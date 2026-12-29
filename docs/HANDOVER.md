# Handover

Where the work stands, for whoever goes on with it. Rewrite this file rather than adding to it: git keeps
the old ones. Decisions that last belong in [ARCHITECTURE.md](ARCHITECTURE.md), not here.

**Last updated:** 2026-12-29

## The goal

A port of the whole Java emulator, one subject at a time, each finished and checked against the emulator
before the next. [STATUS.md](STATUS.md) says how far that is, and is
brought up to date with every piece of work. [PORTING.md](PORTING.md) counts it, and is written by a script:

```bash
python3 .claude/skills/port-feature/coverage.py <Polaris-Emulator checkout> > docs/PORTING.md
```

The reference is the emulator's `dev` at `404e846`. The golden files were made at `3b10d6a3`; "Fidelity
discipline" in ARCHITECTURE.md says how it was seen that they hold.

## Done last

Furniture that dresses whoever walks onto it, steps wired does not hear of, encrypted connections to the database, the settings of wired from their own table, the emulator's console commands, and figure data from the web.

Before that pictures of the badges of groups for a website (`guild/painter.rs`), how many packets a client may send, and reports of dice that are none and badges that somebody does not have.

Before that clothes that are made over by the client's pattern, and clothing that is unlocked as it is bought (`looks/pattern.rs`, `shop/till.rs`).

Before that small settings: what somebody is greeted with, the older window, rooms without a clock, the door of public rooms, two jokes, and the first three searches. What was "Not here yet" in `ARCHITECTURE.md` and is here by now is gone from there.

Frank (`room/bot/escort.rs` in `game`, `bot/manners.rs` in `server`).

Before that treasure hunts (`crates/server/src/treasure/`).

Before that coming back after the line has dropped (`crates/server/src/returning/`).

Before that the page about how the hotel is doing (`crates/server/src/gauges/`).

Before that pictures that people put on their profiles (`crates/server/src/likeness/`, `crates/photo/src/strip.rs`), with `:profileimage` and their removal in the staff's window.

Before that badges that people draw (`crates/server/src/emblem/`) and who has the most of all (`crates/server/src/standing/`). `reception/guard.rs` tells other pages who asks.

Before that the website's orders over HTTP (`crates/server/src/website/`), and `crates/server/src/pages.rs`, where whoever answers another page is added.

Before that requests that are encrypted one by one, and files that are (`crates/server/src/whisper/`).

Before that encrypted connections: TLS of its own (`crates/net/src/wire.rs`), and a key agreed on with the client (`crates/net/src/cipher.rs`), with `GET /api/auth/server-key`.

Before that trying a room out as a visitor (`crates/game/src/room/trying.rs`), picking several things up at once (10017), and who may pick up what is somebody else's, which was too narrow here: only the
owner could.

Before that changing furniture from within the hotel (`gamedata/`, `refit/`, `session/refit.rs`, `hotel/refit.rs`); "Changing furniture from within it" in ARCHITECTURE.md says
how it works. The client's file is also noticed when somebody changes it by hand.

Before that changing the shop from within it (`studio/`, `session/studio.rs`, `hotel/studio.rs`, `shop/reshelving.rs`); "Changing the shop from within it" in
ARCHITECTURE.md says how it works. Replaying the emulator's shop beside this one also showed that `@n` in the contents of an offer of the builders' club means an offer
of the ordinary shop, which was wrong here.

Before that three packets at the login that were missing: the commands a client offers whoever types a colon (4050), whether it is the first time that day (793), and
whether the account is locked for safety (1243). They were read from the Java and tested, not recorded.

Before that the builders' club (`lending/`, `hotel/lending.rs`, `room/lending.rs` in `game`); see its section in ARCHITECTURE.md.

Before that `:perm`, and permissions somebody has of their own (`permission/`, `hotel/permissions.rs`).

Before that what staff type to look otherwise, lead others and copy rooms (`hotel/command/disguising.rs`, `copying.rs`), and to give badges, ranks and presents (`bestowing.rs`).

