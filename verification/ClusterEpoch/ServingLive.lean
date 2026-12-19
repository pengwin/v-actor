import ClusterEpoch.Inv

namespace VActor.Verification.ClusterEpoch

open Aeneas Aeneas.Std Result WP
open v_verified_cluster.v_verified_core.directory.entry
open v_verified_cluster.epochs.model v_verified_cluster.epochs.system
open v_verified_cluster.epochs.host v_verified_cluster.epochs.lame

set_option maxHeartbeats 8000000 in
/-- While the owner serves and an `Activate` may still create the next instance, every event
keeps the invariant. -/
theorem serving_live_step (ep : Std.U64) (own : Std.U32) (st : DirectoryState) (ng : Std.U64)
    (ish : Std.U32) (ig : Std.U64) (ex stop actd rep : Bool)
    (sh : Std.U32) (g aep : Std.U64)
    (aif rif : Option Std.U64) (doubled misrouted : Bool) (ev : EpochEvent)
    (hev : commits ev = false)
    (h : Inv (⟨ep, own, true, ⟨st, ng⟩,
      some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, false, false⟩, aif, rif, doubled, misrouted, none⟩ : EpochSystem)) :
    EpochSystem.step (⟨ep, own, true, ⟨st, ng⟩,
      some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, false, false⟩, aif, rif, doubled, misrouted, none⟩ : EpochSystem) ev
      ⦃ r => Inv r.system ⦄ := by
  obtain ⟨hd, hm, hrest⟩ := h
  simp only [ite_true, ServingInv, and_true] at hd hm hrest
  subst hd hm
  obtain ⟨haif, hrif, hst, hng, hex, hg⟩ := hrest
  subst hst hng hex
  rcases hg with hg | ⟨ha, hr⟩
  · subst hg
    cases ev <;> rcases haif with h1 | h1 <;> rcases hrif with h2 | ⟨h2, _⟩ <;>
      subst h1 h2 <;> epoch_simp
  · subst ha hr
    cases ev <;> epoch_simp

end VActor.Verification.ClusterEpoch
