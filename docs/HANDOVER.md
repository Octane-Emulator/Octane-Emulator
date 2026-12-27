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

What the rooms of one owner share ("Wired" in ARCHITECTURE.md): variables of one room that are used in others, what lies with
them and goes along, and texts that hold in all of a room or come from another. Before that Links, messages that have things
written into them, and variables with levels, times and names.

A room that is open knows all it needs of others by itself. `Entry::Declared` says what it offers and needs, `Entry::Shared` what
becomes of a shared variable, and `Command::Borrow`, `NoteOffer` and `HearOf` tell it of others. A box whose form needs what is in
other rooms is another `asks_around` in `room/wired/setting.rs`; rewards and chests have such boxes.

What goes from one room to another goes by the hotel: the room enters it in its ledger (`Entry::Sent`), `hotel/links.rs` says
where it comes out, and the other room is told (`Command::Deliver`).

Whatever takes a Link out of a room, or changes who has rights in one, has to have `hotel/links.rs` look at the networks again.
Trading and giving furniture away will, once they are here.

An effect goes off once for the same `Errand`, which says where and when it all began. What comes from another room brings its own
along.

What is worked out of a variable is one as well, with a number of its own (`PartId`). Whatever takes a variable by its number
has to go through `variables/known.rs`, which knows both, and not ask `values` itself: those only hold what a box has made.

An extra that writes something into messages is another `Written`, and is filled in by `room/wired/variables/wording.rs`. Those for
lists are not here yet.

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

Wired, a block at a time and each in a pull request of its own. The next is lists and tables of numbers, and variables that
stand for others or are drawn beside who has them. After them bots, games and scores, rewards and chests, and the creator
tools.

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

A few of the tests over real connections go by the clock, such as `commands::people_are_shown_out`,
`commands::those_who_run_the_hotel_are_read` and `regime::whoever_is_banned_is_gone_and_stays_out_until_they_are_let_in`.
On a machine that has far too much to do they fail now and then. They ought to wait for what they are about instead.
