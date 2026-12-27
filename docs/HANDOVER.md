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

Messages that have things written into them, what is said and taken apart, and variables with levels, times and names
("Wired" in ARCHITECTURE.md): seven extras, all about texts and what is worked out of a variable. Before that what there
is to know of everything without a box having made a variable of it, and furniture that falls.

What is worked out of a variable is one as well, with a number of its own (`PartId`). Whatever takes a variable by its number
has to go through `variables/known.rs`, which knows both, and not ask `values` itself: those only hold what a box has made.

An extra that writes something into messages is another `Written`, and is filled in by `room/wired/variables/wording.rs`. Those that
hold in all of a room, and those for lists, are not here yet.

`furniture/wired/variable/built_in.rs` says what there is and what can be done with it, and `room/wired/variables/facts/`
what it is worth. Something new the hotel comes to have, such as teams or trades, is read there, and its row is on the
list already.

Clients are told of one thing that happens at a time, and only once all of it is done: whatever wired does goes through
`news.rs`. An effect that waits alone is the exception (`tell_at_once`), so anything new that tells clients something has
to call that as well.

A variable that a box makes is changed only through `room/wired/variables/changes.rs`, which writes it down, has the
triggers go off and lets the box show it. A trigger for variables goes off in the middle of the effect, so whatever
loops over targets there must not hold on to anything of the room.

`order.rs` has the rules for effects that wait for others beside them, but for those about scores, clocks and
scenes, whose boxes are not here yet.

A selector for gestures finds whoever sits, stands, lies, sleeps, dances or shows a sign. Waving, kissing and
laughing have to be remembered in `Visitor::lately` once the hotel reads the requests for them.

## In progress

Wired, a block at a time and each in a pull request of its own. The next are links and what several rooms share: names in
messages that hold in all of a room, variables that stand for others, and extras for more than their own stack. After them
bots, games and scores, rewards and chests, and the creator tools, with lists and tables of numbers.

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
