---
paths:
  - "crates/game/**/*.rs"
  - "crates/runtime/**/*.rs"
---

# Rooms

- Synchronous code only: a room cycles every 500 ms on a worker it shares with other rooms. No I/O, no
  waiting, no `async`.
- A room is reached with a `Command`, answers through the `Client` trait, and reports whatever must
  outlive it through `Ledger::enter`, which must not wait either.
- `game` knows nothing of sockets, SQL or the hotel's texts. If a room needs a text or a lookup, the
  server passes it in, or sends a `Question` closure.
- Commands name a `VisitId`, not a user, so that a replaced connection cannot act on a newer visit.
- Randomness comes from the room's seeded `chance`, so that tests know what is coming.
- Anything iterated where order can be seen by a client needs a fixed order. Do not iterate a `HashMap`.
- Heights are `f64` on purpose, as in the emulator. Do not change them to fixed point.
- Tests are in `tests/suite/`, one binary. `room/stage.rs` there sets up a room with listening clients.
