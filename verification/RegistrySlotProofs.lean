import Aeneas
import VVerifiedCore

namespace VActor.Verification.RegistrySlot

open Aeneas Aeneas.Std Result WP
open v_verified_core.registry_slot.slot v_verified_core.registry_slot.machine
open v_verified_core.lifecycle.state

/-!
Formal verification of the pure Sans-IO virtual actor activation slot state machine
in `crates/v-verified-core/src/registry_slot/`, extracted from `v-core`'s `ActorRegistry`.

The slot is told the phase of the instance it tracks (`InstancePhase`): `Live`, `Stopping`
(stopped, but its task still runs) or `Released` (the task finished or the context is gone).

Proved properties:
1. `SlotMachine.new_spec`: starts in `Absent` with `next_generation = 0`.
2. `SlotMachine.no_double_activation`: while `Activating`, any `Request` coalesces
   into `EnqueueWaiter` and never emits `StartActivation` (single-flight activation).
3. `SlotMachine.activating_protected_from_remove`: while `Activating`, `RemoveIfStopped`
   is always a no-op (`SlotEffect.None`), preventing the GC-vs-activation double-spawn race.
4. `SlotMachine.unreleased_active_protected_from_remove`: an `Active` slot whose instance is
   not `Released` is never removed by `RemoveIfStopped`.
5. `SlotMachine.stopping_active_awaits_release`: a `Request` for an `Active` slot whose
   instance is `Stopping` answers `AwaitRelease` and changes nothing: no new activation
   starts while the old instance exists.
6. `SlotMachine.stale_activation_succeeded_ignored` & `stale_activation_failed_ignored`:
   completion events for a mismatched generation (or non-activating state) are no-ops.
7. `SlotMachine.activation_succeeded_publishes`: matching success transitions to `Active`.
8. `SlotMachine.activation_failed_clears` & `attached_activation_failed_keeps_instance`:
   a failed activation that created no instance resets to `Absent`; one whose instance is
   attached keeps the slot `Active` and asks to stop that instance.
9. `SlotMachine.attached_activation_abandoned_keeps_instance`: when the caller of an
   activation with an attached instance goes away, the slot becomes `Active`.
10. `SlotMachine.step_total_and_preserves_wf`: `step` never panics and keeps at least one
    waiter in an `Activating` slot.
11. `SlotMachine.start_activation_only_on_request`: `StartActivation` is emitted only by a
    `Request`, and only from `Absent` or an `Active` slot whose instance is `Released`.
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
    (gen nextGen : Std.U64) (waiters : Std.Usize) (attached : Bool) (phase : InstancePhase) :
    SlotMachine.step
      { state := SlotState.Activating gen waiters attached, next_generation := nextGen }
      (SlotEvent.Request phase) ⦃ res =>
      res.effect = SlotEffect.EnqueueWaiter gen ∧
      ∃ w', res.machine.state = SlotState.Activating gen w' attached ∧
        res.machine.next_generation = nextGen ⦄ := by
  unfold SlotMachine.step SlotMachine.on_request SlotMachine.with_state
  simp [lift]

/-- GC safety: `RemoveIfStopped` never removes or mutates a slot that is currently `Activating`. -/
theorem SlotMachine.activating_protected_from_remove
    (gen nextGen : Std.U64) (waiters : Std.Usize) (attached : Bool) (phase : InstancePhase) :
    SlotMachine.step
      { state := SlotState.Activating gen waiters attached, next_generation := nextGen }
      (SlotEvent.RemoveIfStopped phase) ⦃ res =>
      res.effect = SlotEffect.None ∧
      res.machine =
        { state := SlotState.Activating gen waiters attached, next_generation := nextGen } ⦄ := by
  unfold SlotMachine.step SlotMachine.on_remove_if_stopped SlotMachine.unchanged
  simp

/-- An `Active` slot is never evicted by `RemoveIfStopped` while its instance exists. -/
theorem SlotMachine.unreleased_active_protected_from_remove
    (gen nextGen : Std.U64) (phase : InstancePhase) (h : phase ≠ InstancePhase.Released) :
    SlotMachine.step
      { state := SlotState.Active gen, next_generation := nextGen }
      (SlotEvent.RemoveIfStopped phase) ⦃ res =>
      res.effect = SlotEffect.None ∧
      res.machine = { state := SlotState.Active gen, next_generation := nextGen } ⦄ := by
  unfold SlotMachine.step SlotMachine.on_remove_if_stopped SlotMachine.unchanged
    SlotMachine.with_state
  cases phase <;> simp at h ⊢

