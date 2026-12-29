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

The reference is the emulator's `dev` at `841c57a`. The golden files were made at `3b10d6a3`; "Fidelity
discipline" in ARCHITECTURE.md says how it was seen that they hold.

## Done last

All that is left is counted in [PORTING.md](PORTING.md), and each subject's "Not here yet" in ARCHITECTURE.md says what it lacks. That is nearly nothing. The last pieces, latest first:

- what the database takes long over (`slow.rs` in `persistence`), and what transactions see of each other
- rooms shown on a website by the livecam (`livecam/`, `hotel/livecam.rs`, `room/filming.rs` in `game`)
- furniture that dresses whoever walks onto it, encrypted connections to the database, the settings of wired from their own table, the emulator's console commands, and figure data from the web
- pictures of the badges of groups for a website (`guild/painter.rs`), how many packets a client may send, and clothes that are made over (`looks/pattern.rs`)
- Frank (`room/bot/escort.rs` in `game`, `bot/manners.rs`), treasure hunts (`treasure/`), coming back after the line has dropped (`returning/`)
- how the hotel is doing (`gauges/`), pictures on profiles (`likeness/`), badges that people draw (`emblem/`)
- the website over HTTP (`website/`), encrypted requests (`whisper/`) and connections (`cipher.rs` and `wire.rs` in `net`)
- changing furniture and the shop from within the hotel (`refit/`, `studio/`), the builders' club (`lending/`), `:perm` (`permission/`)

What was built on, and has to be used by whatever comes next:

- `Hotel::strive(user, goal, now)` and `Entry::Strove` are for what the emulator tells `QuestProgressEvents`; `Hotel::achieve(user, name, step)` and `Entry::Feat` for
  `AchievementManager.progressAchievement`. Tasks and tracks hear of the same goals.
- `prize/` gives somebody what they have earned, in the transaction of whoever calls it.
- An order of RCON goes into `rcon/order.rs` (and `Order::KEYS`) and `hotel/rcon/`. Another page for the website goes into `pages.rs`.
- Games are in `room/games/`; a room is woken between its cycles by `room/timetable.rs`.
- In a test of the hotel, `settle_in` goes to a room and reads all that is said of it. Whoever listens for the next few packets after that needs it, and not `go_to`.

Of these the livecam's turns, coming back, the greeting packets at the login and how Frank times what he says were read from the Java and tested, not compared with the emulator. Nothing at all was tried
with a real client. How each earlier piece was checked is in the older versions of this file and in the commits.

What went wrong on the way, and what to do instead, is in [LESSONS.md](LESSONS.md).

Of wired the last was having the boxes of a room built again in another (`furniture/wired/blueprint.rs` and `room/wired/copying.rs` in `game`,
`wired/blueprint/` and `hotel/blueprints.rs` in `server`), and furniture that staff give themselves (`hotel/sundry.rs`).
Shortly before that came the boxes of wired that show the view of people around as in a film, the windows that furniture has and boxes open, and
labels (`film.rs`, `window.rs` and `label.rs` in `furniture/wired/`, `furniture/window/`, `filming.rs`, `windows.rs` and `labels.rs` in `room/wired/`, `variables/endings.rs`,
and `furniture/window.rs` in `server`). Nobody has tried them in a real client.

Before that the triggers of wired that wait for what people do, clicks on people and the menus boxes put buttons into, and the boxes that
talk to people and for them (`happening.rs`, `menu.rs` and `directive.rs` in `furniture/wired/`, `happenings.rs`, `taps.rs`, `menu.rs`,
`directives.rs` and `environment.rs` in `room/wired/`, `hotel/dictation.rs` in `server`).

Before that the boxes of wired that get people further with what the whole hotel counts, and those about groups (`room/wired/progress.rs`,
`room/wired/variables/pursuits.rs` and `room/syllabus.rs` in `game`, `hotel/progress.rs`, `hotel/enrolling.rs` and `wired/progress.rs` in `server`).

Beside that, the boxes of wired that ask who people are, that let them by only so often, and that give them effects and tags
(`person.rs` and `style.rs` in `furniture/wired/`, `persons.rs`, `passes.rs` and `styling.rs` in `room/wired/`), with what people do by
the buttons of their clients (`room/gesture.rs`). "Wired" and "A running room" in ARCHITECTURE.md say how it works.

