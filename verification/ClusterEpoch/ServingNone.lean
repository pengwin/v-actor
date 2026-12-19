import ClusterEpoch.Inv

namespace VActor.Verification.ClusterEpoch

open Aeneas Aeneas.Std Result WP
open v_verified_cluster.v_verified_core.directory.entry
open v_verified_cluster.epochs.model v_verified_cluster.epochs.system
open v_verified_cluster.epochs.host v_verified_cluster.epochs.lame

set_option maxHeartbeats 8000000 in
/-- While the owner serves and no instance was ever created, every event keeps the invariant. -/
theorem serving_none_step (ep : Std.U64) (own : Std.U32) (st : DirectoryState) (ng : Std.U64)
    (act : Option EpochActivation)
    (aif rif : Option Std.U64) (doubled misrouted : Bool) (ev : EpochEvent)
    (hev : commits ev = false)
    (h : Inv (⟨ep, own, true, ⟨st, ng⟩, none, act,
      aif, rif, doubled, misrouted, none⟩ : EpochSystem)) :
    EpochSystem.step (⟨ep, own, true, ⟨st, ng⟩, none, act,
      aif, rif, doubled, misrouted, none⟩ : EpochSystem) ev
      ⦃ r => Inv r.system ⦄ := by
  obtain ⟨hd, hm, hrest⟩ := h
  simp only [ite_true, ServingInv, and_true] at hd hm hrest
  subst hd hm
  obtain ⟨haif, hrif, hact⟩ := hrest
  subst haif hrif
  rcases act with _ | ⟨sh, g, aep, _ | _, _ | _⟩
  · subst hact
    cases ev <;> epoch_simp
  · obtain ⟨hst, hng⟩ := hact
    subst hst hng
    cases ev <;> epoch_simp
  all_goals
    subst hact
    cases ev <;> epoch_simp

end VActor.Verification.ClusterEpoch
