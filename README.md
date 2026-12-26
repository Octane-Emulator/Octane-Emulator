# polaris-rs

A rewrite of the [Polaris](https://github.com/duckietm/Polaris-Emulator) hotel emulator in Rust,
built from the core outwards.

The existing client and the existing database are fixed points: this has to speak the same protocol,
byte for byte, and read the same schema. Nothing here is a redesign of the game — it is the same
hotel with a different engine underneath.

> **Status: early.** A client can connect, its packets are decoded, rate limited and delivered, the
> server can write back, the rules that decide who may log in are in place, and a room runs with people
> walking about in it. The layers are not joined up yet, and items and wired are missing. This does not run
> a hotel yet.

## What is here

| Crate | What it does | State |
|---|---|---|
| [`polaris-protocol`](crates/protocol) | Frame codec, packet body reader and writer, headers | Complete — 45 tests, byte-exact against the Java |
| [`polaris-runtime`](crates/runtime) | Shard workers, exclusive room ownership, the tick loop | Rooms complete — 20 tests; session actors still to come |
| [`polaris-net`](crates/net) | WebSocket transport, policy probe, rate limiting, keepalive | Complete — 45 tests, 14 against real sockets; TLS not yet |
| [`polaris-session`](crates/session) | Per-visitor limits, login throttling, handshake rules | Complete — 39 tests; resolving a ticket waits for the database |
| [`polaris-persistence`](crates/persistence) | Schema migrations and the MariaDB pool | Complete — 39 tests, 7 against a real MariaDB in CI |
| [`polaris-game`](crates/game) | The room: its floor, who walks on it, and what the clients are told | Floor, walking and running rooms complete — 112 tests, held to the emulator's own classes; furniture, pets and wired not yet |

Read [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) before touching anything: it records the wire
contracts taken from the reference implementation, the ownership model the rest of the rewrite
depends on, and why the core was built first.

## Build and test

Needs a stable Rust toolchain (1.88 or newer; `rust-toolchain.toml` pins the channel).

```bash
cargo test
```

```bash
cargo clippy --all-targets -- -D warnings
```

```bash
cargo fmt --check
```

All three run in CI and all three must pass. The lint set is deliberately strict — no `unsafe`, no
`unwrap` or `expect` in library code, no slice indexing, no lossy casts — because the packet layer
parses hostile input and the class of bug this rewrite exists to leave behind is mostly sign and
width mistakes.

## Checking fidelity against the Java

The port is tested against what the emulator's own code answered, not only against what somebody
read in it. Each crate's `tests/golden/` holds those answers: packets byte for byte, height codes,
unit statuses, and the paths found across 616 rooms. The tests named `fidelity` have to reproduce
them. The Java that wrote them is not kept here; [how they were made](docs/ARCHITECTURE.md#fidelity-discipline)
says where to find it.

## Layout

```
crates/
  protocol/      the wire format: frames, reader, writer
  runtime/       shard workers and the room cycle
  net/           WebSocket transport and its limits
  session/       who may connect
  persistence/   the MariaDB pool and the migrations
  game/
    floor/       squares, heights, and the models rooms are read from
    walking/     units, and the way they find
    room/        a running room, its visitors, and what their clients are told
docs/            the design, and the contracts read out of the Java
attic/           finished work that is not part of the core yet, out of the build
```

Every crate keeps its sources in `src/` and its tests in `tests/`, with the emulator's answers in
`tests/golden/`.

## Licence

MIT.
