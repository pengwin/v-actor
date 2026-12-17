import Aeneas
import VVerifiedCore

namespace VActor.Verification.RegistrySlot

open Aeneas Aeneas.Std Result WP
open v_verified_core.registry_slot.slot v_verified_core.registry_slot.machine

/-!
Formal verification of the pure Sans-IO virtual actor activation slot state machine
in `crates/v-verified-core/src/registry_slot/`, extracted from `v-core`'s `ActorRegistry`.

Proved properties:
1. `SlotMachine.new_spec`: starts in `Absent` with `next_generation = 0`.
2. `SlotMachine.no_double_activation`: while `Activating`, any `Request` coalesces
   into `EnqueueWaiter` and never emits `StartActivation` (single-flight activation).
3. `SlotMachine.activating_protected_from_remove`: while `Activating`, `RemoveIfStopped`
   is always a no-op (`SlotEffect.None`), preventing the GC-vs-activation double-spawn race.
4. `SlotMachine.live_active_protected_from_remove`: a non-terminal `Active` slot is
   never removed by `RemoveIfStopped`.
5. `SlotMachine.stale_activation_succeeded_ignored` & `stale_activation_failed_ignored`:
   completion events for a mismatched generation (or non-activating state) are no-ops.
6. `SlotMachine.activation_succeeded_publishes` & `activation_failed_clears`:
   matching completion transitions cleanly to `Active` (with `PublishAndWake`) or
   `Absent` (with `FailWaiters`).
-/

/-- `SlotMachine.new` starts in `Absent` with generation counter `0`. -/
theorem SlotMachine.new_spec :
    SlotMachine.new ⦃ m =>
      m.state = SlotState.Absent ∧ m.next_generation = 0#u64 ⦄ := by
  unfold SlotMachine.new
  simp

/-- Single-flight activation: when a slot is already `Activating`, any incoming `Request`
coalesces as `EnqueueWaiter` and never triggers a second `StartActivation`. -/
theorem SlotMachine.no_double_activation
    (gen nextGen : Std.U64) (waiters : Std.Usize) (isTerm : Bool) :
    SlotMachine.step
      { state := SlotState.Activating gen waiters, next_generation := nextGen }
      (SlotEvent.Request isTerm) ⦃ res =>
      res.effect = SlotEffect.EnqueueWaiter gen ∧
      ∃ w', res.machine.state = SlotState.Activating gen w' ∧
        res.machine.next_generation = nextGen ⦄ := by
  unfold SlotMachine.step SlotMachine.on_request
  simp [lift]

/-- GC safety: `RemoveIfStopped` never removes or mutates a slot that is currently `Activating`. -/
theorem SlotMachine.activating_protected_from_remove
    (gen nextGen : Std.U64) (waiters : Std.Usize) (isTerm : Bool) :
    SlotMachine.step
      { state := SlotState.Activating gen waiters, next_generation := nextGen }
      (SlotEvent.RemoveIfStopped isTerm) ⦃ res =>
      res.effect = SlotEffect.None ∧
      res.machine = { state := SlotState.Activating gen waiters, next_generation := nextGen } ⦄ := by
  unfold SlotMachine.step SlotMachine.on_remove_if_stopped
  simp

/-- Live actor safety: `RemoveIfStopped { active_is_terminal := false }` never evicts an `Active` actor. -/
theorem SlotMachine.live_active_protected_from_remove
    (gen nextGen : Std.U64) :
    SlotMachine.step
      { state := SlotState.Active gen, next_generation := nextGen }
      (SlotEvent.RemoveIfStopped false) ⦃ res =>
      res.effect = SlotEffect.None ∧
      res.machine = { state := SlotState.Active gen, next_generation := nextGen } ⦄ := by
  unfold SlotMachine.step SlotMachine.on_remove_if_stopped
  simp

/-- Stale `ActivationSucceeded` for a different generation is always ignored. -/
theorem SlotMachine.stale_activation_succeeded_ignored
    (curGen staleGen nextGen : Std.U64) (waiters : Std.Usize) (hne : curGen ≠ staleGen) :
    SlotMachine.step
      { state := SlotState.Activating curGen waiters, next_generation := nextGen }
      (SlotEvent.ActivationSucceeded staleGen) ⦃ res =>
      res.effect = SlotEffect.None ∧
      res.machine = { state := SlotState.Activating curGen waiters, next_generation := nextGen } ⦄ := by
  unfold SlotMachine.step SlotMachine.on_activation_succeeded
  simp [hne]

/-- Stale `ActivationFailed` for a different generation is always ignored. -/
theorem SlotMachine.stale_activation_failed_ignored
    (curGen staleGen nextGen : Std.U64) (waiters : Std.Usize) (hne : curGen ≠ staleGen) :
    SlotMachine.step
      { state := SlotState.Activating curGen waiters, next_generation := nextGen }
      (SlotEvent.ActivationFailed staleGen) ⦃ res =>
      res.effect = SlotEffect.None ∧
      res.machine = { state := SlotState.Activating curGen waiters, next_generation := nextGen } ⦄ := by
  unfold SlotMachine.step SlotMachine.on_activation_failed
  simp [hne]

/-- Matching `ActivationSucceeded` transitions to `Active` and emits `PublishAndWake`. -/
theorem SlotMachine.activation_succeeded_publishes
    (gen nextGen : Std.U64) (waiters : Std.Usize) :
    SlotMachine.step
      { state := SlotState.Activating gen waiters, next_generation := nextGen }
      (SlotEvent.ActivationSucceeded gen) ⦃ res =>
      res.effect = SlotEffect.PublishAndWake gen waiters ∧
      res.machine.state = SlotState.Active gen ∧
      res.machine.next_generation = nextGen ⦄ := by
  unfold SlotMachine.step SlotMachine.on_activation_succeeded
  simp

