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

The rest of furniture that stands on its own. What each piece does and where it differs is in "Furniture" and "Pets" of
ARCHITECTURE.md; the last pieces, latest first:

- the effects somebody has, and wearing one (`effect/closet.rs` in `server`)
- riding (`room/pet/riding.rs`), the fences that horses jump over (`room/fence.rs`) and what horses wear (`room/pet/attire.rs`)
- tents and furniture that talks, plants to water, screens with videos, the jukebox
- furniture in any colour, spaces to rent, mystery boxes

All of these were read from the Java and tested, not compared with the emulator's own classes. Nothing of furniture was tried
with a real client. How each earlier piece was checked is in the older versions of this file and in the commits.

What went wrong on the way, and what to do instead, is in [LESSONS.md](LESSONS.md).

Beside that, the variables that boxes make ("Wired" in ARCHITECTURE.md): giving, taking, changing, asking for and waiting
for them, those that are for good over the closing of a room, and the list of them for the client's editor. Before that
whatever moves people, and selectors, filters and signals.

## Known of wired

Whether people have slid all the way is told apart from where they are: `Unit::shift` puts them there, and
`Unit::report` says nothing of it until the pulse they were to keep still for is over. Whatever moves people next
has to go through `pushing.rs` for that.

Clients hear where people have stepped at the end of a cycle: `take_turns` says who, and `Room::tell_of_steps` where. Whoever
is told of otherwise by then has to be taken off that list, as those are whom a roller takes along.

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

Files with the emulator's answers that are made and agree, and that somebody who may still has to put in
`crates/server/tests/golden/` (`details.txt`, `ruling.txt`, `rollers.txt`, `cracks.txt`, `parcels.txt` and `neighbours.txt` in `crates/game/tests/golden/`). Then the `#[ignore]`s in the test of the same name go, and it takes the file with
`include_str!`, as `settings.rs` does. Until then the variable holds the test to a file anywhere:

- `details.txt`, `ruling.txt`, `rollers.txt` and `cracks.txt`: `POLARIS_CRACKS_GOLDEN=<file> POLARIS_DETAILS_GOLDEN=<file> POLARIS_RULING_GOLDEN=<file> POLARIS_ROLLERS_GOLDEN=<file> cargo test -p polaris-game --test suite -- --ignored`
- `parcels.txt`: the same with `POLARIS_PARCELS_GOLDEN`.
- `neighbours.txt`: the same with `POLARIS_NEIGHBOURS_GOLDEN`.
- `door.txt`: `POLARIS_DOOR_GOLDEN=<file> cargo test -p polaris-server --test fidelity -- --ignored`
- `friends.txt`: the same with `POLARIS_FRIENDS_GOLDEN`. It holds what is written to friends as well.
- `clothes.txt`: the same with `POLARIS_CLOTHES_GOLDEN`.
- `money.txt`: the same with `POLARIS_MONEY_GOLDEN`.
- `notes.txt`: the same with `POLARIS_NOTES_GOLDEN`.
- `trade.txt`: the same with `POLARIS_TRADE_GOLDEN`.
- `building.txt`: the same with `POLARIS_BUILDING_GOLDEN`. It holds what it costs to rent as well.
- `buy.txt`: the same with `POLARIS_BUY_GOLDEN`.
- `club.txt`: the same with `POLARIS_CLUB_GOLDEN`. It holds what is told of vouchers as well.
- `bundles.txt`: the same with `POLARIS_BUNDLES_GOLDEN`.
- `deals.txt`: the same with `POLARIS_DEALS_GOLDEN`.
- `forums.txt`: `POLARIS_FORUMS_GOLDEN`, with `--test hotel everybody_is_answered -- --ignored`.
- `gates.txt`: the same with `POLARIS_GATES_GOLDEN`.
- `gifts.txt`: the same with `POLARIS_GIFTS_GOLDEN`.
- `guilds.txt`: the same with `POLARIS_GUILDS_GOLDEN`. It holds invitations as well, and
  `--test hotel groups_are_listed -- --ignored` reads the lists of groups in it.
- `house.txt`: the same with `POLARIS_HOUSE_GOLDEN`. It is what the staff's own window is told.
- `watch.txt`: the same with `POLARIS_WATCH_GOLDEN`. It is what moderators are told.
- `shop.txt`: `POLARIS_SHOP_GOLDEN`, and it is a database test: `--test database a_shop_is -- --ignored`.

## Next, as proposed

1. The rest of wired, as above.
2. Games, with the furniture that belongs to them. What else is left of furniture waits for another subject: seeds for monster
   plants, chests and the key to press for wired, emeralds for collectibles, statues with a promise for achievements, and
   checking sold clothing for changing one's looks.
3. What is left: quests, achievements, camera, marketplace, crafting and so on.

## Watch out for

The emulator lists rooms from what it has in memory. Where that shows, see the navigator's table in
ARCHITECTURE.md.

The hotel this is tried out on has the older structure in `Old_setup/export.sql`. Every query has to work over
that one too; `test-db.sh` sees to it.
