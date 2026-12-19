# Cluster membership and epochs

The static cluster (`docs/cluster.md`) has a fixed node list: an owner retries a request to a
node that is down forever, a restarted node forgets the entries it owned and the generations it
saw, and nodes cannot join or leave. This document plans how the cluster survives node failure,
restart and membership changes.

The rule: **consensus decides membership only**, never a single activation. Consensus commits
membership epochs; an epoch names the members and, through them, the owner of every partition
of ids. Everything per id stays the owner/host protocol of the static cluster, extended by
epochs: a new owner rebuilds the entries of its partitions from what the hosts answer, and
hosts refuse what owners of earlier epochs send once they answered the new one.

## Step 1: the verified model (done)

`v_verified_core::cluster::epoch::EpochSystem` models one id: the epoch and its owner, whether
the owner serves, its `DirectoryEntry` (the one of the static cluster, unchanged), the latest
instance on its host, the latest `Activate` with the epoch of its sender, and the copies of
`Activated` and `Released` on their way. Beside the owner that rebuilds, the owner of an earlier
epoch may still serve: it has not applied the new epoch yet (the lame duck, with its own entry
and its own copies of `Activated` and `Released`). `verification/ClusterEpochProofs.lean` proves for every
sequence of events that an id never has two instances (`no_instance_is_ever_doubled`) and that
requests, wake-ups and stops go only to the latest instance (`no_message_is_ever_misrouted`).
`crates/v-verified-core/src/cluster/epoch/system_tests.rs` has scenarios and a property test
over the same events.

| Event | Meaning |
| --- | --- |
| `Reassign { owner }` | Consensus commits the next epoch with `owner` (possibly the same node). A serving previous owner becomes the lame duck: it keeps its entry and the host messages on their way to it. |
| `HostDown { shard, owner }` | Consensus removes the node of `shard` in the next epoch, after its lease expired: its instance ends without `Released`, an `Activate` to it is lost, and it counts as having answered "nothing". |
| `HostReply { shard }` | A host answers the rebuilding owner with what it runs of the id (exists? activated?). From then on it reports to that owner and refuses an `Activate` of an earlier epoch (its barrier is the epoch). |
| `RebuildDone { next_generation }` | The owner serves. Allowed only once the host of the latest instance answered and an `Activate` of an earlier epoch that may still create an instance is fenced (its host answered). |
| `Request`, `Migrate`, `Deactivate` | As in the static cluster, only while the owner serves; a rebuilding owner parks requests. |
| `DeliverActivation`, `HostActivated`, `HostReleased`, deliveries and acknowledgements | As in the static cluster. A message a host sends before its answer goes to the lame duck (lost if there is none); `Activated` after the answer is added to the answer while the owner rebuilds; `Released` after the answer reaches the owner once it serves. |
| `LameRequest`, `LameMigrate`, `LameDeactivate`, `LameDeliverActivated`, `LameDeliverReleased` | The lame duck steps its entry and executes what it decides: `Activate` tagged with its own epoch, `Stop`, routes and wake-ups. Only while the new owner rebuilds. |
| `LameApplies` | The lame duck applied the new epoch and stops serving. When the new owner serves, the lame duck can do nothing more and is dropped: every host answered, so its `Activate` and `Stop` are refused. |

The rebuilt entry: an instance reported as existing and activated is `Active`, one reported as
existing only is `Activating`, otherwise `Absent`. With an instance the next generation is the
one after it; without one it is `next_generation`, which is any value: the proof covers every
choice, because no message about an earlier instance can reach the new owner.

### Assumption: lease timing

`HostDown` is atomic in the model. In the system it rests on leases and a bound on clock drift:
a node is removed only after its lease expired by the clock of the committing leader, with the
drift bound added. A node that cannot renew its lease stops serving and stops its instances
before the lease runs out by its own clock (self-fencing), so by the time it is removed its
instances are gone and it handles nothing that is still in flight to it.

`Reassign` needs no such assumption: the previous owner may serve on as the lame duck, and the
proof shows that the host barriers are enough.

If clocks drift more than the bound, or a paused process (GC, VM migration, `SIGSTOP`) resumes
after its lease ended without checking it, two owners or two instances can exist. The proof
does not cover that; the implementation must check the lease before every effect it executes
as owner and before every message an instance handles.

### Not covered by the model

