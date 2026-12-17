import Aeneas
import VVerifiedCore

namespace VActor.Verification

open Aeneas Aeneas.Std Result WP
open v_verified_core.round_robin.step v_verified_core.round_robin.scheduler

/-!
Formal verification of the pure round-robin core in `crates/v-verified-core/src/round_robin/`,
extracted from `v-core` (`RoundRobbinPlacement` and `RoundRobbinOrchestrator`).

Proved properties for the Rust code in `crates/v-verified-core/src/round_robin/`:
1. `step_index`: panic-free for all `current` and `len` (no `len - 1` underflow or
   `current + 1` overflow); when `len > 0`, always returns `some next` with `next < len`.
2. `RoundRobin.new`: panic-free, returns `EmptySlots` for `len = 0`, and establishes
   the invariant `next_index < len` when `len > 0`.
3. `RoundRobin.next_slot`: under `0 < len` and `next_index < len`, panic-free,
   advances `next_index` to `(next_index + 1) % len`, and preserves `next_index < len`.
4. `RoundRobin.pick_from_slice`: never panics on `items[idx]` and returns `items[self.next_index]`.
-/

/-- `step_index` is panic-free for any `usize` inputs and returns `next < len` when `len > 0`. -/
theorem step_index_spec (current len : Std.Usize) :
    step_index current len ⦃ res =>
      if len.val = 0 then
        res = none
      else
        ∃ next, res = some next ∧
          next.val < len.val ∧
          next.val = (if current.val + 1 < len.val then current.val + 1 else 0) ⦄ := by
  unfold step_index
  split <;> step* <;> simp_all; omega

/-- `RoundRobin.new` is panic-free, returns `EmptySlots` when `len = 0`,
and establishes the initial invariant `next_index < len` when `len > 0`. -/
theorem RoundRobin.new_spec (len : Std.Usize) :
    RoundRobin.new len ⦃ res =>
      if len.val = 0 then
        res = core.result.Result.Err RoundRobinError.EmptySlots
      else
        ∃ rr, res = core.result.Result.Ok rr ∧ rr.len = len ∧ rr.next_index.val = 0 ∧
          rr.next_index.val < rr.len.val ⦄ := by
  unfold RoundRobin.new
  split <;> step*
  simp_all
  omega

/-- Step correctness invariant for `RoundRobin.next_slot`:
panic-free, exact wrap-around modulo `len`, and preserves `next_index < len`. -/
@[step]
theorem RoundRobin.next_slot_spec (self : RoundRobin)
    (hlen : 0 < self.len.val) (hidx : self.next_index.val < self.len.val) :
    RoundRobin.next_slot self ⦃ idxOpt self' =>
      ∃ idx, idxOpt = some idx ∧
        idx = self.next_index ∧
        idx.val < self.len.val ∧
        self'.len = self.len ∧
        self'.next_index.val = (self.next_index.val + 1) % self.len.val ∧
        self'.next_index.val < self'.len.val ⦄ := by
  unfold RoundRobin.next_slot
  split
  · exfalso; scalar_tac
  · split
    · exfalso; scalar_tac
    · step*
      · simp_all
      · have hlt : self.next_index.val + 1 < self.len.val := by scalar_tac
        simp_all [Nat.mod_eq_of_lt]

/-- `RoundRobin.pick_from_slice` never panics on `items[idx]`
and returns the element at `self.next_index`. -/
theorem RoundRobin.pick_from_slice_spec (self : RoundRobin) (items : Slice Std.U32)
    (hlen : 0 < self.len.val) (hidx : self.next_index.val < self.len.val)
    (hmatch : items.length = self.len.val) :
    RoundRobin.pick_from_slice self items ⦃ valOpt self' =>
      ∃ val, valOpt = some val ∧
        val = items.val[self.next_index.val]'(by scalar_tac) ∧
        self'.len = self.len ∧
        self'.next_index.val = (self.next_index.val + 1) % self.len.val ∧
        self'.next_index.val < self'.len.val ⦄ := by
  unfold RoundRobin.pick_from_slice
  dsimp only
  split
  · simp_all
  · step*

/-- Executes `k` consecutive `RoundRobin.next_slot` steps. -/
def RoundRobin.runSteps (rr : RoundRobin) : Nat → Result RoundRobin
  | 0 => ok rr
  | k + 1 => do
    let (_, rr') ← RoundRobin.next_slot rr
    RoundRobin.runSteps rr' k

/-- Multi-step fairness & periodicity: after `k` steps from a valid `RoundRobin`,
`next_index` equals `(rr.next_index + k) % rr.len` (panic-free). -/
theorem RoundRobin.runSteps_spec (k : Nat) (rr : RoundRobin)
    (hlen : 0 < rr.len.val) (hidx : rr.next_index.val < rr.len.val) :
    RoundRobin.runSteps rr k ⦃ rr' =>
      rr'.len = rr.len ∧
      rr'.next_index.val = (rr.next_index.val + k) % rr.len.val ∧
      rr'.next_index.val < rr'.len.val ⦄ := by
  induction k generalizing rr with
  | zero =>
    unfold RoundRobin.runSteps
    simp [Nat.mod_eq_of_lt hidx, hidx]
  | succ k ih =>
    unfold RoundRobin.runSteps
    step as ⟨ _, rr1, idx, _, _, _, hlen1, hnext1, hlt1 ⟩
    have hlen1_pos : 0 < rr1.len.val := by scalar_tac
    have hstep := ih rr1 hlen1_pos hlt1
    step with hstep as ⟨ rr2, hlen2, hnext2, hlt2 ⟩
    refine ⟨ by simp [hlen2, hlen1], ?_, hlt2 ⟩
    rw [hnext2, hlen1, hnext1]
    rw [Nat.add_mod, Nat.mod_mod, ← Nat.add_mod, Nat.add_assoc, Nat.add_comm 1 k]

/-- Full-cycle periodicity: starting from `next_index = 0`, after `rr.len` steps
the scheduler wraps back to `next_index = 0`. -/
theorem RoundRobin.full_cycle_returns_to_zero (rr : RoundRobin)
    (hlen : 0 < rr.len.val) (hzero : rr.next_index.val = 0) :
    RoundRobin.runSteps rr rr.len.val ⦃ rr' =>
      rr'.len = rr.len ∧ rr'.next_index.val = 0 ⦄ := by
  have hidx : rr.next_index.val < rr.len.val := by omega
  have h := RoundRobin.runSteps_spec rr.len.val rr hlen hidx
  step with h as ⟨ rr', hlen', hnext', _ ⟩
  exact ⟨ hlen', by simp [hnext', hzero] ⟩

end VActor.Verification
