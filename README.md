# Octane-Emulator

A rewrite of the [Polaris](https://github.com/duckietm/Polaris-Emulator) hotel emulator in Rust,
built from the core outwards.

The existing client and the existing database are fixed points: this has to speak the same protocol,
byte for byte, and read the same schema. Nothing here is a redesign of the game — it is the same
hotel with a different engine underneath.

> **Status: early.** Somebody logs in or makes an account on the existing client's page, comes in with the ticket, goes to a room of the existing
> database, and walks about in it with everybody else who is there. Rooms have their furniture, and
> people put theirs down, move it, use it and take it back. They talk, shout and whisper to each other,
> and 74 of the `:commands` do what they do in the existing hotel. Bots stroll about, serve drinks and tell
> who has called. Pets do as they are told, or not, and get hungry, tired and bored. Rooms do things
> by themselves with all 330 wired boxes. The rest of the hotel comes next:
> [`docs/STATUS.md`](docs/STATUS.md) says what is done and what is not.

## What is here

| Crate | What it does | State |
|---|---|---|
| [`octane-protocol`](crates/protocol) | Frame codec, packet body reader and writer, headers | Complete — 45 tests, byte-exact against the Java |
| [`octane-runtime`](crates/runtime) | Shard workers, exclusive room ownership, the tick loop | Rooms complete — 20 tests |
| [`octane-net`](crates/net) | WebSocket transport, web requests, policy probe, rate limiting, keepalive | Complete — 78 tests, 27 against real sockets; TLS not yet |
| [`octane-session`](crates/session) | Per-visitor limits, login throttling, handshake rules | Complete — 39 tests |
| [`octane-persistence`](crates/persistence) | Schema migrations and the MariaDB pool | Complete — 40 tests, 8 against a real MariaDB in CI |
| [`octane-game`](crates/game) | The room: its floor, who walks on it, and what the clients are told | Floor, walking, running rooms, plain furniture, chat, bots, pets and the first wired complete — 1516 tests, held to the emulator's own classes |
| [`octane-badge`](crates/badge) | Guild badges: reading their codes and drawing them | Drawing complete — 8 tests, pixel-exact against the Java |
| [`octane-photo`](crates/photo) | Photos: what a client says there is to see, and the picture of it | Complete — 20 tests, point for point what the Java draws |
| [`octane-server`](crates/server) | The hotel: all of the above joined up, and the program that runs it | Logging in, making an account and changing it on a web page, a mailed link for a forgotten password, going to rooms, finding them in the navigator, making, setting and deleting them, rights, kicks, bans and mutes, the doorbell and the queue, friends and what they write to each other, money, trading, the shop, buying in it, vouchers, the club, gifts, deals and whole rooms, groups, looking after the hotel and the staff's own window for that, walking, furniture, chat, bots, pets, the first wired and the first commands complete — 2078 tests, 976 over real connections and 382 against a real MariaDB in CI |

Read [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) before touching anything: it records the wire
contracts taken from the reference implementation, the ownership model the rest of the rewrite
depends on, and why the core was built first. [`docs/PORTING.md`](docs/PORTING.md) counts how much of
what a client may ask is read here so far.

## Build and test

Needs a stable Rust toolchain (1.88 or newer; `rust-toolchain.toml` pins the channel) and a C compiler, for TLS.

```bash
cargo test
```

```bash
cargo clippy --all-targets -- -D warnings
```

```bash
cargo fmt --check
```

Tests that need a database are skipped without one. `OCTANE_TEST_DB_HOST` names it, with
`OCTANE_TEST_DB_PORT`, `OCTANE_TEST_DB_USER` and `OCTANE_TEST_DB_PASSWORD`; each test makes a
database of its own there and drops it.

All three run in CI and all three must pass. The lint set is deliberately strict — no `unsafe`, no
`unwrap` or `expect` in library code, no slice indexing, no lossy casts — because the packet layer
parses hostile input and the class of bug this rewrite exists to leave behind is mostly sign and
width mistakes.

## Without compiling it

Every push to `main` that passes CI and changes the program is a [release](https://github.com/Octane-Emulator/Octane-Emulator/releases):
`v1.00`, `v1.01` and so on. It has the program for Ubuntu 24.04 and 26.04 on x64, with its SHA-256 and a `config.ini` to begin with. The newest is always here:

```bash
curl -fLO https://github.com/Octane-Emulator/Octane-Emulator/releases/latest/download/octane-emulator-linux-x64
```

[`release.yml`](.github/workflows/release.yml) makes them, and says how they are numbered. The All-in-1 Manager goes by the names of the files, so do not change those.

## Running it

It needs the database of a hotel of Polaris or Arcturus, or an empty one for a new hotel. The hotel brings it up to date by
itself, with the same migrations as the Java emulator. **It copies the database first, which takes `mariadb-dump`.** Install the client tools of MariaDB, or
make a copy of your own and set `db.migrations.backup.enabled=0`. `db.migrate.on_startup=false` has the database left as it is.

The old table `permissions` is dropped then, as the ranks are in `permission_ranks` and `permission_definitions`. If Octane-CMS is on the same database, update and start that first: until then the table stays.
**The Java emulator does not open the hotel after that**, unless the copy is put back.

Copy the example, fill in where that database is, and start:

```bash
cp example/config.ini config.ini
```

```bash
cargo run --release
```

To see first what would be done, without changing anything:

```bash
cargo run --release -- --migrations=validate
```

Or double-click `target/release/octane.exe`. Its window takes a few commands, `help` among them, and stays open
when something is wrong. [`example/`](example/README.md) says what each setting is and which goes first. The emulator's own
`config.ini` works as well. Do not run it over a database the Java emulator is
running on: on starting it marks everybody as offline.

## Checking fidelity against the Java

The port is tested against what the emulator's own code answered, not only against what somebody
read in it. Each crate's `tests/golden/` holds those answers: packets byte for byte, height codes,
unit statuses, the paths found across 616 rooms, and what became of furnished rooms that people moved
things about in, lines filtered and heard, commands taken apart, bots taught to talk, pets told to do things, and badges pixel by pixel. The emulator they are
held to is the one on the `dev` branch. The tests named `fidelity` have to reproduce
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
    furniture/   what things are, where they may stand, and what stands where
    room/        a running room, its visitors, and what their clients are told
  badge/         what a guild badge's code means, and the picture of it
  server/
    hotel/       who is in and where, and what comes of what they ask
    session/     one client: what it asks, and where it stands
    account/     a user, their rank and their preferences
    room/        a room as the database has it, and who may come in
    furniture/   the catalogue, and what of it somebody has
    bot/         whose bots there are, and what may be made of them
    pet/         whose pets there are, and what every kind of animal is like
    chat/        what may be said, how much of it, and in which bubble
    navigator/   how rooms are sorted, shown and found
    command/     what can be typed with a colon in front, and how it is read
    store/       what is asked of the database, and who goes and asks
example/         a config.ini to begin with
database/        the hotel's own tables, which the server does not use yet, and the way to them
docs/            the design, and the contracts read out of the Java
```

Every crate keeps its sources in `src/` and its tests in `tests/`, with the emulator's answers in
`tests/golden/`.

## Licence

MIT.
