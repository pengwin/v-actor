import Aeneas
import VVerifiedCluster

namespace VActor.Verification.ClusterEpoch

open Aeneas Aeneas.Std Result WP
open v_verified_cluster.v_verified_core.directory.entry
open v_verified_cluster.epochs.model v_verified_cluster.epochs.system
open v_verified_cluster.epochs.host v_verified_cluster.epochs.lame

/-!
Formal verification of the directory entry of one id across membership epochs
(`crates/v-verified-cluster/src/epochs/{model,system,host,lame}.rs`).

Consensus commits membership epochs, and every epoch names the owner node of the partition of
the id. The owner of a new epoch rebuilds the entry before it serves: every live host answers
with what it runs of the id, and from its answer on reports to the new owner and refuses an
`Activate` of an earlier epoch. The owner serves once the host of the latest instance answered
and an `Activate` of an earlier epoch that may still create an instance is fenced. Within an
epoch owner and hosts follow the protocol of `ClusterProofs`, over a network that delays,
loses and duplicates messages.

The owner of the previous epoch does not stop when consensus commits the next one: it keeps
serving its entry as a lame duck until it applies the new epoch, steps its entry with requests,
migrations, deactivations and the `Activated` and `Released` of hosts that have not answered
the new owner yet, and sends `Activate` tagged with its own epoch, stops and routes. Only the
host barriers stop it: a host that answered the new owner reports to it and refuses an `Activate`
of an earlier epoch. An `Activate` of the lame duck that reaches a host after its answer is the
same as one fenced by a repeated answer (`HostReply` may happen any number of times).

Assumption (lease timing, bounded clock drift): a node is removed only after its lease expired.
So `HostDown` is atomic: once a node is removed its instances are gone and nothing in flight to
it arrives.

Proved properties, for every sequence of epochs with any owners, removed hosts, answers,
rebuilds with any first generation, requests with any placement, migrations to any shard,
deactivations, deliveries of copies of `Activate`, `Activated` and `Released`, finished
activations, ends of the instance and acknowledgements, requests, migrations, deactivations and
deliveries to a lame duck, and the moment it applies the new epoch, in any order:
1. `EpochSystem.new_inv`, `EpochSystem.step_preserves_inv`, `run_preserves_inv`: the invariant
   `Inv` holds initially and after every event, and `step` never panics.
2. `no_instance_is_ever_doubled`: an id never has two instances, whatever happens to
   membership and the network.
3. `no_message_is_ever_misrouted`: requests, wake-ups and stops, of the serving owner and of
   a lame duck, go only to the latest instance, on the shard that hosts it.

The key facts: an `Activate` of an earlier epoch creates nothing once its host answered, and
the new owner serves only once the host of the latest instance answered and every `Activate` of
an earlier epoch was fenced or delivered, so after the rebuild only the serving owner creates
instances; while the new owner rebuilds it creates nothing, so the lame duck keeps the invariant
of a serving owner (`LameInv`), relaxed for an `Activate` of it that was fenced: its entry waits
for an instance that never comes, and nothing it does then reaches a host; and within an epoch
the argument of `ClusterProofs` applies.
-/

/-- The generation after `x`. -/
abbrev next (x : Std.U64) : Std.U64 := core.num.U64.wrapping_add x 1#u64

/-- The next generation differs from the current one, also when it wraps around. -/
@[simp] theorem wrapping_add_one_ne (x : Std.U64) : next x ≠ x := by
  intro h
  have hv := congrArg UScalar.bv h
  simp at hv

/-- The current generation differs from the next one. -/
@[simp] theorem ne_wrapping_add_one (x : Std.U64) : x ≠ next x :=
  fun h => wrapping_add_one_ne x h.symm

