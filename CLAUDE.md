# Octane-Emulator

A Rust rewrite of the Polaris (Java) hotel emulator, called polaris-rs before. "Polaris" is always the Java one, and stays where the client
or the database goes by it: the names of games, the migrations and their history. The existing client and the existing database are
fixed points: same bytes on the wire, same schema. "The emulator" in these docs is always the Java one.

## Commands

```bash
cargo test -p octane-game pets          # one crate, tests whose name contains "pets"
cargo test --all-targets                 # everything that needs no database (about a minute cold)
cargo clippy --all-targets -- -D warnings
cargo fmt
.claude/skills/check/check.sh            # everything CI's first job runs; use before a push
cargo run --release -p octane-game --example load -- wired 7000 free   # what rooms carry; see "Without a hotel"
.claude/skills/check/test-db.sh          # the database tests, against a throwaway MariaDB in Docker
```

Without `OCTANE_TEST_DB_HOST` the database tests **return early and report as passed**. After touching
SQL, a `table.rs`, or `database/`, a green `cargo test` proves nothing: run `test-db.sh`.

Running the hotel itself needs an existing hotel's database; see README. Never point it at one the Java
emulator is using: it marks everybody offline on start.

## Where things are

Crates, lowest first; one may only depend on those before it:
`protocol` (frames, reader, writer) → `runtime` (shards, room cycle) → `net` (WebSocket) → `session`
(who may connect) → `game` (rooms) → `persistence` (pool, migrations) → `badge` → `photo` → `server` (joins all).

A feature usually touches both `game` and `server`:

| What | Where |
|---|---|
| What a client asks: header numbers and parsing | `crates/server/src/session/<subject>.rs`, called from `request.rs` |
| What comes of it | `crates/server/src/hotel/<subject>.rs` |
| What happens in the room | `crates/game/src/room/<subject>/` |
| What clients are told | `packet.rs` beside the subject, in either crate |
| SQL | `crates/server/src/<subject>/table.rs`, reached through the `Store` trait in `store/` |

Read the matching section before working on a subject; do not load the whole file (1500+ lines):
- `docs/ARCHITECTURE.md`: ownership, threads, wire contracts, and per subject the deliberate
  differences from the emulator and what is "Not here yet".
- `database/emulator/`: the emulator's migrations, copied as they are and run when the hotel opens. Never edit one: its sum is in the
  history of every hotel. New ones of the emulator are put beside them, with its `contract.json`.
- `docs/DATABASE.md`: the hotel's own future tables and their rules. **The server does not use them yet.**
- `docs/HANDOVER.md`: where the last piece of work stopped.
- `docs/LESSONS.md`: what went wrong before and how to avoid it. Short; read it before starting on a feature.
- `docs/STATUS.md`: what is done and what is not, for people.

## Rules that are easy to break

- **Reproduce the emulator, quirks included.** Do not tidy odd behaviour in passing. A deliberate
  difference goes in that subject's table in `docs/ARCHITECTURE.md`.
- **Two structures of the emulator's database have to work**: `crates/server/tests/database/schema.sql`, as
  its migrations leave it, and `Old_setup/export.sql`, of a hotel that has run for years. A query uses only
  what both have. `test-db.sh` runs the tests over each.
- **Never edit `tests/golden/` by hand.** Those are the emulator's own answers. If one disagrees with the
  Rust, the Rust is wrong.
- **Rooms are owned, not shared.** No `Arc<Room>`, no locks: send a `Command`.
- **Nothing on the hotel's thread or in a room may wait for the database.** Ask through `Desk`.
- **No panics or lossy casts in library code.** `unwrap`, `expect`, `x[i]`, `/` on integers and narrowing
  `as` are denied by clippy. Use `get()`, slice patterns and `try_from`. If a lint has to go, use
  `#[expect(lint, reason = "...")]` on the one item, never crate-wide.
- Public items need doc comments, and a broken doc link fails CI.
- A finished feature updates the test counts and status in `README.md`, `docs/ARCHITECTURE.md` and
  `docs/STATUS.md`.

## Habits

- Doc comments and commits are plain sentences saying what something does and why. Commit titles are
  imperative, without prefixes: "Let bots stroll, serve and tell who has called".
- Commits carry the owner's name as author and Claude as co-author. In a fresh clone, first run
  `git config author.name DuckieTM` and `git config author.email` with the address of their own latest upload
  in `git log`; the committer stays as it is, for the signature.
- Tests are named as statements: `a_long_stall_realigns_in_one_step`.
- When something tricky is solved, add what was learnt to `docs/LESSONS.md`.
- When work spans sessions, rewrite `docs/HANDOVER.md` before stopping.