/-- A request for a slot whose instance is stopping waits for that instance: the slot does
not change, and in particular no activation starts. -/
theorem SlotMachine.stopping_active_awaits_release
    (gen nextGen : Std.U64) :
    SlotMachine.step
      { state := SlotState.Active gen, next_generation := nextGen }
      (SlotEvent.Request InstancePhase.Stopping) ⦃ res =>
      res.effect = SlotEffect.AwaitRelease gen ∧
      res.machine = { state := SlotState.Active gen, next_generation := nextGen } ⦄ := by
  unfold SlotMachine.step SlotMachine.on_request
  simp

/-- Stale `ActivationSucceeded` for a different generation is always ignored. -/
theorem SlotMachine.stale_activation_succeeded_ignored
    (curGen staleGen nextGen : Std.U64) (waiters : Std.Usize) (attached : Bool)
    (hne : curGen ≠ staleGen) :
    SlotMachine.step
      { state := SlotState.Activating curGen waiters attached, next_generation := nextGen }
      (SlotEvent.ActivationSucceeded staleGen) ⦃ res =>
      res.effect = SlotEffect.None ∧
      res.machine =
        { state := SlotState.Activating curGen waiters attached, next_generation := nextGen } ⦄ := by
  unfold SlotMachine.step SlotMachine.on_activation_succeeded SlotMachine.unchanged
    SlotMachine.with_state
  simp [hne]

/-- Stale `ActivationFailed` for a different generation is always ignored. -/
theorem SlotMachine.stale_activation_failed_ignored
    (curGen staleGen nextGen : Std.U64) (waiters : Std.Usize) (attached : Bool)
    (hne : curGen ≠ staleGen) :
    SlotMachine.step
      { state := SlotState.Activating curGen waiters attached, next_generation := nextGen }
      (SlotEvent.ActivationFailed staleGen) ⦃ res =>
      res.effect = SlotEffect.None ∧
      res.machine =
        { state := SlotState.Activating curGen waiters attached, next_generation := nextGen } ⦄ := by
  unfold SlotMachine.step SlotMachine.on_activation_failed SlotMachine.unchanged
    SlotMachine.with_state
  simp [hne]

/-- Matching `ActivationSucceeded` transitions to `Active` and emits `PublishAndWake`. -/
theorem SlotMachine.activation_succeeded_publishes
    (gen nextGen : Std.U64) (waiters : Std.Usize) (attached : Bool) :
    SlotMachine.step
      { state := SlotState.Activating gen waiters attached, next_generation := nextGen }
      (SlotEvent.ActivationSucceeded gen) ⦃ res =>
      res.effect = SlotEffect.PublishAndWake gen waiters ∧
      res.machine.state = SlotState.Active gen ∧
      res.machine.next_generation = nextGen ⦄ := by
  unfold SlotMachine.step SlotMachine.on_activation_succeeded SlotMachine.with_state
  simp

/-- A failed activation that created no instance resets to `Absent` and emits `FailWaiters`. -/
theorem SlotMachine.activation_failed_clears
    (gen nextGen : Std.U64) (waiters : Std.Usize) :
    SlotMachine.step
      { state := SlotState.Activating gen waiters false, next_generation := nextGen }
      (SlotEvent.ActivationFailed gen) ⦃ res =>
      res.effect = SlotEffect.FailWaiters gen waiters ∧
      res.machine.state = SlotState.Absent ∧
      res.machine.next_generation = nextGen ⦄ := by
  unfold SlotMachine.step SlotMachine.on_activation_failed SlotMachine.with_state
  simp

/-- A failed activation whose instance already exists keeps the slot on that instance and
asks to stop it; the slot does not become `Absent`, so the key cannot be activated again
before the instance is released. -/
theorem SlotMachine.attached_activation_failed_keeps_instance
    (gen nextGen : Std.U64) (waiters : Std.Usize) :
    SlotMachine.step
      { state := SlotState.Activating gen waiters true, next_generation := nextGen }
      (SlotEvent.ActivationFailed gen) ⦃ res =>
      res.effect = SlotEffect.StopAndFailWaiters gen waiters ∧
      res.machine.state = SlotState.Active gen ∧
      res.machine.next_generation = nextGen ⦄ := by
  unfold SlotMachine.step SlotMachine.on_activation_failed SlotMachine.with_state
  simp

/-- When the caller driving an activation goes away after the instance was created, the
instance becomes the active one of the slot. -/
theorem SlotMachine.attached_activation_abandoned_keeps_instance
    (gen nextGen : Std.U64) (waiters : Std.Usize) :
    SlotMachine.step
      { state := SlotState.Activating gen waiters true, next_generation := nextGen }
      (SlotEvent.ActivationAbandoned gen) ⦃ res =>
      res.effect = SlotEffect.PublishAndWake gen waiters ∧
      res.machine.state = SlotState.Active gen ∧
      res.machine.next_generation = nextGen ⦄ := by
  unfold SlotMachine.step SlotMachine.on_activation_abandoned SlotMachine.with_state
  simp

