# Handover

Where the work stands, for whoever goes on with it. Rewrite this file rather than adding to it: git keeps
the old ones. Decisions that last belong in [ARCHITECTURE.md](ARCHITECTURE.md), not here.

**Last updated:** 2026-12-27

## The goal

A port of the whole Java emulator, one subject at a time, each finished and checked against the emulator
before the next. [PORTING.md](PORTING.md) counts how far that is. It is written by a script:

```bash
python3 .claude/skills/port-feature/coverage.py <Polaris-Emulator checkout> > docs/PORTING.md
```

The reference is the emulator's `dev` at `3b10d6a3`, which is what every golden file comes from.

## Done last

The first part of rooms: making and deleting them, the category asked for afterwards, calling one home,
favourites and likes. See "Having rooms" in ARCHITECTURE.md.

## In progress

`crates/server/tests/golden/estate.txt`, the emulator's answers for new rooms, is still to be added by hand.
Until then its test in `tests/fidelity/estate.rs` is ignored; `POLARIS_ESTATE_GOLDEN` can name the file. Once
it is there, take the `#[ignore]` off and use `include_str!` as the others do.

## Next, as proposed

1. The rest of rooms: their settings; then rights, kicks, bans and mutes; then the doorbell and the queue.
2. Friends and messages.
3. Money, the shop and trading. Everything that pays out waits for this.
4. Guilds and their forums (`badge` can draw theirs already).
5. Moderation and housekeeping.
6. The rest of furniture and wired, which is the largest by far, and then games.
7. What is left: quests, achievements, camera, marketplace, crafting and so on.

## Watch out for

The emulator lists rooms from what it has in memory. Where that shows, see the navigator's table in
ARCHITECTURE.md.

The hotel this is tried out on has the older structure in `Old_setup/export.sql`. Every query has to work over
that one too; `test-db.sh` sees to it.
