import Aeneas
import VVerifiedCore

namespace VActor.Verification.Lifecycle

open Aeneas Aeneas.Std Result WP
open v_verified_core.lifecycle.state v_verified_core.lifecycle.flags v_verified_core.lifecycle.send_policy

/-!
Formal verification of the pure actor lifecycle state machine and mailbox
send/retry policy in `crates/v-verified-core/src/lifecycle/`, extracted from `v-core`.

Proved properties for `crates/v-verified-core/src/lifecycle/`:
1. `ActorLifecycleState.is_terminal`: panic-free, returns `true` iff the state is
   `Finished`, `ContextDropped`, or `Stopped` (equivalently `stateRank s ≥ 3`).
2. `LifecycleFlags.new`: panic-free, resolves to `Starting` (non-terminal).
3. `LifecycleFlags.resolve`: panic-free, returns the unique active state with
   maximal priority rank (`isActive flags state ∧ ∀ s, isActive flags s → stateRank s ≤ stateRank state`).
4. `LifecycleFlags.resolve_rank_monotonic` & `LifecycleFlags.terminal_monotonic`:
   applying any `LifecycleEvent` can never decrease the priority rank of the resolved state,
   and preserves terminality (no resurrection from terminal states).
5. `LifecycleFlags.drop_context_is_terminal`: applying `DropContext` always resolves
   to `ContextDropped` (terminal, maximal rank).
6. `check_send`: panic-free, allows sending iff the state is `Starting` or `Started`,
   and rejects every terminal state as well as `GracefullyStopped`.
7. `decide_retry`: panic-free, waits for finish iff `reason = GracefulCancellationRequested`
   and the current state is non-terminal (never waits on a terminal actor).
8. `check_send_then_decide_retry`: end-to-end composition of `check_send` and `decide_retry`.
-/

/-- Priority rank of each lifecycle state (`Starting < Started < GracefullyStopped < Stopped < Finished < ContextDropped`). -/
def stateRank : ActorLifecycleState → Nat
  | .Starting          => 0
  | .Started           => 1
  | .GracefullyStopped => 2
  | .Stopped           => 3
  | .Finished          => 4
  | .ContextDropped    => 5

