import Aeneas
import ClusterEpoch.RebuildAlone
import ClusterEpoch.RebuildLameNone
import ClusterEpoch.RebuildLameIdle
import ClusterEpoch.RebuildLameLive
import ClusterEpoch.RebuildLameFenced
import ClusterEpoch.RebuildLameDelivered
import ClusterEpoch.RebuildLameDeliveredFenced
import ClusterEpoch.ServingNone
import ClusterEpoch.ServingLive
import ClusterEpoch.ServingIdle
import ClusterEpoch.ServingFenced
import ClusterEpoch.ServingDelivered
import ClusterEpoch.ServingDeliveredFenced
import ClusterEpoch.ServingReassign
import ClusterEpoch.ServingHostDown

namespace VActor.Verification.ClusterEpoch

open Aeneas Aeneas.Std Result WP
open v_verified_cluster.v_verified_core.directory.entry
open v_verified_cluster.epochs.model v_verified_cluster.epochs.system
open v_verified_cluster.epochs.host v_verified_cluster.epochs.lame

/-!
The step lemmas live in `ClusterEpoch/`, one file per shape of the state, so that Lake
checks them in parallel; `ClusterEpoch/Inv.lean` holds the invariant and what it is for.
-/



/-- While the owner rebuilds beside a lame duck, every event keeps the invariant. -/
theorem rebuild_lame_step (s : EpochSystem) (ev : EpochEvent) (h : Inv s)
    (hs : s.serving = false) (l : LameDuck) (hl : s.lame = some l) :
    EpochSystem.step s ev ⦃ r => Inv r.system ⦄ := by
  obtain ⟨ep, own, serving, ⟨st, ng⟩, inst, act, aif, rif, doubled, misrouted, lame⟩ := s
  obtain ⟨lep, ⟨lst, lng⟩, laif, lrif⟩ := l
  simp only at hs hl
  subst hs hl
  rcases inst with _ | ⟨ish, ig, ex, stop, actd, rep⟩
  · exact rebuild_lame_none_step ep own st ng act aif rif doubled misrouted lep lst lng laif
      lrif ev h
  rcases act with _ | ⟨sh, g, aep, _ | _, _ | _⟩
  · exact rebuild_lame_idle_step ep own st ng ish ig ex stop actd rep aif rif doubled
      misrouted lep lst lng laif lrif ev h
  · exact rebuild_lame_live_step ep own st ng ish ig ex stop actd rep sh g aep aif rif doubled
      misrouted lep lst lng laif lrif ev h
  · exact rebuild_lame_fenced_step ep own st ng ish ig ex stop actd rep sh g aep aif rif
      doubled misrouted lep lst lng laif lrif ev h
  · exact rebuild_lame_delivered_step ep own st ng ish ig ex stop actd rep sh g aep aif rif
      doubled misrouted lep lst lng laif lrif ev h
  · exact rebuild_lame_delivered_fenced_step ep own st ng ish ig ex stop actd rep sh g aep aif
      rif doubled misrouted lep lst lng laif lrif ev h

/-- While the owner serves, a new epoch keeps the invariant, and events of a lame duck change
nothing: there is none. -/
theorem serving_commit_step (s : EpochSystem) (ev : EpochEvent) (h : Inv s)
    (hs : s.serving = true) (hev : commits ev = true) :
    EpochSystem.step s ev ⦃ r => Inv r.system ⦄ := by
  cases ev
  case Reassign owner => exact serving_reassign_step s owner h hs
  case HostDown shard owner => exact serving_host_down_step s shard owner h hs
  all_goals
    obtain ⟨ep, own, serving, ⟨st, ng⟩, inst, act, aif, rif, doubled, misrouted, lame⟩ := s
    simp only at hs
    subst hs
    obtain ⟨hd, hm, hrest⟩ := h
    simp only [ite_true] at hd hm hrest
    obtain ⟨hserv, hl⟩ := hrest
    subst hd hm hl
    first
      | (simp only [commits, Bool.false_eq_true] at hev; done)
      | epoch_simp

