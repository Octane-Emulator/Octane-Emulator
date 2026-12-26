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

The writer is not merely tested against bytes written by hand; it is tested against bytes produced
by Java. `tools/java-oracle/Oracle.java` builds the same packets through `java.io.DataOutput` — the
interface Netty's `ByteBufOutputStream` implements, whose contract fixes the layout of every
primitive the emulator writes — and its output is committed as a golden file.

Paths, height codes, unit statuses and rotations go further: `tools/java-oracle/polaris/` holds the
emulator's own classes, copied unmodified, and the oracles run them.

Regenerate every golden file with JDK 21 or newer:

```bash
tools/java-oracle/regenerate.sh
```

`crates/protocol/tests/fidelity.rs` then rebuilds every case with `PacketWriter` and compares.
A case in the golden file that the test does not know how to rebuild fails the suite, so the
coverage cannot quietly lapse.

## Layout

```
crates/protocol/     the wire protocol: no sockets, no state, no runtime
  tests/golden/      bytes produced by the Java reference implementation
tools/java-oracle/   the program that produces them
docs/ARCHITECTURE.md the design, and the contracts read out of the Java
attic/               finished work that is not part of the core yet, out of the build
```

## Licence

MIT.
