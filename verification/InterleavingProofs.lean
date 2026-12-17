import Aeneas
import VVerifiedCore
import SlotSystemProofs

namespace VActor.Verification.Interleaving

open Aeneas Aeneas.Std Result WP
open v_verified_core.registry_slot.slot v_verified_core.registry_slot.machine
open v_verified_core.registry_slot.system v_verified_core.registry_slot.plan
open v_verified_core.lifecycle.state v_verified_core.lifecycle.flags
open VActor.Verification.SlotInstance

/-!
All interleavings of the callers of one slot.

`SlotSystemProofs` shows that no sequence of events makes the slot leak an instance. Here
the callers themselves are part of the model. Every caller of `SlotRegistry::get_or_init`
is a small program (ask, then wait, await the release or activate, depending on the reply),
and every step that touches the slot is one critical section of the coordinator. `Step`
lets any caller take its next step at any time, lets callers be cancelled, and interleaves
all of it with garbage collection and the lifecycle of the instance. The slot itself is the
code generated from Rust: `SlotSystem.step`, which executes `SlotMachine.plan`.

Proved for every reachable world (`Reachable.inv`), for any number of callers:
1. `Reachable.no_leak`: the slot never stops tracking an instance that still exists.
2. `Reachable.one_activator`: at most one caller drives an activation, and it is the one
   the slot has in flight.
3. `Reachable.waiter_has_activator`: a waiting caller always has an activator that will
   wake it; all waiters are woken in the step that ends the activation.
4. `Reachable.activation_has_driver`: an activation in flight is never orphaned.
5. `Reachable.published_is_tracked`: the read index holds a reference only while the slot is
   `Active` and tracks an instance, which is what the lock-free fast path relies on.

What stays outside the proof: that each critical section of the real coordinator does what
`SlotSystem.step` does (checked at run time by `SlotPlan::audit`), that the mutex makes it
atomic, and that a cancelled activator reports `ActivationAbandoned` (its drop guard). These
are exercised on the real registry under a schedule explorer in `v-core`.
-/

/-- Generation of the activation in flight, if the slot has one. -/
def flight : SlotState → Option Std.U64
  | SlotState.Activating g _ _ => some g
  | _ => none

/-- Whether a plan wakes the callers waiting for the activation. -/
def wakes : WaiterAction → Bool
  | WaiterAction.WakeWithInstance => true
  | WaiterAction.WakeEmpty => true
  | _ => false

/-- How one step of the slot changes the activation in flight, and what it tells the caller
and the waiters. -/
def Shape (old : SlotState) (ev : SystemEvent) (r : SystemStep) : Prop :=
  match ev with
  | SystemEvent.Request =>
    ∃ p, r.plan = some p ∧ wakes p.waiters = false ∧
      match flight old with
      | some g => flight r.system.machine.state = some g ∧ p.reply = Reply.Wait
      | none =>
        (∃ g, flight r.system.machine.state = some g ∧ p.reply = Reply.Activate g) ∨
        (flight r.system.machine.state = none ∧
          (p.reply = Reply.Active ∨ p.reply = Reply.AwaitRelease))
  | SystemEvent.Attach _ =>
    flight r.system.machine.state = flight old ∧
      ∃ p, r.plan = some p ∧ wakes p.waiters = false
  | SystemEvent.ActivationSucceeded g _ =>
    ∃ p, r.plan = some p ∧
      if flight old = some g
      then flight r.system.machine.state = none ∧ wakes p.waiters = true
      else flight r.system.machine.state = flight old ∧ wakes p.waiters = false
  | SystemEvent.ActivationFailed g =>
    ∃ p, r.plan = some p ∧
      if flight old = some g
      then flight r.system.machine.state = none ∧ wakes p.waiters = true
      else flight r.system.machine.state = flight old ∧ wakes p.waiters = false
  | SystemEvent.ActivationAbandoned g =>
    ∃ p, r.plan = some p ∧
      if flight old = some g
      then flight r.system.machine.state = none ∧ wakes p.waiters = true
      else flight r.system.machine.state = flight old ∧ wakes p.waiters = false
  | SystemEvent.RemoveIfStopped =>
    flight r.system.machine.state = flight old ∧
      ∃ p, r.plan = some p ∧ wakes p.waiters = false
  | SystemEvent.Lifecycle _ =>
    flight r.system.machine.state = flight old ∧ r.plan = none

