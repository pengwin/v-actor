import Aeneas
import VVerifiedCore

namespace VActor.Verification.SlotInstance

open Aeneas Aeneas.Std Result WP
open v_verified_core.registry_slot.slot v_verified_core.registry_slot.machine
open v_verified_core.registry_slot.system v_verified_core.registry_slot.plan
open v_verified_core.registry_slot.audit
open v_verified_core.lifecycle.state v_verified_core.lifecycle.flags

/-!
Formal verification of the slot together with the instance it tracks
(`crates/v-verified-core/src/registry_slot/{plan,system}.rs`).

`SlotMachine.plan` spells out everything the driver does for one event: what to tell the
caller, what to do with the tracked instance, the read index and the waiters, whether to
stop the instance and whether to drop the slot. The driver in `v-core` executes that plan
field by field and decides nothing itself. `SlotSystem` executes the same plan in the model:
it owns the lifecycle flags of the tracked instance, computes the phase from them and
records in `leaked` whether the slot ever stopped tracking an instance that still existed,
which is the only way a second instance of one key could be started.

Proved properties:
1. `phase_released_only_if_released`: the phase is `Released` only when the task finished
   or the context was dropped; a stopped actor that still runs is never `Released`.
2. `SlotSystem.new_inv`, `SlotSystem.step_preserves_inv`, `run_preserves_inv`: the invariant
   `Inv` (nothing leaked; the slot tracks an instance exactly in the states that say so)
   holds initially and after every event, and `step` never panics.
3. `no_instance_is_ever_leaked`: for every sequence of events applied to a fresh slot the
   `leaked` flag stays `false`.
4. `SlotSystem.consistent_of_inv`: the consistency check the driver runs on the real
   registry holds in every reachable state of the model.
5. `plan_forgets_only_released`, `plan_shape`: the driver is told to forget an instance only
   for the phase `Released`, to drop a slot only when it is `Absent`, to adopt an instance
   only for an activation that has none, and a caller told to activate owns the slot.
6. `SlotSystem.step_passes_audit`: the model never trips `SlotPlan.audit`, the check the
   driver in `v-core` runs on the real registry after every step. A violation at run time
   therefore means the driver did something the model does not do.
-/