Before that the boxes of wired for games (`room/wired/games.rs`), and with them the game that wired has of its own, teams that boxes
put people in, points they give, and clocks they order and set (`teams.rs`, `scores.rs`, `blobs.rs` and `clock.rs` in `room/games/`).
"Games" in ARCHITECTURE.md says how it works.

Before that chests and what wired does with them (`furniture/chest/`, `room/chests.rs` and `room/wired/chests.rs` in `game`,
`chest/` and `hotel/chests.rs` in `server`), contracts by which people deal with them (`furniture/wired/contract/` and
`room/wired/contracts.rs` in `game`, `chest/exchange.rs` and `hotel/contracts.rs` in `server`), boxes that give people things and ask what they have (`room/wired/gifts.rs`, and `handout` and `badge` in
`server`), bots and pets that do what wired says (`room/wired/bots.rs`), other names for variables and what shows them, and
variables that are whole tables ("Wired" in ARCHITECTURE.md): the boxes that make them, those that change, ask for and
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
already. The list is in the recordings as well (`list` in those `tests/fidelity/moves.rs` plays): a row more, and all of those have to be made again.

What is remembered of a throw is in `room/wired/shots.rs`, by the clock of the room as far as clients see things fly (`Clock::time_of_flight`). Whether
somebody's view is shown around is `View::is_guided`, and `@is_camera_controlled` says that.

What an extra has read of a variable to move something by holds until the stack goes off again (`Memory::numbers`). Anything new that goes by a
curve or a throw has to call `keep_numbers` or `keep_height` once it does.

Clients are told of one thing that happens at a time, and only once all of it is done: whatever wired does goes through
`news.rs`. An effect that waits alone is the exception (`tell_at_once`), so anything new that tells clients something has
to call that as well.

A room that is open knows all it needs of others by itself. `Entry::Declared` says what it offers and needs, `Entry::Shared` what
becomes of a shared variable, and `WiredCommand::Borrow`, `NoteOffer` and `HearOf` tell it of others. A box whose form needs what is in
other rooms is another `asks_around` in `room/wired/setting.rs`; there are more such boxes in the emulator.
Rooms share only as long as one owner has both: a room that is handed to somebody else says so if it is open, and
`Hotel::has_changed_hands` has it looked up again if it is not.

A code for the boxes of a room is made of their forms (`Room::form_of`), and building one reads them as any form (`setup_from`). So a new kind of
box is copied without a word about it, as long as its sheet has everything that its form is read from, and reading it takes no longer than it has to: a room has
three hundred of them read at once. What stands for a box on a form has to be a
pick, a variable or `custom:` and its number in the text; a number in any other place is that of a piece in the first room, and of nothing in the next.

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
The creator tools look into tables and change them. `Room::change_table` in `tables/changes.rs`, and `change_number` which goes
by it, ask whether that may be, keep what comes of it and write it down. Whoever calls them has to ask `allows_work` first and
have the triggers go off with `tell_of_table`.

Whatever changes a variable and is no box does so through `change_for` in `variables/tools/mod.rs`, which says where it came from and has
the triggers go off. What somebody has who is away is changed by `keep_quietly` and `change_kept_quietly`, of which none hears.
Who somebody is that is not there is asked with `ask_for_faces`, and whatever waits for that is told in `hear_faces`.

Keys for programs are in the form and the sheet of their box, in packets 59 and 2168 and in the headers of requests. None of those may ever be
written to the log. `WebKey` hides itself from `{:?}`, and only `WebKey::text` gives it away.

Furniture that is made for somebody anywhere has to ask `boxes::may_have` in `wired/api` first, for somebody can have only so many
of the boxes with keys. How much one can see through a piece, and its colour, belong in `OF_PIECES` of `tools/inspecting.rs`, which reads and sets them once they
are among the facts of furniture. What boxes say of a click on somebody goes into `packet::selected`.

