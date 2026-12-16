import Aeneas
import VVerifiedCore

namespace VActor.Verification.Lifecycle

open Aeneas Aeneas.Std Result WP
open v_verified_core.lifecycle

/-!
Formal verification of the pure actor lifecycle state machine and mailbox
send/retry policy in `crates/v-verified-core/src/lifecycle.rs`, extracted from `v-core`.

Proved properties for `crates/v-verified-core/src/lifecycle.rs`:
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
  | .Started           => flags.started = true
  | .GracefullyStopped => flags.graceful_stopped = true
  | .Stopped           => flags.stopped = true
  | .Finished          => flags.finished = true
  | .ContextDropped    => flags.context_dropped = true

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

/-- `LifecycleFlags.new` initializes all flags to `false` and resolves to `Starting`. -/
theorem LifecycleFlags.new_spec :
    (do
      let flags ← LifecycleFlags.new
      let state ← LifecycleFlags.resolve flags
      let term ← ActorLifecycleState.is_terminal state
      ok (state, term)) ⦃ res =>
      res = (ActorLifecycleState.Starting, false) ⦄ := by
  unfold LifecycleFlags.new LifecycleFlags.resolve ActorLifecycleState.is_terminal
  simp

/-- Relational specification for `LifecycleFlags.resolve`:
returns an active state whose priority rank is maximal among all active states. -/
@[step]
theorem LifecycleFlags.resolve_spec (flags : LifecycleFlags) :
    LifecycleFlags.resolve flags ⦃ state =>
      isActive flags state ∧
      ∀ s, isActive flags s → stateRank s ≤ stateRank state ⦄ := by
  unfold LifecycleFlags.resolve
  cases flags with
  | mk started graceful_stopped stopped finished context_dropped =>
    cases context_dropped <;> cases finished <;> cases stopped <;>
      cases graceful_stopped <;> cases started <;>
      simp [isActive, stateRank] <;>
      intro s hs <;> cases s <;> simp at hs ⊢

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
  unfold LifecycleFlags.resolve LifecycleFlags.apply_event
  cases flags with
  | mk started graceful_stopped stopped finished context_dropped =>
    cases ev <;> cases context_dropped <;> cases finished <;> cases stopped <;>
      cases graceful_stopped <;> cases started <;> simp [stateRank]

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
  unfold LifecycleFlags.resolve LifecycleFlags.apply_event ActorLifecycleState.is_terminal
  cases flags with
  | mk started graceful_stopped stopped finished context_dropped =>
    cases ev <;> cases context_dropped <;> cases finished <;> cases stopped <;>
      cases graceful_stopped <;> cases started <;> simp

/-- Dropping the actor context always resolves to `ContextDropped` (terminal). -/
theorem LifecycleFlags.drop_context_is_terminal (flags : LifecycleFlags) :
    (do
      let flags1 ← LifecycleFlags.apply_event flags LifecycleEvent.DropContext
      let s1 ← LifecycleFlags.resolve flags1
      let t1 ← ActorLifecycleState.is_terminal s1
      ok (s1, t1)) ⦃ res =>
      res = (ActorLifecycleState.ContextDropped, true) ⦄ := by
  unfold LifecycleFlags.apply_event LifecycleFlags.resolve ActorLifecycleState.is_terminal
  simp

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

/-- Bitmask roundtrip: encoding `LifecycleFlags` into `LifecycleBits` and decoding back
recovers the exact same flags. -/
theorem LifecycleFlags.from_bits_to_bits (flags : LifecycleFlags) :
    (do
      let bits ← LifecycleFlags.to_bits flags
      LifecycleFlags.from_bits bits) ⦃ decoded =>
      decoded = flags ⦄ := by
  unfold LifecycleFlags.to_bits LifecycleFlags.from_bits
    LifecycleBits.union LifecycleBits.intersects
    LifecycleBits.EMPTY LifecycleBits.STARTED LifecycleBits.GRACEFUL_STOPPED
    LifecycleBits.STOPPED LifecycleBits.FINISHED LifecycleBits.CONTEXT_DROPPED
  cases flags with
  | mk started graceful_stopped stopped finished context_dropped =>
    cases started <;> cases graceful_stopped <;> cases stopped <;>
      cases finished <;> cases context_dropped <;> simp [lift] <;> decide

/-- Bitwise homomorphism: `AtomicU8::fetch_or(event.mask().bits())` on the encoded bitset
is bit-for-bit equivalent to `LifecycleFlags::apply_event(event)`. -/
theorem LifecycleFlags.apply_event_eq_bitor
    (flags : LifecycleFlags) (ev : LifecycleEvent) :
    (do
      let bits ← LifecycleFlags.to_bits flags
      let m ← LifecycleEvent.mask ev
      let combined ← LifecycleBits.union bits m
      let viaBits ← LifecycleFlags.from_bits combined
      let viaEvent ← LifecycleFlags.apply_event flags ev
      ok (viaBits, viaEvent)) ⦃ res =>
      res.1 = res.2 ⦄ := by
  unfold LifecycleFlags.to_bits LifecycleFlags.from_bits LifecycleFlags.apply_event
    LifecycleEvent.mask LifecycleBits.union LifecycleBits.intersects
    LifecycleBits.EMPTY LifecycleBits.STARTED LifecycleBits.GRACEFUL_STOPPED
    LifecycleBits.STOPPED LifecycleBits.FINISHED LifecycleBits.CONTEXT_DROPPED
  cases flags with
  | mk started graceful_stopped stopped finished context_dropped =>
    cases ev <;> cases started <;> cases graceful_stopped <;> cases stopped <;>
      cases finished <;> cases context_dropped <;> simp [lift] <;> decide

/-- Idempotence of lifecycle events: applying the same event twice has no additional effect. -/
theorem LifecycleFlags.apply_event_idempotent
    (flags : LifecycleFlags) (ev : LifecycleEvent) :
    (do
      let f1 ← LifecycleFlags.apply_event flags ev
      let f2 ← LifecycleFlags.apply_event f1 ev
      ok (f1, f2)) ⦃ res =>
      res.1 = res.2 ⦄ := by
  unfold LifecycleFlags.apply_event
  cases flags with
  | mk started graceful_stopped stopped finished context_dropped =>
    cases ev <;> cases started <;> cases graceful_stopped <;> cases stopped <;>
      cases finished <;> cases context_dropped <;> simp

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
  unfold LifecycleFlags.apply_event
  cases flags with
  | mk started graceful_stopped stopped finished context_dropped =>
    cases e1 <;> cases e2 <;> simp

end VActor.Verification.Lifecycle