/-- The instance with these flags no longer exists: its task finished or its context is gone. -/
def released (f : LifecycleFlags) : Prop :=
  (f &&& 8#u8) ≠ 0#u8 ∨ (f &&& 16#u8) ≠ 0#u8

private theorem u8_eq_of_bv {a b : Std.U8} (h : a.bv = b.bv) : a = b := by
  cases a; cases b; cases h; rfl

private theorem released_intersects (f : Std.U8) (h : released f) :
    (f &&& (8#u8 ||| 16#u8)) ≠ 0#u8 := by
  intro h0
  have h0' : f.bv &&& (8#8 ||| 16#8) = 0#8 := by
    have := congrArg UScalar.bv h0
    simpa [UScalar.bv_and, UScalar.bv_or] using this
  rcases h with h | h <;> apply h <;> apply u8_eq_of_bv
  · have : f.bv &&& 8#8 = 0#8 := by bv_decide
    simpa [UScalar.bv_and] using this
  · have : f.bv &&& 16#8 = 0#8 := by bv_decide
    simpa [UScalar.bv_and] using this

private theorem released_val (f : Std.U8) (h : released f) : ¬ (f.val &&& 24 = 0) := by
  intro h0
  have hb : f.bv &&& 24#8 = 0#8 := by
    apply BitVec.eq_of_toNat_eq
    simpa [BitVec.toNat_and] using h0
  rcases h with h | h <;> apply h <;> apply u8_eq_of_bv
  · have : f.bv &&& 8#8 = 0#8 := by bv_decide
    simpa [UScalar.bv_and] using this
  · have : f.bv &&& 16#8 = 0#8 := by bv_decide
    simpa [UScalar.bv_and] using this

/-- The phase the slot is told is `Released` only for an instance that no longer exists. -/
theorem phase_released_only_if_released (f : LifecycleFlags) :
    (do
      let s ← LifecycleFlags.resolve f
      ActorLifecycleState.phase s) ⦃ p =>
      p = InstancePhase.Released → released f ⦄ := by
  unfold LifecycleFlags.resolve LifecycleFlags.intersects
    LifecycleFlags.STARTED LifecycleFlags.GRACEFUL_STOPPED
    LifecycleFlags.STOPPED LifecycleFlags.FINISHED LifecycleFlags.CONTEXT_DROPPED
    ActorLifecycleState.phase
  by_cases h16 : (f &&& 16#u8) = 0#u8 <;> by_cases h8 : (f &&& 8#u8) = 0#u8 <;>
    by_cases h4 : (f &&& 4#u8) = 0#u8 <;> by_cases h2 : (f &&& 2#u8) = 0#u8 <;>
    by_cases h1 : (f &&& 1#u8) = 0#u8 <;> simp [lift, released, *]

/-- The slot tracks no instance, or one that no longer exists. -/
def NoLiveInstance (s : SlotSystem) : Prop :=
  match s.instance with
  | none => True
  | some i => released i.flags

/-- The phase reported for the tracked instance is `Released` only if that instance no
longer exists (or no instance is tracked). -/
theorem SlotSystem.phase_spec (s : SlotSystem) :
    SlotSystem.phase s ⦃ p => p = InstancePhase.Released → NoLiveInstance s ⦄ := by
  unfold SlotSystem.phase NoLiveInstance
  cases h : s.instance with
  | none => simp
  | some i => simpa using phase_released_only_if_released i.flags

/-- An instance that no longer exists is not counted as existing. -/
theorem SlotSystem.instance_exists_of_no_live (s : SlotSystem) (h : NoLiveInstance s) :
    SlotSystem.instance_exists s = ok false := by
  unfold SlotSystem.instance_exists
  unfold NoLiveInstance at h
  cases hi : s.instance with
  | none => simp
  | some i =>
    rw [hi] at h
    have hne := released_intersects _ h
    unfold LifecycleFlags.union LifecycleFlags.intersects LifecycleFlags.FINISHED
      LifecycleFlags.CONTEXT_DROPPED
    simp [lift, hne]

/-- The invariant of the slot together with the instance it tracks: nothing was leaked, and
the slot tracks an instance exactly in the states that say so (an `Absent` slot and an
activation that created no instance yet track none; an activation with an attached instance
and an `Active` slot track one), and the read index holds a reference only for an `Active`
slot, so the lock-free fast path can only hand out the tracked instance. -/
def Inv (s : SlotSystem) : Prop :=
  s.leaked = false ∧
  (match s.machine.state with
  | SlotState.Absent => s.instance = none
  | SlotState.Activating _ _ false => s.instance = none
  | SlotState.Activating _ _ true => s.instance ≠ none
  | SlotState.Active _ => s.instance ≠ none)
  ∧ (s.published = true → ∃ g, s.machine.state = SlotState.Active g)

/-- A fresh slot satisfies the invariant. -/
theorem SlotSystem.new_inv : SlotSystem.new ⦃ s => Inv s ⦄ := by
  unfold SlotSystem.new SlotMachine.new
  simp [Inv]

/-- What the slot machine is told for an event of the system: the phase it gets with a
`Request` or `RemoveIfStopped` is `Released` only when no live instance is tracked. -/
theorem SlotSystem.driver_event_spec (s : SlotSystem) (ev : SystemEvent) :
    SlotSystem.driver_event s ev ⦃ o =>
      match ev with
      | SystemEvent.Request =>
        ∃ ip, o = some (DriverEvent.Request ip) ∧
          (ip = InstancePhase.Released → NoLiveInstance s)
      | SystemEvent.RemoveIfStopped =>
        ∃ ip, o = some (DriverEvent.RemoveIfStopped ip) ∧
          (ip = InstancePhase.Released → NoLiveInstance s)
      | SystemEvent.Attach g => o = some (DriverEvent.Attach g)
      | SystemEvent.ActivationSucceeded g b => o = some (DriverEvent.Succeeded g b)
      | SystemEvent.ActivationFailed g => o = some (DriverEvent.Failed g)
      | SystemEvent.ActivationAbandoned g => o = some (DriverEvent.Abandoned g)
      | SystemEvent.Lifecycle _ => o = none ⦄ := by
  unfold SlotSystem.driver_event
  cases ev with
  | Request =>
    apply spec_bind (SlotSystem.phase_spec s)
    intro ip hip
    simpa using hip
  | RemoveIfStopped =>
    apply spec_bind (SlotSystem.phase_spec s)
    intro ip hip
    simpa using hip
  | Attach g => simp
  | ActivationSucceeded g b => simp
  | ActivationFailed g => simp
  | ActivationAbandoned g => simp
  | Lifecycle e => simp

/-- Whether an instance comes with the event. -/
def offers (ev : SystemEvent) : Bool :=
  match ev with
  | SystemEvent.Attach _ => true
  | SystemEvent.ActivationSucceeded _ b => b
  | _ => false

/-- Unfolds the plan, the slot machine and the execution of a plan. -/
macro "slot_simp" : tactic =>
  `(tactic| simp_all [Inv, lift, offers,
      v_verified_core.registry_slot.plan.SlotMachine.plan,
      v_verified_core.registry_slot.plan.SlotMachine.plan_request,
      v_verified_core.registry_slot.plan.SlotMachine.plan_attach,
      v_verified_core.registry_slot.plan.SlotMachine.plan_succeeded,
      v_verified_core.registry_slot.plan.SlotMachine.plan_failed,
      v_verified_core.registry_slot.plan.SlotMachine.plan_abandoned,
      v_verified_core.registry_slot.plan.SlotMachine.plan_remove,
      SlotPlan.quiet, SlotPlan.cleared, SlotPlan.published, SlotPlan.impl.reply,
      SlotPlan.impl.instance, SlotPlan.impl.index, SlotPlan.impl.waiters,
      SlotPlan.stopping_instance, SlotPlan.dropping_slot,
      SlotMachine.step, SlotMachine.on_request, SlotMachine.on_instance_attached,
      SlotMachine.on_activation_succeeded, SlotMachine.on_activation_failed,
      SlotMachine.on_activation_abandoned, SlotMachine.on_remove_if_stopped,
      SlotMachine.unchanged, SlotMachine.with_state, SlotMachine.start_fresh_activation,
      SlotMachine.new, SlotState.is_attached_activation,
      SlotSystem.execute, SlotSystem.offered_generation, SlotPlan.audit,
      v_verified_core.registry_slot.plan.SlotState.tracks_instance, SlotSystem.instance_exists,
      LifecycleFlags.new, LifecycleFlags.apply_event, LifecycleEvent.mask,
      LifecycleFlags.union, LifecycleFlags.intersects, LifecycleFlags.STOPPED,
      LifecycleFlags.FINISHED, LifecycleFlags.CONTEXT_DROPPED])

/-- Every event keeps the invariant: `step` never panics, it never stops tracking an
instance that still exists, and the slot and its instance stay consistent. -/
theorem SlotSystem.step_preserves_inv (s : SlotSystem) (ev : SystemEvent) (h : Inv s) :
    SlotSystem.step s ev ⦃ r => Inv r.system ⦄ := by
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
    cases inst with
    | none => simp [Inv] at hinst ⊢; exact ⟨hinst, hpub⟩
    | some i => cases st <;> cases e <;> simp_all [Inv, lift]
  | Request =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    obtain ⟨ip, rfl, hip⟩ := ho
    cases st with
    | Absent => slot_simp
    | Activating cur w a => cases a <;> slot_simp
    | Active cur =>
      cases ip <;> cases inst <;> simp [NoLiveInstance] at hip hinst <;> slot_simp
      exact released_val _ hip
  | RemoveIfStopped =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    obtain ⟨ip, rfl, hip⟩ := ho
    cases st with
    | Absent => slot_simp
    | Activating cur w a => cases a <;> slot_simp
    | Active cur =>
      cases ip <;> cases inst <;> simp [NoLiveInstance] at hip hinst <;> slot_simp
      exact released_val _ hip
  | Attach g =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    subst ho
    cases st with
    | Absent => slot_simp
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> slot_simp
    | Active cur => slot_simp
  | ActivationSucceeded g b =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    subst ho
    cases st with
    | Absent => slot_simp
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> cases b <;> slot_simp
    | Active cur => slot_simp
  | ActivationFailed g =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    subst ho
    cases st with
    | Absent => slot_simp
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> cases inst <;> slot_simp
    | Active cur => slot_simp
  | ActivationAbandoned g =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    subst ho
    cases st with
    | Absent => slot_simp
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> slot_simp
    | Active cur => slot_simp

/-- Applies a sequence of events to the slot and its instance. -/
def run (s : SlotSystem) : List SystemEvent → Result SlotSystem
  | [] => ok s
  | ev :: rest => do
    let r ← SlotSystem.step s ev
    run r.system rest

/-- Any sequence of events keeps the invariant. -/
theorem run_preserves_inv (events : List SystemEvent) (s : SlotSystem) (h : Inv s) :
    run s events ⦃ s' => Inv s' ⦄ := by
  induction events generalizing s with
  | nil => simpa [run] using h
  | cons ev rest ih =>
    unfold run
    exact spec_bind (SlotSystem.step_preserves_inv s ev h) (fun r hr => ih r.system hr)

/-- One instance per key. Whatever requests, activations (attached, completed, failed or
abandoned), removals and lifecycle events of the instance happen to a fresh slot, and in
whatever order, the slot never stops tracking an instance that still exists. Since an
activation is started only for a slot that tracks no instance, a second instance cannot be
created while the first one exists. -/
theorem no_instance_is_ever_leaked (events : List SystemEvent) :
    (do
      let s ← SlotSystem.new
      run s events) ⦃ s' => s'.leaked = false ⦄ := by
  apply spec_bind SlotSystem.new_inv
  intro s hs
  exact spec_mono (run_preserves_inv events s hs) (fun _ h => h.1)

/-- The check the driver runs on the real registry after every step holds in the model:
the slot tracks an instance exactly in the states that say so. -/
theorem SlotSystem.consistent_of_inv (s : SlotSystem) (h : Inv s) :
    SlotSystem.is_consistent s ⦃ b => b = true ⦄ := by
  obtain ⟨⟨st, nextGen⟩, inst, leaked, published⟩ := s
  obtain ⟨_, hinst, hpub⟩ := h
  simp only at hpub
  unfold SlotSystem.is_consistent v_verified_core.registry_slot.plan.SlotState.tracks_instance
  cases st with
  | Absent => simp_all
  | Activating cur w a => cases a <;> cases inst <;> simp_all
  | Active cur => cases inst <;> simp_all

set_option maxHeartbeats 4000000 in
/-- The model passes the audit the driver runs on the real registry. For every reachable
state and every event, the plan that was executed and what the model observed while
executing it satisfy `SlotPlan.audit`, provided the forgotten instance (if any) is reported
`Released`, which is what `plan_forgets_only_released` guarantees. So a violation at run
time can only come from the driver doing something else than the model. -/
theorem SlotSystem.step_passes_audit (s : SlotSystem) (ev : SystemEvent) (h : Inv s)
    (forgotten : Option InstancePhase)
    (hf : forgotten = none ∨ forgotten = some InstancePhase.Released) :
    SlotSystem.step s ev ⦃ r =>
      ∀ p, r.plan = some p →
        SlotPlan.audit p
          { tracked_before := s.instance.isSome, forgotten := forgotten,
            offered := offers ev,
            after := { tracked := r.system.instance.isSome,
                       published := r.system.published } } = ok none ⦄ := by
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
    cases inst <;> cases e <;> simp [lift]
  | Request =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    obtain ⟨ip, rfl, hip⟩ := ho
    rcases hf with rfl | rfl <;> cases st with
    | Absent => slot_simp
    | Activating cur w a => cases a <;> cases inst <;> slot_simp
    | Active cur => cases ip <;> cases inst <;> slot_simp
  | RemoveIfStopped =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    obtain ⟨ip, rfl, hip⟩ := ho
    rcases hf with rfl | rfl <;> cases st with
    | Absent => slot_simp
    | Activating cur w a => cases a <;> cases inst <;> slot_simp
    | Active cur => cases ip <;> cases inst <;> slot_simp
  | Attach g =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    subst ho
    rcases hf with rfl | rfl <;> cases st with
    | Absent => slot_simp
    | Activating cur w a =>
      by_cases hg : cur = g <;> cases a <;> cases inst <;> slot_simp
    | Active cur => cases inst <;> slot_simp
  | ActivationSucceeded g b =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    subst ho
    rcases hf with rfl | rfl <;> cases st with
    | Absent => slot_simp
    | Activating cur w a =>
      by_cases hg : cur = g <;> cases a <;> cases b <;> cases inst <;> slot_simp
    | Active cur => cases inst <;> slot_simp
  | ActivationFailed g =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    subst ho
    rcases hf with rfl | rfl <;> cases st with
    | Absent => slot_simp
    | Activating cur w a =>
      by_cases hg : cur = g <;> cases a <;> cases inst <;> slot_simp
    | Active cur => cases inst <;> slot_simp
  | ActivationAbandoned g =>
    apply spec_bind (SlotSystem.driver_event_spec _ _)
    intro o ho
    subst ho
    rcases hf with rfl | rfl <;> cases st with
    | Absent => slot_simp
    | Activating cur w a =>
      by_cases hg : cur = g <;> cases a <;> cases inst <;> slot_simp
    | Active cur => cases inst <;> slot_simp

/-! ### The plan the driver executes -/

/-- The driver is told to stop tracking an instance only by a `Request` or a
`RemoveIfStopped` that reports the phase `Released`, or for an `Absent` slot. -/
theorem plan_forgets_only_released (m : SlotMachine) (ev : DriverEvent) :
    v_verified_core.registry_slot.plan.SlotMachine.plan m ev ⦃ p =>
      p.instance = InstanceAction.Forget →
        ∃ ip, (ev = DriverEvent.Request ip ∨ ev = DriverEvent.RemoveIfStopped ip) ∧
          (m.state = SlotState.Absent ∨ ip = InstancePhase.Released) ⦄ := by
  obtain ⟨st, nextGen⟩ := m
  cases ev with
  | Request ip => cases st <;> cases ip <;> slot_simp
  | RemoveIfStopped ip => cases st <;> cases ip <;> slot_simp
  | Attach g =>
    cases st with
    | Absent => slot_simp
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> slot_simp
    | Active cur => slot_simp
  | Succeeded g b =>
    cases st with
    | Absent => slot_simp
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> cases b <;> slot_simp
    | Active cur => slot_simp
  | Failed g =>
    cases st with
    | Absent => slot_simp
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> slot_simp
    | Active cur => slot_simp
  | Abandoned g =>
    cases st with
    | Absent => slot_simp
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> slot_simp
    | Active cur => slot_simp

/-- A slot is dropped only when it is `Absent`, and a caller is told to activate only when
the slot then holds exactly that activation, with no instance yet. -/
theorem plan_shape (m : SlotMachine) (ev : DriverEvent) :
    v_verified_core.registry_slot.plan.SlotMachine.plan m ev ⦃ p =>
      (p.drop_slot = true → p.machine.state = SlotState.Absent) ∧
      (∀ g, p.reply = Reply.Activate g →
        p.machine.state = SlotState.Activating g 1#usize false) ∧
      (p.instance = InstanceAction.Adopt →
        ∃ g w, m.state = SlotState.Activating g w false) ⦄ := by
  obtain ⟨st, nextGen⟩ := m
  cases ev with
  | Request ip => cases st <;> cases ip <;> slot_simp
  | RemoveIfStopped ip => cases st <;> cases ip <;> slot_simp
  | Attach g =>
    cases st with
    | Absent => slot_simp
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> slot_simp
    | Active cur => slot_simp
  | Succeeded g b =>
    cases st with
    | Absent => slot_simp
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> cases b <;> slot_simp
    | Active cur => slot_simp
  | Failed g =>
    cases st with
    | Absent => slot_simp
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> slot_simp
    | Active cur => slot_simp
  | Abandoned g =>
    cases st with
    | Absent => slot_simp
    | Activating cur w a => by_cases hg : cur = g <;> cases a <;> slot_simp
    | Active cur => slot_simp

end VActor.Verification.SlotInstance
