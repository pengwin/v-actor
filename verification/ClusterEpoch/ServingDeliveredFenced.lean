import ClusterEpoch.Inv

namespace VActor.Verification.ClusterEpoch

open Aeneas Aeneas.Std Result WP
open v_verified_cluster.v_verified_core.directory.entry
open v_verified_cluster.epochs.model v_verified_cluster.epochs.system
open v_verified_cluster.epochs.host v_verified_cluster.epochs.lame

set_option maxHeartbeats 16000000 in
/-- While the owner serves and the latest `Activate` created the latest instance before its host
was fenced, every event keeps the invariant. -/
theorem serving_delivered_fenced_step (ep : Std.U64) (own : Std.U32) (st : DirectoryState)
    (ng : Std.U64)
    (ish : Std.U32) (ig : Std.U64) (ex stop actd rep : Bool)
    (sh : Std.U32) (g aep : Std.U64)
    (aif rif : Option Std.U64) (doubled misrouted : Bool) (ev : EpochEvent)
    (hev : commits ev = false)
    (h : Inv (⟨ep, own, true, ⟨st, ng⟩,
      some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, true, true⟩, aif, rif, doubled, misrouted, none⟩ : EpochSystem)) :
    EpochSystem.step (⟨ep, own, true, ⟨st, ng⟩,
      some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, true, true⟩, aif, rif, doubled, misrouted, none⟩ : EpochSystem) ev
      ⦃ r => Inv r.system ⦄ := by
  obtain ⟨hd, hm, hrest⟩ := h
  simp only [ite_true, ServingInv, and_true] at hd hm hrest
  subst hd hm
  obtain ⟨haif, hrif, hdisj, hstate⟩ := hrest
  rcases hdisj with hng | ⟨hst, ha, hr⟩
  · subst hng
    cases ex <;> cases st <;> cases ev <;> rcases haif with h1 | h1 <;>
      rcases hrif with h2 | ⟨h2, _⟩ <;> subst h1 h2 <;> epoch_simp <;>
      (repeat' split) <;> epoch_simp
  · subst hst ha hr
    cases ev <;> epoch_simp

end VActor.Verification.ClusterEpoch
