import Aeneas
import VVerifiedCore

namespace VActor.Verification.Directory

open Aeneas Aeneas.Std Result WP
open v_verified_core.directory.entry v_verified_core.directory.system

/-!
Formal verification of the directory entry of one id together with the instance it places
(`crates/v-verified-core/src/directory/{entry,system}.rs`).

The entry is changed by its owner shard only, one event at a time. The instance lives on a
host shard, which decides on its own when the instance ends and tells the entry with a
`Released` message that may arrive arbitrarily late. `DirectorySystem` executes what the
entry decides and records in `doubled` an activation started while an instance existed, and
in `misrouted` a request, a wake-up or a stop sent to anything but the tracked instance.

Proved properties, for every sequence of requests with any placement, migrations to any
shard, deactivations, finished activations, ends of the instance and deliveries of the
`Released` message, in any order:
1. `DirectorySystem.new_inv`, `DirectorySystem.step_preserves_inv`, `run_preserves_inv`:
   the invariant `Inv` holds initially and after every event, and `step` never panics.
2. `no_instance_is_ever_doubled`: an id never has two instances. A migration starts the
   next instance only once the `Released` message of the old one arrived.
3. `no_message_is_ever_misrouted`: requests, wake-ups and stops go only to the instance the
   entry tracks, on the shard that hosts it.

Since placement and migration targets are arbitrary inputs, the properties hold for any
placement strategy and any balancer.
-/

/-- The invariant. Before the first activation there is no instance and the entry is
`Absent`. Afterwards the system holds the latest instance: a `Released` message on its way
is about that instance once it ended; an existing instance has no such message; an `Absent`
entry has an instance that ended and was reported; every other state names the shard and
generation of the instance, which still exists or whose `Released` message is on its way. -/
def Inv (s : DirectorySystem) : Prop :=
  s.doubled = false ∧ s.misrouted = false ∧
  match s.instance with
  | none => s.released_in_flight = none ∧ s.entry.state = DirectoryState.Absent
  | some i =>
    (s.released_in_flight = none ∨
      (s.released_in_flight = some i.generation ∧ i.exists = false)) ∧
    (i.exists = true → s.released_in_flight = none) ∧
    match s.entry.state with
    | DirectoryState.Absent => i.exists = false ∧ s.released_in_flight = none
    | DirectoryState.Activating sh g =>
      i.shard = sh ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)
    | DirectoryState.Active sh g =>
      i.shard = sh ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)
    | DirectoryState.Migrating f _ g =>
      i.shard = f ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)
    | DirectoryState.Deactivating sh g =>
      i.shard = sh ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)

/-- A fresh entry satisfies the invariant. -/
theorem DirectorySystem.new_inv : DirectorySystem.new ⦃ s => Inv s ⦄ := by
  unfold DirectorySystem.new DirectoryEntry.new
  simp [Inv]

/-- Unfolds the entry and the execution of its effects. -/
macro "dir_simp" : tactic =>
  `(tactic| simp_all [Inv, lift,
      DirectorySystem.step, DirectorySystem.deliver, DirectorySystem.unchanged,
      DirectorySystem.host_activated, DirectorySystem.host_released,
      DirectorySystem.deliver_released, DirectorySystem.execute,
      DirectorySystem.targets_instance, DirectorySystem.instance_exists,
      DirectoryEntry.step, DirectoryEntry.on_request, DirectoryEntry.on_activated,
      DirectoryEntry.on_released, DirectoryEntry.on_migrate, DirectoryEntry.on_deactivate,
      DirectoryEntry.activate, DirectoryEntry.unchanged, DirectoryEntry.with_state])

/-- Every event keeps the invariant, and `step` never panics. -/
theorem DirectorySystem.step_preserves_inv (s : DirectorySystem) (ev : SystemEvent)
    (h : Inv s) : DirectorySystem.step s ev ⦃ r => Inv r.system ⦄ := by
  obtain ⟨⟨st, ng⟩, inst, rif, doubled, misrouted⟩ := s
  obtain ⟨hd, hm, hrest⟩ := h
  simp only at hd hm hrest
  subst hd hm
  cases inst with
  | none =>
    obtain ⟨hrif, hst⟩ := hrest
    subst hrif hst
    cases ev <;> dir_simp
  | some i =>
    obtain ⟨shard, gen, ex, stop⟩ := i
    obtain ⟨hrif, hex, hst⟩ := hrest
    cases ex <;> cases st <;> cases ev <;> rcases hrif with hrif | ⟨hrif, _⟩ <;>
      subst hrif <;> dir_simp <;> (split <;> dir_simp)

/-- Applies a sequence of events to the entry and its instance. -/
def run (s : DirectorySystem) : List SystemEvent → Result DirectorySystem
  | [] => ok s
  | ev :: rest => do
    let r ← DirectorySystem.step s ev
    run r.system rest

/-- Any sequence of events keeps the invariant. -/
theorem run_preserves_inv (events : List SystemEvent) (s : DirectorySystem) (h : Inv s) :
    run s events ⦃ s' => Inv s' ⦄ := by
  induction events generalizing s with
  | nil => simpa [run] using h
  | cons ev rest ih =>
    unfold run
    exact spec_bind (DirectorySystem.step_preserves_inv s ev h) (fun r hr => ih r.system hr)

/-- One instance per id. Whatever requests (with any placement), migrations (to any shard),
deactivations, finished activations, ends of the instance and late `Released` messages happen
to a fresh entry, and in whatever order, no activation starts while an instance exists. In
particular a migration starts the next instance only after the old one is gone and the entry
was told so. -/
theorem no_instance_is_ever_doubled (events : List SystemEvent) :
    (do
      let s ← DirectorySystem.new
      run s events) ⦃ s' => s'.doubled = false ⦄ := by
  apply spec_bind DirectorySystem.new_inv
  intro s hs
  exact spec_mono (run_preserves_inv events s hs) (fun _ h => h.1)

/-- Requests, wake-ups of parked requests and stops go only to the instance the entry
tracks, on the shard that hosts it, for any sequence of events. -/
theorem no_message_is_ever_misrouted (events : List SystemEvent) :
    (do
      let s ← DirectorySystem.new
      run s events) ⦃ s' => s'.misrouted = false ⦄ := by
  apply spec_bind DirectorySystem.new_inv
  intro s hs
  exact spec_mono (run_preserves_inv events s hs) (fun _ h => h.2.1)

end VActor.Verification.Directory
