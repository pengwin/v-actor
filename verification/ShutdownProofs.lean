import Aeneas
import VVerifiedCore

namespace VActor.Verification.Shutdown

open Aeneas Aeneas.Std Result WP
open v_verified_core.shutdown.tally v_verified_core.shutdown.machine

/-!
Formal verification of `crates/v-verified-core/src/shutdown/`:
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

/-- Step specification for `ShutdownMachine.step` tracking both phase progression and failure count. -/
@[step]
theorem ShutdownMachine.step_spec (m : ShutdownMachine) (prevFailed : Bool)
    (hbound : m.failed_phases.val < 4) :
    ShutdownMachine.step m prevFailed ⦃ res =>
      res.machine.phase =
        (match m.phase with
        | .Running               => .GracefulStopActors
        | .GracefulStopActors    => .GracefulStopExecutors
        | .GracefulStopExecutors => .CancelRuntime
        | .CancelRuntime         => .WaitActors
        | .WaitActors            => .WaitExecutors
        | .WaitExecutors         => .Done
        | .Done                  => .Done) ∧
      res.machine.failed_phases.val =
        (match m.phase with
        | .Running | .CancelRuntime | .Done => m.failed_phases.val
        | _ => m.failed_phases.val + (if prevFailed then 1 else 0)) ⦄ := by
  unfold ShutdownMachine.step
  cases m with
  | mk ph failed =>
    cases prevFailed
    · cases ph <;> simp
    · simp only [↓reduceIte]
      split
      · step*
      · exfalso; scalar_tac

/-- End-to-end 6-step completion: starting from `ShutdownMachine.new`, any 6 phase
outcomes always reach `ShutdownPhase.Done` with `failed_phases ≤ 4` equal to the exact
number of failed failable phases (`f2`, `f3`, `f5`, `f6`). -/
theorem ShutdownMachine.six_steps_to_done (f1 f2 f3 f4 f5 f6 : Bool) :
    (do
      let m0 ← ShutdownMachine.new
      let s1 ← ShutdownMachine.step m0 f1
      let s2 ← ShutdownMachine.step s1.machine f2
      let s3 ← ShutdownMachine.step s2.machine f3
      let s4 ← ShutdownMachine.step s3.machine f4
      let s5 ← ShutdownMachine.step s4.machine f5
      let s6 ← ShutdownMachine.step s5.machine f6
      ok s6) ⦃ s6 =>
      s6.machine.phase = ShutdownPhase.Done ∧
      s6.machine.failed_phases.val ≤ 4 ∧
      s6.machine.failed_phases.val =
        (if f2 then 1 else 0) + (if f3 then 1 else 0) +
        (if f5 then 1 else 0) + (if f6 then 1 else 0) ⦄ := by
  unfold ShutdownMachine.new
  step*
  all_goals (cases f2 <;> cases f3 <;> cases f5 <;> cases f6 <;> simp_all)

end VActor.Verification.Shutdown
