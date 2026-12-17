import Aeneas
import VVerifiedRuntime

namespace VActor.Verification.Gc

open Aeneas Aeneas.Std Result WP
open v_verified_runtime.gc.observation v_verified_runtime.gc.policy

/-!
Formal verification of the pure Sans-IO garbage collection policy in
`crates/v-verified-runtime/src/gc/`, extracted from `v-runtime`.

Proved properties:
1. `evaluate_gc_pass_spec`: empty actor set always stops collection; non-empty
   schedules next tick iff `start_gc = true`.
2. `evaluate_gc_actor_terminal_removes`: terminal actors or actors without stats
   always produce `GcAction.Remove`.
3. `evaluate_gc_actor_active_never_shuts_down`: when counters changed (and the actor
   is non-terminal with stats), it is never shut down, returns `KeepActive`, and
   updates `last_activity_ms = now_ms`.
4. `evaluate_gc_actor_idle_evicts`: when non-terminal with stats, counters unchanged,
   and `now_ms ≥ last_activity_ms + idle_timeout_ms`, it always produces `GracefulShutdown`.
5. `evaluate_gc_actor_clock_skew_safe`: when `now_ms < last_activity_ms` and
   `idle_timeout_ms > 0`, evaluation is panic-free (no underflow) and returns `KeepActive`.
-/

/-- Exact specification of `evaluate_gc_pass`. -/
theorem evaluate_gc_pass_spec (tracked_count : Std.Usize) (start_gc : Bool) :
    evaluate_gc_pass tracked_count start_gc ⦃ sched =>
      if tracked_count.val = 0 then
        sched = GcPassSchedule.StopCollection
      else if start_gc then
        sched = GcPassSchedule.ScheduleNextTick
      else
        sched = GcPassSchedule.RunOnce ⦄ := by
  unfold evaluate_gc_pass
  split
  · simp_all
  · cases start_gc <;> simp_all

/-- Terminal actors or actors with missing stats are always removed. -/
theorem evaluate_gc_actor_terminal_removes
    (tracker : TrackedActor) (obs : ActorObservation) (now_ms idle_timeout_ms : Std.U64)
    (hterm : obs.is_terminal = true ∨ obs.has_stats = false) :
    evaluate_gc_actor tracker obs now_ms idle_timeout_ms ⦃ step =>
      step.action = GcAction.Remove ⦄ := by
  unfold evaluate_gc_actor
  rcases hterm with h | h <;> simp [h]

/-- Safety (no false shutdown): an actor whose sent or processed counter changed
is kept active and has its `last_activity_ms` updated to `now_ms`. -/
theorem evaluate_gc_actor_active_never_shuts_down
    (tracker : TrackedActor) (obs : ActorObservation) (now_ms idle_timeout_ms : Std.U64)
    (hlive : obs.is_terminal = false) (hstats : obs.has_stats = true)
    (hchanged : obs.sent_messages ≠ tracker.sent_counter ∨
                obs.processed_messages ≠ tracker.processed_counter) :
    evaluate_gc_actor tracker obs now_ms idle_timeout_ms ⦃ step =>
      step.action = GcAction.KeepActive ∧
      step.tracker.last_activity_ms = now_ms ∧
      step.tracker.sent_counter = obs.sent_messages ∧
      step.tracker.processed_counter = obs.processed_messages ⦄ := by
  unfold evaluate_gc_actor
  simp only [hlive, hstats, Bool.false_eq_true, ↓reduceIte]
  rcases hchanged with hs | hp
  · simp [hs]
  · by_cases hs : obs.sent_messages = tracker.sent_counter <;> simp [hs, hp]

/-- Liveness (idle eviction): a non-terminal actor with unchanged counters that has been
idle for at least `idle_timeout_ms` is always gracefully shut down. -/
theorem evaluate_gc_actor_idle_evicts
    (tracker : TrackedActor) (obs : ActorObservation) (now_ms idle_timeout_ms : Std.U64)
    (hlive : obs.is_terminal = false) (hstats : obs.has_stats = true)
    (hsame_s : obs.sent_messages = tracker.sent_counter)
    (hsame_p : obs.processed_messages = tracker.processed_counter)
    (hmono : tracker.last_activity_ms.val ≤ now_ms.val)
    (hidle : idle_timeout_ms.val ≤ now_ms.val - tracker.last_activity_ms.val) :
    evaluate_gc_actor tracker obs now_ms idle_timeout_ms ⦃ step =>
      step.action = GcAction.GracefulShutdown ⦄ := by
  unfold evaluate_gc_actor
  simp only [hlive, hstats, hsame_s, hsame_p, Bool.false_eq_true, bne_self_eq_false, ↓reduceIte]
  split
  · step*
  · exfalso; scalar_tac

/-- Clock-skew safety: if `now_ms < last_activity_ms` and `idle_timeout_ms > 0`,
`evaluate_gc_actor` never underflows and keeps the actor active. -/
theorem evaluate_gc_actor_clock_skew_safe
    (tracker : TrackedActor) (obs : ActorObservation) (now_ms idle_timeout_ms : Std.U64)
    (hlive : obs.is_terminal = false) (hstats : obs.has_stats = true)
    (hsame_s : obs.sent_messages = tracker.sent_counter)
    (hsame_p : obs.processed_messages = tracker.processed_counter)
    (hskew : now_ms.val < tracker.last_activity_ms.val)
    (htimeout : 0 < idle_timeout_ms.val) :
    evaluate_gc_actor tracker obs now_ms idle_timeout_ms ⦃ step =>
      step.action = GcAction.KeepActive ⦄ := by
  unfold evaluate_gc_actor
  simp only [hlive, hstats, hsame_s, hsame_p, Bool.false_eq_true, bne_self_eq_false, ↓reduceIte]
  split
  · exfalso; scalar_tac
  · step*

/-- Total panic-freedom: `evaluate_gc_actor` never panics or underflows for any inputs. -/
theorem evaluate_gc_actor_panic_free
    (tracker : TrackedActor) (obs : ActorObservation) (now_ms idle_timeout_ms : Std.U64) :
    evaluate_gc_actor tracker obs now_ms idle_timeout_ms ⦃ _ => True ⦄ := by
  unfold evaluate_gc_actor
  cases obs with
  | mk it hs sm pm =>
    cases it <;> cases hs <;> simp only [Bool.false_eq_true, ↓reduceIte]
    · simp
    · step*
      split <;> step*
    · simp
    · simp

/-- Sub-timeout safety: a live actor with stats whose idle elapsed time is strictly less
than `idle_timeout_ms` is always kept active (never shut down prematurely). -/
theorem evaluate_gc_actor_before_timeout_keeps_active
    (tracker : TrackedActor) (obs : ActorObservation) (now_ms idle_timeout_ms : Std.U64)
    (hlive : obs.is_terminal = false) (hstats : obs.has_stats = true)
    (hmono : tracker.last_activity_ms.val ≤ now_ms.val)
    (hfresh : now_ms.val - tracker.last_activity_ms.val < idle_timeout_ms.val) :
    evaluate_gc_actor tracker obs now_ms idle_timeout_ms ⦃ step =>
      step.action = GcAction.KeepActive ⦄ := by
  unfold evaluate_gc_actor
  simp only [hlive, hstats, Bool.false_eq_true, ↓reduceIte]
  step*
  split
  · step*
  · exfalso; scalar_tac

end VActor.Verification.Gc