Before that monster plants and the rest of this list. Monster plants, nests to breed in and pets that retire (`room/pet/` in `game`, `pet/nursery.rs` and `hotel/nursery.rs` in `server`), guides and guardians (`guide/`), competitions between rooms (`contest/`), making songs (`composer/`), the hub of games (`arcade/`), videos in a room (`cinema/`), translations (`translation/`), raids on rooms (`raid/`), the small windows (`sundry/`), the window for earnings (`earnings/`), the calendar (`calendar/`), the lists of older clients (`navigator/older.rs`), the front of the hotel (`front/`) and goals for everybody (`goal/`), naming people in chat (`mention/`), habbicons (`habbicon/`), throwing things away, what there is for people who are new (`newcomer/`), taking another name (`naming/`), the window about somebody, blocking and preferences (`profile/`), texts and icons beside names (`finery/`), looks, mottos and wardrobes (`looks/`), and badges somebody has and wears (`insignia/`).

Before that the floor plan editor (`room/drawing.rs`, `room/redrawing.rs` in both crates, `hotel/drawing.rs`).

Before that the words of a room and one's own, and picks of the staff (`chat/words.rs`, `hotel/words.rs`); see "Chat" in ARCHITECTURE.md.

Before that dancing, waving, signs, votes and respect (`room/gesture.rs`, `respect/`, `hotel/gestures.rs`). "Dancing, waving, signs and respect" in ARCHITECTURE.md says how they work. Requests about pets moved to `session/pets.rs`.

Before that events in rooms, which the emulator calls promotions (`event/`, `hotel/events.rs`), and `giveroomad`. "Events in rooms" in ARCHITECTURE.md says how they work.

Before that the rest of RCON that needs nothing new: reading things again (`rcon/reading.rs`, `hotel/rcon/reading.rs`), housekeeping (`rcon/errand.rs`, `hotel/housekeeping/site.rs`) and typing commands (`hotel/rcon/telling.rs`). 
Before that rooms and places in a guild that a website gives people (`hotel/rcon/homes.rs`, `room/replica/`).

Before that furniture, presents, pets, bots and collectibles (`rcon/thing.rs`, `hotel/rcon/things.rs`).

Before that what is only theirs: badges, effects, time in a club and ten more (`rcon/gift.rs`, `rcon/bounty.rs`, `hotel/rcon/gifts.rs`).

Before that the first half of RCON (`rcon/`, `hotel/rcon/`). "RCON" in ARCHITECTURE.md says how it works, which orders there are and which are not. The next ones go into `rcon/order.rs` (reading them, and `Order::KEYS`), `hotel/rcon/` (doing them)
and the recording of `rcon.txt`.

Before that the wheel of fortune (`wheel/`, `hotel/wheel.rs`). "The wheel of fortune" in ARCHITECTURE.md says how it works.

Before that polls (`poll/`, `hotel/polls.rs`) and what a whole room is asked (`room/quizzing.rs`). "Polls" in ARCHITECTURE.md says how they work.
Their golden file also showed that two levels of how rare a badge is were the wrong way round (`rarity` in `shop/notice.rs`).

Before that the soundboard (`soundboard/`, `hotel/soundboard.rs`). "The soundboard" in ARCHITECTURE.md says how it works.

Before that collectibles (`collectible/`, `hotel/collectibles.rs`). "Collectibles" in ARCHITECTURE.md says how it works.

Before that the recycler (`recycler/`, `hotel/recycler.rs`). "The recycler" in ARCHITECTURE.md says how it works.

Before that crafting (`craft/`, `hotel/crafting.rs`). "Crafting" in ARCHITECTURE.md says how it works.

Before that wallpaper, floors and landscapes (`hotel/papers.rs`). "Papers" in ARCHITECTURE.md says how it works.

Before that the marketplace (`market/`), with collectibles, private offers and tokens. "The marketplace" in ARCHITECTURE.md says how it works.

Before that the camera (`camera/`), and drawing photos (`crates/photo`, `camera/darkroom.rs`). "The camera" in ARCHITECTURE.md says how it works.

Before that tasks of the day (`task/`) and reward tracks with the window to change them (`track/`). "Tasks of the day and reward tracks" in ARCHITECTURE.md says how it works.
`prize/` gives somebody what they have earned, whatever that is, in the transaction of whoever calls it: the next thing that gives rewards should use it.