Whatever looks for furniture or people for a box asks `furniture_for` or `people_for` in `room/wired/sources.rs`, which note it if there is
nothing. Where that is as it should be, as with what goes along with a signal, it is `furniture_at` or `people_at`, and whatever is
only tried out goes between `begin_looking` and `end_looking`. Whatever cannot be done and somebody who builds should know of is
another `note_…` in `room/wired/monitor/report.rs`. What is noted has to be the same each time a room is played again, so nothing of the
clock may be in it.

An effect that moves furniture by itself has to be in `foreseeing.rs` too, or the condition for that takes it for one that can.

What somebody wants to build is refused in `room/testing.rs` while they try a room out. A new command that builds belongs in its list.

An extra that writes something into messages is another `Written`, and is filled in by `room/wired/variables/wording.rs`. Those for
lists are not here yet.

A variable that a box makes is changed only through `room/wired/variables/changes.rs`, which writes it down, has the
triggers go off and lets the box show it. A trigger for variables goes off in the middle of the effect, so whatever
loops over targets there must not hold on to anything of the room.

What looks otherwise than it is belongs to the room alone (`room/wired/looks.rs`). Whatever tells a client of furniture or people it has
not seen before has to call `describe_looks` after that, as coming in does. Something new that clients draw is one more `Layer`.

`order.rs` has the rules for effects that wait for others beside them. Those about the view of people have a place each and come after all others.

Whatever takes something out of a chest does so in memory first, by `Chest::take`, `draw` or `take_coins`, and puts it back if the
database refuses. Whatever puts something in tells the chest what to `expect`, and does so once the database has it. Both end in
`Hotel::note_movement`, which writes the line, shows the chest and tells its owner. What does
both at once is a `Settlement`, which is one question for `ChestRecords`, and `Movement::part_of` ties its chests together.

Whoever is at a counter is so for a chest or by a `Proposal` (`Aim` in `chest/counter.rs`). Whatever ends that has to go through
`Hotel::close_counter`, which tells the room as well. Nothing says of a room whether somebody deals but the `Pocket`.

What boxes give people goes through `Hotel::endow_from_box` and the `Handouts`, and prizes through `Store::draw_prize`, which gives and writes down in one
transaction. Anything new that somebody can have and wired can ask for belongs in the `Pocket`. Furniture gets there by itself, as every
`Inventory` counts what comes and goes; badges when `Guest::gain_badge` and `Guest::lose_badge` are used.

What wired wants of the hotel that no room can see to is a `Provision` (`Entry::Provided`, and `hotel/provisions.rs` does it). Whatever is
made for a room comes back by `WiredCommand::PutOut`, also if there is nothing, for the room counts what it waits for.

What is only a double has a number that `ItemId::is_double` knows. The ledger drops whatever is entered about one, so an entry that the room
waits for an answer to has to be let through in `Entry::without_doubles`, and a new entry about furniture has to be in `is_about_a_double`. New
furniture that has rows of its own in the database, or money behind it, belongs in `Doubling::can_be_of`.

`Room::put_new` puts anything new on the floor, whoever has it do so. `Room::fail` tells whoever has rights that a box cannot do its part.
What wired does with somebody's view is the `View` in their `Visitor`. A new command by which somebody uses furniture has to be in `hold_back` in
`room/testing.rs`, or it works while they are shown around and may use nothing, and a new way to walk by oneself has to ask `View::may_walk`.

What boxes get people further with is an `Entry` that the hotel sees to in `hotel/progress.rs`, and never something the room does.
Whatever changes how far somebody is with quests or tasks has to call `Hotel::tell_headway`, or variables of those go by what was. If a box
has asked for it that says during which visit, and it is the answer the room waits for. Whoever is on another visit by now only has
that room told how far they are, for it has asked for something else, if for anything.
Every `Entry::Pursued` has to be answered with a `Headway` that says so, for the room counts how many it still waits for.

What clients are told of the wired in a room is `Environment` in `room/wired/environment.rs`, which is packet 347. They are told again
whenever it is something else after a box or a window has been set, put down or taken away.

`Entry::Gagged` tells the hotel that somebody may say nothing while they are shown around. Whatever people come to say by goes through `Room::is_silenced`, which
knows it as well, and in the hotel by `is_gagged`.