set_option maxHeartbeats 4000000 in
/-- Every step of the slot has the shape `Shape`. -/
theorem SlotSystem.step_shape (s : SlotSystem) (ev : SystemEvent) (h : Inv s) :
    SlotSystem.step s ev ⦃ r => Shape s.machine.state ev r ⦄ := by
  obtain ⟨⟨st, nextGen⟩, inst, leaked, published⟩ := s
  obtain ⟨hleak, hinst, hpub⟩ := h
  simp only at hleak hinst hpub
  subst hleak
  unfold SlotSystem.step
  cases ev with
  | Lifecycle e =>
    unfold SlotSystem.apply_lifecycle LifecycleFlags.apply_event
      LifecycleEvent.mask LifecycleFlags.union LifecycleFlags.STARTED
      LifecycleFlags.GRACEFUL_STOPPED LifecycleFlags.STOPPED LifecycleFlags.FINISHED
      LifecycleFlags.CONTEXT_DROPPED
    cases inst <;> cases e <;> simp [lift, Shape]
  | Request =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    obtain ⟨ip, rfl, hip⟩ := ho
    cases st with
    | Absent => simp [Shape, flight, wakes]; slot_simp
    | Activating cur w a => cases a <;> simp [Shape, flight, wakes] <;> slot_simp
    | Active cur => cases ip <;> cases inst <;> simp [Shape, flight, wakes] <;> slot_simp
  | RemoveIfStopped =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    obtain ⟨ip, rfl, hip⟩ := ho
    cases st with
    | Absent => simp [Shape, flight, wakes]; slot_simp
    | Activating cur w a => cases a <;> simp [Shape, flight, wakes] <;> slot_simp
    | Active cur => cases ip <;> cases inst <;> simp [Shape, flight, wakes] <;> slot_simp
  | Attach g =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    subst ho
    cases st with
    | Absent => simp [Shape, flight, wakes]; slot_simp
    | Activating cur w a =>
      by_cases hg : cur = g <;> cases a <;> simp [Shape, flight, wakes] <;> slot_simp
    | Active cur => simp [Shape, flight, wakes]; slot_simp
  | ActivationSucceeded g b =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    subst ho
    cases st with
    | Absent => simp [Shape, flight, wakes]; slot_simp
    | Activating cur w a =>
      by_cases hg : cur = g <;> cases a <;> cases b <;> simp [Shape, flight, wakes, hg] <;>
        slot_simp
    | Active cur => simp [Shape, flight, wakes]; slot_simp
  | ActivationFailed g =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    subst ho
    cases st with
    | Absent => simp [Shape, flight, wakes]; slot_simp
    | Activating cur w a =>
      by_cases hg : cur = g <;> cases a <;> cases inst <;>
        simp [Shape, flight, wakes, hg] <;> slot_simp
    | Active cur => simp [Shape, flight, wakes]; slot_simp
  | ActivationAbandoned g =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    subst ho
    cases st with
    | Absent => simp [Shape, flight, wakes]; slot_simp
    | Activating cur w a =>
      by_cases hg : cur = g <;> cases a <;> simp [Shape, flight, wakes, hg] <;> slot_simp
    | Active cur => simp [Shape, flight, wakes]; slot_simp

/-- What one caller of `get_or_init` is doing. -/
inductive Caller where
  /-- About to ask the slot (for the first time or again). -/
  | idle
  /-- Enqueued behind the activation in flight. -/
  | waiting
  /-- Waiting for the stopping instance to be released. -/
  | awaiting
  /-- Driving the activation of this generation. -/
  | activating (g : Std.U64)
  /-- Left the protocol: got its answer, failed or was cancelled. -/
  | done

/-- One slot and all the callers working with it. -/
structure World where
  sys : SlotSystem
  callers : Nat → Caller

