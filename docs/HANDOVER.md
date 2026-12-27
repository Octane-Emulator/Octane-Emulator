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

Teleporters: booths, tiles and arrows, within a room and to another, and having two lead to each other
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

## In progress

Files with the emulator's answers that are made and agree, and that somebody who may still has to put in
`crates/server/tests/golden/`. Then the `#[ignore]`s in the test of the same name go, and it takes the file with
`include_str!`, as `settings.rs` does. Until then the variable holds the test to a file anywhere:

- `door.txt`: `POLARIS_DOOR_GOLDEN=<file> cargo test -p polaris-server --test fidelity -- --ignored`
- `friends.txt`: the same with `POLARIS_FRIENDS_GOLDEN`. It holds what is written to friends as well.
- `money.txt`: the same with `POLARIS_MONEY_GOLDEN`.
- `trade.txt`: the same with `POLARIS_TRADE_GOLDEN`.
- `buy.txt`: the same with `POLARIS_BUY_GOLDEN`.
- `club.txt`: the same with `POLARIS_CLUB_GOLDEN`. It holds what is told of vouchers as well.
- `bundles.txt`: the same with `POLARIS_BUNDLES_GOLDEN`.
- `deals.txt`: the same with `POLARIS_DEALS_GOLDEN`.
- `forums.txt`: `POLARIS_FORUMS_GOLDEN`, with `--test hotel everybody_is_answered -- --ignored`.
- `gifts.txt`: the same with `POLARIS_GIFTS_GOLDEN`.
- `guilds.txt`: the same with `POLARIS_GUILDS_GOLDEN`. It holds invitations as well, and
  `--test hotel groups_are_listed -- --ignored` reads the lists of groups in it.
- `house.txt`: the same with `POLARIS_HOUSE_GOLDEN`. It is what the staff's own window is told.
- `watch.txt`: the same with `POLARIS_WATCH_GOLDEN`. It is what moderators are told.
- `shop.txt`: `POLARIS_SHOP_GOLDEN`, and it is a database test: `--test database a_shop_is -- --ignored`.

## Next, as proposed

1. The rest of furniture (gates and tiles that only let some people through first, then hoppers and
   stickies) and of wired, which is the largest by far, and then games.
2. What is left: quests, achievements, camera, marketplace, crafting and so on.

## Watch out for

The emulator lists rooms from what it has in memory. Where that shows, see the navigator's table in
ARCHITECTURE.md.

The hotel this is tried out on has the older structure in `Old_setup/export.sql`. Every query has to work over
that one too; `test-db.sh` sees to it.
