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

The reference is the emulator's `dev` at `7dcb420`. The golden files were made at `3b10d6a3`; "Fidelity
discipline" in ARCHITECTURE.md says how it was seen that they hold.

## Done last

The wired that moves furniture: putting it back as it was, moving and turning it, chasing, fleeing, going back
and forth and being put beside something, with the trigger for running into people and the two extras for how
things slide ("Wired" in ARCHITECTURE.md). Before that rights, kicks, bans and mutes in a room.

## In progress

Wired, a block at a time and each in a pull request of its own. The next is what goes along with furniture:
people carried by it, things that fall, curve and are thrown, moving by heights, by distances and in groups,
and which ways each piece can face. After it selectors and signals, whatever moves people, variables and links,
bots, games and scores, rewards and chests, and the creator tools.

`tests/fidelity/moves.rs` lists three rooms that end otherwise than in the emulator. The first of them, room 6,
is to come off that list with the people who are carried; the test says so by failing.

## Next, as proposed

1. The rest of rooms: the doorbell and the queue.
2. Friends and messages.
3. Money, the shop and trading. Everything that pays out waits for this.
4. Guilds and their forums (`badge` can draw theirs already).
5. Moderation and housekeeping.
6. The rest of furniture, and then games.
7. What is left: quests, achievements, camera, marketplace, crafting and so on.

## Watch out for

The emulator lists rooms from what it has in memory. Where that shows, see the navigator's table in
ARCHITECTURE.md.

The hotel this is tried out on has the older structure in `Old_setup/export.sql`. Every query has to work over
that one too; `test-db.sh` sees to it.