/-- What a caller does with the reply to its request. -/
def afterRequest : Reply → Caller
  | Reply.Wait => Caller.waiting
  | Reply.AwaitRelease => Caller.awaiting
  | Reply.Activate g => Caller.activating g
  | Reply.Active => Caller.done
  | Reply.None => Caller.done

/-- What happens to a caller when a plan is executed: waiters that are woken with the
instance are done, waiters woken without one ask again. -/
def woken (p : Option SlotPlan) (c : Caller) : Caller :=
  match p, c with
  | some p, Caller.waiting =>
    match p.waiters with
    | WaiterAction.WakeWithInstance => Caller.done
    | WaiterAction.WakeEmpty => Caller.idle
    | _ => Caller.waiting
  | _, c => c

/-- Whether the event ends the activation `g`. -/
def ends (g : Std.U64) : SystemEvent → Prop
  | SystemEvent.ActivationSucceeded g' _ => g' = g
  | SystemEvent.ActivationFailed g' => g' = g
  | SystemEvent.ActivationAbandoned g' => g' = g
  | _ => False

/-- One atomic step of the world. Every step that touches the slot is one critical section
of the coordinator; the steps of different callers interleave in any order. -/
inductive Step : World → World → Prop where
  /-- A caller asks the slot and acts on the reply. -/
  | request (w : World) (i : Nat) (r : SystemStep) (p : SlotPlan) :
    w.callers i = Caller.idle →
    SlotSystem.step w.sys SystemEvent.Request = ok r → r.plan = some p →
    Step w ⟨r.system, Function.update w.callers i (afterRequest p.reply)⟩
  /-- The activator hands the instance it created to the slot. -/
  | attach (w : World) (i : Nat) (g : Std.U64) (r : SystemStep) :
    w.callers i = Caller.activating g →
    SlotSystem.step w.sys (SystemEvent.Attach g) = ok r →
    Step w ⟨r.system, w.callers⟩
  /-- The activator reports success or failure, or goes away; the waiters are woken. -/
  | finish (w : World) (i : Nat) (g : Std.U64) (ev : SystemEvent) (r : SystemStep) :
    w.callers i = Caller.activating g → ends g ev →
    SlotSystem.step w.sys ev = ok r →
    Step w ⟨r.system, Function.update (fun j => woken r.plan (w.callers j)) i Caller.done⟩
  /-- A caller that is not an activator is cancelled. -/
  | cancel (w : World) (i : Nat) :
    (∀ g, w.callers i ≠ Caller.activating g) →
    Step w ⟨w.sys, Function.update w.callers i Caller.done⟩
  /-- A caller stops waiting for the release (it was released, or the wait timed out) and
  asks again. -/
  | retry (w : World) (i : Nat) :
    w.callers i = Caller.awaiting →
    Step w ⟨w.sys, Function.update w.callers i Caller.idle⟩
  /-- Garbage collection asks to remove the slot. -/
  | remove (w : World) (r : SystemStep) :
    SlotSystem.step w.sys SystemEvent.RemoveIfStopped = ok r →
    Step w ⟨r.system, w.callers⟩
  /-- The instance moves on in its lifecycle. -/
  | lifecycle (w : World) (e : LifecycleEvent) (r : SystemStep) :
    SlotSystem.step w.sys (SystemEvent.Lifecycle e) = ok r →
    Step w ⟨r.system, w.callers⟩

/-- The invariant of the world. -/
def WInv (w : World) : Prop :=
  Inv w.sys ∧
  (∀ i g, w.callers i = Caller.activating g → flight w.sys.machine.state = some g) ∧
  (∀ i j g g', w.callers i = Caller.activating g → w.callers j = Caller.activating g' →
    i = j) ∧
  (∀ i, w.callers i = Caller.waiting → flight w.sys.machine.state ≠ none) ∧
  (∀ g, flight w.sys.machine.state = some g → ∃ i, w.callers i = Caller.activating g)

private theorem of_step {s : SlotSystem} {ev : SystemEvent} {r : SystemStep}
    {P : SystemStep → Prop} (hs : SlotSystem.step s ev = ok r)
    (h : SlotSystem.step s ev ⦃ r => P r ⦄) : P r := by
  rw [hs] at h
  simpa using h

