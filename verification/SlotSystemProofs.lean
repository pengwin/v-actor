import Aeneas
import VVerifiedCore

namespace VActor.Verification.SlotInstance

open Aeneas Aeneas.Std Result WP
open v_verified_core.registry_slot.slot v_verified_core.registry_slot.machine
open v_verified_core.registry_slot.system
open v_verified_core.lifecycle.state v_verified_core.lifecycle.flags

/-!
Formal verification of the slot together with the instance it tracks
(`crates/v-verified-core/src/registry_slot/system.rs`).

`SlotMachine` alone is told the phase of its instance by the driver. `SlotSystem` closes
that gap: it owns the lifecycle flags of the tracked instance, computes the phase from them
and records in `leaked` whether the slot ever stopped tracking an instance that still
existed, which is the only way a second instance of one key could be started.

Proved properties:
1. `phase_released_only_if_released`: the phase is `Released` only when the task finished
   or the context was dropped; a stopped actor that still runs is never `Released`.
2. `SlotSystem.new_inv`, `SlotSystem.step_preserves_inv`, `run_preserves_inv`: the invariant
   `Inv` (nothing leaked; an `Absent` slot and an activation without an instance track no
   instance) holds initially and after every event, and `step` never panics.
3. `no_instance_is_ever_leaked`: for every sequence of events applied to a fresh slot the
   `leaked` flag stays `false`.
4. `attach_only_without_instance`: an instance is never replaced by attaching another one.
-/

