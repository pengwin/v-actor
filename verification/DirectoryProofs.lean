import Aeneas
import VVerifiedCore

namespace VActor.Verification.Directory

open Aeneas Aeneas.Std Result WP
open v_verified_core.directory.entry v_verified_core.directory.system
open v_verified_core.directory.delivery
open v_verified_core.directory.shared

/-!
Formal verification of the directory entry of one id together with the instance it places
(`crates/v-verified-core/src/directory/{entry,system}.rs`).

The entry is changed by its owner shard only, one event at a time. The instance lives on a
host shard, which decides on its own when the instance ends and tells the entry with a
`Released` message that may arrive arbitrarily late. `DirectorySystem` executes what the
entry decides and records in `doubled` an activation started while an instance existed, and
in `misrouted` a request, a wake-up or a stop sent to anything but the tracked instance.

Proved properties, for every sequence of requests with any placement, migrations to any
shard, deactivations, finished activations, ends of the instance and deliveries of the
`Released` message, in any order:
1. `DirectorySystem.new_inv`, `DirectorySystem.step_preserves_inv`, `run_preserves_inv`:
   the invariant `Inv` holds initially and after every event, and `step` never panics.
2. `no_instance_is_ever_doubled`: an id never has two instances. A migration starts the
   next instance only once the `Released` message of the old one arrived.
3. `no_message_is_ever_misrouted`: requests, wake-ups and stops go only to the instance the
   entry tracks, on the shard that hosts it.

Since placement and migration targets are arbitrary inputs, the properties hold for any
placement strategy and any balancer.

`DeliverySystem` adds the mailbox of the instance and a sender that sends its messages one
after the other and sends a message handed back again before any later one. A stopping
instance accepts no new message and ends only once it handled the messages it accepted.
Proved for every sequence of events in any order (`DeliverySystem.step_preserves_inv`,
`delivery_is_exactly_once_in_order`): besides 2 and 3 above, no accepted message is left
behind for a new instance (`lost`), and every message is handled in the order it was sent
(`out_of_order`): the instance handles exactly the sequence numbers 0, 1, 2, ... one by one.
-/

/-- The invariant. Before the first activation there is no instance and the entry is
`Absent`. Afterwards the system holds the latest instance: a `Released` message on its way
is about that instance once it ended; an existing instance has no such message; an `Absent`
entry has an instance that ended and was reported; every other state names the shard and
generation of the instance, which still exists or whose `Released` message is on its way. -/
def Inv (s : DirectorySystem) : Prop :=
  s.doubled = false ∧ s.misrouted = false ∧
  match s.instance with
  | none => s.released_in_flight = none ∧ s.entry.state = DirectoryState.Absent
  | some i =>
    (s.released_in_flight = none ∨
      (s.released_in_flight = some i.generation ∧ i.exists = false)) ∧
    (i.exists = true → s.released_in_flight = none) ∧
    match s.entry.state with
    | DirectoryState.Absent => i.exists = false ∧ s.released_in_flight = none
    | DirectoryState.Activating sh g =>
      i.shard = sh ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)
    | DirectoryState.Active sh g =>
      i.shard = sh ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)
    | DirectoryState.Migrating f _ g =>
      i.shard = f ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)
    | DirectoryState.Deactivating sh g =>
      i.shard = sh ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)

/-- A fresh entry satisfies the invariant. -/
theorem DirectorySystem.new_inv : DirectorySystem.new ⦃ s => Inv s ⦄ := by
  unfold DirectorySystem.new DirectoryEntry.new
  simp [Inv]

