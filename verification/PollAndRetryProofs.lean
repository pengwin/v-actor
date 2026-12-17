import Aeneas
import VVerifiedCore

namespace VActor.Verification.PollAndRetry

open Aeneas Aeneas.Std Result WP
open v_verified_core.poll.budget
open v_verified_core.address_retry.ref_acquire v_verified_core.address_retry.delivery
open v_verified_core.executor_start.executor v_verified_core.executor_start.spawn v_verified_core.executor_start.mailbox
open v_verified_core.lifecycle.state v_verified_core.lifecycle.flags v_verified_core.lifecycle.send_policy

/-!
Formal verification of:
- `crates/v-verified-core/src/poll/` (`PollBudget`):
  1. `PollBudget.new_spec`: panic-free for all `wait_us`, `interval_us` (never divides by zero).
  2. `PollBudget.on_check_spec`: panic-free; `is_finished = true` returns `Finished`;
     `is_finished = false` returns `TimedOut` when `remaining_attempts = 0`, otherwise
     returns `Continue` and strictly decreases `remaining_attempts` (termination measure).
- `crates/v-verified-core/src/address_retry/` (`RefAcquireMachine`):
  3. `RefAcquireMachine.never_uses_terminal_ref`: `UseRef` is never emitted when
     `ref_is_terminal = true`.
  4. `RefAcquireMachine.retry_succeeds_on_live_ref`: in `FetchedRetry`, a non-terminal
     ref succeeds with `UseRef true` (preventing the `actor_ref.is_terminal()` copy-paste bug).
  5. `RefAcquireMachine.strict_progress`: every step from a non-`Done` state strictly
     decreases `acquireRank`, proving termination in at most 3 steps (2 registry fetches).
-/

/-- `PollBudget.new` is panic-free for all `u64` inputs, including `interval_us = 0`. -/
theorem PollBudget.new_spec (wait_us interval_us : Std.U64) :
    PollBudget.new wait_us interval_us ⦃ budget =>
      if interval_us.val = 0 then
        budget.remaining_attempts.val = 0
      else
        budget.remaining_attempts.val = wait_us.val / interval_us.val ⦄ := by
  unfold PollBudget.new
  split
  · simp_all
  · step*
    simp_all

/-- `PollBudget.on_check` is panic-free, terminates immediately on `is_finished = true`,
and strictly decreases `remaining_attempts` on every `Continue` step. -/
theorem PollBudget.on_check_spec (self : PollBudget) (is_finished : Bool) :
    PollBudget.on_check self is_finished ⦃ decision self' =>
      if is_finished then
        decision = PollDecision.Finished ∧ self' = self
      else if self.remaining_attempts.val = 0 then
        decision = PollDecision.TimedOut ∧ self' = self
      else
        decision = PollDecision.Continue ∧
        self'.remaining_attempts.val + 1 = self.remaining_attempts.val ∧
        self'.remaining_attempts.val < self.remaining_attempts.val ⦄ := by
  unfold PollBudget.on_check
  cases is_finished
  · simp only [Bool.false_eq_true, ↓reduceIte]
    split
    · simp_all
    · step*
      simp_all
      omega
  · simp

/-- Termination measure for `RefAcquireState`. -/
def acquireRank : RefAcquireState → Nat
  | .CheckCached  => 3
  | .FetchedFirst => 2
  | .FetchedRetry => 1
  | .Done         => 0

/-- Soundness: `RefAcquireMachine.step` never emits `UseRef` when the inspected ref is terminal. -/
theorem RefAcquireMachine.never_uses_terminal_ref (m : RefAcquireMachine) :
    RefAcquireMachine.step m true ⦃ res =>
      ∀ upd, res.effect ≠ RefAcquireEffect.UseRef upd ⦄ := by
  unfold RefAcquireMachine.step
  cases m with
  | mk st =>
    cases st <;> simp

/-- Retry correctness: in `FetchedRetry`, a non-terminal ref succeeds and updates the cache. -/
theorem RefAcquireMachine.retry_succeeds_on_live_ref :
    RefAcquireMachine.step { state := RefAcquireState.FetchedRetry } false ⦃ res =>
      res.machine.state = RefAcquireState.Done ∧
      res.effect = RefAcquireEffect.UseRef true ⦄ := by
  unfold RefAcquireMachine.step
  simp

/-- Bounded termination: every step from any non-`Done` state strictly decreases `acquireRank`. -/
theorem RefAcquireMachine.strict_progress
    (m : RefAcquireMachine) (isTerm : Bool) (hnotdone : m.state ≠ RefAcquireState.Done) :
    RefAcquireMachine.step m isTerm ⦃ res =>
      acquireRank res.machine.state < acquireRank m.state ⦄ := by
  unfold RefAcquireMachine.step
  cases m with
  | mk st =>
    cases st <;> cases isTerm <;> simp [acquireRank] at hnotdone ⊢