private theorem woken_activating {p : Option SlotPlan} {c : Caller} {g : Std.U64}
    (h : woken p c = Caller.activating g) : c = Caller.activating g := by
  cases p with
  | none => cases c <;> simp_all [woken]
  | some p =>
    cases c <;> simp [woken] at h ⊢
    · split at h <;> simp at h
    · exact h

private theorem woken_not_waiting {p : SlotPlan} {c : Caller}
    (h : wakes p.waiters = true) : woken (some p) c ≠ Caller.waiting := by
  cases c <;> simp [woken]
  cases hw : p.waiters <;> simp_all [wakes]

/-- The invariant survives when a caller that is not an activator changes what it does and
the slot changes without touching the activation in flight. -/
private theorem WInv.reframe {w : World} (s' : SlotSystem) (i : Nat) (c : Caller)
    (h : WInv w) (hinv' : Inv s')
    (hfl : flight s'.machine.state = flight w.sys.machine.state)
    (hi : ∀ g, w.callers i ≠ Caller.activating g)
    (hc : ∀ g, c ≠ Caller.activating g)
    (hcw : c = Caller.waiting → flight s'.machine.state ≠ none) :
    WInv ⟨s', Function.update w.callers i c⟩ := by
  obtain ⟨_, hact, huniq, hwait, hdrv⟩ := h
  refine ⟨hinv', ?_, ?_, ?_, ?_⟩ <;> dsimp only
  · intro j g hj
    by_cases hji : j = i
    · subst hji; simp at hj; exact absurd hj (hc g)
    · rw [Function.update_of_ne hji] at hj; rw [hfl]; exact hact j g hj
  · intro j k g g' hj hk
    by_cases hji : j = i
    · subst hji; simp at hj; exact absurd hj (hc g)
    · by_cases hki : k = i
      · subst hki; simp at hk; exact absurd hk (hc g')
      · rw [Function.update_of_ne hji] at hj
        rw [Function.update_of_ne hki] at hk
        exact huniq j k g g' hj hk
  · intro j hj
    by_cases hji : j = i
    · subst hji; simp at hj; exact hcw hj
    · rw [Function.update_of_ne hji] at hj; rw [hfl]; exact hwait j hj
  · intro g hg
    rw [hfl] at hg
    obtain ⟨k, hk⟩ := hdrv g hg
    have hki : k ≠ i := by
      intro hki
      subst hki
      exact hi g hk
    exact ⟨k, by rw [Function.update_of_ne hki]; exact hk⟩

/-- Every step of the world keeps the invariant. -/
theorem Step.preserves {w w' : World} (h : WInv w) (hs : Step w w') : WInv w' := by
  obtain ⟨hinv, hact, huniq, hwait, hdrv⟩ := h
  cases hs with
  | request i r p hi hstep hp =>
    have hinv' := of_step hstep (SlotSystem.step_preserves_inv _ _ hinv)
    have hsh := of_step hstep (SlotSystem.step_shape _ _ hinv)
    have hw : WInv w := ⟨hinv, hact, huniq, hwait, hdrv⟩
    have hidle : ∀ g, w.callers i ≠ Caller.activating g := by simp [hi]
    simp only [Shape] at hsh
    obtain ⟨p', hp', _, hcase⟩ := hsh
    rw [hp] at hp'
    cases hp'
    cases hfl : flight w.sys.machine.state with
    | some g =>
      rw [hfl] at hcase
      obtain ⟨hnew, hreply⟩ := hcase
      rw [hreply]
      exact WInv.reframe r.system i _ hw hinv' (by rw [hnew, hfl]) hidle
        (by simp [afterRequest]) (by simp [hnew])
    | none =>
      rw [hfl] at hcase
      rcases hcase with ⟨g, hnew, hreply⟩ | ⟨hnew, hreply⟩
      · rw [hreply]
        have hnone : ∀ j g', w.callers j ≠ Caller.activating g' := by
          intro j g' hj
          have := hact j g' hj
          rw [hfl] at this
          cases this
        refine ⟨hinv', ?_, ?_, ?_, ?_⟩ <;> dsimp only [afterRequest]
        · intro j g' hj
          by_cases hji : j = i
          · subst hji; simp at hj; rw [hnew, hj]
          · rw [Function.update_of_ne hji] at hj; exact absurd hj (hnone j g')
        · intro j k g1 g2 hj hk
          by_cases hji : j = i
          · by_cases hki : k = i
            · rw [hji, hki]
            · rw [Function.update_of_ne hki] at hk; exact absurd hk (hnone k g2)
          · rw [Function.update_of_ne hji] at hj; exact absurd hj (hnone j g1)
        · intro j _
          simp [hnew]
        · intro g' hg'
          rw [hnew] at hg'
          cases hg'
          exact ⟨i, by simp⟩
      · refine WInv.reframe r.system i _ hw hinv' (by rw [hnew, hfl]) hidle ?_ ?_
        · rcases hreply with h | h <;> simp [h, afterRequest]
        · rcases hreply with h | h <;> simp [h, afterRequest]
  | attach i g r hi hstep =>
    have hinv' := of_step hstep (SlotSystem.step_preserves_inv _ _ hinv)
    have hsh := of_step hstep (SlotSystem.step_shape _ _ hinv)
    simp only [Shape] at hsh
    refine ⟨hinv', ?_, huniq, ?_, ?_⟩ <;> simp only [hsh.1] <;> assumption
  | finish i g ev r hi hev hstep =>
    have hinv' := of_step hstep (SlotSystem.step_preserves_inv _ _ hinv)
    have hsh := of_step hstep (SlotSystem.step_shape _ _ hinv)
    have hfl := hact i g hi
    have hend : ∃ p, r.plan = some p ∧ flight r.system.machine.state = none ∧
        wakes p.waiters = true := by
      cases ev <;> simp only [ends] at hev <;> subst hev <;> simp only [Shape] at hsh <;>
        obtain ⟨p, hp, hcase⟩ := hsh <;> simp only [hfl, ite_true] at hcase <;> exact ⟨p, hp, hcase⟩
    obtain ⟨p, hp, hnew, hwakes⟩ := hend
    rw [hp]
    have hother : ∀ j g', j ≠ i → woken (some p) (w.callers j) ≠ Caller.activating g' := by
      intro j g' hji hj
      exact hji (huniq j i g' g (woken_activating hj) hi)
    refine ⟨hinv', ?_, ?_, ?_, ?_⟩ <;> dsimp only
    · intro j g' hj
      by_cases hji : j = i
      · subst hji; simp at hj
      · rw [Function.update_of_ne hji] at hj; exact absurd hj (hother j g' hji)
    · intro j k g1 g2 hj hk
      by_cases hji : j = i
      · subst hji; simp at hj
      · rw [Function.update_of_ne hji] at hj; exact absurd hj (hother j g1 hji)
    · intro j hj
      by_cases hji : j = i
      · subst hji; simp at hj
      · rw [Function.update_of_ne hji] at hj; exact absurd hj (woken_not_waiting hwakes)
    · intro g' hg'
      rw [hnew] at hg'
      cases hg'
  | cancel i hi =>
    exact WInv.reframe w.sys i _ ⟨hinv, hact, huniq, hwait, hdrv⟩ hinv rfl hi
      (by simp) (by simp)
  | retry i hi =>
    exact WInv.reframe w.sys i _ ⟨hinv, hact, huniq, hwait, hdrv⟩ hinv rfl
      (by simp [hi]) (by simp) (by simp)
  | remove r hstep =>
    have hinv' := of_step hstep (SlotSystem.step_preserves_inv _ _ hinv)
    have hsh := of_step hstep (SlotSystem.step_shape _ _ hinv)
    simp only [Shape] at hsh
    refine ⟨hinv', ?_, huniq, ?_, ?_⟩ <;> simp only [hsh.1] <;> assumption
  | lifecycle e r hstep =>
    have hinv' := of_step hstep (SlotSystem.step_preserves_inv _ _ hinv)
    have hsh := of_step hstep (SlotSystem.step_shape _ _ hinv)
    simp only [Shape] at hsh
    refine ⟨hinv', ?_, huniq, ?_, ?_⟩ <;> simp only [hsh.1] <;> assumption

/-- The worlds that can be reached from a fresh slot and callers that have not asked yet.
There are unboundedly many callers; each joins by making its first request. -/
inductive Reachable : World → Prop where
  | init (s : SlotSystem) : SlotSystem.new = ok s → Reachable ⟨s, fun _ => Caller.idle⟩
  | step (w w' : World) : Reachable w → Step w w' → Reachable w'

/-- The invariant holds in every reachable world: for any number of callers and any
interleaving of their steps with cancellations, garbage collection and the lifecycle of the
instance. -/
theorem Reachable.inv {w : World} (h : Reachable w) : WInv w := by
  induction h with
  | init s hs =>
    have hinv : Inv s := by
      have := SlotSystem.new_inv
      rw [hs] at this
      simpa using this
    have hfl : flight s.machine.state = none := by
      unfold SlotSystem.new SlotMachine.new at hs
      simp at hs
      subst hs
      rfl
    refine ⟨hinv, ?_, ?_, ?_, ?_⟩ <;> dsimp only
    · intro i g hi; cases hi
    · intro i j g g' hi; cases hi
    · intro i hi; cases hi
    · intro g hg; rw [hfl] at hg; cases hg
  | step w w' _ hs ih => exact Step.preserves ih hs

/-- One instance per key, for all interleavings: the slot never stops tracking an instance
that still exists. -/
theorem Reachable.no_leak {w : World} (h : Reachable w) : w.sys.leaked = false :=
  h.inv.1.1

/-- The lock-free fast path is safe: whenever the read index holds a reference, the slot is
`Active` and tracks an instance, so the reference handed out without the lock is to the one
instance the slot tracks. -/
theorem Reachable.published_is_tracked {w : World} (h : Reachable w)
    (hp : w.sys.published = true) :
    (∃ g, w.sys.machine.state = SlotState.Active g) ∧ w.sys.instance ≠ none := by
  obtain ⟨_, hinst, hpub⟩ := h.inv.1
  obtain ⟨g, hg⟩ := hpub hp
  rw [hg] at hinst
  exact ⟨⟨g, hg⟩, hinst⟩

/-- Single flight: at most one caller drives an activation at any time, and it drives the
activation the slot has in flight. Generations restart when a slot is dropped, yet two
callers never hold an activation at once, so a result is never taken for another one's. -/
theorem Reachable.one_activator {w : World} (h : Reachable w) {i j : Nat} {g g' : Std.U64}
    (hi : w.callers i = Caller.activating g) (hj : w.callers j = Caller.activating g') :
    i = j ∧ g = g' ∧ flight w.sys.machine.state = some g := by
  obtain ⟨_, hact, huniq, _, _⟩ := h.inv
  have hij := huniq i j g g' hi hj
  subst hij
  rw [hi] at hj
  cases hj
  exact ⟨rfl, rfl, hact i g hi⟩

/-- No lost wake-up: while a caller waits for an activation, some caller is driving one.
That caller ends it by success, failure or by going away, and each of these wakes every
waiter in the same step (`Step.finish`), so a waiter is never left behind. -/
theorem Reachable.waiter_has_activator {w : World} (h : Reachable w) {i : Nat}
    (hi : w.callers i = Caller.waiting) : ∃ j g, w.callers j = Caller.activating g := by
  obtain ⟨_, _, _, hwait, hdrv⟩ := h.inv
  cases hfl : flight w.sys.machine.state with
  | none => exact absurd hfl (hwait i hi)
  | some g =>
    obtain ⟨j, hj⟩ := hdrv g hfl
    exact ⟨j, g, hj⟩

/-- An activation in flight is never orphaned: it always has the caller that drives it. -/
theorem Reachable.activation_has_driver {w : World} (h : Reachable w) {g : Std.U64}
    (hg : flight w.sys.machine.state = some g) : ∃ i, w.callers i = Caller.activating g :=
  h.inv.2.2.2.2 g hg

end VActor.Verification.Interleaving
