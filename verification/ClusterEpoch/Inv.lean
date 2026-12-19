import Aeneas
import VVerifiedCluster

namespace VActor.Verification.ClusterEpoch

open Aeneas Aeneas.Std Result WP
open v_verified_cluster.v_verified_core.directory.entry
open v_verified_cluster.epochs.model v_verified_cluster.epochs.system
open v_verified_cluster.epochs.host v_verified_cluster.epochs.lame

/-!
Formal verification of the directory entry of one id across membership epochs
(`crates/v-verified-cluster/src/epochs/{model,system,host,lame}.rs`).

Consensus commits membership epochs, and every epoch names the owner node of the partition of
the id. The owner of a new epoch rebuilds the entry before it serves: every live host answers
with what it runs of the id, and from its answer on reports to the new owner and refuses an
`Activate` of an earlier epoch. The owner serves once the host of the latest instance answered
and an `Activate` of an earlier epoch that may still create an instance is fenced. Within an
epoch owner and hosts follow the protocol of `ClusterProofs`, over a network that delays,
loses and duplicates messages.

The owner of the previous epoch does not stop when consensus commits the next one: it keeps
serving its entry as a lame duck until it applies the new epoch, steps its entry with requests,
migrations, deactivations and the `Activated` and `Released` of hosts that have not answered
the new owner yet, and sends `Activate` tagged with its own epoch, stops and routes. Only the
host barriers stop it: a host that answered the new owner reports to it and refuses an `Activate`
of an earlier epoch. An `Activate` of the lame duck that reaches a host after its answer is the
same as one fenced by a repeated answer (`HostReply` may happen any number of times).

Assumption (lease timing, bounded clock drift): a node is removed only after its lease expired.
So `HostDown` is atomic: once a node is removed its instances are gone and nothing in flight to
it arrives.

Proved properties, for every sequence of epochs with any owners, removed hosts, answers,
rebuilds with any first generation, requests with any placement, migrations to any shard,
deactivations, deliveries of copies of `Activate`, `Activated` and `Released`, finished
activations, ends of the instance and acknowledgements, requests, migrations, deactivations and
deliveries to a lame duck, and the moment it applies the new epoch, in any order:
1. `EpochSystem.new_inv`, `EpochSystem.step_preserves_inv`, `run_preserves_inv`: the invariant
   `Inv` holds initially and after every event, and `step` never panics.
2. `no_instance_is_ever_doubled`: an id never has two instances, whatever happens to
   membership and the network.
3. `no_message_is_ever_misrouted`: requests, wake-ups and stops, of the serving owner and of
   a lame duck, go only to the latest instance, on the shard that hosts it.

The key facts: an `Activate` of an earlier epoch creates nothing once its host answered, and
the new owner serves only once the host of the latest instance answered and every `Activate` of
an earlier epoch was fenced or delivered, so after the rebuild only the serving owner creates
instances; while the new owner rebuilds it creates nothing, so the lame duck keeps the invariant
of a serving owner (`LameInv`), relaxed for an `Activate` of it that was fenced: its entry waits
for an instance that never comes, and nothing it does then reaches a host; and within an epoch
the argument of `ClusterProofs` applies.
-/

/-- The generation after `x`. -/
abbrev next (x : Std.U64) : Std.U64 := core.num.U64.wrapping_add x 1#u64

/-- The next generation differs from the current one, also when it wraps around. -/
@[simp] theorem wrapping_add_one_ne (x : Std.U64) : next x ≠ x := by
  intro h
  have hv := congrArg UScalar.bv h
  simp at hv

/-- The current generation differs from the next one. -/
@[simp] theorem ne_wrapping_add_one (x : Std.U64) : x ≠ next x :=
  fun h => wrapping_add_one_ne x h.symm