/-- The instance with these flags no longer exists: its task finished or its context is gone. -/
def released (f : LifecycleFlags) : Prop :=
  (f &&& 8#u8) ≠ 0#u8 ∨ (f &&& 16#u8) ≠ 0#u8

private theorem u8_eq_of_bv {a b : Std.U8} (h : a.bv = b.bv) : a = b := by
  cases a; cases b; cases h; rfl

private theorem released_intersects (f : Std.U8) (h : released f) :
    (f &&& (8#u8 ||| 16#u8)) ≠ 0#u8 := by
  intro h0
  have h0' : f.bv &&& (8#8 ||| 16#8) = 0#8 := by
    have := congrArg UScalar.bv h0
    simpa [UScalar.bv_and, UScalar.bv_or] using this
  rcases h with h | h <;> apply h <;> apply u8_eq_of_bv
  · have : f.bv &&& 8#8 = 0#8 := by bv_decide
    simpa [UScalar.bv_and] using this
  · have : f.bv &&& 16#8 = 0#8 := by bv_decide
    simpa [UScalar.bv_and] using this

/-- The phase the slot is told is `Released` only for an instance that no longer exists. -/
theorem phase_released_only_if_released (f : LifecycleFlags) :
    (do
      let s ← LifecycleFlags.resolve f
      ActorLifecycleState.phase s) ⦃ p =>
      p = InstancePhase.Released → released f ⦄ := by
  unfold LifecycleFlags.resolve LifecycleFlags.intersects
    LifecycleFlags.STARTED LifecycleFlags.GRACEFUL_STOPPED
    LifecycleFlags.STOPPED LifecycleFlags.FINISHED LifecycleFlags.CONTEXT_DROPPED
    ActorLifecycleState.phase
  by_cases h16 : (f &&& 16#u8) = 0#u8 <;> by_cases h8 : (f &&& 8#u8) = 0#u8 <;>
    by_cases h4 : (f &&& 4#u8) = 0#u8 <;> by_cases h2 : (f &&& 2#u8) = 0#u8 <;>
    by_cases h1 : (f &&& 1#u8) = 0#u8 <;> simp [lift, released, *]

/-- The phase reported for the tracked instance is `Released` only if that instance no
longer exists (or no instance is tracked). -/
theorem SlotSystem.phase_spec (s : SlotSystem) :
    SlotSystem.phase s ⦃ p =>
      p = InstancePhase.Released →
        match s.instance with
        | none => True
        | some i => released i.flags ⦄ := by
  unfold SlotSystem.phase
  cases h : s.instance with
  | none => simp
  | some i => simpa using phase_released_only_if_released i.flags

/-- The invariant of the slot together with the instance it tracks: nothing was leaked, and
a slot that is `Absent` or whose activation created no instance yet tracks no instance. -/
def Inv (s : SlotSystem) : Prop :=
  s.leaked = false ∧
  match s.machine.state with
  | SlotState.Absent => s.instance = none
  | SlotState.Activating _ _ false => s.instance = none
  | _ => True

/-- A fresh slot satisfies the invariant. -/
theorem SlotSystem.new_inv : SlotSystem.new ⦃ s => Inv s ⦄ := by
  unfold SlotSystem.new SlotMachine.new
  simp [Inv]

/-- Every event keeps the invariant: `step` never panics, and it never stops tracking an
instance that still exists. -/
theorem SlotSystem.step_preserves_inv (s : SlotSystem) (ev : SystemEvent) (h : Inv s) :
    SlotSystem.step s ev ⦃ s' => Inv s' ⦄ := by
  obtain ⟨⟨st, nextGen⟩, inst, leaked⟩ := s
  obtain ⟨hleak, hinst⟩ := h
  simp only at hleak hinst
  subst hleak
  unfold SlotSystem.step
  cases ev with
  | Request =>
    apply spec_bind (SlotSystem.phase_spec _)
    intro ip hip
    unfold SlotMachine.step SlotMachine.on_request SlotMachine.start_fresh_activation
      SlotMachine.with_state SlotSystem.forget_instance SlotSystem.instance_exists
      SlotSystem.with_machine
    cases st with
    | Absent => simp_all [Inv, lift]
    | Activating cur w a => cases a <;> simp_all [Inv, lift]
    | Active cur =>
      cases ip <;> cases inst <;> simp_all [Inv, lift]
      have hne := released_intersects _ hip
      unfold LifecycleFlags.union LifecycleFlags.intersects LifecycleFlags.FINISHED
        LifecycleFlags.CONTEXT_DROPPED
      simp [lift, hne]
  | Attach g =>
    unfold SlotMachine.step SlotMachine.on_instance_attached SlotMachine.unchanged
      SlotMachine.with_state SlotSystem.forget_instance SlotSystem.instance_exists
      SlotSystem.with_machine SlotState.is_attached_activation LifecycleFlags.new
    cases st with
    | Absent => simp_all [Inv]
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> simp_all [Inv]
    | Active cur => simp_all [Inv]
  | ActivationSucceeded g =>
    unfold SlotMachine.step SlotMachine.on_activation_succeeded SlotMachine.unchanged SlotMachine.with_state SlotSystem.with_machine
    cases st with
    | Absent => simp_all [Inv]
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> simp_all [Inv]
    | Active cur => simp_all [Inv]
  | ActivationFailed g =>
    unfold SlotMachine.step SlotMachine.on_activation_failed SlotMachine.unchanged
      SlotMachine.with_state SlotSystem.apply_lifecycle SlotSystem.with_machine
      LifecycleFlags.apply_event LifecycleEvent.mask
      LifecycleFlags.union LifecycleFlags.STOPPED
    cases st with
    | Absent => simp_all [Inv]
    | Activating cur w a =>
      by_cases hg : cur = g <;> cases a <;> cases inst <;> simp_all [Inv, lift]
    | Active cur => simp_all [Inv]
  | ActivationAbandoned g =>
    unfold SlotMachine.step SlotMachine.on_activation_abandoned SlotMachine.unchanged SlotMachine.with_state SlotSystem.with_machine
    cases st with
    | Absent => simp_all [Inv]
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> simp_all [Inv]
    | Active cur => simp_all [Inv]
  | RemoveIfStopped =>
    cases st with
    | Absent =>
      unfold SlotSystem.phase SlotMachine.step SlotMachine.on_remove_if_stopped
        SlotMachine.unchanged SlotSystem.with_machine
      simp_all [Inv]
    | Activating cur w a =>
      apply spec_bind (SlotSystem.phase_spec _)
      intro ip hip
      unfold SlotMachine.step SlotMachine.on_remove_if_stopped
        SlotMachine.unchanged SlotSystem.with_machine
      cases a <;> simp_all [Inv]
    | Active cur =>
      apply spec_bind (SlotSystem.phase_spec _)
      intro ip hip
      unfold SlotMachine.step SlotMachine.on_remove_if_stopped
        SlotMachine.unchanged SlotMachine.with_state SlotSystem.forget_instance
        SlotSystem.instance_exists SlotSystem.with_machine
      cases ip <;> cases inst <;> simp_all [Inv]
      have hne := released_intersects _ hip
      unfold LifecycleFlags.union LifecycleFlags.intersects LifecycleFlags.FINISHED
        LifecycleFlags.CONTEXT_DROPPED
      simp [lift, hne]
  | Lifecycle e =>
    unfold SlotSystem.apply_lifecycle SlotSystem.with_machine LifecycleFlags.apply_event
      LifecycleEvent.mask LifecycleFlags.union LifecycleFlags.STARTED
      LifecycleFlags.GRACEFUL_STOPPED LifecycleFlags.STOPPED LifecycleFlags.FINISHED
      LifecycleFlags.CONTEXT_DROPPED
    cases inst with
    | none => simpa [Inv] using hinst
    | some i =>
      cases st with
      | Absent => simp at hinst
      | Activating cur w a => cases a <;> cases e <;> simp_all [Inv, lift]
      | Active cur => cases e <;> simp [Inv, lift]

/-- Applies a sequence of events to the slot and its instance. -/
def run (s : SlotSystem) : List SystemEvent → Result SlotSystem
  | [] => ok s
  | ev :: rest => do
    let s' ← SlotSystem.step s ev
    run s' rest

/-- Any sequence of events keeps the invariant. -/
theorem run_preserves_inv (events : List SystemEvent) (s : SlotSystem) (h : Inv s) :
    run s events ⦃ s' => Inv s' ⦄ := by
  induction events generalizing s with
  | nil => simpa [run] using h
  | cons ev rest ih =>
    unfold run
    exact spec_bind (SlotSystem.step_preserves_inv s ev h) (fun s' hs' => ih s' hs')

/-- One instance per key. Whatever requests, activations (attached, completed, failed or
abandoned), removals and lifecycle events of the instance happen to a fresh slot, and in
whatever order, the slot never stops tracking an instance that still exists. Since an
activation is started only for a slot that tracks no instance, a second instance cannot be
created while the first one exists. -/
theorem no_instance_is_ever_leaked (events : List SystemEvent) :
    (do
      let s ← SlotSystem.new
      run s events) ⦃ s' => s'.leaked = false ⦄ := by
  apply spec_bind SlotSystem.new_inv
  intro s hs
  exact spec_mono (run_preserves_inv events s hs) (fun _ h => h.1)

/-- An instance is attached only to a slot that tracks none: `Attach` never replaces an
instance, so two instances of one key are never tracked, let alone alive, together. -/
theorem attach_only_without_instance (s : SlotSystem) (g : Std.U64) (h : Inv s)
    (i : TrackedInstance) (hi : s.instance = some i) :
    SlotSystem.step s (SystemEvent.Attach g) ⦃ s' => s'.instance = some i ⦄ := by
  obtain ⟨⟨st, nextGen⟩, inst, leaked⟩ := s
  obtain ⟨hleak, hinst⟩ := h
  simp only at hleak hinst hi
  subst hi
  unfold SlotSystem.step SlotMachine.step SlotMachine.on_instance_attached
    SlotMachine.unchanged SlotMachine.with_state SlotSystem.forget_instance
    SlotSystem.instance_exists SlotSystem.with_machine SlotState.is_attached_activation
    LifecycleFlags.new
  cases st with
  | Absent => simp at hinst
  | Activating cur w a => by_cases hg : cur = g <;> cases a <;> simp_all
  | Active cur => simp

end VActor.Verification.SlotInstance
