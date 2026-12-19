import ClusterEpoch.Inv

namespace VActor.Verification.ClusterEpoch

open Aeneas Aeneas.Std Result WP
open v_verified_cluster.v_verified_core.directory.entry
open v_verified_cluster.epochs.model v_verified_cluster.epochs.system
open v_verified_cluster.epochs.host v_verified_cluster.epochs.lame

set_option maxHeartbeats 16000000 in
/-- A serving owner becomes the lame duck when consensus commits the next epoch: what held of it
while it served holds of it as a lame duck, and the new owner starts its rebuild. -/
theorem serving_reassign_step (s : EpochSystem) (owner : Std.U32) (h : Inv s)
    (hs : s.serving = true) :
    EpochSystem.step s (.Reassign owner) ⦃ r => Inv r.system ⦄ := by
  obtain ⟨ep, own, serving, ⟨st, ng⟩, inst, act, aif, rif, doubled, misrouted, lame⟩ := s
  simp only at hs
  subst hs
  obtain ⟨hd, hm, hrest⟩ := h
  simp only [ite_true] at hd hm hrest
  obtain ⟨hserv, hl⟩ := hrest
  subst hd hm hl
  rcases inst with _ | ⟨ish, ig, ex, stop, actd, rep⟩ <;>
    rcases act with _ | ⟨sh, g, aep, _ | _, _ | _⟩ <;> cases st <;>
    simp only [ServingInv] at hserv <;> casesm* _ ∧ _, _ ∨ _ <;> subst_vars <;> epoch_simp

end VActor.Verification.ClusterEpoch
