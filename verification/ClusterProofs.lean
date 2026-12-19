import Aeneas
import VVerifiedCluster

namespace VActor.Verification.Cluster

open Aeneas Aeneas.Std Result WP
open v_verified_cluster.v_verified_core.directory.entry
open v_verified_cluster.v_verified_core.directory.system
open v_verified_cluster.remote.model v_verified_cluster.remote.system

/-!
Formal verification of the directory entry of one id in a static cluster, where the owner of
the entry and the hosts of its instances are different nodes
(`crates/v-verified-cluster/src/remote/{model,system}.rs`).

The owner talks to the hosts over a network that delays, loses and duplicates messages. The
owner sends `Activate` until a copy arrives; a host creates an instance only for a generation
it has not seen, so later copies create nothing. Hosts send `Activated` and `Released` until
the owner acknowledges them, so any number of copies of each may arrive, arbitrarily late, or
none. `RemoteSystem` executes what the entry decides and records in `doubled` an instance
created while another existed, and in `misrouted` a request, a wake-up or a stop sent to
anything but the latest instance.

Proved properties, for every sequence of requests with any placement, migrations to any shard,
deactivations, deliveries of copies of `Activate`, `Activated` and `Released`, finished
activations, ends of the instance and acknowledgements, in any order:
1. `RemoteSystem.new_inv`, `RemoteSystem.step_preserves_inv`, `run_preserves_inv`: the
   invariant `Inv` holds initially and after every event, and `step` never panics.
2. `no_instance_is_ever_doubled`: an id never has two instances, however the network treats
   the messages.
3. `no_message_is_ever_misrouted`: requests, wake-ups and stops go only to the latest
   instance, on the shard that hosts it.

The key fact is that the owner starts the next generation only once it heard `Released` of
the current one, and the next generation differs from the current one
(`wrapping_add_one_ne`): every late copy of a host message about an earlier instance carries
a generation the entry no longer tracks, and is ignored.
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

/-- The invariant. Copies of `Activated` on the network carry the generation of the latest
instance; copies of `Released` carry it too, and only once it ended. While an `Activate` is
on its way and no copy arrived, the entry is activating its generation, which is the one after
the latest instance, and that instance ended. Otherwise the entry tracks the latest instance:
an `Absent` entry has none, or one that ended; every other state names its shard and
generation, and the next generation is the one after it. -/
def Inv (s : RemoteSystem) : Prop :=
  s.doubled = false ∧ s.misrouted = false ∧
  match s.instance with
  | none =>
    s.activated_in_flight = none ∧ s.released_in_flight = none ∧
    match s.activation with
    | some ⟨sh, g, false⟩ =>
      s.entry.state = DirectoryState.Activating sh g ∧ s.entry.next_generation = next g
    | _ => s.entry.state = DirectoryState.Absent
  | some i =>
    (s.activated_in_flight = none ∨ s.activated_in_flight = some i.generation) ∧
    (s.released_in_flight = none ∨
      (s.released_in_flight = some i.generation ∧ i.exists = false)) ∧
    match s.activation with
    | some ⟨sh, g, false⟩ =>
      s.entry.state = DirectoryState.Activating sh g ∧ s.entry.next_generation = next g ∧
      i.exists = false ∧ g = next i.generation
    | _ =>
      s.entry.next_generation = next i.generation ∧
      match s.entry.state with
      | DirectoryState.Absent => i.exists = false
      | DirectoryState.Activating sh g => i.shard = sh ∧ i.generation = g
      | DirectoryState.Active sh g => i.shard = sh ∧ i.generation = g
      | DirectoryState.Migrating f _ g => i.shard = f ∧ i.generation = g
      | DirectoryState.Deactivating sh g => i.shard = sh ∧ i.generation = g

/-- A fresh entry with an empty network satisfies the invariant. -/
theorem RemoteSystem.new_inv : RemoteSystem.new ⦃ s => Inv s ⦄ := by
  unfold RemoteSystem.new DirectoryEntry.new
  simp [Inv]

