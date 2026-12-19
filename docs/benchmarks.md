# Benchmarks

`just bench` runs the criterion benchmarks in `crates/v-actor/benches/runtime` (about 5 minutes).
Arguments go to criterion: `just bench throughput` runs one group, `just bench --test` checks that
every benchmark runs once. Reports are written to `target/criterion`.

Every actor is a `Worker` that counts the `Touch` messages it gets and replies with the count. The
64 virtual actor types `Type00`..`Type63` share that behaviour, so one type and many types differ
only in what the runtime does per type. Callers run on a 4-thread tokio runtime; actors run on the
executor threads of the node. Starting an actor means `local_addr(id)` and the first `send_local`
until its reply, which is how an application activates one.

| Group | Measures |
|---|---|
| `activation/one_by_one` | one caller, one actor at a time, 1024 actors; one type, 64 types, one type without GC |
| `activation/concurrent` | 64 callers, 8192 actors, 1/2/4/8 executor threads, one type and 64 types |
| `activation/first_of_type` | the first actor of 64 types against 64 actors of one type |
| `activation/populated` | 1024 starts with 0, 10 000 and 100 000 live actors |
| `throughput/ask` | `send_local` to one actor from 1, 16 and 256 concurrent callers |
| `throughput/tell` | `dispatch_local` to one actor from 1 and 4 producers, until the actor handled all |
| `baseline/*` | the same with a hand-written tokio actor: a `spawn_local` task reading an mpsc channel |
| `remote/ask_latency` | one `ask` at a time from node `b` to the instance on node `a`, by transport |
| `remote/ask_throughput` | `ask` from 64 concurrent senders on `b` to the instance on `a`, by transport |
| `remote/directory_latency` | one `resolve` at a time from `b` to the owner `a`, by transport |

## Results

AMD Ryzen 7 7800X3D, Linux 7.3, performance governor, Rust 1.100.1, release profile, commit
822f3aa. Two runs differed by less than 5%.

Starting actors:

| Benchmark | Time per actor | Actors per second |
|---|---|---|
| one by one, one type | 26.4 µs | 38 k |
| one by one, 64 types | 30.9 µs | 32 k |
| one by one, one type without GC | 23.0 µs | 43 k |
| baseline: tokio task, one by one | 8.1 µs | 123 k |
| concurrent, one type, 1 / 2 / 4 / 8 threads | | 193 k / 155 k / 120 k / 108 k |
| concurrent, 64 types, 1 / 2 / 4 / 8 threads | | 163 k / 130 k / 111 k / 101 k |
| first actor of a new type | +20 µs | |
| with 0 / 10 000 / 100 000 live actors | | 186 k / 189 k / 185 k |

One actor:

| Benchmark | v-actor | Baseline |
|---|---|---|
| ask, 1 caller (round trip) | 9.0 µs, 111 k/s | 7.9 µs, 127 k/s |
| ask, 16 callers | 0.94 M/s | 3.5 M/s |
| ask, 256 callers | 0.96 M/s | 6.3 M/s |
| tell, 1 producer | 0.90 M/s | 12 M/s |
| tell, 4 producers | 1.0 M/s | 10.5 M/s |

Between two cluster nodes in one process, on localhost (`remote/*`, commit 27aa6e1). Every
request crosses the network once; the percentiles come from every timed request (250 000 to
500 000 of them):

| Benchmark | HTTP (axum + reqwest, JSON) | TCP (v-tcp-transport, postcard) |
|---|---|---|
| ask, mean | 41.1 µs | 28.7 µs |
| ask, p50 / p99 | 37.5 / 74.1 µs | 27.8 / 42.9 µs |
| ask, 64 senders | 173 k/s | 882 k/s |
| directory request, mean | 34.8 µs | 19.9 µs |
| directory request, p50 / p99 | 33.0 / 65.4 µs | 19.2 / 30.7 µs |

## Reading

- A start costs about 17 µs beyond the round trip of its first message; a tokio task costs well
  under 1 µs. The garbage collector adds 3.4 µs per actor (registration with the GC actor).
- The first actor of a type also starts the GC actor of that type: 20 µs once per type. Without GC
  a new type costs nothing extra.