Before that quests (`quest/`, `hotel/quests.rs`): campaigns, those of a season and of the day. "Quests" in ARCHITECTURE.md says how it works.
`Hotel::strive(user, goal, now)` is where everything comes together that somebody does, and a room says it by an `Entry::Strove`: whatever is ported
next calls these where the emulator calls `QuestProgressEvents`. The tasks of the day and the tracks
hear of the same goals.

Before that achievements, with what counts for them, citizens and helpers (`talent/`), and promises on statues (`promise/`). "Achievements" in
ARCHITECTURE.md says how it works and what does not count yet. `Hotel::achieve(user, name, step)` counts what somebody has done, and a
room says it by an `Entry::Feat`: whatever is ported next calls these where the emulator calls
`AchievementManager.progressAchievement`. The boxes of wired that give achievements are for whoever does wired.

Before that games: clocks, Battle Banzai, Freeze, football and tag (`room/games/` in `game`), and rooms that are woken between their cycles
(`room/timetable.rs`, `Room::due` and `Room::reach` in `runtime`). "Games" in ARCHITECTURE.md says how it works.

Before that the rest of furniture that stands on its own. What each piece does and where it differs is in "Furniture" and "Pets" of
ARCHITECTURE.md; the last pieces, latest first:

- the effects somebody has, and wearing one (`effect/closet.rs` in `server`)
- riding (`room/pet/riding.rs`), the fences that horses jump over (`room/fence.rs`) and what horses wear (`room/pet/attire.rs`)
- tents and furniture that talks, plants to water, screens with videos, the jukebox
- furniture in any colour, spaces to rent, mystery boxes

All of these were read from the Java and tested, not compared with the emulator's own classes. Nothing of furniture was tried
with a real client. How each earlier piece was checked is in the older versions of this file and in the commits.

What went wrong on the way, and what to do instead, is in [LESSONS.md](LESSONS.md).

Beside that, variables that are whole tables ("Wired" in ARCHITECTURE.md): the boxes that make them, those that change, ask for and
mark their rows, and tables in all other boxes for variables. Before that what the rooms of one owner share, Links, messages that have things
written into them, and variables with levels, times and names.

## Known of wired

Whether people have slid all the way is told apart from where they are: `Unit::shift` puts them there, and
`Unit::report` says nothing of it until the pulse they were to keep still for is over. Whatever moves people next
has to go through `pushing.rs` for that.

Whoever wired moves comes to be on something as if they had walked: `arrive` in `pushing.rs` has the furniture react
(`change_footing` in `room/tread.rs`), and a gate send them back. Whatever a new way to move people or furniture does, it
has to do all of that as well; `tests/suite/room/wired/surroundings.rs` is where that is tried.

Clients hear where people have stepped at the end of a cycle: `take_turns` says who, and `Room::tell_of_steps` where. Whoever
is told of otherwise by then has to be taken off that list, as those are whom a roller takes along.

`furniture/wired/variable/built_in.rs` says what there is and what can be done with it, and `room/wired/variables/facts/`
what it is worth. Something new the hotel comes to have, such as teams, is read there, and its row is on the list
already. Trades are here by now, and not read yet.

Clients are told of one thing that happens at a time, and only once all of it is done: whatever wired does goes through
`news.rs`. An effect that waits alone is the exception (`tell_at_once`), so anything new that tells clients something has
to call that as well.

A room that is open knows all it needs of others by itself. `Entry::Declared` says what it offers and needs, `Entry::Shared` what
becomes of a shared variable, and `WiredCommand::Borrow`, `NoteOffer` and `HearOf` tell it of others. A box whose form needs what is in
other rooms is another `asks_around` in `room/wired/setting.rs`; rewards and chests have such boxes.
Rooms share only as long as one owner has both: a room that is handed to somebody else says so if it is open, and
`Hotel::has_changed_hands` has it looked up again if it is not.

What goes from one room to another goes by the hotel: the room enters it in its ledger (`Entry::Sent`), `hotel/links.rs` says
where it comes out, and the other room is told (`WiredCommand::Deliver`).

Whatever takes a Link out of a room, or changes who has rights in one, has to have `hotel/links.rs` look at the networks again.
Handing a room to somebody else does, and so does what is rented when it runs out. What people only have with them is on no
network, so trading and giving away need not.

