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

## Step 2 onwards: plan

### Consensus library

Proposal: **openraft**. It is async (tokio), lets the application provide the network
(`RaftNetwork`) and the storage (`RaftLogStorage`, `RaftStateMachine`), supports joint
consensus for membership changes and learners, and is maintained (used by Databend and
others). `raft-rs` (TiKV) is the alternative: battle-tested but lower level (a synchronous
`RawNode` to drive by hand, protobuf messages), more code on our side. Writing our own Raft is
out of scope.

Raft runs over our TCP transport: new frame kinds for `AppendEntries`, `Vote` and
`InstallSnapshot` with postcard payloads, sent through the existing `PeerActor` connections.
The state machine is small: the membership (members with endpoints and incarnations, the
epoch, leases), so snapshots are a few kilobytes.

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
   in-memory log; static bootstrap from the configuration. Tests with nodes in one process.
2. Leases, self-fencing and the failure detector; `HostDown` by lease expiry.
3. Epoch-tagged directory protocol, host barriers, owner rebuild and parked requests in
   `ClusterDirectory`, following `EpochSystem`.
4. Joins, graceful leaves and handoff of partitions.
5. Failure tests: kill, restart and partition nodes under load and check the one-instance
   invariant from the instances' own reports.

## Open questions

1. Raft library: openraft (proposed) or raft-rs?
2. Voters: every node, or a fixed set of 3 or 5 voters with the other nodes as learners?
3. Raft log storage: in memory (a restart of the whole cluster starts again from the
   configuration) or on disk?
4. Lease length and drift bound: for example a 10 s lease and 500 ms bound. Shorter leases make
   failover faster and self-fencing more frequent under load.
5. Requests while an owner rebuilds: park them (proposed) or fail fast with a retry hint?
6. Owners per id by rendezvous hashing (proposed, rebuild per node that changed) or a fixed
   number of partitions with an owner table in the replicated state (rebuild per partition,
   allows balancing owners)?
7. Generation scheme: `epoch << 32 | counter` (proposed) or another split of the 64 bits?
8. A restarted node always as a new incarnation (proposed), or may it keep its identity when it
   comes back before its lease expired?