/-- Well-formedness invariant: an `Activating` slot always has at least 1 waiter. -/
def SlotMachine.wf (m : SlotMachine) : Prop :=
  match m.state with
  | SlotState.Activating _ waiters _ => 0 < waiters.val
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
    | Request phase =>
      unfold SlotMachine.on_request SlotMachine.start_fresh_activation SlotMachine.with_state
      cases st with
      | Absent => simp [lift, SlotMachine.wf]
      | Activating g w a =>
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
      | Active g => cases phase <;> simp [lift, SlotMachine.wf]
    | InstanceAttached g =>
      unfold SlotMachine.on_instance_attached SlotMachine.unchanged SlotMachine.with_state
      cases st with
      | Absent => simp [SlotMachine.wf]
      | Activating cur w a =>
        cases a <;> by_cases h : cur = g <;> simp [h, SlotMachine.wf] at hwf ⊢ <;> exact hwf
      | Active cur => simp [SlotMachine.wf]
    | ActivationSucceeded g =>
      unfold SlotMachine.on_activation_succeeded SlotMachine.unchanged SlotMachine.with_state
      cases st with
      | Absent => simp [SlotMachine.wf]
      | Activating cur w a =>
        by_cases h : cur = g <;> simp [h, SlotMachine.wf] at hwf ⊢
        exact hwf
      | Active cur => simp [SlotMachine.wf]
    | ActivationFailed g =>
      unfold SlotMachine.on_activation_failed SlotMachine.unchanged SlotMachine.with_state
      cases st with
      | Absent => simp [SlotMachine.wf]
      | Activating cur w a =>
        cases a <;> by_cases h : cur = g <;> simp [h, SlotMachine.wf] at hwf ⊢ <;> exact hwf
      | Active cur => simp [SlotMachine.wf]
    | ActivationAbandoned g =>
      unfold SlotMachine.on_activation_abandoned SlotMachine.unchanged SlotMachine.with_state
      cases st with
      | Absent => simp [SlotMachine.wf]
      | Activating cur w a =>
        cases a <;> by_cases h : cur = g <;> simp [h, SlotMachine.wf] at hwf ⊢ <;> exact hwf
      | Active cur => simp [SlotMachine.wf]
    | RemoveIfStopped phase =>
      unfold SlotMachine.on_remove_if_stopped SlotMachine.unchanged SlotMachine.with_state
      cases st with
      | Absent => simp [SlotMachine.wf]
      | Activating cur w a =>
        simp only [SlotMachine.wf] at hwf ⊢
        simpa using hwf
      | Active cur => cases phase <;> simp [SlotMachine.wf]

/-- Spawn exclusivity: `StartActivation` can ONLY be emitted by `SlotEvent.Request`,
and ONLY from `Absent` or an `Active` slot whose instance is `Released`. A stopped
instance that still exists never lets a new activation start. -/
theorem SlotMachine.start_activation_only_on_request
    (m : SlotMachine) (ev : SlotEvent) :
    SlotMachine.step m ev ⦃ res =>
      (∃ g, res.effect = SlotEffect.StartActivation g) →
        (∃ phase, ev = SlotEvent.Request phase ∧
          (m.state = SlotState.Absent ∨
            (∃ cur, m.state = SlotState.Active cur ∧ phase = InstancePhase.Released))) ⦄ := by
  unfold SlotMachine.step
  cases m with
  | mk st nextGen =>
    cases ev with
    | Request phase =>
      unfold SlotMachine.on_request SlotMachine.start_fresh_activation SlotMachine.with_state
      cases st <;> cases phase <;> simp [lift]
    | InstanceAttached g =>
      unfold SlotMachine.on_instance_attached SlotMachine.unchanged SlotMachine.with_state
      cases st with
      | Absent => simp
      | Activating cur w a => cases a <;> by_cases h : cur = g <;> simp [h]
      | Active cur => simp
    | ActivationSucceeded g =>
      unfold SlotMachine.on_activation_succeeded SlotMachine.unchanged SlotMachine.with_state
      cases st with
      | Absent => simp
      | Activating cur w a => by_cases h : cur = g <;> simp [h]
      | Active cur => simp
    | ActivationFailed g =>
      unfold SlotMachine.on_activation_failed SlotMachine.unchanged SlotMachine.with_state
      cases st with
      | Absent => simp
      | Activating cur w a => cases a <;> by_cases h : cur = g <;> simp [h]
      | Active cur => simp
    | ActivationAbandoned g =>
      unfold SlotMachine.on_activation_abandoned SlotMachine.unchanged SlotMachine.with_state
      cases st with
      | Absent => simp
      | Activating cur w a => cases a <;> by_cases h : cur = g <;> simp [h]
      | Active cur => simp
    | RemoveIfStopped phase =>
      unfold SlotMachine.on_remove_if_stopped SlotMachine.unchanged SlotMachine.with_state
      cases st <;> cases phase <;> simp

end VActor.Verification.RegistrySlot