/-- End-to-end bounded termination: starting from `RefAcquireMachine.new`,
any sequence of 3 inspection outcomes always terminates in `RefAcquireState.Done`. -/
theorem RefAcquireMachine.terminates_in_at_most_3_steps (b1 b2 b3 : Bool) :
    (do
      let m0 ← RefAcquireMachine.new
      let s1 ← RefAcquireMachine.step m0 b1
      let s2 ← RefAcquireMachine.step s1.machine b2
      let s3 ← RefAcquireMachine.step s2.machine b3
      ok s3) ⦃ s3 =>
      s3.machine.state = RefAcquireState.Done ⦄ := by
  unfold RefAcquireMachine.new RefAcquireMachine.step
  cases b1 <;> cases b2 <;> cases b3 <;> simp

/-- Startup soundness: `decide_executor_start` returns `Started` if and only if
`event = ExecutorStartEvent.ActorStarted` (no timeout or drop can ever be treated as started). -/
theorem decide_executor_start_spec (ev : ExecutorStartEvent) :
    decide_executor_start ev ⦃ d =>
      (d = ExecutorStartDecision.Started ↔ ev = ExecutorStartEvent.ActorStarted) ∧
      (ev = ExecutorStartEvent.JoinTimedOut → d = ExecutorStartDecision.StartWaitTimeout) ∧
      (ev = ExecutorStartEvent.PollTimedOut → d = ExecutorStartDecision.StartWaitTimeout) ∧
      (ev = ExecutorStartEvent.ActorContextDropped → d = ExecutorStartDecision.StartWaitTimeout) ⦄ := by
  unfold decide_executor_start
  cases ev <;> simp

/-- Actor spawn soundness: `decide_actor_spawn` returns `Started` if and only if
`event = ActorSpawnEvent.ActorStarted` (timeouts, cancellation, and premature task exit
can never be treated as a successful spawn). -/
theorem decide_actor_spawn_spec (ev : ActorSpawnEvent) :
    decide_actor_spawn ev ⦃ d =>
      (d = ActorSpawnDecision.Started ↔ ev = ActorSpawnEvent.ActorStarted) ∧
      (ev = ActorSpawnEvent.RuntimeCancelled → d = ActorSpawnDecision.Cancelled) ∧
      (ev = ActorSpawnEvent.TaskPollTimedOut → d = ActorSpawnDecision.StartWaitTimeout) ∧
      (ev = ActorSpawnEvent.TaskJoinTimedOut → d = ActorSpawnDecision.StartWaitTimeout) ∧
      (ev = ActorSpawnEvent.TaskFinishedWithoutError →
        d = ActorSpawnDecision.ActorFinishedWithoutError) ∧
      (ev = ActorSpawnEvent.TaskFinishedWithError →
        d = ActorSpawnDecision.ActorFinishedWithError) ⦄ := by
  unfold decide_actor_spawn
  cases ev <;> simp

/-- Mailbox capacity safety: `mailbox_capacity` is panic-free and always returns `>= 1`,
preventing `tokio::sync::mpsc::channel(0)` panics while preserving non-zero capacities. -/
theorem mailbox_capacity_spec (requested : Std.Usize) :
    mailbox_capacity requested ⦃ cap =>
      1 ≤ cap.val ∧ (1 ≤ requested.val → cap = requested) ⦄ := by
  unfold mailbox_capacity
  split
  · simp_all
  · simp_all
    omega

/-- Bounded delivery retry: `LocalDeliveryMachine` allows at most one retry (from `RetryAttempt`
or `Done`, `on_error` always emits `Fail` and ends in `Done`). -/
theorem LocalDeliveryMachine.at_most_one_retry
    (m : LocalDeliveryMachine) (err : DeliveryError) (st : ActorLifecycleState)
    (hnotinit : m.state ≠ DeliveryState.InitialAttempt) :
    LocalDeliveryMachine.on_error m err st ⦃ res =>
      res.machine.state = DeliveryState.Done ∧ res.effect = DeliveryEffect.Fail ⦄ := by
  unfold LocalDeliveryMachine.on_error
  cases m with
  | mk ds =>
    cases ds <;> cases err <;> simp at hnotinit ⊢

/-- `LocalDeliveryMachine.on_error` never waits for finish when the actor is already terminal. -/
theorem LocalDeliveryMachine.never_waits_on_terminal
    (m : LocalDeliveryMachine) (err : DeliveryError) (st : ActorLifecycleState) :
    (do
      let term ← ActorLifecycleState.is_terminal st
      let res ← LocalDeliveryMachine.on_error m err st
      ok (term, res.effect)) ⦃ pair =>
      pair.1 = true → pair.2 ≠ DeliveryEffect.WaitForFinishThenRetry ⦄ := by
  unfold LocalDeliveryMachine.on_error decide_retry ActorLifecycleState.is_terminal
  cases m with
  | mk ds =>
    cases ds <;> cases err with
    | RetryableStopped reason has_payload =>
      cases has_payload <;> cases reason <;> cases st <;> simp
    | NonRetryable =>
      cases st <;> simp

end VActor.Verification.PollAndRetry