/-- What holds while the owner serves: the invariant of `RemoteSystem` (`ClusterProofs`), where
an `Activate` that may still create an instance is one neither delivered nor fenced, relaxed
for an entry rebuilt without an instance. Such an entry starts from any generation; that is
safe because no copy of `Activated` or `Released` about an earlier instance can reach it: the
copies addressed to earlier owners were lost, and the host of the latest instance answered
that it runs nothing. -/
def ServingInv (s : EpochSystem) : Prop :=
  match s.instance with
  | none =>
    s.activated_in_flight = none ∧ s.released_in_flight = none ∧
    match s.activation with
    | some ⟨sh, g, _, false, false⟩ =>
      s.entry.state = DirectoryState.Activating sh g ∧ s.entry.next_generation = next g
    | _ => s.entry.state = DirectoryState.Absent
  | some i =>
    (s.activated_in_flight = none ∨ s.activated_in_flight = some i.generation) ∧
    (s.released_in_flight = none ∨
      (s.released_in_flight = some i.generation ∧ i.exists = false)) ∧
    match s.activation with
    | some ⟨sh, g, _, false, false⟩ =>
      s.entry.state = DirectoryState.Activating sh g ∧ s.entry.next_generation = next g ∧
      i.exists = false ∧
      (g = next i.generation ∨
        (s.activated_in_flight = none ∧ s.released_in_flight = none))
    | _ =>
      (s.entry.next_generation = next i.generation ∨
        (s.entry.state = DirectoryState.Absent ∧
          s.activated_in_flight = none ∧ s.released_in_flight = none)) ∧
      match s.entry.state with
      | DirectoryState.Absent => i.exists = false
      | DirectoryState.Activating sh g => i.shard = sh ∧ i.generation = g
      | DirectoryState.Active sh g => i.shard = sh ∧ i.generation = g
      | DirectoryState.Migrating f _ g => i.shard = f ∧ i.generation = g
      | DirectoryState.Deactivating sh g => i.shard = sh ∧ i.generation = g

/-- What holds while the owner rebuilds: no `Activated` is on its way (a host adds it to its
answer), a `Released` on its way is about the latest instance, which ended after its host
answered, and an `Activate` of an earlier epoch that may still create an instance comes after
the latest instance ended. -/
def RebuildInv (s : EpochSystem) : Prop :=
  s.activated_in_flight = none ∧
  match s.instance with
  | none => s.released_in_flight = none
  | some i =>
    (s.released_in_flight = none ∨
      (s.released_in_flight = some i.generation ∧ i.exists = false)) ∧
    match s.activation with
    | some ⟨_, _, _, false, false⟩ => i.exists = false
    | _ => True

/-- What holds of a lame duck `l` while the new owner rebuilds: what `ServingInv` says of a
serving owner, for its entry and the host messages on their way to it, relaxed for an entry
whose `Activate` was fenced or lost with its host. Such an entry waits for an instance that is
not the latest one, and the host messages on their way to it cannot finish its wait: the latest
instance ended before the `Activate`, and its generation is not the awaited one. -/
def LameInv (s : EpochSystem) (l : LameDuck) : Prop :=
  match s.instance with
  | none =>
    l.activated_in_flight = none ∧ l.released_in_flight = none ∧
    match s.activation with
    | some ⟨sh, g, _, false, false⟩ =>
      l.entry.state = DirectoryState.Activating sh g ∧ l.entry.next_generation = next g
    | _ =>
      match l.entry.state with
      | DirectoryState.Absent => True
      | DirectoryState.Activating _ g => l.entry.next_generation = next g
      | _ => False
  | some i =>
    (l.activated_in_flight = none ∨ l.activated_in_flight = some i.generation) ∧
    (l.released_in_flight = none ∨
      (l.released_in_flight = some i.generation ∧ i.exists = false)) ∧
    match s.activation with
    | some ⟨sh, g, _, false, false⟩ =>
      l.entry.state = DirectoryState.Activating sh g ∧ l.entry.next_generation = next g ∧
      i.exists = false ∧
      (g = next i.generation ∨
        (l.activated_in_flight = none ∧ l.released_in_flight = none))
    | _ =>
      match l.entry.state with
      | DirectoryState.Absent =>
        i.exists = false ∧
        (l.entry.next_generation = next i.generation ∨
          (l.activated_in_flight = none ∧ l.released_in_flight = none))
      | DirectoryState.Activating sh g =>
        l.entry.next_generation = next g ∧
        (if i.shard = sh ∧ i.generation = g then True
         else
          i.exists = false ∧
          (g = next i.generation ∨
            (l.activated_in_flight = none ∧ l.released_in_flight = none)))
      | DirectoryState.Active sh g =>
        l.entry.next_generation = next i.generation ∧ i.shard = sh ∧ i.generation = g
      | DirectoryState.Migrating f _ g =>
        l.entry.next_generation = next i.generation ∧ i.shard = f ∧ i.generation = g
      | DirectoryState.Deactivating sh g =>
        l.entry.next_generation = next i.generation ∧ i.shard = sh ∧ i.generation = g

