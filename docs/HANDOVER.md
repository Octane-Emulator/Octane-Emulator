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

The list of effects somebody has, and putting one on (`effect/closet.rs` in `server`), and before that riding (`room/pet/riding.rs`) and the fences that horses jump over (`room/fence.rs`), and before that what horses wear (`room/pet/attire.rs`), and before that tents and furniture that talks (`room/chat/furniture.rs`), and before that plants that people water (`room/plants.rs`), and before that screens with videos of YouTube (`room/screens/` and `video/` in `server`), and before that the jukebox and its discs (`room/music/` and `music/` in `server`), and before that giving furniture another colour (`room/colouring.rs`), spaces that people rent (`room/letting.rs`) and mystery boxes and mystery trophies (`room/mystery.rs`). All of it is read from the Java and tested, not compared with the emulator's own
classes, and not tried with a real client.

Before that furniture that does something with people: traps, slopes, equipment to work out on, tiles that give an effect, ways out,
puzzle boxes and cannons (`room/snares.rs` and `room/heavy.rs`). Read from the Java and tested, not compared with the
emulator's own classes, and not tried with a real client.

Before that furniture that goes by its neighbours or has a trick of its own: water and what floats on it, totems, fireworks, pyramids,
the stone for vikings, and boxes with an effect ("Furniture" in ARCHITECTURE.md). The edges of water and all of what totems
do was compared with the emulator's own classes; the rest was read from the Java and tested. None of it was tried with a
real client.

Before that boxes with a pet in them, and how rare seeds are ("Furniture" in ARCHITECTURE.md). Which furniture is such a box, what is
told of it and what a seed shows was compared with the emulator's own classes; naming the pet and what comes out of the
box was read from the Java and tested. None of it was tried with a real client.

Before that clothing that comes as furniture and goes into a wardrobe ("Furniture" in ARCHITECTURE.md). What is told of it, and what
the list of it gets from the furniture, was compared with the emulator's own classes; the rest was read from the Java and
tested. None of it was tried with a real client.

Before that things that people strike until they break, with what `items_crackable` says is in them ("Furniture" in ARCHITECTURE.md). What
is told of them, and how that table is read, was compared with the emulator's own classes; the rest was read from the
Java and tested. None of it was tried with a real client. The achievements for it wait for achievements.

Before that rollers, the switch for how fast they go, and `:setspeed` ("Furniture" in ARCHITECTURE.md). One turn in each of 1500 rooms
made up at random was compared with the emulator's own class, packets and places alike: all agree but one, which the emulator
leaves to chance (see the table there); the switch, stepping on things
afterwards and saving were read from the Java and tested. None of it was tried with a real client. Of furniture, what single pieces do
is next.

Before that furniture that shows what people put there (mannequins, love locks, the colour or picture behind a room and so on), and
furniture that decides something for the room: switches, and areas in which nobody is heard, others may build or things are
hidden ("Furniture" in ARCHITECTURE.md). With it, putting away what one holds and giving it to somebody. What is told of all that was
compared with the emulator's own classes, the rest was read from the Java and tested. None of it was tried with a real
client.

Before that the height people build at, walking under what is put down, tiles that are set to a height, putting something exactly somewhere, and
what is rented: that it runs out, what it costs to keep it, and paying for that ("Furniture" in ARCHITECTURE.md). What is told of
them was compared with the emulator's own classes, the rest was read from the Java and tested. None of it was tried with a real
client.

Before that notes on the walls: sticking, writing, reading and tearing them off, the pole at which visitors leave one, and `:multi` ("Furniture"
in ARCHITECTURE.md). What is told of them was compared with the emulator's own classes, the rest was read from the Java
and tested. None of it was tried with a real client. The achievements for leaving and getting notes wait for achievements.

Before that hoppers: the plain one, the one for the club and the one for a costume, within a room and to another ("Furniture" in
ARCHITECTURE.md). Read from the Java and tested, not run beside it, and not tried with a real client. The achievement for using
one in costume waits for achievements.

Before that gates that only open for the club, for a group or for who wears a costume, the tile for the club, and furniture of a
group: it shows its badge and colours, and is sold to its members ("Furniture" in ARCHITECTURE.md). What is told of it was
compared with the emulator's own classes; walking through gates was read from the Java. None of it was tried with a real
client.

Before that two lines of work were joined, which had gone on side by side: what is around the rooms, with the furniture
that people use, and wired.

Of the first: teleporters: booths, tiles and arrows, within a room and to another, and having two lead to each other
("Furniture" in ARCHITECTURE.md). Read from the Java and tested, not run beside it, and not tried with a real client. Before that dimmers, with the wired box that switches them ("Furniture" in ARCHITECTURE.md). Before that
the rest of the client's own page: a mailed link for a forgotten password, another password, name or address for mail,
and Turnstile ("Logging in on a web page" in ARCHITECTURE.md). Before that logging in there and making an account.
Before that furniture that people use or step on: dice, colour wheels, machines, switches, plates, effect tiles and one-way
gates ("Furniture" in ARCHITECTURE.md). It was read from the Java and tested, not run beside it. Before that
housekeeping: the staff's own window in the client, closing for maintenance, and `:maintenance` ("The staff's own
window" in ARCHITECTURE.md). Before that the moderation tool: calls for help, what is done to people, and what moderators look up ("Looking after the
hotel" in ARCHITECTURE.md). Before that groups, with asking others to join, the window that lists them, and forums ("Groups"), rooms that are sold with
what is in them, deals, gifts, vouchers and the club with its gifts and payday, the shop and buying in it, trading, money, and friends
with what they write to each other.

Of the second: selectors, the filters beside them, the condition that counts what they find, and signals ("Wired" in
ARCHITECTURE.md). Before that furniture that wired moves in groups, in a curve or as if it were thrown.

A box can name a variable already (`furniture/wired/variable/`), but variables are worth nothing yet. Where a
curve, a throw or a filter goes by one, it goes as if the variable were not there. The two selectors that go by
one are still to come.

A selector for gestures finds whoever sits, stands, lies, sleeps, dances or shows a sign. Waving, kissing and
laughing have to be remembered in `Visitor::lately` once the hotel reads the requests for them.

## In progress

Wired, a block at a time and each in a pull request of its own. The next is whatever moves people. After it
variables and links (furniture falls once there are variables), bots, games and scores,
rewards and chests, and the creator tools.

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
