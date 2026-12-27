---
paths:
  - "crates/protocol/**/*.rs"
  - "crates/net/**/*.rs"
  - "crates/session/**/*.rs"
  - "crates/**/packet.rs"
  - "crates/server/src/session/request.rs"
---

# Packets and connections

- Everything read from a client is hostile. A short or malformed packet is an `Err`, never a panic and
  never a default filled in.
- Header numbers are named `const`s at the top of the file that uses them, and come from the emulator's
  `Incoming.java` / `Outgoing.java`. Never guess one.
- Outgoing packets are functions returning `Result<Packet, WriteError>`: `PacketWriter::new(HEADER)`,
  writes in the emulator's order, then `Packet::seal`. Document `# Errors`.
- `write_bool` is one byte and `write_bool_as_i32` is four. The emulator uses both, so check which.
- Strings are a `u16` byte count and UTF-8. Doubles are big-endian raw bits.
- Rate limits, keepalive and login checks have known off-by-ones that are kept on purpose and documented
  at the field. Do not correct them.
- `protocol` and `session` have no sockets, clock or database in them. Keep decisions pure and pass time in.
- `async` stops at the public surface of `net`.
- A new packet needs a `fidelity` test against a golden file.