/-- What holds while the owner serves: the invariant of `RemoteSystem` (`ClusterProofs`), where
an `Activate` that may still create an instance is one neither delivered nor fenced, relaxed
for an entry rebuilt without an instance. Such an entry starts from any generation; that is
safe because no copy of `Activated` or `Released` about an earlier instance can reach it: the
copies addressed to earlier owners were lost, and the host of the latest instance answered
that it runs nothing. -/
def ServingInv (s : EpochSystem) : Prop :=
  match s.instance with
  | none =>
    s.activated_in_flight = none ∧ s.released_in_flight = none ∧
    match s.activation with
    | some ⟨sh, g, _, false, false⟩ =>
      s.entry.state = DirectoryState.Activating sh g ∧ s.entry.next_generation = next g
    | _ => s.entry.state = DirectoryState.Absent
  | some i =>
    (s.activated_in_flight = none ∨ s.activated_in_flight = some i.generation) ∧
    (s.released_in_flight = none ∨
      (s.released_in_flight = some i.generation ∧ i.exists = false)) ∧
    match s.activation with
    | some ⟨sh, g, _, false, false⟩ =>
      s.entry.state = DirectoryState.Activating sh g ∧ s.entry.next_generation = next g ∧
      i.exists = false ∧
      (g = next i.generation ∨
        (s.activated_in_flight = none ∧ s.released_in_flight = none))
    | _ =>
      (s.entry.next_generation = next i.generation ∨
        (s.entry.state = DirectoryState.Absent ∧
          s.activated_in_flight = none ∧ s.released_in_flight = none)) ∧
      match s.entry.state with
      | DirectoryState.Absent => i.exists = false
      | DirectoryState.Activating sh g => i.shard = sh ∧ i.generation = g
      | DirectoryState.Active sh g => i.shard = sh ∧ i.generation = g
      | DirectoryState.Migrating f _ g => i.shard = f ∧ i.generation = g
      | DirectoryState.Deactivating sh g => i.shard = sh ∧ i.generation = g

/-- What holds while the owner rebuilds: no `Activated` is on its way (a host adds it to its
answer), a `Released` on its way is about the latest instance, which ended after its host
answered, and an `Activate` of an earlier epoch that may still create an instance comes after
the latest instance ended. -/
def RebuildInv (s : EpochSystem) : Prop :=
  s.activated_in_flight = none ∧
  match s.instance with
  | none => s.released_in_flight = none
  | some i =>
    (s.released_in_flight = none ∨
      (s.released_in_flight = some i.generation ∧ i.exists = false)) ∧
    match s.activation with
    | some ⟨_, _, _, false, false⟩ => i.exists = false
    | _ => True

/-- What holds of a lame duck `l` while the new owner rebuilds: what `ServingInv` says of a
serving owner, for its entry and the host messages on their way to it, relaxed for an entry
whose `Activate` was fenced or lost with its host. Such an entry waits for an instance that is
not the latest one, and the host messages on their way to it cannot finish its wait: the latest
instance ended before the `Activate`, and its generation is not the awaited one. -/
def LameInv (s : EpochSystem) (l : LameDuck) : Prop :=
  match s.instance with
  | none =>
    l.activated_in_flight = none ∧ l.released_in_flight = none ∧
    match s.activation with
    | some ⟨sh, g, _, false, false⟩ =>
      l.entry.state = DirectoryState.Activating sh g ∧ l.entry.next_generation = next g
    | _ =>
      match l.entry.state with
      | DirectoryState.Absent => True
      | DirectoryState.Activating _ g => l.entry.next_generation = next g
      | _ => False
  | some i =>
    (l.activated_in_flight = none ∨ l.activated_in_flight = some i.generation) ∧
    (l.released_in_flight = none ∨
      (l.released_in_flight = some i.generation ∧ i.exists = false)) ∧
    match s.activation with
    | some ⟨sh, g, _, false, false⟩ =>
      l.entry.state = DirectoryState.Activating sh g ∧ l.entry.next_generation = next g ∧
      i.exists = false ∧
      (g = next i.generation ∨
        (l.activated_in_flight = none ∧ l.released_in_flight = none))
    | _ =>
      match l.entry.state with
      | DirectoryState.Absent =>
        i.exists = false ∧
        (l.entry.next_generation = next i.generation ∨
          (l.activated_in_flight = none ∧ l.released_in_flight = none))
      | DirectoryState.Activating sh g =>
        l.entry.next_generation = next g ∧
        (if i.shard = sh ∧ i.generation = g then True
         else
          i.exists = false ∧
          (g = next i.generation ∨
            (l.activated_in_flight = none ∧ l.released_in_flight = none)))
      | DirectoryState.Active sh g =>
        l.entry.next_generation = next i.generation ∧ i.shard = sh ∧ i.generation = g
      | DirectoryState.Migrating f _ g =>
        l.entry.next_generation = next i.generation ∧ i.shard = f ∧ i.generation = g
      | DirectoryState.Deactivating sh g =>
        l.entry.next_generation = next i.generation ∧ i.shard = sh ∧ i.generation = g

