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

The variables that boxes make ("Wired" in ARCHITECTURE.md): giving, taking, changing, asking for and waiting
for them, those that are for good over the closing of a room, and the list of them for the client's editor. Before
that whatever moves people, and selectors, filters and signals.

A variable is changed only through `room/wired/variables/changes.rs`, which writes it down, has the triggers go
off and lets the box show it. A trigger for variables goes off in the middle of the effect, so whatever loops over
targets there must not hold on to anything of the room.

Boxes can name the variables that are there by themselves (`Variable::BuiltIn`), but these are worth nothing yet.
They come next: `reading.rs` is where they are to be read, and `changes.rs` where they are to be set. Where a curve,
a throw or a filter goes by a variable, it still goes as if that were not there.

`order.rs` has the rules for effects that wait for others beside them, but for those about scores, clocks and
scenes, whose boxes are not here yet.

A selector for gestures finds whoever sits, stands, lies, sleeps, dances or shows a sign. Waving, kissing and
laughing have to be remembered in `Visitor::lately` once the hotel reads the requests for them.

## In progress

Wired, a block at a time and each in a pull request of its own. The next is the variables that are there by
themselves, with the two selectors and two filters that go by a variable, amounts that do, and furniture that
falls. Then links and variables with texts and levels. After them bots, games and scores, rewards and chests, and
the creator tools, with lists and tables of numbers.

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
