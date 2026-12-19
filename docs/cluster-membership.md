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
`Activated` and `Released` on their way. `verification/ClusterEpochProofs.lean` proves for every
sequence of events that an id never has two instances (`no_instance_is_ever_doubled`) and that
requests, wake-ups and stops go only to the latest instance (`no_message_is_ever_misrouted`).
`crates/v-verified-core/src/cluster/epoch/system_tests.rs` has scenarios and a property test
over the same events.

| Event | Meaning |
| --- | --- |
| `Reassign { owner }` | Consensus commits the next epoch with `owner` (possibly the same node). The previous owner stopped serving before the commit. |
| `HostDown { shard, owner }` | Consensus removes the node of `shard` in the next epoch, after its lease expired: its instance ends without `Released`, an `Activate` to it is lost, and it counts as having answered "nothing". |
| `HostReply { shard }` | A host answers the rebuilding owner with what it runs of the id (exists? activated?). From then on it reports to that owner and refuses an `Activate` of an earlier epoch (its barrier is the epoch). |
| `RebuildDone { next_generation }` | The owner serves. Allowed only once the host of the latest instance answered and an `Activate` of an earlier epoch that may still create an instance is fenced (its host answered). |
| `Request`, `Migrate`, `Deactivate` | As in the static cluster, only while the owner serves; a rebuilding owner parks requests. |
| `DeliverActivation`, `HostActivated`, `HostReleased`, deliveries and acknowledgements | As in the static cluster. A message a host sends before its answer goes to the previous owner and is lost; `Activated` after the answer is added to the answer while the owner rebuilds; `Released` after the answer reaches the owner once it serves. |

The rebuilt entry: an instance reported as existing and activated is `Active`, one reported as
existing only is `Activating`, otherwise `Absent`. With an instance the next generation is the
one after it; without one it is `next_generation`, which is any value: the proof covers every
choice, because no message about an earlier instance can reach the new owner.

### Assumption: lease timing

`Reassign` and `HostDown` are atomic in the model. In the system they rest on leases and a
bound on clock drift:

- An owner serves a partition only while it holds a lease. The next epoch is committed only
  after the previous owner handed the partition over (it stopped serving and said so), or after
  its lease expired by the clock of the committing leader, with the drift bound added.
- A node is removed only after its lease expired the same way. A node that cannot renew its
  lease stops serving and stops its instances before the lease runs out by its own clock
  (self-fencing), so by the time it is removed its instances are gone and it handles nothing
  that is still in flight to it.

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

Generations stay as in the static cluster in this step. The scheme `epoch << 32 | counter` is
needed once owners rebuild entries across epochs (step 4): a rebuilt entry without an instance
starts at `epoch << 32`.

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

- Rejoining does not wait until the hosted instances finished stopping; with owner rebuild
  (step 4) the new incarnation answers for what it still runs.
- The owner entries a fenced node kept stay in memory; nothing reads them while it is fenced,
  and step 4 rebuilds them per epoch.
- Raft itself does not depend on leases: a fenced voter keeps voting.

## Step 4 onwards: plan

### Membership state and owners

- `Membership { epoch, members: [(NodeId, incarnation, endpoint)] }` is the replicated state.
  Every committed change increments the epoch.
- The owner of an id is derived from the members as today (rendezvous hashing over live
  members), so consensus stores no table of owners: removing a node moves only its keys,
  adding one only the keys it wins.
- A restarted node is a new incarnation: it rejoins as a new member in a new epoch. Its old
  incarnation is removed (or replaced in the same change), so nothing from before the restart
  is trusted.

### `ClusterActor` as the home of membership

`ClusterActor` (already the home of configuration and peer status) holds the Raft handle:

- It applies committed membership changes and publishes `MembershipChanged { epoch, members }`
  to the directories of every actor type on the node.
- It renews the lease of the node and self-fences when renewal fails: it tells the directories
  to stop serving as owners and the hosts to stop their instances.
- On the leader it is the failure detector: peer statuses (`PeerChanged`) and missed lease
  renewals lead to a proposal to remove the node once its lease expired.
- Join and leave go through it: `JoinCluster` on a new node, a graceful `LeaveCluster` that
  hands partitions over before the node is removed.

The configuration fingerprint in the handshake becomes the cluster identity plus the epoch: a
node with an older epoch is not rejected but brought up to date by Raft.

### Owner rebuild protocol on the wire

Directory messages carry the epoch of the sender:

- `Activate`, `Stop` and `Watch` from an owner carry its epoch. A host refuses them with
  `StaleEpoch { epoch }` when the sender's epoch is below the host's barrier.
- After applying epoch `e`, a new owner sends `Rebuild { epoch: e, partition }` to every live
  member. The host raises its barrier for the partition to `e` and answers `RebuildReply` with
  every instance it runs of an id of the partition: actor type, id, generation, shard, whether
  it finished its activation. From then on its `Activated` and `Released` for those ids go to
  the new owner, tagged with `e`; the owner ignores messages tagged with another epoch.
- The owner serves the partition once every live member answered. That is stricter than the
  model (which needs only the host of the latest instance and the hosts of activations still
  in flight), so the proof applies.
- Requests that reach an owner that is rebuilding are parked; requests that reach a node that
  is no longer the owner are answered with `NotOwner { epoch }`, and the sender retries after it
  learned the epoch.

### Generation numbering across epochs

The proof allows any first generation for an entry rebuilt without an instance and requires
the one after the reported generation otherwise. Proposal: a generation is `epoch << 32 |
counter`; a rebuilt entry without an instance starts at `epoch << 32`, one with an instance
continues after the reported generation. A host creates an instance only for an `Activate` of
an epoch not below its barrier and a generation it has not seen, and a restarted host starts
with no history but a barrier equal to the epoch it joined in.

### Order of the next steps

1. Membership state machine and openraft in `ClusterActor`, Raft frames on the TCP transport,
   in-memory log; static bootstrap from the configuration. Tests with nodes in one process
   (done, step 2 above).
2. Leases, self-fencing and the failure detector; `HostDown` by lease expiry (done, step 3
   above).
3. Epoch-tagged directory protocol, host barriers, owner rebuild and parked requests in
   `ClusterDirectory`, following `EpochSystem`.
4. Joins, graceful leaves and handoff of partitions.
5. Failure tests: kill, restart and partition nodes under load and check the one-instance
   invariant from the instances' own reports.

## Open questions

Settled: openraft as the library, a fixed set of voters with learners, the log in memory
(step 2); leases of 10 s with a drift bound of 500 ms by default, configurable, and a fenced or
restarted node always as a new incarnation (step 3).

1. Requests while an owner rebuilds: park them (proposed) or fail fast with a retry hint?
2. Owners per id by rendezvous hashing (proposed, rebuild per node that changed) or a fixed
   number of partitions with an owner table in the replicated state (rebuild per partition,
   allows balancing owners)?
3. Generation scheme: `epoch << 32 | counter` (proposed) or another split of the 64 bits?