- Liveness: that a rebuild finishes, a parked request is answered, an epoch is committed.
- Consensus itself: epochs are assumed totally ordered and agreed on by every node.
- Several ids and partitions: the model has one id, and the owner of a partition is the owner of
  each of its ids. Partitions are independent, so the property holds per id.
- Generation deduplication on a host across epochs is abstracted as "a delivered `Activate`
  creates nothing again".

## Step 2: consensus on membership (done)

Decisions: **openraft** 0.10.2 as the Raft library, a **limited set of voters** from the
configuration with every other node a learner, and the Raft log **in memory**.

### Where it runs

The crate `v-membership` holds the consensus; `v-core::cluster` holds only its interface
(`MembershipConsensus`, `MembershipConsensusFactory`, `RaftClient`, `RaftInbox`,
`Membership`), so v-core and v-runtime do not depend on openraft.

- `ClusterActor` owns the consensus: its factory starts it when the actor is created
  (`VRuntimeBuilder::with_cluster_membership`, or `TcpCluster::with_membership`), and
  `on_shutdown` stops it.
- Openraft runs with its `single-threaded` feature on the tokio runtime of the executor thread of
  `ClusterActor` (the pinned actor's thread, a `current_thread` runtime with a `LocalSet`): its
  tasks are spawned with `spawn_local` there, and the log and the state machine are shared
  through `Rc`. This needs openraft's `tokio-rt` feature next to `serde` and `single-threaded`.
  An `AsyncRuntime` over `v-async-runtime` was not possible: openraft's runtime needs `spawn`,
  sleeping, timeouts, mpsc/oneshot/watch channels and a mutex, while `v-async-runtime` offers
  only spawning of `Send` closures; the executors are tokio already, so `TokioRuntime` runs on
  them as they are.
- Messages from other nodes do not pass through the mailbox of `ClusterActor`: the transport
  hands them to the `RaftInbox` it got from `GetRaftInbox` when the server started, a channel to
  a task of the consensus on the same thread. A join that waits for the leader therefore holds
  up no heartbeat.

### Voters and learners

`ClusterConfig::voters` are the voters: by default the first three nodes by id
(`DEFAULT_VOTERS`), or a chosen set of 1 to 7 (`with_voters`). They are part of the
fingerprint, so every node agrees on them or the handshake refuses it. Every voter starts the
consensus with `initialize(voters)`, all with the same voters, so whichever does it first, they
agree; the others' calls fail harmlessly.

`JoinCluster` sends `Join(member)` to the leader (found from the metrics of the local node, or
by asking each voter in turn, following `NotLeader` hints, for up to 10 s). The leader adds the
node as a learner if Raft does not know it yet, promotes it if it is a configured voter that
does not vote yet, and commits `Register(member)` with the incarnation of the node.
`LeaveCluster` and `RemoveNode(node)` commit `Unregister(node)` and then take the node out of the
voters (joint consensus) or the learners.

### State machine and epochs

The replicated state is `MembershipState`: the voters and learners as openraft keeps them, the
registered members (node with endpoint, incarnation) and the epoch. The epoch is the log index
of the last entry that changed the membership: a membership entry of openraft, a registration
of a new incarnation or an unregistration. Every node applies the same log, so it gets the same
epoch for the same membership, and epochs only grow. A blank entry of a new leader or a
registration that repeats the registered incarnation is no change.

After every applied change the consensus hands the `Membership { epoch, voters, learners,
members }` to `ClusterActor` (`MembershipApplied`), which keeps it and passes it on to every
listener registered with `SubscribeMembership`: this is the `MembershipChanged` broadcast. Who
listens (the directories, to rebuild owners) is item 3 of the order below. `GetMembership`
answers the leader known to the node and the current membership.

### On the wire

Raft messages are new TCP frame kinds, `Raft` and `RaftReply` (protocol version 2), on the
connections of the peer actors. The payload is a postcard `RaftRequest`: `Append`, `Vote`,
`PreVote`, `Snapshot` (the whole state machine, a few hundred bytes) and the membership changes
`Join` and `Remove`; the answer a `RaftResponse`. Openraft's `AppendResult` is not
serializable, so `AppendReply` carries it.

The handshake keeps the configuration fingerprint as the identity of the cluster rather than a
separate cluster id: which nodes may take part is still the configured node list, and the
voters are part of it. The fingerprint is also the `cluster_name` of openraft. A cluster id that
admits nodes outside the configuration belongs to joins of new nodes (item 4 of the order below).

### In-memory log: what it means

- A node that restarts comes back with an empty log and vote, as a new incarnation (the clock at
  its start). A learner or a voter that restarts while the other voters keep a majority is
  brought up to date by the leader (entries or a snapshot) and registers its new incarnation.
- A voter that restarts lost its vote and log; this is safe only while the voters that kept
  theirs are a majority of the voters. If a majority of voters restart, entries committed by
  them can be lost and two leaders of the same term become possible. Restart voters one at a time
  and only after they caught up.
- A cluster that restarts as a whole starts again from its configuration: the voters initialize
  a new log, epochs start again from the beginning, and nothing from before is kept. Epochs are
  therefore only comparable within one run of the cluster; the owner rebuild must not let a barrier from an
  earlier run outlive it (hosts restart too, so their barriers start empty).

### Tests

`crates/v-membership/tests/membership_tests.rs` runs four nodes in one process, each with its
runtime and TCP transport on local ports: three voters and one learner elect a leader and agree
on voters, learners and members; removing the learner and taking it back are two later epochs;
when the leader stops, the two other voters elect one of them, which removes the stopped node.
`state_machine/state_tests.rs` checks which entries start an epoch. The tests use real time
(elections take about a second): a deterministic run with tokio's paused clock is possible,
since openraft runs on tokio, but the TCP connections run on real I/O; it is left for the
failure tests.

### Not done in step 2

- Leases, self-fencing and the failure detector: step 3 below.
- Directories do not listen to the membership yet, and owners are still computed from the
  configured node list.

## Step 3: leases, failure detection and self-fencing (done)

A node acts as a member only while it holds a lease; the leader removes a member only once its
lease must have run out. This is the assumption the proof of step 1 makes about `HostDown`: by
the time a node is removed, it stopped acting and its instances are gone.

### Settings

`ClusterConfig::lease` holds the `LeaseSettings`: the lease `L` (default 10 s), the drift bound
`D` (default 500 ms) and the renew interval (default `L / 3`). `LeaseSettings::new` refuses
settings that do not leave two renewals before the node stops acting
(`2 * renew < L - 2 * D`). They are part of the fingerprint: nodes that time leases
differently refuse each other at the handshake.

### Renewal and the failure detector

- Every member renews with the leader every renew interval: a `Renew(member)` Raft frame, no log
  entry. The leader first confirms with a quorum that it still leads (`ensure_linearizable`
  with `ReadIndex`), then checks that the incarnation is the registered one, and records the
  renewal at its clock, in memory only (`LeaderLeases`). A join counts as a renewal.
- A leader that takes over knows no earlier renewal: it counts every lease from its takeover.
- On the leader the failure detector runs every half renew interval: a member whose last
  renewal (or the takeover, if later) is `L + D` old by the leader's clock is unregistered in a
  new epoch (the `HostDown` of the model). A learner also leaves Raft; a voter stays a voter, so
  the quorum keeps its size and the voter registers again when it comes back. An explicit
  `RemoveNode` still takes a voter out of the voters.
- A renewal from an incarnation that is not registered any more is answered `NotMember`.

### Self-fencing and rejoin

The node keeps its lease in a `v_core::cluster::Lease`: after a renewal sent at `s` by its
monotonic clock was granted, it acts until `s + L - D`. `Lease::is_held` compares that deadline
with the clock, so whatever checks it stops at the deadline even before the consensus notices.
When the deadline passes without a newer grant, or the leader answers `NotMember`, the node
fences itself (`Lease::fence`):

- every `ClusterDirectory` given the lease (`with_lease`, the lease comes from
  `TcpCluster::lease`) asks every instance it hosts to stop gracefully;
- without the lease a directory refuses owner requests (`ClusterError::Fenced`), sends no
  directory request, not even an owner's effect it was retrying, and answers an `Activate` as
  an instance that is gone (`Released`) after recording the generation as seen, so it creates
  nothing;
- the cluster actor publishes `MembershipEvent::Fenced { incarnation }` to its subscribers;
- the node rejoins as a new incarnation (the clock, and at least the old one plus one) until a
  leader registers it, which replaces the old incarnation in a new epoch, and then publishes
  `MembershipEvent::Rejoined(member)`. Every applied membership is published as
  `MembershipEvent::Changed`.

Step 4 subscribes the directories to these events to rebuild owners.

### The timing inequality

Let the node send its last granted renewal at real time `s`, and let every clock run at a rate
within `ρ` of real time.

- The node stops acting by real time `s + (L - D)(1 + ρ)`.
- The leader that granted the renewal received it at `r >= s` and recorded it after its quorum
  round, at `c >= r`; it removes the node no earlier than real time `c + (L + D)(1 - ρ)`.
- A successor takes over at `t > s`: the granting leader started its quorum round after `r`,
  so a voter that answered it voted for the successor only afterwards. The successor removes
  the node no earlier than `t + (L + D)(1 - ρ)`.

So the node stops acting strictly before any leader may remove it when
`(L - D)(1 + ρ) < (L + D)(1 - ρ)`, that is `ρ < D / L`: 5 % with the defaults, far above the
drift of real clocks. A deposed leader that has not noticed yet grants nothing, since it cannot
complete the quorum round. `lease_timing_tests.rs` checks the inequality with `LeaderLeases`
and `Lease` over clocks that run up to `D / (2L)` fast or slow, with and without a successor;
weakening the node's deadline to `s + L` makes it fail.

What the inequality does not cover is the same as in step 1: a process paused after it checked
the lease and before the effect it checked for, and clocks outside the bound.

### Generations

Generations stay as in the static cluster in this step; step 4 introduces `epoch << 32 |
counter`.

### Tests

- `crates/v-core/src/cluster/lease_tests.rs`: the lease handle (deadline, no shortening, fence
  hooks) and the settings check.
- `crates/v-core/tests/cluster/cluster_directory.rs`: a fenced node stops the instance it hosts,
  refuses to resolve and answers `Activate` as gone without creating an instance.
- `crates/v-membership/src/lease/leader_leases_tests.rs`: removal exactly `L + D` after the last
  renewal, a new leader waiting a full lease after taking over.
- `crates/v-membership/tests/membership/lease_tests.rs`, four nodes over TCP with a lease of
  2 s, a drift bound of 200 ms and renewals every 400 ms: a healthy cluster removes nobody over
  two leases; a learner whose consensus messages are cut fences itself before the leader
  removes it in a later epoch, and rejoins as a new incarnation once it can talk again; when the
  leader stops, the new leader removes it no earlier than `L + D` after it stopped, and nobody
  else fences. These run on real time (each a few seconds; nextest gives them 30 s): the TCP
  connections and the executors of every node have their own runtimes, so tokio's paused
  clock cannot drive them. The timing logic itself is tested without I/O, as above.

### Limits of step 3

- Rejoining did not wait until the hosted instances finished stopping; step 4 does.
- The owner entries a fenced node kept stayed in memory; step 4 drops them.
- Raft itself does not depend on leases: a fenced voter keeps voting.

## Step 4: epochs in the directory (done)

`ClusterDirectory` follows the membership: the owners of an epoch are chosen among its members,
an owner rebuilds its entries from the reports of every member before it serves in a new epoch,
and hosts refuse owners of earlier epochs once they answered a later one. Code:
`crates/v-core/src/cluster/{epochs,owner_ops,rebuild,host,directory}.rs`.

### Wiring

`ClusterDirectory::with_lease(lease)` switches a directory from the static view to the
membership: until it applied a membership that includes the node it owns nothing, and its host
refuses every `Activate` (its barrier is closed). The directory takes every `MembershipEvent`
of the node through `ClusterDirectory::membership_listener()`, given to the cluster actor with
`SubscribeMembership`, which also hands over the current membership at once. A directory without
a lease keeps the static view: epoch 0, every configured node a member, serving from the start,
the same owners and generations as before.

### The view of the epochs

`Epochs` holds the epoch, its members, the phase of the node and the owner entries of the epoch,
under one lock:

| Phase | Meaning |
| --- | --- |
| `Serving` | Owns the ids that hash to it among the members, and serves them. |
| `Rebuilding` | A member in a new epoch: owner requests park until the rebuild is done. |
| `Unknown` | No membership applied yet. |
| `Outside` | Not a member of the epoch: owns nothing. |
| `Behind` | A host answered a rebuild of a later epoch: waits until it applies that one. |
| `Fenced` | The node fenced itself: owns nothing until it rejoined in a later epoch. |

Every new epoch, a fence and falling behind retire every entry: a caller parked on one asks
again, and an owner effect in progress ends with a retry. Entries are created and retired under
the lock of the view, so no entry of an earlier epoch serves in a later one. Owners are
rendezvous hashing over the member ids, the same hash as the static cluster, so removing a node
moves only its keys and adding one only the keys it wins.

### Protocol

Every `DirectoryRequest` carries the epoch of its sender (0 in a static cluster).

| Request or answer | Meaning |
| --- | --- |
| `Rebuild` (owner → every member) | Report every instance of the actor type; refuse owners of earlier epochs from now on. |
| `Rebuilt { instances }` | The answer: id, generation and whether each instance finished its activation. |
| `StaleEpoch { barrier }` | A host that answered the rebuild of `barrier` refuses `Activate`, `Stop` or `Watch` of an earlier epoch. |
| `NotOwner { epoch }` | The node does not own the id in its epoch; the sender asks again once it applied `epoch`. |
| `NotYet` | The owner has not applied the sender's epoch, is behind or fenced, or rebuilds for longer than it parks a request (1 s); the sender asks again. |

- **Host barrier.** A host admits an instance with its barrier read-locked; a rebuild raises
  the barrier and reports the instances under the write lock. So every instance an owner of an
  earlier epoch created is in the report, and none is created after it. A host also raises its
  barrier when its node applies an epoch: refusing more than the model requires only makes
  owners ask again.
- **Rebuild.** The first owner request in a new epoch drives the rebuild; later ones wait for
  it, at most 1 s, then answer `NotYet`. A driver that is dropped (a caller that gave up) hands
  the rebuild to the next request. The owner asks every member, itself directly, until each
  answered; it gives up when the view leaves the epoch, and falls behind when a member answers
  `StaleEpoch`. It serves once all answered, which is stricter than the model (the host of the
  latest instance and the hosts of activations still in flight). The entry of each reported id
  it owns is `Active` if the instance finished its activation and `Activating` otherwise, with
  the next generation after it; an id without a report gets an `Absent` entry on its first
  request. Two members may report two generations of one id when an older owner moved it while
  they answered; the earlier one ended before the later one started, so the latest is kept.
- **Callers.** `ClusterAddress` and the directory's `resolve`, `migrate` and `deactivate` ask the
  owner of the id in the node's view, with the node's epoch, and ask again on `NotOwner` (after
  the view reached that epoch) and `NotYet` (after a pause), for at most four times
  `L + D`. A message the transport could not hand to a host now also clears the cached
  placement, so the next one asks the owner: a killed host is never asked again forever.
- **Owner effects.** `Activate`, `Stop` and `Watch` carry the epoch of the entry. `StaleEpoch`
  makes the owner fall behind and the caller ask again in the later epoch. An effect retried
  over a lossy network stops once the node left the epoch of the entry, so a request to a host
  that is gone for good ends with the epoch.

### Generations

A generation is `epoch << 32 | counter`. An entry created without an instance starts at
`epoch << 32`, above every generation of an earlier epoch while an owner uses fewer than 2^32
generations of one id per epoch; a rebuilt entry continues after the reported generation, as
the model requires. A host creates an instance only for an `Activate` of an epoch not below its
barrier and a generation newer than every one it saw of the id. In a static cluster the epoch is
0 and generations are as before.

### Fence and rejoin

`MembershipEvent::Fenced` drops every owner entry; the lease hook stops every hosted instance
gracefully, and a fenced host answers messages to its instances with `Bounced`. The lease keeper
rejoins only once `Lease::drained` completed, that is every instance the fence stopped has
ended (`Lease::on_drain`, registered by each directory). After `Rejoined` the directory
rebuilds in the first epoch later than the one it fenced in.

### Where the runtime goes beyond the model

An owner that stays a member (a node joins and wins some of its ids, or another node is removed
and the owner keeps its ids) serves the earlier epoch until it applies the new one. The model
covers this since the lame duck was added to `EpochSystem` (step 1): while the new owner
rebuilds, the lame duck steps its entry, sends `Activate` with its own epoch, stops and routes,
and hears `Activated` and `Released` from hosts that have not answered yet; the proof
(`LameInv` in `ClusterEpochProofs.lean`) shows that this never doubles an instance and never
routes or stops anything but the latest instance. The host barrier is what makes it hold: an
`Activate` of the lame duck either reaches its host before the host answered, and the instance
is in the answer, or is refused.

What the model still leaves out:

- The model has one lame duck, the last owner that served. Owners of epochs that never served
  (consensus moved on during their rebuild) never executed anything, so there is nothing of
  theirs to model.
- A host refuses an `Activate` of an earlier epoch by remembering the highest epoch it answered.
  The model marks only the `Activate` in flight as fenced when its host answers; an `Activate`
  of the lame duck that reaches a host after its answer is the same as one fenced by a repeated
  answer, since `HostReply` may happen any number of times.
- Once the new owner serves, the model drops the lame duck. In the runtime it may still route a
  request before it applies the epoch; its `Activate` and `Stop` are refused by every host, and
  a routed request names the generation: the host hands it to that instance while it runs and
  bounces it otherwise. Generations of different owners differ (`epoch << 32`), so a late route
  never reaches a newer instance by accident. This is about where a message goes, not about how
  many instances exist; the model does not need distinct generations for its properties.

### Tests

- `crates/v-core/src/cluster/epochs_tests.rs`: the view: static serving, waiting for the
  membership, the first request drives the rebuild and the next ones wait, an abandoned rebuild
  is driven again, `NotOwner` and `NotYet`, retirement of entries, a node outside the
  membership, fence and rejoin, falling behind.
- `crates/v-core/tests/cluster/`: every directory test of the static cluster now runs in epoch 1
  of a membership, so every owner rebuilds first, also over the network that loses and repeats
  requests. `cluster_epochs.rs` adds: a host that answered the rebuild of epoch 2 refuses an
  `Activate` of epoch 1 and accepts one of epoch 2; the ids of a fenced owner move to the others
  once they applied the epoch without it, and a caller that asked meanwhile waits and then gets
  the new instance, started only after the old one ended; senders lose nothing while ten epochs
  come one after another, applied by the nodes at different times, while a balancer moves the
  actor over the lossy network.
- `crates/v-actor/tests/cluster_membership_tests.rs`, four nodes over TCP with leases of 2 s:
  twelve actors hosted by the learner, with senders on the other nodes writing every 10 ms;
  the learner is cut off from consensus (it fences itself, is removed, and rejoins once it can
  talk again) or killed. The actors come back on the other nodes, every sender's messages are
  handled once and in order (after a kill, a message sent again after a refused connection is
  counted once), and no id ever has two instances, counted by the instances themselves. A node
  that joins takes over the ids it wins by a rebuild while senders write: no instance moves or
  is created again.

### Limits of step 4

- A fenced node stops its instances gracefully. The model assumes they are gone when the node
  is removed; the margin is `2D` (the node stops acting at `L - D`, the leader removes it at
  `L + D`), so an instance must finish what it accepted within that, or a new instance may
  start while the old one still handles messages.
- Owners keep serving the epoch before until they apply the next one; the proof covers it
  (see above).
- An owner that rebuilds waits for every member, so a member that is cut off but not yet
  removed delays the owners for up to `L + D` plus detection.
- Hosts report every instance of the actor type in one answer; with many instances per node
  the answer is large. Filtering by the owner, or partitions, would cut it down.

## Step 5 onwards: plan

### `ClusterActor` as the home of membership

`ClusterActor` holds the Raft handle, applies committed membership changes and publishes them
to its subscribers (the directories), renews the lease and fences the node, and on the leader
detects failures (steps 2 to 4). Still planned: a graceful `LeaveCluster` that hands
partitions over before the node is removed, and joins that hand partitions over before the
commit. The configuration fingerprint in the handshake becomes the cluster identity plus the
epoch: a node with an older epoch is not rejected but brought up to date by Raft.

### Order of the next steps

1. Membership state machine and openraft in `ClusterActor`, Raft frames on the TCP transport,
   in-memory log; static bootstrap from the configuration (done, step 2).
2. Leases, self-fencing and the failure detector; `HostDown` by lease expiry (done, step 3).
3. Epoch-tagged directory protocol, host barriers, owner rebuild and parked requests in
   `ClusterDirectory`, following `EpochSystem` (done, step 4).
4. Joins, graceful leaves and handoff of partitions. `EpochSystem` already has an owner that
   keeps serving an earlier epoch (proved); a handover before the commit would shorten the
   time owners park requests.
5. Failure tests: restart nodes under load and check the one-instance invariant from the
   instances' own reports.

## Open questions

Settled: openraft as the library, a fixed set of voters with learners, the log in memory
(step 2); leases of 10 s with a drift bound of 500 ms by default, configurable, and a fenced or
restarted node always as a new incarnation (step 3); requests park while an owner rebuilds, for
at most 1 s before the sender asks again; owners by rendezvous hashing over the members, rebuilt
per epoch; generations `epoch << 32 | counter` (step 4).

1. Partitions with an owner table in the replicated state instead of rendezvous hashing, to
   balance owners and to rebuild per partition?
2. Should a host's rebuild answer be filtered to the ids the asking owner owns?
