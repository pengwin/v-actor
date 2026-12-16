import Aeneas
import VVerifiedCore

namespace VActor.Verification.Shutdown

open Aeneas Aeneas.Std Result WP
open v_verified_core.shutdown

/-!
Formal verification of `crates/v-verified-core/src/shutdown.rs`:
1. `WaitTally.new_spec` & `WaitTally.all_timed_out_spec`: establish `finished + timed_out ≤ total`
   (and exact equality `finished + timed_out = total` for `all_timed_out`).
2. `WaitTally.record_spec`: panic-free, preserves `finished + timed_out ≤ total` and `total`,
   and advances `finished + timed_out` by 1 whenever `< total`.
3. `ShutdownMachine.strict_phase_progress`: every step from any non-`Done` phase strictly
   advances `phaseRank` by 1, proving strict phase ordering and termination in 6 steps.
4. `ShutdownMachine.done_is_absorbing`: once `Done`, stays `Done` and emits `Finish`.
-/

/-- `WaitTally.new` establishes `finished + timed_out ≤ total`. -/
theorem WaitTally.new_spec (total : Std.Usize) :
    WaitTally.new total ⦃ t =>
      t.finished.val = 0 ∧ t.timed_out.val = 0 ∧ t.total = total ∧
      t.finished.val + t.timed_out.val ≤ t.total.val ⦄ := by
  unfold WaitTally.new
  simp

/-- `WaitTally.all_timed_out` satisfies `finished + timed_out = total`. -/
theorem WaitTally.all_timed_out_spec (total : Std.Usize) :
    WaitTally.all_timed_out total ⦃ t =>
      t.finished.val = 0 ∧ t.timed_out = total ∧ t.total = total ∧
      t.finished.val + t.timed_out.val = t.total.val ⦄ := by
  unfold WaitTally.all_timed_out
  simp

/-- `WaitTally.record` is panic-free (never overflows `usize`) and preserves
`finished + timed_out ≤ total`, advancing the sum by 1 when `< total`. -/
theorem WaitTally.record_spec (self : WaitTally) (succeeded : Bool)
    (hbound : self.finished.val + self.timed_out.val ≤ self.total.val) :
    WaitTally.record self succeeded ⦃ self' =>
      self'.total = self.total ∧
      self'.finished.val + self'.timed_out.val ≤ self'.total.val ∧
      (self.finished.val + self.timed_out.val < self.total.val →
        self'.finished.val + self'.timed_out.val =
          self.finished.val + self.timed_out.val + 1) ⦄ := by
  unfold WaitTally.record
  split
  · step*
  · exfalso; scalar_tac

/-- Strict ordering rank of shutdown phases (`Running = 0` .. `Done = 6`). -/
def phaseRank : ShutdownPhase → Nat
  | .Running               => 0
  | .GracefulStopActors    => 1
  | .GracefulStopExecutors => 2
  | .CancelRuntime         => 3
  | .WaitActors            => 4
  | .WaitExecutors         => 5
  | .Done                  => 6

/-- Every step from a non-`Done` phase strictly advances `phaseRank` by 1 and is panic-free. -/
theorem ShutdownMachine.strict_phase_progress
    (m : ShutdownMachine) (prevFailed : Bool) (hnotdone : m.phase ≠ ShutdownPhase.Done) :
    ShutdownMachine.step m prevFailed ⦃ res =>
      phaseRank res.machine.phase = phaseRank m.phase + 1 ⦄ := by
  unfold ShutdownMachine.step
  cases m with
  | mk ph failed =>
    cases prevFailed
    · cases ph <;> simp [phaseRank] at hnotdone ⊢
    · simp only [↓reduceIte]
      split
      · step* <;> simp [phaseRank] at hnotdone ⊢
      · cases ph <;> simp [phaseRank] at hnotdone ⊢

/-- Once `ShutdownMachine` reaches `Done`, it stays `Done` and emits `Finish`. -/
theorem ShutdownMachine.done_is_absorbing (failed : Std.U8) (prevFailed : Bool) :
    ShutdownMachine.step { phase := ShutdownPhase.Done, failed_phases := failed } prevFailed ⦃ res =>
      res.machine.phase = ShutdownPhase.Done ∧
      res.action = ShutdownAction.Finish failed ⦄ := by
  unfold ShutdownMachine.step
  cases prevFailed
  · simp
  · simp only [↓reduceIte]
    split
    · step*
    · simp

end VActor.Verification.Shutdown
