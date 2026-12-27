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

Rights, kicks, bans and mutes in a room ("Who may do what in a room" in ARCHITECTURE.md). Before that making
and deleting rooms, favourites and likes, and the window with their settings.

## In progress

The emulator's answers for rights, kicks, bans and mutes are made and agree, but `regime.txt` still has to be
put in `crates/server/tests/golden/` by somebody who may. Then take the two `#[ignore]`s out of
`crates/server/tests/fidelity/regime.rs` and have it `include_str!` the file, as `settings.rs` beside it does.
Until then `POLARIS_REGIME_GOLDEN=<file> cargo test -p polaris-server --test fidelity -- --ignored` holds to it.

## Next, as proposed

1. The rest of rooms: the doorbell and the queue.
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
