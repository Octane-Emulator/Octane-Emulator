# Handover

Where the work stands, for whoever goes on with it. Rewrite this file rather than adding to it: git keeps
the old ones. Decisions that last belong in [ARCHITECTURE.md](ARCHITECTURE.md), not here.

**Last updated:** 2026-12-27, at `70dae16`

## Done last

- The first 41 wired boxes (`47926b7`).
- The hotel's own tables and the import from an old hotel (`70dae16`). They are tested, and **the server does
  not use them yet**: it still reads and writes the emulator's.

## In progress

Nothing.

## Next

Not decided. What is missing is listed under "Not here yet" in each section of ARCHITECTURE.md. The larger
pieces are the rest of wired (moving furniture, selectors, signals, variables), the shop and money, the
navigator, guilds (`badge` can draw theirs but is not joined to the hotel), TLS, and moving the server over
to its own tables, for which the website has to move too.

## Watch out for

Nothing beyond what `CLAUDE.md` says.
