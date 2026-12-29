---
name: port-feature
description: Step-by-step way to port a feature or packet of the Java Polaris emulator to Octane-Emulator, from reading the Java to golden tests and docs. Use when asked to add, port or finish hotel behaviour such as a packet, command, wired box, or anything listed as "Not here yet".
---

# Port a feature

1. **Read what is known.** How far the port is: `docs/PORTING.md`, which `coverage.py` beside this file
   writes; run it again when a subject is done. The subject's section in `docs/ARCHITECTURE.md`, above all its "Not here yet",
   and `docs/LESSONS.md`.
2. **Read the Java.** The reference is the `dev` branch of `duckietm/Polaris-Emulator`; `main` is behind it.
   If it is not at hand, ask for it. Do not port from memory of other Habbo emulators: they differ.
   Note the headers, the order and width of every field, the checks and their order, limits, and SQL.
3. **For anything large, write a spec first.** Copy [spec-template.md](spec-template.md) to
   `docs/specs/<feature>.md` and agree on it before building. When the feature is done, move what lasts
   into `docs/ARCHITECTURE.md` and delete the spec.
4. **Get golden answers** from the emulator's own classes, as "Fidelity discipline" in
   `docs/ARCHITECTURE.md` describes. If that is not possible, say so: the feature is then unverified.
5. **Build from the inside out**, with tests at each step:
   1. `crates/game`: the behaviour, its `Command`, its packets, a `Ledger` entry if it must be saved
   2. `crates/server/src/<subject>/`: data, `packet.rs`, `table.rs`
   3. `Store`: the trait, `store/mysql.rs`, and `tests/hotel/memory.rs`
   4. `session/request.rs`: the header and how it is read
   5. `hotel/<subject>.rs`: what comes of it, permissions included
6. **Test** in `game/tests/suite/` (behaviour), `tests/fidelity/` (bytes), `server/tests/hotel/` (over a
   real connection), and `server/tests/database/` (SQL).
7. **Write down** each deliberate difference in the subject's table, and what is left in "Not here yet".
8. Run the `check` skill.
