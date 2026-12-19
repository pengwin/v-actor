import ClusterEpoch.Inv

namespace VActor.Verification.ClusterEpoch

open Aeneas Aeneas.Std Result WP
open v_verified_cluster.v_verified_core.directory.entry
open v_verified_cluster.epochs.model v_verified_cluster.epochs.system
open v_verified_cluster.epochs.host v_verified_cluster.epochs.lame

set_option maxHeartbeats 16000000 in
/-- While the owner rebuilds beside a lame duck and an `Activate` of the lame duck may still create the next instance, every event keeps the invariant. -/
theorem rebuild_lame_live_step (ep : Std.U64) (own : Std.U32) (st : DirectoryState)
    (ng : Std.U64) (ish : Std.U32) (ig : Std.U64) (ex stop actd rep : Bool)
    (sh : Std.U32) (g aep : Std.U64)
    (aif rif : Option Std.U64) (doubled misrouted : Bool) (lep : Std.U64)
    (lst : DirectoryState) (lng : Std.U64) (laif lrif : Option Std.U64) (ev : EpochEvent)
    (h : Inv (⟨ep, own, false, ⟨st, ng⟩, some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, false, false⟩, aif, rif, doubled, misrouted,
      some ⟨lep, ⟨lst, lng⟩, laif, lrif⟩⟩ : EpochSystem)) :
    EpochSystem.step (⟨ep, own, false, ⟨st, ng⟩, some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, false, false⟩, aif, rif, doubled, misrouted,
      some ⟨lep, ⟨lst, lng⟩, laif, lrif⟩⟩ : EpochSystem) ev
      ⦃ r => Inv r.system ⦄ := by
  obtain ⟨hd, hm, hrest⟩ := h
  simp only [Bool.false_eq_true, ite_false, RebuildInv, LamesInv, LameInv] at hd hm hrest
  subst hd hm
  obtain ⟨⟨haif, hrif, -⟩, hlaif, hlrif, hst, hng, hex, hg⟩ := hrest
  subst haif hst hng hex
  rcases hrif with h1 | ⟨h1, _⟩ <;> subst h1 <;> rcases hg with hg | ⟨ha, hr⟩ <;>
    (try subst hg) <;> (try subst ha hr) <;>
    cases ev <;> epoch_simp <;> (repeat' split) <;> epoch_simp

end VActor.Verification.ClusterEpoch