/-- Unfolds the entry and the execution of its effects. -/
macro "dir_simp" : tactic =>
  `(tactic| simp_all [Inv, lift,
      DirectorySystem.step, DirectorySystem.deliver, DirectorySystem.unchanged,
      DirectorySystem.host_activated, DirectorySystem.host_released,
      DirectorySystem.deliver_released, DirectorySystem.execute,
      DirectorySystem.targets_instance, DirectorySystem.instance_exists,
      DirectoryEntry.step, DirectoryEntry.on_request, DirectoryEntry.on_activated,
      DirectoryEntry.on_released, DirectoryEntry.on_migrate, DirectoryEntry.on_deactivate,
      DirectoryEntry.activate, DirectoryEntry.unchanged, DirectoryEntry.with_state])

/-- Every event keeps the invariant, and `step` never panics. -/
theorem DirectorySystem.step_preserves_inv (s : DirectorySystem) (ev : SystemEvent)
    (h : Inv s) : DirectorySystem.step s ev ⦃ r => Inv r.system ⦄ := by
  obtain ⟨⟨st, ng⟩, inst, rif, doubled, misrouted⟩ := s
  obtain ⟨hd, hm, hrest⟩ := h
  simp only at hd hm hrest
  subst hd hm
  cases inst with
  | none =>
    obtain ⟨hrif, hst⟩ := hrest
    subst hrif hst
    cases ev <;> dir_simp
  | some i =>
    obtain ⟨shard, gen, ex, stop⟩ := i
    obtain ⟨hrif, hex, hst⟩ := hrest
    cases ex <;> cases st <;> cases ev <;> rcases hrif with hrif | ⟨hrif, _⟩ <;>
      subst hrif <;> dir_simp <;> (split <;> dir_simp)

/-- Applies a sequence of events to the entry and its instance. -/
def run (s : DirectorySystem) : List SystemEvent → Result DirectorySystem
  | [] => ok s
  | ev :: rest => do
    let r ← DirectorySystem.step s ev
    run r.system rest

/-- Any sequence of events keeps the invariant. -/
theorem run_preserves_inv (events : List SystemEvent) (s : DirectorySystem) (h : Inv s) :
    run s events ⦃ s' => Inv s' ⦄ := by
  induction events generalizing s with
  | nil => simpa [run] using h
  | cons ev rest ih =>
    unfold run
    exact spec_bind (DirectorySystem.step_preserves_inv s ev h) (fun r hr => ih r.system hr)

/-- One instance per id. Whatever requests (with any placement), migrations (to any shard),
deactivations, finished activations, ends of the instance and late `Released` messages happen
to a fresh entry, and in whatever order, no activation starts while an instance exists. In
particular a migration starts the next instance only after the old one is gone and the entry
was told so. -/
theorem no_instance_is_ever_doubled (events : List SystemEvent) :
    (do
      let s ← DirectorySystem.new
      run s events) ⦃ s' => s'.doubled = false ⦄ := by
  apply spec_bind DirectorySystem.new_inv
  intro s hs
  exact spec_mono (run_preserves_inv events s hs) (fun _ h => h.1)

/-- Requests, wake-ups of parked requests and stops go only to the instance the entry
tracks, on the shard that hosts it, for any sequence of events. -/
theorem no_message_is_ever_misrouted (events : List SystemEvent) :
    (do
      let s ← DirectorySystem.new
      run s events) ⦃ s' => s'.misrouted = false ⦄ := by
  apply spec_bind DirectorySystem.new_inv
  intro s hs
  exact spec_mono (run_preserves_inv events s hs) (fun _ h => h.2.1)


/-! ### Delivery of the messages of one sender -/

/-- The invariant of the delivery model. On top of the directory invariant: the mailbox of
the latest instance ends at the message the sender is sending and starts at the message the
sender expects to be handled next, so every accepted message is handled exactly once and in
order; and an instance that ended has an empty mailbox. Before the first activation nothing
was accepted. -/
def DInv (s : DeliverySystem) : Prop :=
  s.routing.doubled = false ∧ s.routing.misrouted = false ∧ s.delivery.lost = false ∧
  s.delivery.out_of_order = false ∧
  match s.instance with
  | none =>
    s.released_in_flight = none ∧ s.entry.state = DirectoryState.Absent ∧
    s.next_to_handle = s.next_to_send
  | some i =>
    i.mailbox.end = s.next_to_send ∧ i.mailbox.first = s.next_to_handle ∧
    (i.exists = false → i.mailbox.first = i.mailbox.end) ∧
    (s.released_in_flight = none ∨
      (s.released_in_flight = some i.generation ∧ i.exists = false)) ∧
    (i.exists = true → s.released_in_flight = none) ∧
    match s.entry.state with
    | DirectoryState.Absent => i.exists = false ∧ s.released_in_flight = none
    | DirectoryState.Activating sh g =>
      i.shard = sh ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)
    | DirectoryState.Active sh g =>
      i.shard = sh ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)
    | DirectoryState.Migrating f _ g =>
      i.shard = f ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)
    | DirectoryState.Deactivating sh g =>
      i.shard = sh ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)

/-- A fresh system satisfies the invariant. -/
theorem DeliverySystem.new_inv : DeliverySystem.new ⦃ s => DInv s ⦄ := by
  unfold DeliverySystem.new DirectoryEntry.new
  simp [DInv]

/-- Unfolds the delivery model, the entry and the execution of its effects. -/
macro "del_simp" : tactic =>
  `(tactic| simp_all [DInv, lift,
      DeliverySystem.step, DeliverySystem.deliver, DeliverySystem.without_effect,
      DeliverySystem.send, DeliverySystem.arrive, DeliverySystem.handle,
      DeliverySystem.host_activated, DeliverySystem.host_released,
      DeliverySystem.deliver_released, DeliverySystem.execute, DeliverySystem.wake,
      DeliverySystem.hand_back, DeliverySystem.with_instance, DeliverySystem.with_transit,
      DeliverySystem.targets_instance, DeliverySystem.instance_exists, Mailbox.is_empty,
      DirectoryEntry.step, DirectoryEntry.on_request, DirectoryEntry.on_activated,
      DirectoryEntry.on_released, DirectoryEntry.on_migrate, DirectoryEntry.on_deactivate,
      DirectoryEntry.activate, DirectoryEntry.unchanged, DirectoryEntry.with_state])

