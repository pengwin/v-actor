import Aeneas
import VVerifiedCore

namespace VActor.Verification.RegistrySlot

open Aeneas Aeneas.Std Result WP
open v_verified_core.registry_slot

/-!
Formal verification of the pure Sans-IO virtual actor activation slot state machine
in `crates/v-verified-core/src/registry_slot.rs`, extracted from `v-core`'s `ActorRegistry`.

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

end VActor.Verification.RegistrySlot
