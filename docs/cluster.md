# Static cluster

Distributing virtual actors over several nodes. This document describes the static cluster: the
set of nodes is fixed in configuration and every configured node is a member. A directory that
follows the membership decided by consensus works the same way within one epoch, and rebuilds
its entries between epochs: see `docs/cluster-membership.md`. Code: `crates/v-cluster` (on top
of the single-node `v-core`), HTTP routes in `crates/v-axum-transport/src/cluster`, HTTP client in `crates/v-reqwest-transport/src/cluster`,
model and proof in `crates/v-verified-cluster/src/remote` and `verification/ClusterProofs.lean`.

## Roles

- **Configuration.** `ClusterConfig` lists every node (`NodeId` and transport endpoint) and
  names the local one. Every node has the same list, in any order.
- **Owner.** The owner of an id keeps its directory entry, the verified `DirectoryEntry`
  state machine. It is the node with the highest rendezvous score for the key of the actor:
  64-bit FNV-1a over the actor type name and the id serialized as JSON, mixed with the node id
  through the SplitMix64 finalizer. The hash is pinned by tests: it must not change between
  builds, as every node computes owners on its own. It does not depend on the order of the
  nodes, and if a node were removed, only the keys it owned would move.
- **Host.** Any node can host the instance of any id. A new instance goes to the node that
  asked for it; a migration moves it to any node.

`ClusterDirectory<A>` plays both roles for the actor type `A` on one node.
`ClusterAddress<A, C>` sends to an id from any node.

## Protocol

The owner talks to hosts with requests that carry the generation of the instance they are
about. Receiving the answer acknowledges a request; a request without an answer is sent again,
so a host may receive any number of copies, late or not at all.

| Request | From → to | Answer |
| --- | --- | --- |
| `Resolve { placement, stale }` | any node → owner | `Placement { node, generation }` once the instance runs |
| `Migrate { to }`, `Deactivate` | any node → owner | `Done` once the instance runs on `to` / is gone |
| `Activate { generation }` | owner → host | `Activated` or `Released` for that generation |
| `Stop { generation }` | owner → host | `Done`; the instance stops after what it accepted |
| `Watch { generation }` | owner → host | `Released` once the instance no longer exists |
| `Rebuild` | owner → every member | `Rebuilt { instances }`; only when following the membership |

Every request carries the membership epoch of its sender, 0 in a static cluster. With epochs a
host refuses requests of owners of earlier epochs with `StaleEpoch`, and an owner answers
`NotOwner` or `NotYet` when it does not own the id in its epoch or is not ready
(`docs/cluster-membership.md`, step 4).

- A host creates an instance only for a generation of the id newer than every one it saw. Every
  other copy of `Activate` is answered with what became of that generation.
- The owner steps its entry with every answer. The entry ignores an answer about a generation
  it does not track, so late and repeated answers change nothing.
- As in `ShardedDirectory`, whoever steps an entry executes its effect. A caller the entry parks
  asks the host itself: it sends its own copy of `Activate` while the entry activates, and
  `Watch` while the instance stops. No background task is needed for progress, and a cancelled
  caller leaves the work to the next one.
- A message to an actor goes to the host with the generation the sender resolved. If that
  instance is gone or stopping, the message bounces. The sender then sends `Resolve` with
  `stale` set to that generation: the owner answers once that instance is gone and the next one
  runs. A sender sends one message at a time, so its messages are handled in order. A message is
  never sent again after a transport error, because it may have arrived.

`v_verified_cluster::remote::RemoteSystem` models the entry, the latest instance and the copies of
`Activate`, `Activated` and `Released` on the network. `verification/ClusterProofs.lean` proves
for any sequence of events that an id never has two instances, and that requests and stops go
only to the instance the entry tracks. The key lemma is that the next generation differs from
the current one, also when it wraps around.

## Transport

Over HTTP every node serves `POST /cluster/directory` for the protocol, and
`POST /cluster/actor/{actor}/{ask|tell}/{message}` for the messages of every actor type
registered with `ClusterRouter`. These are the `#[remote_message]` messages of the actor.
`ReqwestClusterClient` sends both. Requests to the local node and messages to a local instance
take no network.

The binary TCP transport (`crates/v-tcp-transport`) does the same with less latency: an
endpoint is `host:port`, `TcpClusterClient` is the client and `TcpClusterServer` the server.

- **One connection per pair of nodes**, opened on the first request with `TCP_NODELAY` and
  opened again after it failed. All requests to a node share it; answers come back in any order,
  so a long `Watch` holds up nothing.
- **Frames**: a 17-byte header (u32 length, u64 request id, u8 kind, u32 route) and the payload.
  Kinds are a directory request, an `ask`, a `tell`, a message of the consensus on membership
  (`docs/cluster-membership.md`) and their answers. The route of a message is
  32-bit FNV-1a of the actor and message names, computed on both sides; the server refuses a
  second message type on a route that is taken.