An effect goes off once for the same `Errand`, which says where and when it all began. What comes from another room brings its own
along.

What is worked out of a variable is one as well, with a number of its own (`PartId`). Whatever takes a variable by its number
has to go through `variables/known.rs`, which knows both, and not ask `values` itself: those only hold what a box has made.

The boxes of a room may make a variable that is another's: `Wired::maker` finds those as well, and `Wired::own_maker` only what is
kept by its own number. Whatever keeps, forgets or shares variables goes by the second. Effects, conditions and selectors have
their pointers looked up once, by `pointed` in `variables/aliases.rs`, before they do anything.

Whether a variable is a table is for `Room::layout_of` to say, and every box for variables asks that first. `Wired::layout` says
less: it is nothing while the table is in another room that has changed it, and whatever reads or writes one goes by that.
The creator tools will look into tables and change them. `Room::change_table` in `tables/changes.rs`, and `change_number` which goes
by it, ask whether that may be, keep what comes of it and write it down. Whoever calls them has to ask `allows_work` first and
have the triggers go off with `tell_of_table`.

An extra that writes something into messages is another `Written`, and is filled in by `room/wired/variables/wording.rs`. Those for
lists are not here yet.

A variable that a box makes is changed only through `room/wired/variables/changes.rs`, which writes it down, has the
triggers go off and lets the box show it. A trigger for variables goes off in the middle of the effect, so whatever
loops over targets there must not hold on to anything of the room.

`order.rs` has the rules for effects that wait for others beside them, but for those about scores, clocks and
scenes, whose boxes are not here yet.

A selector for gestures finds whoever sits, stands, lies, sleeps, dances or shows a sign. Waving, kissing and
laughing have to be remembered in `Visitor::lately` once the hotel reads the requests for them.

## In progress

Nothing of games. What is played in teams is a `Sport` in
`room/games/mod.rs`, which says what goes for all of them; the game that wired has of its own would be another.

What the emulator changed up to `404e846` is here, but for storage chests of wired, which are for whoever does those: what may be taken
out of them and by whom, what more room costs, and the settings `wired.chests.*`. Its migration for the official topics of
calls for help only changes rows, so nothing here depends on it.

Wired, a block at a time and each in a pull request of its own. The next is bots, games and scores. After them rewards and
chests, and the creator tools.

Files with the emulator's answers that are made and agree, and that somebody who may still has to put in
`crates/server/tests/golden/` (`details.txt`, `ruling.txt`, `rollers.txt`, `cracks.txt`, `parcels.txt` and `neighbours.txt` in `crates/game/tests/golden/`). Then the `#[ignore]`s in the test of the same name go, and it takes the file with
`include_str!`, as `settings.rs` does. Until then the variable holds the test to a file anywhere:

