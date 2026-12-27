# Handover

Where the work stands, for whoever goes on with it. Rewrite this file rather than adding to it: git keeps
the old ones. Decisions that last belong in [ARCHITECTURE.md](ARCHITECTURE.md), not here.

**Last updated:** 2026-12-27

## The goal

A port of the whole Java emulator, one subject at a time, each finished and checked against the emulator
before the next. [STATUS.md](STATUS.md) says how far that is, and is
brought up to date with every piece of work. [PORTING.md](PORTING.md) counts it, and is written by a script:

```bash
python3 .claude/skills/port-feature/coverage.py <Polaris-Emulator checkout> > docs/PORTING.md
```

The reference is the emulator's `dev` at `7dcb420`. The golden files were made at `3b10d6a3`; "Fidelity
discipline" in ARCHITECTURE.md says how it was seen that they hold.

## Done last

Wired that does something with people: pushing and turning them, holding them, having them sit, lie down, hurry
or walk somewhere, and taking them and furniture to each other ("Wired" in ARCHITECTURE.md), with the conditions
that ask how somebody is. Before that selectors, filters and signals.

Whether people have slid all the way is told apart from where they are: `Unit::shift` puts them there, and
`Unit::report` says nothing of it until the pulse they were to keep still for is over. Whatever moves people next
has to go through `pushing.rs` for that.

A box can name a variable already (`furniture/wired/variable/`), but variables are worth nothing yet. Where a
curve, a throw or a filter goes by one, it goes as if the variable were not there. The two selectors that go by
one are still to come.

A selector for gestures finds whoever sits, stands, lies, sleeps, dances or shows a sign. Waving, kissing and
laughing have to be remembered in `Visitor::lately` once the hotel reads the requests for them.

## In progress

Wired, a block at a time and each in a pull request of its own. The next is variables and
links (furniture falls once there are variables). After them bots, games and scores, rewards and chests, and the
creator tools.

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