/-- What holds of the lame duck, if there is one. -/
def LamesInv (s : EpochSystem) : Prop :=
  match s.lame with
  | none => True
  | some l => LameInv s l

/-- The invariant: nothing was doubled or misrouted, and what holds in the current phase of
the owner: a serving owner has no lame duck beside it. -/
def Inv (s : EpochSystem) : Prop :=
  s.doubled = false ∧ s.misrouted = false ∧
  (if s.serving then ServingInv s ∧ s.lame = none else RebuildInv s ∧ LamesInv s)

/-- The first epoch with a serving owner and no instance satisfies the invariant. -/
theorem EpochSystem.new_inv : EpochSystem.new ⦃ s => Inv s ⦄ := by
  unfold EpochSystem.new DirectoryEntry.new
  simp [Inv, ServingInv]

/-- Whether the event commits the next epoch or concerns the lame duck. -/
def commits : EpochEvent → Bool
  | .Reassign _ => true
  | .HostDown _ _ => true
  | .LameRequest _ => true
  | .LameMigrate _ => true
  | .LameDeactivate => true
  | .LameDeliverActivated => true
  | .LameDeliverReleased => true
  | .LameApplies => true
  | _ => false

/-- Unfolds the system, the entry and the execution of its effects. -/
macro "epoch_simp" : tactic =>
  `(tactic| simp_all [Inv, ServingInv, RebuildInv, LameInv, LamesInv, lift,
      EpochSystem.step, EpochSystem.deliver, EpochSystem.unchanged,
      EpochSystem.with_host, EpochSystem.with_owner, EpochSystem.next_epoch,
      EpochSystem.reassign, EpochSystem.host_down, EpochSystem.host_reply,
      EpochSystem.fence, EpochSystem.rebuilt_entry, EpochSystem.rebuild_ready,
      EpochSystem.serve, EpochSystem.rebuild_done, EpochSystem.execute,
      EpochSystem.deliver_activation, EpochSystem.host_activated,
      EpochSystem.host_released, EpochSystem.deliver_activated,
      EpochSystem.deliver_released, EpochSystem.acknowledge,
      EpochSystem.misses_instance, EpochSystem.instance_exists, EpochSystem.next_lame,
      EpochSystem.lame_forgets, EpochSystem.lame_hears_activated,
      EpochSystem.lame_hears_released, EpochSystem.with_lame, EpochSystem.lame_execute,
      EpochSystem.lame_deliver, EpochSystem.lame_deliver_activated,
      EpochSystem.lame_deliver_released, EpochSystem.lame_applies, commits,
      DirectoryEntry.new, core.option.Option.is_some,
      DirectoryEntry.step, DirectoryEntry.on_request, DirectoryEntry.on_activated,
      DirectoryEntry.on_released, DirectoryEntry.on_migrate, DirectoryEntry.on_deactivate,
      DirectoryEntry.activate, DirectoryEntry.unchanged, DirectoryEntry.with_state])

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

set_option maxHeartbeats 16000000 in
/-- While the owner rebuilds, no instance was ever created and a lame duck serves, every event
keeps the invariant. -/
theorem rebuild_lame_none_step (ep : Std.U64) (own : Std.U32) (st : DirectoryState)
    (ng : Std.U64) (act : Option EpochActivation) (aif rif : Option Std.U64)
    (doubled misrouted : Bool) (lep : Std.U64) (lst : DirectoryState) (lng : Std.U64)
    (laif lrif : Option Std.U64) (ev : EpochEvent)
    (h : Inv (⟨ep, own, false, ⟨st, ng⟩, none, act, aif, rif, doubled, misrouted,
      some ⟨lep, ⟨lst, lng⟩, laif, lrif⟩⟩ : EpochSystem)) :
    EpochSystem.step (⟨ep, own, false, ⟨st, ng⟩, none, act, aif, rif, doubled, misrouted,
      some ⟨lep, ⟨lst, lng⟩, laif, lrif⟩⟩ : EpochSystem) ev
      ⦃ r => Inv r.system ⦄ := by
  obtain ⟨hd, hm, hrest⟩ := h
  simp only [Bool.false_eq_true, ite_false, RebuildInv, LamesInv, LameInv] at hd hm hrest
  subst hd hm
  obtain ⟨⟨haif, hrif⟩, hlaif, hlrif, hl⟩ := hrest
  subst haif hrif hlaif hlrif
  rcases act with _ | ⟨sh, g, aep, _ | _, _ | _⟩ <;> cases lst <;> simp only at hl <;>
    obtain ⟨hl1, hl2⟩ := hl <;> (try subst hl2) <;>
    cases ev <;> epoch_simp <;> (repeat' split) <;> epoch_simp

set_option maxHeartbeats 16000000 in
/-- While the owner rebuilds beside a lame duck and no `Activate` was sent since the latest instance, every event keeps the invariant. -/
theorem rebuild_lame_idle_step (ep : Std.U64) (own : Std.U32) (st : DirectoryState)
    (ng : Std.U64) (ish : Std.U32) (ig : Std.U64) (ex stop actd rep : Bool)
    (aif rif : Option Std.U64) (doubled misrouted : Bool) (lep : Std.U64)
    (lst : DirectoryState) (lng : Std.U64) (laif lrif : Option Std.U64) (ev : EpochEvent)
    (h : Inv (⟨ep, own, false, ⟨st, ng⟩, some ⟨ish, ig, ex, stop, actd, rep⟩,
      none, aif, rif, doubled, misrouted,
      some ⟨lep, ⟨lst, lng⟩, laif, lrif⟩⟩ : EpochSystem)) :
    EpochSystem.step (⟨ep, own, false, ⟨st, ng⟩, some ⟨ish, ig, ex, stop, actd, rep⟩,
      none, aif, rif, doubled, misrouted,
      some ⟨lep, ⟨lst, lng⟩, laif, lrif⟩⟩ : EpochSystem) ev
      ⦃ r => Inv r.system ⦄ := by
  obtain ⟨hd, hm, hrest⟩ := h
  simp only [Bool.false_eq_true, ite_false, RebuildInv, LamesInv, LameInv] at hd hm hrest
  subst hd hm
  obtain ⟨⟨haif, hrif, -⟩, hlaif, hlrif, hl⟩ := hrest
  subst haif
  rcases hrif with h1 | ⟨h1, _⟩ <;> subst h1 <;> cases lst <;> simp only at hl <;>
    (try split_ifs at hl) <;>
    cases ev <;> epoch_simp <;> (repeat' split) <;> epoch_simp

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

set_option maxHeartbeats 16000000 in
/-- While the owner rebuilds beside a lame duck and the latest `Activate` was fenced, every event keeps the invariant. -/
theorem rebuild_lame_fenced_step (ep : Std.U64) (own : Std.U32) (st : DirectoryState)
    (ng : Std.U64) (ish : Std.U32) (ig : Std.U64) (ex stop actd rep : Bool)
    (sh : Std.U32) (g aep : Std.U64)
    (aif rif : Option Std.U64) (doubled misrouted : Bool) (lep : Std.U64)
    (lst : DirectoryState) (lng : Std.U64) (laif lrif : Option Std.U64) (ev : EpochEvent)
    (h : Inv (⟨ep, own, false, ⟨st, ng⟩, some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, false, true⟩, aif, rif, doubled, misrouted,
      some ⟨lep, ⟨lst, lng⟩, laif, lrif⟩⟩ : EpochSystem)) :
    EpochSystem.step (⟨ep, own, false, ⟨st, ng⟩, some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, false, true⟩, aif, rif, doubled, misrouted,
      some ⟨lep, ⟨lst, lng⟩, laif, lrif⟩⟩ : EpochSystem) ev
      ⦃ r => Inv r.system ⦄ := by
  obtain ⟨hd, hm, hrest⟩ := h
  simp only [Bool.false_eq_true, ite_false, RebuildInv, LamesInv, LameInv] at hd hm hrest
  subst hd hm
  obtain ⟨⟨haif, hrif, -⟩, hlaif, hlrif, hl⟩ := hrest
  subst haif
  rcases hrif with h1 | ⟨h1, _⟩ <;> subst h1 <;> cases lst <;> simp only at hl <;>
    (try split_ifs at hl) <;>
    cases ev <;> epoch_simp <;> (repeat' split) <;> epoch_simp

set_option maxHeartbeats 16000000 in
/-- While the owner rebuilds beside a lame duck and the latest `Activate` created the latest instance, every event keeps the invariant. -/
theorem rebuild_lame_delivered_step (ep : Std.U64) (own : Std.U32) (st : DirectoryState)
    (ng : Std.U64) (ish : Std.U32) (ig : Std.U64) (ex stop actd rep : Bool)
    (sh : Std.U32) (g aep : Std.U64)
    (aif rif : Option Std.U64) (doubled misrouted : Bool) (lep : Std.U64)
    (lst : DirectoryState) (lng : Std.U64) (laif lrif : Option Std.U64) (ev : EpochEvent)
    (h : Inv (⟨ep, own, false, ⟨st, ng⟩, some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, true, false⟩, aif, rif, doubled, misrouted,
      some ⟨lep, ⟨lst, lng⟩, laif, lrif⟩⟩ : EpochSystem)) :
    EpochSystem.step (⟨ep, own, false, ⟨st, ng⟩, some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, true, false⟩, aif, rif, doubled, misrouted,
      some ⟨lep, ⟨lst, lng⟩, laif, lrif⟩⟩ : EpochSystem) ev
      ⦃ r => Inv r.system ⦄ := by
  obtain ⟨hd, hm, hrest⟩ := h
  simp only [Bool.false_eq_true, ite_false, RebuildInv, LamesInv, LameInv] at hd hm hrest
  subst hd hm
  obtain ⟨⟨haif, hrif, -⟩, hlaif, hlrif, hl⟩ := hrest
  subst haif
  rcases hrif with h1 | ⟨h1, _⟩ <;> subst h1 <;> cases lst <;> simp only at hl <;>
    (try split_ifs at hl) <;>
    cases ev <;> epoch_simp <;> (repeat' split) <;> epoch_simp

set_option maxHeartbeats 16000000 in
/-- While the owner rebuilds beside a lame duck and the latest `Activate` created the latest instance before its host was fenced, every event keeps the invariant. -/
theorem rebuild_lame_delivered_fenced_step (ep : Std.U64) (own : Std.U32) (st : DirectoryState)
    (ng : Std.U64) (ish : Std.U32) (ig : Std.U64) (ex stop actd rep : Bool)
    (sh : Std.U32) (g aep : Std.U64)
    (aif rif : Option Std.U64) (doubled misrouted : Bool) (lep : Std.U64)
    (lst : DirectoryState) (lng : Std.U64) (laif lrif : Option Std.U64) (ev : EpochEvent)
    (h : Inv (⟨ep, own, false, ⟨st, ng⟩, some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, true, true⟩, aif, rif, doubled, misrouted,
      some ⟨lep, ⟨lst, lng⟩, laif, lrif⟩⟩ : EpochSystem)) :
    EpochSystem.step (⟨ep, own, false, ⟨st, ng⟩, some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, true, true⟩, aif, rif, doubled, misrouted,
      some ⟨lep, ⟨lst, lng⟩, laif, lrif⟩⟩ : EpochSystem) ev
      ⦃ r => Inv r.system ⦄ := by
  obtain ⟨hd, hm, hrest⟩ := h
  simp only [Bool.false_eq_true, ite_false, RebuildInv, LamesInv, LameInv] at hd hm hrest
  subst hd hm
  obtain ⟨⟨haif, hrif, -⟩, hlaif, hlrif, hl⟩ := hrest
  subst haif
  rcases hrif with h1 | ⟨h1, _⟩ <;> subst h1 <;> cases lst <;> simp only at hl <;>
    (try split_ifs at hl) <;>
    cases ev <;> epoch_simp <;> (repeat' split) <;> epoch_simp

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

set_option maxHeartbeats 16000000 in
/-- While the owner serves and no `Activate` was sent since the latest instance, every event
keeps the invariant. -/
theorem serving_idle_step (ep : Std.U64) (own : Std.U32) (st : DirectoryState) (ng : Std.U64)
    (ish : Std.U32) (ig : Std.U64) (ex stop actd rep : Bool)
    (aif rif : Option Std.U64) (doubled misrouted : Bool) (ev : EpochEvent)
    (hev : commits ev = false)
    (h : Inv (⟨ep, own, true, ⟨st, ng⟩,
      some ⟨ish, ig, ex, stop, actd, rep⟩, none, aif, rif, doubled, misrouted, none⟩ : EpochSystem)) :
    EpochSystem.step (⟨ep, own, true, ⟨st, ng⟩,
      some ⟨ish, ig, ex, stop, actd, rep⟩, none, aif, rif, doubled, misrouted, none⟩ : EpochSystem) ev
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

set_option maxHeartbeats 16000000 in
/-- While the owner serves and the latest `Activate` was refused by a fenced host, every event
keeps the invariant. -/
theorem serving_fenced_step (ep : Std.U64) (own : Std.U32) (st : DirectoryState) (ng : Std.U64)
    (ish : Std.U32) (ig : Std.U64) (ex stop actd rep : Bool)
    (sh : Std.U32) (g aep : Std.U64)
    (aif rif : Option Std.U64) (doubled misrouted : Bool) (ev : EpochEvent)
    (hev : commits ev = false)
    (h : Inv (⟨ep, own, true, ⟨st, ng⟩,
      some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, false, true⟩, aif, rif, doubled, misrouted, none⟩ : EpochSystem)) :
    EpochSystem.step (⟨ep, own, true, ⟨st, ng⟩,
      some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, false, true⟩, aif, rif, doubled, misrouted, none⟩ : EpochSystem) ev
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

set_option maxHeartbeats 16000000 in
/-- While the owner serves and the latest `Activate` created the latest instance, every event
keeps the invariant. -/
theorem serving_delivered_step (ep : Std.U64) (own : Std.U32) (st : DirectoryState) (ng : Std.U64)
    (ish : Std.U32) (ig : Std.U64) (ex stop actd rep : Bool)
    (sh : Std.U32) (g aep : Std.U64)
    (aif rif : Option Std.U64) (doubled misrouted : Bool) (ev : EpochEvent)
    (hev : commits ev = false)
    (h : Inv (⟨ep, own, true, ⟨st, ng⟩,
      some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, true, false⟩, aif, rif, doubled, misrouted, none⟩ : EpochSystem)) :
    EpochSystem.step (⟨ep, own, true, ⟨st, ng⟩,
      some ⟨ish, ig, ex, stop, actd, rep⟩,
      some ⟨sh, g, aep, true, false⟩, aif, rif, doubled, misrouted, none⟩ : EpochSystem) ev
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

set_option maxHeartbeats 16000000 in
/-- A serving owner becomes the lame duck when consensus removes a host in the next epoch. -/
theorem serving_host_down_step (s : EpochSystem) (shard owner : Std.U32) (h : Inv s)
    (hs : s.serving = true) :
    EpochSystem.step s (.HostDown shard owner) ⦃ r => Inv r.system ⦄ := by
  obtain ⟨ep, own, serving, ⟨st, ng⟩, inst, act, aif, rif, doubled, misrouted, lame⟩ := s
  simp only at hs
  subst hs
  obtain ⟨hd, hm, hrest⟩ := h
  simp only [ite_true] at hd hm hrest
  obtain ⟨hserv, hl⟩ := hrest
  subst hd hm hl
  rcases inst with _ | ⟨ish, ig, ex, stop, actd, rep⟩ <;>
    rcases act with _ | ⟨sh, g, aep, _ | _, _ | _⟩ <;> cases st <;>
    simp only [ServingInv] at hserv <;> casesm* _ ∧ _, _ ∨ _ <;> subst_vars <;> epoch_simp <;>
    (repeat' split) <;> epoch_simp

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