Anything new that has a bot say something goes through `speak_up`, or `utter_as_bot` for what wired has already heard. A bot
that brings something or goes after somebody is a `Job` that plans the next look itself. Going after somebody ends when
`Resident::follows` is no longer its own. Bringing something ends once it is handed over, after a minute, when there is no way,
or when the bot has been taken out.

What people do by a button of their client comes to the room as a `Gesture` (`room/gestures.rs`). `Doings` in there remembers it for
wired, longer for selectors than for conditions, and `Room::has_acted` says so to it and sets the triggers off. Whatever else has
somebody wave, dance or show a sign has to go by that; a bot or a pet has no `Doings`.

What waits for something that somebody does is another `Happening`, and `Room::befall` sets it off. Whatever else has somebody dance, hold something or
fall asleep goes through what is there for that (`notice_dancing`, `give`, `fall_asleep`), so that boxes hear of it. What boxes are to hear of that
happens in the hotel and not in the room is a `WiredCommand`, such as `ChangeGroup`.

Whatever mutes somebody, or a room, goes through `keep_quiet`, `let_talk` and `quieten` in `hotel/`, for the room has to know of it: boxes have people talk without asking the hotel.

A condition that lets people by only so often is asked by `lets_by`, which changes nothing, and told by `let_by` once its stack goes off
(`room/wired/passes.rs`). Whom it has let by is in the `Memory` of the box, and only gets into its setup when that is written down:
a new condition of the sort is another `Once`. `Room::is_met` is given the number of the box for that.

Whatever has somebody wear an effect goes through `Bearing`. One that a box gave is marked as such with how much it matters, and the mark
ends with the effect, so nobody has to take it off. The tags of somebody are in their `Profile` while they are in a room, and
`Entry::Tagged` has them written down.

What happens in a game goes to wired by `happen_at_once`, in the middle of what the game is doing. So whatever a game does after that
has to look again at what it goes by: a clock may have been started or stopped, and somebody may be in no team any more.
Wired sees to the pulses of a cycle ahead of time, but what a room does otherwise in a cycle comes at the beginning of it: `Clock::end_with`
is what has `after` count from there.

## In progress

Of games everything is here but whether somebody may wear the clothes of a kit. What is played in teams is a `Sport` in `room/games/mod.rs`, which says what goes for all of them. A round
that is over is written into `room_game_scores` by when it began, and `Room::file_round` writes it on the boards for the best
scores. What is on such a board belongs to the item (`Item::scores`), as what is in a chest does: whatever changes it
gives a `Marking` to `Entry::HighScores`, and `Room::show_boards` has everybody see it.

What the emulator changed up to `841c57a` is here. Its migration for the official topics of
calls for help only changes rows, so nothing here depends on it.

Wired is here as a whole, with all of its boxes and the creator tools. Nobody has tried most of it in a real client.

Files with the emulator's answers that are made and agree, and that somebody who may still has to put in
`crates/server/tests/golden/` (`details.txt`, `ruling.txt`, `rollers.txt`, `cracks.txt`, `parcels.txt` and `neighbours.txt` in `crates/game/tests/golden/`). Then the `#[ignore]`s in the test of the same name go, and it takes the file with
`include_str!`, as `settings.rs` does. Until then the variable holds the test to a file anywhere:

All of them were handed over in one archive on 2026-12-29, in the folders they belong in, and agreed with the code of that day.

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

1. What wired says of habbicons and monster plants (`@habbicon`, `@event.habbicon`), and the few things "Not here yet" names.
2. What is left, as PORTING.md counts it.

## Watch out for

The emulator lists rooms from what it has in memory. Where that shows, see the navigator's table in
ARCHITECTURE.md.

The hotel this is tried out on has the older structure in `Old_setup/export.sql`. Every query has to work over
that one too; `test-db.sh` sees to it.

A few of the tests over real connections go by the clock, such as `commands::people_are_shown_out`,
`commands::those_who_run_the_hotel_are_read` and `regime::whoever_is_banned_is_gone_and_stays_out_until_they_are_let_in`.
On a machine that has far too much to do they fail now and then. They ought to wait for what they are about instead.