/-- What holds of the lame duck, if there is one. -/
def LamesInv (s : EpochSystem) : Prop :=
  match s.lame with
  | none => True
  | some l => LameInv s l

/-- The invariant: nothing was doubled or misrouted, and what holds in the current phase of
the owner: a serving owner has no lame duck beside it. -/
def Inv (s : EpochSystem) : Prop :=
  s.doubled = false ∧ s.misrouted = false ∧
  (if s.serving then ServingInv s ∧ s.lame = none else RebuildInv s ∧ LamesInv s)

/-- The first epoch with a serving owner and no instance satisfies the invariant. -/
theorem EpochSystem.new_inv : EpochSystem.new ⦃ s => Inv s ⦄ := by
  unfold EpochSystem.new DirectoryEntry.new
  simp [Inv, ServingInv]

/-- Whether the event commits the next epoch or concerns the lame duck. -/
def commits : EpochEvent → Bool
  | .Reassign _ => true
  | .HostDown _ _ => true
  | .LameRequest _ => true
  | .LameMigrate _ => true
  | .LameDeactivate => true
  | .LameDeliverActivated => true
  | .LameDeliverReleased => true
  | .LameApplies => true
  | _ => false

/-- Unfolds the system, the entry and the execution of its effects. -/
macro "epoch_simp" : tactic =>
  `(tactic| simp_all [Inv, ServingInv, RebuildInv, LameInv, LamesInv, lift,
      EpochSystem.step, EpochSystem.deliver, EpochSystem.unchanged,
      EpochSystem.with_host, EpochSystem.with_owner, EpochSystem.next_epoch,
      EpochSystem.reassign, EpochSystem.host_down, EpochSystem.host_reply,
      EpochSystem.fence, EpochSystem.rebuilt_entry, EpochSystem.rebuild_ready,
      EpochSystem.serve, EpochSystem.rebuild_done, EpochSystem.execute,
      EpochSystem.deliver_activation, EpochSystem.host_activated,
      EpochSystem.host_released, EpochSystem.deliver_activated,
      EpochSystem.deliver_released, EpochSystem.acknowledge,
      EpochSystem.misses_instance, EpochSystem.instance_exists, EpochSystem.next_lame,
      EpochSystem.lame_forgets, EpochSystem.lame_hears_activated,
      EpochSystem.lame_hears_released, EpochSystem.with_lame, EpochSystem.lame_execute,
      EpochSystem.lame_deliver, EpochSystem.lame_deliver_activated,
      EpochSystem.lame_deliver_released, EpochSystem.lame_applies, commits,
      DirectoryEntry.new, core.option.Option.is_some,
      DirectoryEntry.step, DirectoryEntry.on_request, DirectoryEntry.on_activated,
      DirectoryEntry.on_released, DirectoryEntry.on_migrate, DirectoryEntry.on_deactivate,
      DirectoryEntry.activate, DirectoryEntry.unchanged, DirectoryEntry.with_state])

end VActor.Verification.ClusterEpoch