set_option maxHeartbeats 4000000 in
/-- Every event keeps the invariant, and `step` never panics. -/
theorem DeliverySystem.step_preserves_inv (s : DeliverySystem) (ev : DeliveryEvent)
    (h : DInv s) : DeliverySystem.step s ev ⦃ r => DInv r.system ⦄ := by
  obtain ⟨⟨st, ng⟩, inst, rif, nts, tr, nth, ⟨doubled, misrouted⟩, ⟨lost, ooo⟩⟩ := s
  obtain ⟨hd, hm, hl, ho, hrest⟩ := h
  simp only at hd hm hl ho hrest
  subst hd hm hl ho
  cases inst with
  | none =>
    obtain ⟨hrif, hst, hn⟩ := hrest
    subst hrif hst hn
    cases ev <;> cases tr <;> del_simp
  | some i =>
    obtain ⟨shard, gen, ex, stop, ⟨first, last⟩⟩ := i
    obtain ⟨hend, hfirst, hdrained, hrif, hex, hst⟩ := hrest
    simp only at hend hfirst hdrained
    subst hend hfirst
    cases ex <;> cases st <;> cases ev <;> cases tr <;> rcases hrif with hrif | ⟨hrif, _⟩ <;>
      subst hrif <;> del_simp <;> (repeat' split) <;> del_simp

/-- Applies a sequence of events to the delivery model. -/
def runDelivery (s : DeliverySystem) : List DeliveryEvent → Result DeliverySystem
  | [] => ok s
  | ev :: rest => do
    let r ← DeliverySystem.step s ev
    runDelivery r.system rest

/-- Any sequence of events keeps the invariant. -/
theorem runDelivery_preserves_inv (events : List DeliveryEvent) (s : DeliverySystem)
    (h : DInv s) : runDelivery s events ⦃ s' => DInv s' ⦄ := by
  induction events generalizing s with
  | nil => simpa [runDelivery] using h
  | cons ev rest ih =>
    unfold runDelivery
    exact spec_bind (DeliverySystem.step_preserves_inv s ev h) (fun r hr => ih r.system hr)

/-- Exactly once and in order, across any migrations. Whatever sends, arrivals, handling,
migrations, deactivations, finished activations, ends of instances and late `Released`
messages happen, in whatever order: no second instance starts while one exists, nothing goes
to an instance the entry does not track, no accepted message is left behind for a new
instance, and the messages of the sender are handled in the order they were sent. -/
theorem delivery_is_exactly_once_in_order (events : List DeliveryEvent) :
    (do
      let s ← DeliverySystem.new
      runDelivery s events) ⦃ s' =>
        s'.routing.doubled = false ∧ s'.routing.misrouted = false ∧
        s'.delivery.lost = false ∧ s'.delivery.out_of_order = false ⦄ := by
  apply spec_bind DeliverySystem.new_inv
  intro s hs
  exact spec_mono (runDelivery_preserves_inv events s hs)
    (fun _ h => ⟨h.1, h.2.1, h.2.2.1, h.2.2.2.1⟩)


/-! ### One virtual mailbox for any number of senders -/

/-- The invariant of the shared mailbox: the mailbox of the latest instance holds exactly the
tickets accepted and not yet handled, an instance that ended has an empty mailbox, and before
the first activation nothing was accepted. Where the messages on their way are does not
matter: the mailbox gives a ticket only at acceptance. -/
def SInv (s : SharedMailboxSystem) : Prop :=
  s.routing.doubled = false ∧ s.routing.misrouted = false ∧ s.delivery.lost = false ∧
  s.delivery.out_of_order = false ∧
  match s.instance with
  | none =>
    s.released_in_flight = none ∧ s.entry.state = DirectoryState.Absent ∧
    s.handled = s.accepted
  | some i =>
    i.mailbox.end = s.accepted ∧ i.mailbox.first = s.handled ∧
    (i.exists = false → i.mailbox.first = i.mailbox.end) ∧
    (s.released_in_flight = none ∨
      (s.released_in_flight = some i.generation ∧ i.exists = false)) ∧
    (i.exists = true → s.released_in_flight = none) ∧
    match s.entry.state with
    | DirectoryState.Absent => i.exists = false ∧ s.released_in_flight = none
    | DirectoryState.Activating sh g =>
      i.shard = sh ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)
    | DirectoryState.Active sh g =>
      i.shard = sh ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)
    | DirectoryState.Migrating f _ g =>
      i.shard = f ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)
    | DirectoryState.Deactivating sh g =>
      i.shard = sh ∧ i.generation = g ∧ (i.exists = true ∨ s.released_in_flight = some g)

