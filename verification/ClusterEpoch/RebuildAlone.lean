import ClusterEpoch.Inv

namespace VActor.Verification.ClusterEpoch

open Aeneas Aeneas.Std Result WP
open v_verified_cluster.v_verified_core.directory.entry
open v_verified_cluster.epochs.model v_verified_cluster.epochs.system
open v_verified_cluster.epochs.host v_verified_cluster.epochs.lame

set_option maxHeartbeats 8000000 in
/-- While the owner rebuilds and no lame duck serves, every event keeps the invariant. -/
theorem rebuild_alone_step (s : EpochSystem) (ev : EpochEvent) (h : Inv s)
    (hs : s.serving = false) (hl : s.lame = none) : EpochSystem.step s ev ⦃ r => Inv r.system ⦄ := by
  obtain ⟨ep, own, serving, ⟨st, ng⟩, inst, act, aif, rif, doubled, misrouted, lame⟩ := s
  simp only at hs hl
  subst hs hl
  obtain ⟨hd, hm, hrest⟩ := h
  simp only [Bool.false_eq_true, ite_false, RebuildInv, LamesInv, and_true] at hd hm hrest
  subst hd hm
  obtain ⟨haif, hrest⟩ := hrest
  subst haif
  cases inst with
  | none =>
    simp only at hrest
    subst hrest
    rcases act with _ | ⟨sh, g, aep, _ | _, _ | _⟩ <;> cases ev <;> epoch_simp <;>
      (repeat' split) <;> epoch_simp
  | some i =>
    obtain ⟨ish, ig, ex, stop, actd, rep⟩ := i
    obtain ⟨hrif, hact⟩ := hrest
    rcases act with _ | ⟨sh, g, aep, _ | _, _ | _⟩ <;>
      rcases hrif with hrif | ⟨hrif, _⟩ <;> subst hrif <;> cases ev <;> epoch_simp <;>
      (repeat' split) <;> epoch_simp

end VActor.Verification.ClusterEpoch