/-- Unfolds the system, the entry and the execution of its effects. -/
macro "cluster_simp" : tactic =>
  `(tactic| simp_all [Inv, lift,
      RemoteSystem.step, RemoteSystem.deliver, RemoteSystem.unchanged,
      RemoteSystem.with_in_flight, RemoteSystem.deliver_activation,
      RemoteSystem.host_activated, RemoteSystem.deliver_activated,
      RemoteSystem.drop_activated, RemoteSystem.host_released,
      RemoteSystem.deliver_released, RemoteSystem.drop_released, RemoteSystem.execute,
      RemoteSystem.targets_instance, RemoteSystem.instance_exists,
      DirectoryEntry.step, DirectoryEntry.on_request, DirectoryEntry.on_activated,
      DirectoryEntry.on_released, DirectoryEntry.on_migrate, DirectoryEntry.on_deactivate,
      DirectoryEntry.activate, DirectoryEntry.unchanged, DirectoryEntry.with_state])

set_option maxHeartbeats 8000000 in
/-- Every event keeps the invariant, and `step` never panics. -/
theorem RemoteSystem.step_preserves_inv (s : RemoteSystem) (ev : RemoteEvent)
    (h : Inv s) : RemoteSystem.step s ev ⦃ r => Inv r.system ⦄ := by
  obtain ⟨⟨st, ng⟩, inst, act, aif, rif, doubled, misrouted⟩ := s
  obtain ⟨hd, hm, hrest⟩ := h
  simp only at hd hm hrest
  subst hd hm
  cases inst with
  | none =>
    obtain ⟨haif, hrif, hact⟩ := hrest
    subst haif hrif
    rcases act with _ | ⟨sh, g, _ | _⟩
    · subst hact
      cases ev <;> cluster_simp
    · obtain ⟨hst, hng⟩ := hact
      subst hst hng
      cases ev <;> cluster_simp
    · subst hact
      cases ev <;> cluster_simp
  | some i =>
    obtain ⟨shard, gen, ex, stop⟩ := i
    obtain ⟨haif, hrif, hact⟩ := hrest
    rcases act with _ | ⟨sh, g, _ | _⟩
    · obtain ⟨hng, hst⟩ := hact
      simp only at hng
      subst hng
      cases ex <;> cases st <;> cases ev <;> rcases haif with haif | haif <;>
        rcases hrif with hrif | ⟨hrif, _⟩ <;> subst haif hrif <;> cluster_simp <;>
        (repeat' split) <;> cluster_simp
    · obtain ⟨hst, hng, hex, hg⟩ := hact
      simp only at hex hg
      subst hst hng hex hg
      cases ev <;> rcases haif with haif | haif <;>
        rcases hrif with hrif | ⟨hrif, _⟩ <;> subst haif hrif <;> cluster_simp
    · obtain ⟨hng, hst⟩ := hact
      simp only at hng
      subst hng
      cases ex <;> cases st <;> cases ev <;> rcases haif with haif | haif <;>
        rcases hrif with hrif | ⟨hrif, _⟩ <;> subst haif hrif <;> cluster_simp <;>
        (repeat' split) <;> cluster_simp

/-- Applies a sequence of events to the owner, the hosts and the network. -/
def run (s : RemoteSystem) : List RemoteEvent → Result RemoteSystem
  | [] => ok s
  | ev :: rest => do
    let r ← RemoteSystem.step s ev
    run r.system rest

/-- Any sequence of events keeps the invariant. -/
theorem run_preserves_inv (events : List RemoteEvent) (s : RemoteSystem) (h : Inv s) :
    run s events ⦃ s' => Inv s' ⦄ := by
  induction events generalizing s with
  | nil => simpa [run] using h
  | cons ev rest ih =>
    unfold run
    exact spec_bind (RemoteSystem.step_preserves_inv s ev h) (fun r hr => ih r.system hr)

/-- One instance per id across nodes. Whatever requests (with any placement), migrations (to
any shard), deactivations and host events happen to a fresh entry, and however the network
delays, loses and duplicates `Activate`, `Activated` and `Released`, no instance is created
while another exists. -/
theorem no_instance_is_ever_doubled (events : List RemoteEvent) :
    (do
      let s ← RemoteSystem.new
      run s events) ⦃ s' => s'.doubled = false ⦄ := by
  apply spec_bind RemoteSystem.new_inv
  intro s hs
  exact spec_mono (run_preserves_inv events s hs) (fun _ h => h.1)

/-- Requests, wake-ups of parked requests and stops go only to the latest instance, on the
shard that hosts it, for any sequence of events and any behaviour of the network. -/
theorem no_message_is_ever_misrouted (events : List RemoteEvent) :
    (do
      let s ← RemoteSystem.new
      run s events) ⦃ s' => s'.misrouted = false ⦄ := by
  apply spec_bind RemoteSystem.new_inv
  intro s hs
  exact spec_mono (run_preserves_inv events s hs) (fun _ h => h.2.1)

end VActor.Verification.Cluster