/-- While the owner serves, every event keeps the invariant. -/
theorem serving_step (s : EpochSystem) (ev : EpochEvent) (h : Inv s)
    (hs : s.serving = true) : EpochSystem.step s ev ⦃ r => Inv r.system ⦄ := by
  obtain ⟨ep, own, serving, ⟨st, ng⟩, inst, act, aif, rif, doubled, misrouted, lame⟩ := s
  simp only at hs
  subst hs
  have hl : lame = none := by
    simp only [Inv, ite_true] at h
    exact h.2.2.2
  cases hev : commits ev
  case true =>
    exact serving_commit_step _ ev h rfl hev
  subst hl
  rcases inst with _ | ⟨ish, ig, ex, stop, actd, rep⟩
  · exact serving_none_step ep own st ng act aif rif doubled misrouted ev hev h
  rcases act with _ | ⟨sh, g, aep, _ | _, _ | _⟩
  · exact serving_idle_step ep own st ng ish ig ex stop actd rep aif rif doubled misrouted ev hev h
  · exact serving_live_step ep own st ng ish ig ex stop actd rep sh g aep aif rif doubled
      misrouted ev hev h
  · exact serving_fenced_step ep own st ng ish ig ex stop actd rep sh g aep aif rif doubled
      misrouted ev hev h
  · exact serving_delivered_step ep own st ng ish ig ex stop actd rep sh g aep aif rif doubled
      misrouted ev hev h
  · exact serving_delivered_fenced_step ep own st ng ish ig ex stop actd rep sh g aep aif rif
      doubled misrouted ev hev h

/-- Every event keeps the invariant, and `step` never panics. -/
theorem EpochSystem.step_preserves_inv (s : EpochSystem) (ev : EpochEvent) (h : Inv s) :
    EpochSystem.step s ev ⦃ r => Inv r.system ⦄ := by
  cases hs : s.serving
  · cases hl : s.lame with
    | none => exact rebuild_alone_step s ev h hs hl
    | some l => exact rebuild_lame_step s ev h hs l hl
  · exact serving_step s ev h hs

/-- Applies a sequence of events to membership, the owner, the hosts and the network. -/
def run (s : EpochSystem) : List EpochEvent → Result EpochSystem
  | [] => ok s
  | ev :: rest => do
    let r ← EpochSystem.step s ev
    run r.system rest

/-- Any sequence of events keeps the invariant. -/
theorem run_preserves_inv (events : List EpochEvent) (s : EpochSystem) (h : Inv s) :
    run s events ⦃ s' => Inv s' ⦄ := by
  induction events generalizing s with
  | nil => simpa [run] using h
  | cons ev rest ih =>
    unfold run
    exact spec_bind (EpochSystem.step_preserves_inv s ev h) (fun r hr => ih r.system hr)

/-- One instance per id across membership changes. Whatever epochs consensus commits, with any
owners, whichever hosts it removes, in whatever order hosts answer and owners finish their
rebuild, with any first generation of a rebuilt entry, and whatever requests, migrations,
deactivations and host events happen, however the network delays, loses and duplicates
`Activate`, `Activated` and `Released`, no instance is created while another exists. -/
theorem no_instance_is_ever_doubled (events : List EpochEvent) :
    (do
      let s ← EpochSystem.new
      run s events) ⦃ s' => s'.doubled = false ⦄ := by
  apply spec_bind EpochSystem.new_inv
  intro s hs
  exact spec_mono (run_preserves_inv events s hs) (fun _ h => h.1)

/-- Requests, wake-ups of parked requests and stops go only to the latest instance, on the
shard that hosts it, for any sequence of membership changes, answers, rebuilds and events of
the owner, the hosts and the network. -/
theorem no_message_is_ever_misrouted (events : List EpochEvent) :
    (do
      let s ← EpochSystem.new
      run s events) ⦃ s' => s'.misrouted = false ⦄ := by
  apply spec_bind EpochSystem.new_inv
  intro s hs
  exact spec_mono (run_preserves_inv events s hs) (fun _ h => h.2.1)

end VActor.Verification.ClusterEpoch