- **Payloads** are postcard over the same serde types: `PostcardCodec`, behind the `Codec` trait
  the directory and the addresses use, so another binary codec plugs in the same way. The hash
  that picks the owner of an id keeps using JSON, so every transport agrees on owners.
- **Writes**: one writer task per connection takes every frame that queued up while it was busy
  and writes them with one vectored write. Reads take frames out of one buffer without copying.
- **Handshake**: the first frame of a connection is a `Hello` from the node that opened it:
  the magic `VACT`, the protocol version (3), the codec (`postcard`), its node id and the
  fingerprint of its cluster configuration (`ClusterConfig::fingerprint`, a hash of the sorted
  members, their endpoints, the voters of the consensus on membership and the lease settings). The server answers with a `HelloReply`: `Welcome` with its own
  node id and the routes it serves, or `Rejected` with the reason, after which it closes the
  connection. It refuses a different magic, version or codec, a node that is no member of its
  configuration, and a different fingerprint; a first frame that is no `Hello`, or none within
  5 s, ends the connection as well. The client checks that the node that answered is the one
  it dialled, and fails a message to a route the node does not serve without sending it. Every
  new connection, after a failure as well, says hello again.
- **Incompatible nodes** give `ClusterError::Incompatible`, logged as an error on both sides.
  A request of a caller to an owner fails with it at once instead of being sent again: the
  nodes cannot talk until one is redeployed. An effect an owner executes on a host (`Activate`,
  `Stop`, `Watch`) keeps being sent every 500 ms instead, because the entry waits for its
  answer; it goes through once the host is compatible again. Requests of a single message type
  that only some nodes serve still fail one by one with "no route".
- **Failures** are those of HTTP: a request without an answer within 30 s or on a closed
  connection fails, and the cluster sends directory requests again but never a message.

`docs/benchmarks.md` compares both transports.

## Cluster actors

Parts with a life of their own (they start, keep state, wait on timers, stop with the node)
are actors registered on the executor of the runtime with
`VRuntimeBuilder::with_runtime_actors`, as the node and GC actors are, the ordinary way: there
is no separate kind of system actor. They stay up because their factories give them
`Lifetime::Pinned` in their `ActorParameters`: a pinned type gets no garbage collector, so an
instance lives until it is stopped or the runtime shuts down. The default,
`Lifetime::Collected { idle_timeout: 60 s, gc_period: 100 ms }`, would stop the listener,
which hardly receives messages, after a minute. `TcpCluster::install` registers all of them.

- **`ClusterActor`** (v-runtime, id `()`): the configuration and the last status of every peer.
  `DescribeCluster` returns the local node, the members, the fingerprint and the peer
  statuses; transports report with `PeerChanged`. Membership and balancing belong here once
  they exist.
- **`PeerActor`** (v-tcp-transport, one per other node, id `NodeId`): owns the connection to
  that node. `Connect` opens it with the handshake, or returns the open one; when it fails the
  actor opens it again, and after a failed attempt it waits `backoff` (10 ms doubling to 2 s,
  ±25% jitter; 5 s for an incompatible peer) and answers `Connect` at once with the last error
  meanwhile. `GetPeerStatus` gives the state (idle, connected, backoff, incompatible, stopped),
  reconnects, failures in a row and requests in flight; every change goes to the cluster
  actor. On shutdown it closes the connection.
- **`ListenerActor`** (v-tcp-transport, id `()`): `Serve` starts the accept loop, which
  `TcpClusterServer::start` sends; `GetListenerStatus` lists the peers connected after their
  handshake. On shutdown it stops accepting and reading, lets the requests it took finish (up
  to 5 s) and closes the connections.

What stays off the mailboxes is the path of every request: a client keeps the connection the
peer actor handed it and writes frames to its writer task directly, answers come from the
reader task, and the server runs each request in a task of its own. The owner of a directory
entry stays a mutex around the verified state machine and `ClusterAddress` a plain handle:
every resolve and message would otherwise wait in a mailbox, and an owner actor would
serialise every id of a node, as the orchestrator does for starts. Connections and the accept
loop run on the tokio runtime `TcpCluster` was created on, not on the single executor thread
of the actors.

## Not covered yet

`docs/cluster-membership.md` plans the next steps (membership epochs, failure and restart) and
describes their verified model.

- **Node failure, restart and membership changes** are handled by a directory that follows the
  membership (`docs/cluster-membership.md`). A static directory still retries a request to a
  node that is down forever.
- **Liveness.** The proof covers safety only. That a waiting caller eventually gets an answer
  rests on the retries and is checked by tests, not proved.
- **Back pressure and timeouts.** A sender waits as long as the owner and hosts take. A `Watch`
  that times out on the HTTP client is sent again.
