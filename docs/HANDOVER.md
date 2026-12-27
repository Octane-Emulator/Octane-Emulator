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

The navigator: its tabs, categories, text search, saved searches, window, "take me somewhere" and
`:update_navigator`. It also writes down how many people are in each room.

## In progress

`crates/server/tests/golden/navigator.txt` has to be added by hand. It was written by the emulator's own
handlers, and all 848 answers in it were reproduced, but `.claude/settings.json` keeps Claude from writing
in that folder. Once it is there, take `#[ignore]` off
`the_navigator_shows_and_finds_what_it_does_there` in `tests/fidelity/navigator.rs`. Until then, run it with:

```bash
POLARIS_NAVIGATOR_GOLDEN=<file> cargo test -p polaris-server --test fidelity navigator -- --ignored
```

## Next, as proposed

1. Rooms: making, deleting and setting them up, rights, bans, likes, favourites, doorbell and queue.
2. Friends and messages.
3. Money, the shop and trading. Everything that pays out waits for this.
4. Guilds and their forums (`badge` can draw theirs already).
5. Moderation and housekeeping.
6. The rest of furniture and wired, which is the largest by far, and then games.
7. What is left: quests, achievements, camera, marketplace, crafting and so on.

## Watch out for

The emulator lists rooms from what it has in memory. Where that shows, see the navigator's table in
ARCHITECTURE.md.
