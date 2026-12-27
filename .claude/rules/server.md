---
paths:
  - "crates/server/**/*.rs"
---

# The hotel

- Five kinds of thread, each owning its state and only sending messages: network tasks, the hotel's
  thread, the desk's clerks, the studio that reads drawings, the rooms' workers.
  The diagram is in `crates/server/src/lib.rs`.
- The hotel's thread never queries. It hands a question to `Desk`, and the answer arrives in its queue,
  by when the client may have left or asked for something else: check that it is still wanted.
- Furniture, bots and pets are in exactly one place: an inventory, on the way, or a room. Take the thing
  out of the inventory when the request comes, and give it back if the room refuses or closes.
- The crate is laid out by subject. A new subject is a new folder with its data, `packet.rs` and `table.rs`.
- Tests: `tests/hotel/` runs a whole hotel with real connections over `memory.rs`, `tests/fidelity/`
  checks bytes against golden files, `tests/database/` needs MariaDB. Use `sample.rs` for ordinary
  people, rooms and things.