- `details.txt`, `ruling.txt`, `rollers.txt` and `cracks.txt`: `POLARIS_CRACKS_GOLDEN=<file> POLARIS_DETAILS_GOLDEN=<file> POLARIS_RULING_GOLDEN=<file> POLARIS_ROLLERS_GOLDEN=<file> cargo test -p polaris-game --test suite -- --ignored`
- `parcels.txt`: the same with `POLARIS_PARCELS_GOLDEN`.
- `neighbours.txt`: the same with `POLARIS_NEIGHBOURS_GOLDEN`.
- `achievements.txt`: `POLARIS_ACHIEVEMENTS_GOLDEN=<file> cargo test -p polaris-server --test fidelity -- --ignored`
- `talents.txt`: the same with `POLARIS_TALENTS_GOLDEN`.
- `promises.txt`: the same with `POLARIS_PROMISES_GOLDEN`.
- `quests.txt`: the same with `POLARIS_QUESTS_GOLDEN`.
- `camera.txt`: the same with `POLARIS_CAMERA_GOLDEN`.
- `events.txt`: `POLARIS_EVENTS_GOLDEN`, for `--test fidelity events_are -- --ignored`.
- `rcon_events.txt`: `POLARIS_RCON_EVENTS_GOLDEN`, for `--test database a_website_has_events -- --ignored`.
- `older.txt`: `POLARIS_OLDER_GOLDEN`, for `--test database older_clients_are -- --ignored`, with a database.
- `monsters.txt`, which goes into `crates/game/tests/golden`: `POLARIS_MONSTERS_GOLDEN`, for `-p polaris-game --test suite monsters -- --ignored`.
- `livecam.txt`: `POLARIS_LIVECAM_GOLDEN`, for `-p polaris-server --test fidelity nobody_outside -- --ignored`.
- `pattern.txt`: `POLARIS_PATTERN_GOLDEN`, for `-p polaris-server --test fidelity clothes_are -- --ignored`.
- `frank.txt`: `POLARIS_FRANK_GOLDEN`, for `-p polaris-server --test database frank_says -- --ignored`, with a database.
- `treasure.txt`: `POLARIS_TREASURE_GOLDEN`, for `-p polaris-server --test database treasure -- --ignored`, with a database.
- `returning.txt`: `POLARIS_RETURNING_GOLDEN`, for `-p polaris-server --test fidelity returning -- --ignored`.
- `gauges.txt`: `POLARIS_GAUGES_GOLDEN`, for `-p polaris-server --test fidelity gauges -- --ignored`.
- `likeness.txt`: `POLARIS_LIKENESS_GOLDEN`, for `-p polaris-server --test fidelity likeness -- --ignored`.
- `emblems.txt`: `POLARIS_EMBLEMS_GOLDEN`, for `-p polaris-server --test fidelity emblem -- --ignored`.
- `website.txt`: `POLARIS_WEBSITE_GOLDEN`, for `-p polaris-server --test fidelity website -- --ignored`.
- `buy.txt` was made anew: the emulator has other numbers for how rare a badge is since. If the older one was uploaded, replace it.
- `whisper.txt`: `POLARIS_WHISPER_GOLDEN`, for `-p polaris-server --test fidelity whisper -- --ignored`.
- `slow.txt`: `POLARIS_SLOW_GOLDEN`, for `-p polaris-persistence --test slow -- --ignored`. It goes into `crates/persistence/tests/golden/`, which is not there yet.
- `seal.txt`: `POLARIS_SEAL_GOLDEN`, for `-p polaris-net --test cipher -- --ignored`. It goes into `crates/net/tests/golden/`, which is not there yet.
- `refit.txt`: `POLARIS_REFIT_GOLDEN`, for `--test database refit_golden -- --ignored`, with a database.
- `studio.txt`: `POLARIS_STUDIO_GOLDEN`, for `--test database studio_golden -- --ignored`, with a database.
- `html.txt`: `POLARIS_HTML_GOLDEN`, for `--test fidelity studio -- --ignored`.
- `guides.txt`: `POLARIS_GUIDES_GOLDEN`, for `--test fidelity guides -- --ignored`.
- `contests.txt`: `POLARIS_CONTESTS_GOLDEN`, for `--test database contests -- --ignored`.
- `composing.txt`: `POLARIS_COMPOSING_GOLDEN`, for `--test database composing -- --ignored`.
- `talk.txt`: `POLARIS_TALK_GOLDEN`, for `--test fidelity talk -- --ignored`.
- `lending.txt`: `POLARIS_LENDING_GOLDEN`, for `--test fidelity lending -- --ignored`.
- `perms.txt`: `POLARIS_PERMS_GOLDEN`, for `--test fidelity permissions -- --ignored`.
- `raids.txt`: `POLARIS_RAIDS_GOLDEN`, for `--test fidelity raid -- --ignored`.
- `sundry.txt`: `POLARIS_SUNDRY_GOLDEN`, for `--test fidelity small_things -- --ignored` and, with a database, `--test database small_things -- --ignored`.
- `earnings.txt`: `POLARIS_EARNINGS_GOLDEN`, for `--test database what_people_have_earned -- --ignored`, with a database.
- `calendar.txt`: `POLARIS_CALENDAR_GOLDEN`, for `--test database calendars_are -- --ignored`, with a database.
- `front.txt`: `POLARIS_FRONT_GOLDEN`, for `--test database the_front_is -- --ignored`, with a database.
- `mentions.txt`: `POLARIS_MENTIONS_GOLDEN`, for `--test database people_are_named -- --ignored`, with a database.
- `habbicons.txt`: `POLARIS_HABBICONS_GOLDEN`, for `--test database habbicons_are -- --ignored`, with a database.
- `newcomers.txt`: `POLARIS_NEWCOMERS_GOLDEN`, for `--test fidelity newcomers_are -- --ignored`.
- `namings.txt`: `POLARIS_NAMINGS_GOLDEN`, for `--test fidelity names_are_judged -- --ignored`.
- `portraits.txt`: `POLARIS_PORTRAITS_GOLDEN`, for `--test fidelity people_are_told -- --ignored`.
- `finery.txt`: `POLARIS_FINERY_GOLDEN`, for `--test fidelity names_are -- --ignored`.
- `looks.txt`: `POLARIS_LOOKS_GOLDEN`, for `--test fidelity people_look_as -- --ignored`.
- `badges.txt`: `POLARIS_BADGES_GOLDEN`, for `--test fidelity badges_are -- --ignored`.
- `plans.txt`: `POLARIS_PLANS_GOLDEN`, for `--test fidelity plans_ -- --ignored`.
- `words.txt`: `POLARIS_WORDS_GOLDEN`, for `--test fidelity words_are -- --ignored`.
- `gestures.txt`: `POLARIS_GESTURES_GOLDEN`, for `--test fidelity gestures -- --ignored`.
- `rcon_desk.txt`: `POLARIS_RCON_DESK_GOLDEN`, for `--test database a_website_does_what -- --ignored`.
- `rcon_homes.txt`: `POLARIS_RCON_HOMES_GOLDEN`, for `--test database a_website_gives_people_rooms -- --ignored`.
- `rcon_things.txt`: `POLARIS_RCON_THINGS_GOLDEN`, for `--test database a_website_gives_people_things -- --ignored`.
- `rcon_gifts.txt`: `POLARIS_RCON_GIFTS_GOLDEN`, for `--test database a_website_gives_people_what -- --ignored`.
- `rcon.txt`: `POLARIS_RCON_GOLDEN`, for `--test database a_website_is -- --ignored`.
- `wheel.txt`: `POLARIS_WHEEL_GOLDEN`, for `--test database the_wheel_gives -- --ignored`.
- `polls.txt`: `POLARIS_POLLS_GOLDEN`, for `--test fidelity polls -- --ignored` and `--test database polls_are_asked -- --ignored`.
- `sounds.txt`: `POLARIS_SOUNDS_GOLDEN`, for `--test fidelity soundboard -- --ignored` and `--test database pads_are_kept -- --ignored`.
- `collect.txt`: `POLARIS_COLLECT_GOLDEN`, and it is a database test: `--test database collectibles_come -- --ignored`.
- `recycler.txt`: the same with `POLARIS_RECYCLER_GOLDEN`.
- `craft.txt`: the same with `POLARIS_CRAFT_GOLDEN`.
- `market.txt`: the same with `POLARIS_MARKET_GOLDEN`. What it found in a database is a database test as well: `--test database what_is_found -- --ignored`,
  over the rows in `tests/database/market.sql`.
- `scenes.txt`, in `crates/photo/tests/golden/`: `POLARIS_SCENES_GOLDEN=<file> cargo test --release -p polaris-photo --test scenes -- --ignored`
- `tasks.txt` and `tracks.txt`: the same with `POLARIS_TASKS_GOLDEN` and `POLARIS_TRACKS_GOLDEN`.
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
2. The rest of games, as above. What else is left of furniture waits for another subject: seeds for monster
   plants, chests and the key to press for wired, and
   checking sold clothing for changing one's looks.
3. What is left, as PORTING.md counts it.

## Watch out for

The emulator lists rooms from what it has in memory. Where that shows, see the navigator's table in
ARCHITECTURE.md.

The hotel this is tried out on has the older structure in `Old_setup/export.sql`. Every query has to work over
that one too; `test-db.sh` sees to it.

A few of the tests over real connections go by the clock, such as `commands::people_are_shown_out`,
`commands::those_who_run_the_hotel_are_read` and `regime::whoever_is_banned_is_gone_and_stays_out_until_they_are_let_in`.
On a machine that has far too much to do they fail now and then. They ought to wait for what they are about instead.