- More executor threads make concurrent starts slower, not faster: every start goes through the
  round-robin orchestrator actor on the first executor, which waits for the chosen executor's
  spawner before it takes the next request.
- The number of live actors does not slow starts down up to 100 000.
- One actor handled about 1 million messages per second whatever the number of senders. The limit
  was the sender: `MailboxTx::send` polls the cancellation future first, which registered three
  listeners for every message (the runtime token, a stop and a graceful shutdown of the actor).
  A trial that sent with `try_reserve` before that future raised tell to 2.8 M/s and ask with
  16 callers to 2.2 M/s; the same trial on the receiving side (`try_recv` before the
  cancellation futures) added 36% for 4 producers.
- Over TCP a remote round trip costs about 14 µs less than over HTTP, and its p99 is a third
  lower. Under load the gap is five-fold: HTTP/1.1 holds one request per connection at a time,
  so 64 senders need 64 connections and as many system calls per message, while the TCP
  transport multiplexes them over one connection and writes queued frames in one `writev`. What
  remains of a TCP round trip is mostly task handoffs (caller → writer task → server reader →
  request task → writer → client reader → caller) on top of two loopback hops; writing from the
  caller when the connection is idle would save one of them on each side.

## One listener on the lifecycle cell

A cancelled runtime now stops every actor through its lifecycle cell, which subscribes to the
runtime token once, when the actor is created. Senders and the receive loop then wait for one
event of the cell instead of three listeners. Same machine, before and after:

| Benchmark | Before | One listener | Plus fast path | Fewer shared writes | ActorSender |
|---|---|---|---|---|---|
| tell, 1 producer | 0.92 M/s | 1.29 M/s | 2.11 M/s | 2.90 M/s | 5.54 M/s |
| tell, 4 producers | 1.03 M/s | 1.71 M/s | 2.35 M/s | 4.42 M/s | 8.53 M/s |
| ask, 16 callers | 0.93 M/s | 1.37 M/s | 2.29 M/s | 2.24 M/s | 3.42 M/s |
| ask, 256 callers | 0.95 M/s | 1.73 M/s | 2.36 M/s | 3.98 M/s | 4.74 M/s |
| ask, 1 caller (round trip) | 8.9 µs | 8.9 µs | 8.3 µs | 8.0 µs | 7.8 µs |
| concurrent starts, one type, 1 thread | 191 k/s | 264 k/s | 313 k/s | 323 k/s | 326 k/s |
| concurrent starts, 64 types, 1 thread | 165 k/s | 232 k/s | 287 k/s | 302 k/s | 279 k/s |
| starts with 100 000 live actors | 187 k/s | 259 k/s | 305 k/s | 306 k/s | 308 k/s |
| one by one, one type | 37.6 k/s | 39.3 k/s | 43.6 k/s | 44.9 k/s | 45.1 k/s |
| first actor of a new type | +20 µs | +23 µs | +16 µs | +16 µs | +16 µs |

The fast path: `MailboxTx::send` first tries `try_send` and registers the listener only when the
mailbox is full, and a running actor first takes a waiting message with `try_recv`. Both look at
the lifecycle state before, so a stop still wins over waiting messages.

Fewer shared writes: every sender touches the same few cache lines, so each atomic write there
takes the line from the other senders and from the actor thread. A send now looks at the actor
context once (it read it four times, each a lock and a reference count change on shared lines),
the address no longer clones its cached actor reference for each message, and the sent and
processed counters sit on cache lines of their own.

ActorSender: the address read its cached actor reference under a lock and upgraded the weak context
on every send, writing the lock's reader count and the context's reference count, both shared by
every sender. It now keeps the lifecycle cell, a clone of the mailbox sender and the sent counter,
in one allocation shared with the context, and sends through it under a `parking_lot::RwLock`
without touching the context. A stopped actor or a full mailbox still takes the old path. Sharding
that lock per thread made tell with 4 producers 10.8 M/s instead of 8.5 and changed nothing else,
for about 1 KB per address, so it was left out. The bare tokio actor of the baseline does 9.6–12.8
M/s for tell.