/-- A fresh system satisfies the invariant. -/
theorem SharedMailboxSystem.new_inv : SharedMailboxSystem.new ⦃ s => SInv s ⦄ := by
  unfold SharedMailboxSystem.new DirectoryEntry.new
  simp [SInv]

/-- Unfolds the shared mailbox model, the entry and the execution of its effects. -/
macro "shared_simp" : tactic =>
  `(tactic| simp_all [SInv, lift,
      SharedMailboxSystem.step, SharedMailboxSystem.deliver,
      SharedMailboxSystem.without_effect, SharedMailboxSystem.bounce,
      SharedMailboxSystem.send, SharedMailboxSystem.arrive, SharedMailboxSystem.arrive_stale,
      SharedMailboxSystem.handle, SharedMailboxSystem.host_activated,
      SharedMailboxSystem.host_released, SharedMailboxSystem.deliver_released,
      SharedMailboxSystem.execute, SharedMailboxSystem.misrouted_unless,
      SharedMailboxSystem.with_in_flight, SharedMailboxSystem.targets_instance,
      SharedMailboxSystem.instance_exists, Mailbox.is_empty,
      DirectoryEntry.step, DirectoryEntry.on_request, DirectoryEntry.on_activated,
      DirectoryEntry.on_released, DirectoryEntry.on_migrate, DirectoryEntry.on_deactivate,
      DirectoryEntry.activate, DirectoryEntry.unchanged, DirectoryEntry.with_state])

set_option maxHeartbeats 8000000 in
/-- Every event keeps the invariant, and `step` never panics. -/
theorem SharedMailboxSystem.step_preserves_inv (s : SharedMailboxSystem) (ev : SharedEvent)
    (h : SInv s) : SharedMailboxSystem.step s ev ⦃ r => SInv r.system ⦄ := by
  obtain ⟨⟨st, ng⟩, inst, rif, acc, hd, fl, ⟨doubled, misrouted⟩, ⟨lost, ooo⟩⟩ := s
  obtain ⟨hdb, hm, hl, ho, hrest⟩ := h
  simp only at hdb hm hl ho hrest
  subst hdb hm hl ho
  cases inst with
  | none =>
    obtain ⟨hrif, hst, hn⟩ := hrest
    subst hrif hst hn
    cases ev <;> shared_simp <;> (repeat' split) <;> shared_simp
  | some i =>
    obtain ⟨shard, gen, ex, stop, ⟨first, last⟩⟩ := i
    obtain ⟨hend, hfirst, hdrained, hrif, hex, hst⟩ := hrest
    simp only at hend hfirst hdrained
    subst hend hfirst
    cases ex <;> cases st <;> cases ev <;> rcases hrif with hrif | ⟨hrif, _⟩ <;>
      subst hrif <;> shared_simp <;> (repeat' split) <;> shared_simp

/-- Applies a sequence of events to the shared mailbox. -/
def runShared (s : SharedMailboxSystem) : List SharedEvent → Result SharedMailboxSystem
  | [] => ok s
  | ev :: rest => do
    let r ← SharedMailboxSystem.step s ev
    runShared r.system rest

/-- Any sequence of events keeps the invariant. -/
theorem runShared_preserves_inv (events : List SharedEvent) (s : SharedMailboxSystem)
    (h : SInv s) : runShared s events ⦃ s' => SInv s' ⦄ := by
  induction events generalizing s with
  | nil => simpa [runShared] using h
  | cons ev rest ih =>
    unfold runShared
    exact spec_bind (SharedMailboxSystem.step_preserves_inv s ev h)
      (fun r hr => ih r.system hr)

/-- One order for any number of senders, across any migrations. Whatever messages any
senders produce and send, wherever they wait, whichever instance they reach or bounce off,
and whatever migrations, deactivations and host reports happen in whatever order: no second
instance starts while one exists, nothing goes to an instance the entry does not track, no
accepted message is left behind for a new instance, and the messages are handled exactly in
the order the mailbox accepted them. -/
theorem shared_mailbox_keeps_acceptance_order (events : List SharedEvent) :
    (do
      let s ← SharedMailboxSystem.new
      runShared s events) ⦃ s' =>
        s'.routing.doubled = false ∧ s'.routing.misrouted = false ∧
        s'.delivery.lost = false ∧ s'.delivery.out_of_order = false ⦄ := by
  apply spec_bind SharedMailboxSystem.new_inv
  intro s hs
  exact spec_mono (runShared_preserves_inv events s hs)
    (fun _ h => ⟨h.1, h.2.1, h.2.2.1, h.2.2.2.1⟩)

end VActor.Verification.Directory