/-- Predicate stating that a lifecycle state is active under the given `flags`. -/
def isActive (flags : LifecycleFlags) : ActorLifecycleState → Prop
  | .Starting          => True
  | .Started           => (flags &&& 1#u8) ≠ 0#u8
  | .GracefullyStopped => (flags &&& 2#u8) ≠ 0#u8
  | .Stopped           => (flags &&& 4#u8) ≠ 0#u8
  | .Finished          => (flags &&& 8#u8) ≠ 0#u8
  | .ContextDropped    => (flags &&& 16#u8) ≠ 0#u8

private theorem u8_eq_of_bv {a b : Std.U8} (h : a.bv = b.bv) : a = b := by
  cases a; cases b; cases h; rfl

private theorem u8_and_or_ne_zero (a m mask : Std.U8) (h : (a &&& mask) ≠ 0#u8) :
    ((a ||| m) &&& mask) ≠ 0#u8 := by
  intro h0
  apply h
  have h0' : (a.bv ||| m.bv) &&& mask.bv = 0#8 := by
    have := congrArg UScalar.bv h0
    simpa [UScalar.bv_and, UScalar.bv_or] using this
  have : a.bv &&& mask.bv = 0#8 := by bv_decide
  exact u8_eq_of_bv (by simpa [UScalar.bv_and] using this)

private theorem u8_or_idem (a m : Std.U8) : (a ||| m) ||| m = a ||| m := by
  apply u8_eq_of_bv
  simp only [UScalar.bv_or]
  bv_decide

private theorem u8_or_comm_right (a m1 m2 : Std.U8) :
    (a ||| m1) ||| m2 = (a ||| m2) ||| m1 := by
  apply u8_eq_of_bv
  simp only [UScalar.bv_or]
  bv_decide

private theorem u8_drop_context_has_bit (a : Std.U8) :
    ((a ||| (((2#u8 ||| 4#u8) ||| 8#u8) ||| 16#u8)) &&& 16#u8) ≠ 0#u8 := by
  intro h0
  have h0' : (a.bv ||| (((2#8 ||| 4#8) ||| 8#8) ||| 16#8)) &&& 16#8 = 0#8 := by
    have := congrArg UScalar.bv h0
    simpa [UScalar.bv_and, UScalar.bv_or] using this
  bv_decide

/-- `stateRank` uniquely identifies every `ActorLifecycleState`. -/
theorem stateRank_injective (s₁ s₂ : ActorLifecycleState)
    (h : stateRank s₁ = stateRank s₂) : s₁ = s₂ := by
  cases s₁ <;> cases s₂ <;> simp [stateRank] at h ⊢

/-- Exact characterization of terminal actor lifecycle states. -/
@[step]
theorem ActorLifecycleState.is_terminal_spec (state : ActorLifecycleState) :
    ActorLifecycleState.is_terminal state ⦃ b =>
      (b = true ↔
        (state = ActorLifecycleState.Finished ∨
         state = ActorLifecycleState.ContextDropped ∨
         state = ActorLifecycleState.Stopped)) ∧
      (b = true ↔ stateRank state ≥ 3) ⦄ := by
  unfold ActorLifecycleState.is_terminal
  cases state <;> simp [stateRank]

/-- `LifecycleFlags.new` initializes all flags to `EMPTY` and resolves to `Starting`. -/
theorem LifecycleFlags.new_spec :
    (do
      let flags ← LifecycleFlags.new
      let state ← LifecycleFlags.resolve flags
      let term ← ActorLifecycleState.is_terminal state
      ok (state, term)) ⦃ res =>
      res = (ActorLifecycleState.Starting, false) ⦄ := by
  unfold LifecycleFlags.new LifecycleFlags.resolve LifecycleFlags.intersects
    LifecycleFlags.EMPTY LifecycleFlags.STARTED LifecycleFlags.GRACEFUL_STOPPED
    LifecycleFlags.STOPPED LifecycleFlags.FINISHED LifecycleFlags.CONTEXT_DROPPED
    ActorLifecycleState.is_terminal
  simp [lift]

/-- Relational specification for `LifecycleFlags.resolve`:
returns an active state whose priority rank is maximal among all active states. -/
@[step]
theorem LifecycleFlags.resolve_spec (flags : LifecycleFlags) :
    LifecycleFlags.resolve flags ⦃ state =>
      isActive flags state ∧
      ∀ s, isActive flags s → stateRank s ≤ stateRank state ⦄ := by
  unfold LifecycleFlags.resolve LifecycleFlags.intersects
    LifecycleFlags.STARTED LifecycleFlags.GRACEFUL_STOPPED
    LifecycleFlags.STOPPED LifecycleFlags.FINISHED LifecycleFlags.CONTEXT_DROPPED
  simp only [lift]
  by_cases h16 : (flags &&& 16#u8) = 0#u8
  · by_cases h8 : (flags &&& 8#u8) = 0#u8
    · by_cases h4 : (flags &&& 4#u8) = 0#u8
      · by_cases h2 : (flags &&& 2#u8) = 0#u8
        · by_cases h1 : (flags &&& 1#u8) = 0#u8
          · simp [h16, h8, h4, h2, h1, isActive]
            intro s hs
            cases s <;> simp_all [stateRank]
          · simp [h16, h8, h4, h2, h1, isActive]
            intro s hs
            cases s <;> simp_all [stateRank]
        · simp [h16, h8, h4, h2, isActive]
          intro s hs
          cases s <;> simp_all [stateRank]
      · simp [h16, h8, h4, isActive]
        intro s hs
        cases s <;> simp_all [stateRank]
    · simp [h16, h8, isActive]
      intro s hs
      cases s <;> simp_all [stateRank]
  · simp [h16, isActive]
    intro s _
    cases s <;> simp [stateRank]

/-- Monotonicity of priority rank: applying any `LifecycleEvent` never decreases
the priority rank of the resolved state. -/
theorem LifecycleFlags.resolve_rank_monotonic
    (flags : LifecycleFlags) (ev : LifecycleEvent) :
    (do
      let s0 ← LifecycleFlags.resolve flags
      let flags1 ← LifecycleFlags.apply_event flags ev
      let s1 ← LifecycleFlags.resolve flags1
      ok (s0, s1)) ⦃ res =>
      stateRank res.1 ≤ stateRank res.2 ⦄ := by
  step as ⟨s0, hs0_act, _⟩
  unfold LifecycleFlags.apply_event LifecycleEvent.mask
    LifecycleFlags.STARTED LifecycleFlags.GRACEFUL_STOPPED
    LifecycleFlags.STOPPED LifecycleFlags.FINISHED LifecycleFlags.CONTEXT_DROPPED
  cases ev
  all_goals
    simp [LifecycleFlags.union, lift]
    step as ⟨s1, _, hs1_max⟩
    apply hs1_max s0
    cases s0 <;> simp only [isActive] at hs0_act ⊢
    all_goals exact u8_and_or_ne_zero _ _ _ hs0_act

/-- Monotonicity of terminal states: once an actor's resolved state is terminal,
applying any `LifecycleEvent` keeps the resolved state terminal. -/
theorem LifecycleFlags.terminal_monotonic
    (flags : LifecycleFlags) (ev : LifecycleEvent) :
    (do
      let s0 ← LifecycleFlags.resolve flags
      let t0 ← ActorLifecycleState.is_terminal s0
      let flags1 ← LifecycleFlags.apply_event flags ev
      let s1 ← LifecycleFlags.resolve flags1
      let t1 ← ActorLifecycleState.is_terminal s1
      ok (t0, t1)) ⦃ res =>
      res.1 = true → res.2 = true ⦄ := by
  step as ⟨s0, hs0_act, _⟩
  step as ⟨t0, _, ht0_rank⟩
  unfold LifecycleFlags.apply_event LifecycleEvent.mask
    LifecycleFlags.STARTED LifecycleFlags.GRACEFUL_STOPPED
    LifecycleFlags.STOPPED LifecycleFlags.FINISHED LifecycleFlags.CONTEXT_DROPPED
  cases ev
  all_goals
    simp [LifecycleFlags.union, lift]
    step as ⟨s1, _, hs1_max⟩
    step as ⟨t1, _, ht1_rank⟩
    intro hterm0
    have hrank0 : stateRank s0 ≥ 3 := ht0_rank.mp hterm0
    have hle : stateRank s0 ≤ stateRank s1 := by
      apply hs1_max s0
      cases s0 <;> simp only [isActive] at hs0_act ⊢
      all_goals exact u8_and_or_ne_zero _ _ _ hs0_act
    exact ht1_rank.mpr (by omega)

/-- Dropping the actor context always resolves to `ContextDropped` (terminal). -/
theorem LifecycleFlags.drop_context_is_terminal (flags : LifecycleFlags) :
    (do
      let flags1 ← LifecycleFlags.apply_event flags LifecycleEvent.DropContext
      let s1 ← LifecycleFlags.resolve flags1
      let t1 ← ActorLifecycleState.is_terminal s1
      ok (s1, t1)) ⦃ res =>
      res = (ActorLifecycleState.ContextDropped, true) ⦄ := by
  unfold LifecycleFlags.apply_event LifecycleEvent.mask
    LifecycleFlags.GRACEFUL_STOPPED LifecycleFlags.STOPPED
    LifecycleFlags.FINISHED LifecycleFlags.CONTEXT_DROPPED
  simp [LifecycleFlags.union, lift]
  step as ⟨s1, _, hs1_max⟩
  step as ⟨t1, ht1_eq, _⟩
  have h5 : stateRank ActorLifecycleState.ContextDropped ≤ stateRank s1 :=
    hs1_max ActorLifecycleState.ContextDropped (u8_drop_context_has_bit flags)
  have hs1 : s1 = ActorLifecycleState.ContextDropped := by
    cases s1 <;> simp [stateRank] at h5 ⊢
  have ht1 : t1 = true := ht1_eq.mpr (Or.inr (Or.inl hs1))
  simp [hs1, ht1]

/-- Exact specification of `check_send`: allows sending iff `Starting` or `Started`. -/
@[step]
theorem check_send_spec (state : ActorLifecycleState) :
    check_send state ⦃ decision =>
      (decision = SendDecision.Allow ↔
        (state = ActorLifecycleState.Starting ∨ state = ActorLifecycleState.Started)) ∧
      (state = ActorLifecycleState.Stopped → decision = SendDecision.RejectCancelled) ∧
      (state = ActorLifecycleState.ContextDropped →
        decision = SendDecision.RejectStopped SendRejectReason.ContextDropped) ∧
      (state = ActorLifecycleState.Finished →
        decision = SendDecision.RejectStopped SendRejectReason.TaskFinished) ∧
      (state = ActorLifecycleState.GracefullyStopped →
        decision = SendDecision.RejectStopped SendRejectReason.GracefulCancellationRequested) ⦄ := by
  unfold check_send
  cases state <;> simp

/-- Every terminal state is rejected by `check_send` (never returns `Allow`). -/
theorem check_send_rejects_all_terminal (state : ActorLifecycleState) :
    (do
      let term ← ActorLifecycleState.is_terminal state
      let decision ← check_send state
      ok (term, decision)) ⦃ res =>
      res.1 = true → res.2 ≠ SendDecision.Allow ⦄ := by
  unfold ActorLifecycleState.is_terminal check_send
  cases state <;> simp

/-- Exact specification of `decide_retry`: waits for finish iff
`reason = GracefulCancellationRequested` and `current_state` is non-terminal. -/
@[step]
theorem decide_retry_spec (reason : SendRejectReason) (state : ActorLifecycleState) :
    decide_retry reason state ⦃ action =>
      (action = RetryAction.WaitForFinishThenRetry ↔
        (reason = SendRejectReason.GracefulCancellationRequested ∧
         state ≠ ActorLifecycleState.Finished ∧
         state ≠ ActorLifecycleState.ContextDropped ∧
         state ≠ ActorLifecycleState.Stopped)) ⦄ := by
  unfold decide_retry ActorLifecycleState.is_terminal
  cases reason <;> cases state <;> simp

/-- `decide_retry` never waits for finish when the actor is already in a terminal state. -/
theorem decide_retry_never_waits_on_terminal
    (reason : SendRejectReason) (state : ActorLifecycleState) :
    (do
      let term ← ActorLifecycleState.is_terminal state
      let action ← decide_retry reason state
      ok (term, action)) ⦃ res =>
      res.1 = true → res.2 = RetryAction.RetryImmediately ⦄ := by
  unfold decide_retry ActorLifecycleState.is_terminal
  cases reason <;> cases state <;> simp

/-- End-to-end composition: when `check_send` rejects with `RejectStopped reason`,
`decide_retry reason state` waits for finish iff `state = GracefullyStopped`. -/
theorem check_send_then_decide_retry_spec (state : ActorLifecycleState) :
    (do
      let decision ← check_send state
      match decision with
      | SendDecision.RejectStopped reason =>
        let action ← decide_retry reason state
        ok (some action)
      | _ => ok none) ⦃ actionOpt =>
      (actionOpt = some RetryAction.WaitForFinishThenRetry ↔
        state = ActorLifecycleState.GracefullyStopped) ∧
      (actionOpt = some RetryAction.RetryImmediately ↔
        (state = ActorLifecycleState.Finished ∨ state = ActorLifecycleState.ContextDropped)) ⦄ := by
  unfold check_send decide_retry ActorLifecycleState.is_terminal
  cases state <;> simp

/-- Idempotence of lifecycle events: applying the same event twice has no additional effect. -/
theorem LifecycleFlags.apply_event_idempotent
    (flags : LifecycleFlags) (ev : LifecycleEvent) :
    (do
      let f1 ← LifecycleFlags.apply_event flags ev
      let f2 ← LifecycleFlags.apply_event f1 ev
      ok (f1, f2)) ⦃ res =>
      res.1 = res.2 ⦄ := by
  unfold LifecycleFlags.apply_event LifecycleEvent.mask
    LifecycleFlags.STARTED LifecycleFlags.GRACEFUL_STOPPED
    LifecycleFlags.STOPPED LifecycleFlags.FINISHED LifecycleFlags.CONTEXT_DROPPED
  cases ev <;> simp [LifecycleFlags.union, lift] <;> exact (u8_or_idem _ _).symm

/-- Commutativity (CRDT / join-semilattice property): concurrent lifecycle events
converge to the exact same `LifecycleFlags` regardless of interleaving order. -/
theorem LifecycleFlags.apply_event_comm
    (flags : LifecycleFlags) (e1 e2 : LifecycleEvent) :
    (do
      let a1 ← LifecycleFlags.apply_event flags e1
      let a2 ← LifecycleFlags.apply_event a1 e2
      let b1 ← LifecycleFlags.apply_event flags e2
      let b2 ← LifecycleFlags.apply_event b1 e1
      ok (a2, b2)) ⦃ res =>
      res.1 = res.2 ⦄ := by
  unfold LifecycleFlags.apply_event LifecycleEvent.mask
    LifecycleFlags.STARTED LifecycleFlags.GRACEFUL_STOPPED
    LifecycleFlags.STOPPED LifecycleFlags.FINISHED LifecycleFlags.CONTEXT_DROPPED
  cases e1 <;> cases e2 <;> simp [LifecycleFlags.union, lift] <;> exact u8_or_comm_right _ _ _

end VActor.Verification.Lifecycle
