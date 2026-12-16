import Aeneas
import VRoundRobin

namespace VActor.Verification

open Aeneas Aeneas.Std Result WP
open v_round_robin

/-!
Формальная верификация чистого round-robin ядра `crates/v-round-robin`,
выделенного из `v-core` (`RoundRobbinPlacement` и `RoundRobbinOrchestrator`).

Доказываем для настоящего Rust-кода из `crates/v-round-robin/src/lib.rs`:
1. `step_index`: для любых `current` и `len` никогда не паникует (нет переполнений
   `len - 1` и `current + 1`), при `len > 0` всегда даёт `some next` с `next < len`.
2. `RoundRobin.new`: никогда не паникует и при `len > 0` задаёт инвариант `next_index < len`.
3. `RoundRobin.next_slot`: при инварианте `0 < len` и `next_index < len` не паникует,
   сдвигает `next_index` на `(next_index + 1) % len` и сохраняет инвариант `next_index < len`.
4. `RoundRobin.pick_from_slice`: не паникует на `items[idx]` и возвращает `items[self.next_index]`.
-/

/-- `step_index` не паникует ни при каких `usize`, а при `len > 0` всегда возвращает индекс `< len`. -/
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

/-- Конструктор `RoundRobin.new` безопасен, при `len = 0` возвращает `EmptySlots`,
а при `len > 0` задаёт начальный инвариант `next_index < len`. -/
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

/-- Инвариант корректности шага `RoundRobin.next_slot`:
нет паник, точный сдвиг по модулю `len` и сохранение `next_index < len`. -/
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

/-- `RoundRobin.pick_from_slice` никогда не паникует на `items[idx]`
и возвращает элемент под индексом `self.next_index`. -/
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