/-- Matching `ActivationFailed` resets to `Absent` and emits `FailWaiters`. -/
theorem SlotMachine.activation_failed_clears
    (gen nextGen : Std.U64) (waiters : Std.Usize) :
    SlotMachine.step
      { state := SlotState.Activating gen waiters, next_generation := nextGen }
      (SlotEvent.ActivationFailed gen) ⦃ res =>
      res.effect = SlotEffect.FailWaiters gen waiters ∧
      res.machine.state = SlotState.Absent ∧
      res.machine.next_generation = nextGen ⦄ := by
  unfold SlotMachine.step SlotMachine.on_activation_failed
  simp

/-- Well-formedness invariant: an `Activating` slot always has at least 1 waiter. -/
def SlotMachine.wf (m : SlotMachine) : Prop :=
  match m.state with
  | SlotState.Activating _ waiters => 0 < waiters.val
  | _ => True

/-- Global safety & totality: `SlotMachine.step` is panic-free for all `(m, ev)`
and preserves the well-formedness invariant `SlotMachine.wf`. -/
theorem SlotMachine.step_total_and_preserves_wf
    (m : SlotMachine) (ev : SlotEvent) (hwf : SlotMachine.wf m) :
    SlotMachine.step m ev ⦃ res =>
      SlotMachine.wf res.machine ⦄ := by
  unfold SlotMachine.step
  cases m with
  | mk st nextGen =>
    cases ev with
    | Request isTerm =>
      unfold SlotMachine.on_request
      cases st with
      | Absent =>
        unfold SlotMachine.start_fresh_activation
        simp [lift, SlotMachine.wf]
      | Activating g w =>
        simp only [SlotMachine.wf] at hwf
        simp [lift, SlotMachine.wf, core.num.Usize.saturating_add, UScalar.saturating_add]
        have hlt : min (UScalar.max UScalarTy.Usize) (w.val + 1) <
            2 ^ UScalarTy.Usize.numBits := by
          have : UScalar.max UScalarTy.Usize < 2 ^ UScalarTy.Usize.numBits := by
            simp [UScalar.max]
          omega
        change 0 < min (UScalar.max UScalarTy.Usize) (w.val + 1) % 2 ^ UScalarTy.Usize.numBits
        rw [Nat.mod_eq_of_lt hlt]
        have hmax_pos : 0 < UScalar.max UScalarTy.Usize := by
          have : w.val ≤ UScalar.max UScalarTy.Usize := by scalar_tac
          omega
        omega
      | Active g =>
        cases isTerm
        · simp [SlotMachine.wf]
        · unfold SlotMachine.start_fresh_activation
          simp [lift, SlotMachine.wf]
    | ActivationSucceeded g =>
      unfold SlotMachine.on_activation_succeeded
      cases st with
      | Absent => simp [SlotMachine.wf]
      | Activating cur w =>
        by_cases h : cur = g <;> simp [h, SlotMachine.wf] at hwf ⊢
        exact hwf
      | Active cur => simp [SlotMachine.wf]
    | ActivationFailed g =>
      unfold SlotMachine.on_activation_failed
      cases st with
      | Absent => simp [SlotMachine.wf]
      | Activating cur w =>
        by_cases h : cur = g <;> simp [h, SlotMachine.wf] at hwf ⊢
        exact hwf
      | Active cur => simp [SlotMachine.wf]
    | RemoveIfStopped isTerm =>
      unfold SlotMachine.on_remove_if_stopped
      cases st with
      | Absent => simp [SlotMachine.wf]
      | Activating cur w =>
        simp only [SlotMachine.wf] at hwf ⊢
        simpa using hwf
      | Active cur =>
        cases isTerm <;> simp [SlotMachine.wf]

/-- Spawn exclusivity: `StartActivation` can ONLY be emitted by `SlotEvent.Request`,
and ONLY from `Absent` or a terminal `Active` slot. -/
theorem SlotMachine.start_activation_only_on_request
    (m : SlotMachine) (ev : SlotEvent) :
    SlotMachine.step m ev ⦃ res =>
      (∃ g, res.effect = SlotEffect.StartActivation g) →
        (∃ isTerm, ev = SlotEvent.Request isTerm ∧
          (m.state = SlotState.Absent ∨ (∃ cur, m.state = SlotState.Active cur ∧ isTerm = true))) ⦄ := by
  unfold SlotMachine.step
  cases m with
  | mk st nextGen =>
    cases ev with
    | Request isTerm =>
      unfold SlotMachine.on_request
      cases st with
      | Absent =>
        unfold SlotMachine.start_fresh_activation
        simp [lift]
      | Activating cur w =>
        simp [lift]
      | Active cur =>
        cases isTerm
        · simp
        · unfold SlotMachine.start_fresh_activation
          simp [lift]
    | ActivationSucceeded g =>
      unfold SlotMachine.on_activation_succeeded
      cases st with
      | Absent => simp
      | Activating cur w => by_cases h : cur = g <;> simp [h]
      | Active cur => simp
    | ActivationFailed g =>
      unfold SlotMachine.on_activation_failed
      cases st with
      | Absent => simp
      | Activating cur w => by_cases h : cur = g <;> simp [h]
      | Active cur => simp
    | RemoveIfStopped isTerm =>
      unfold SlotMachine.on_remove_if_stopped
      cases st with
      | Absent => simp
      | Activating cur w => simp
      | Active cur => cases isTerm <;> simp

end VActor.Verification.RegistrySlot
