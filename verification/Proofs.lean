import Aeneas
import VVerifiedCore

namespace VActor.Verification

open Aeneas Aeneas.Std Result WP
open v_verified_core.round_robin

/-!
Formal verification of the pure round-robin core in `crates/v-verified-core/src/round_robin.rs`,
extracted from `v-core` (`RoundRobbinPlacement` and `RoundRobbinOrchestrator`).

Proved properties for the Rust code in `crates/v-verified-core/src/round_robin.rs`:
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

end VActor.Verification
