# Lessons

What went wrong while porting, why, and what to do instead. Each of these cost time once. Read it before starting on
a feature, and add to it when something tricky is solved: what was seen, what it was, what to do.

What holds for one subject only belongs in [ARCHITECTURE.md](ARCHITECTURE.md), and where the work stands in
[HANDOVER.md](HANDOVER.md).

## Tests that say less than they seem to

- **Green can mean that nothing ran.** Database tests are skipped without a server, a name that matches nothing runs none,
  and a test file without its `mod` line is never compiled. The tests of `room/spending.rs` did not run for a while
  because of that. Look at how many ran, not only at the colour.
- **A test that fails now and then has a cause.** So far it was one of these:
  - It looked into the store before a clerk had written the thing down. Use `world.keeps(…)`, which waits.
  - It waited for packets in another order than they come in. `client.until(header)` drops all that came before.
  - It went into a room with `go_to` and then waited for something that comes of going in. `go_to` reads until the furniture is there and passes
    over what comes before. Ask for the room by hand then.
  - It asked for the same thing over and over until the answer was right. What comes more than eleven times in two seconds is
    dropped, and on a slow machine it came to that. Wait `BETWEEN_QUESTIONS` in between.
  - It asked for something out of the inventory before that was loaded. Ask with 3150 and wait for 994 first.
  - The hotel itself told of two things in changing order. That is a bug, and not one of the test: the room has to
    show what has changed before it tells the hotel that something is used up.
- **The store of the tests has to do as the real one does.** It was stricter once, and a right feature failed. When a method
  of `Store` gets a test in `tests/hotel/`, give the SQL behind it one in `tests/database/` as well.
- **Expect what the emulator does, not what seems likely.** Pets of a guest go home when the guest does. A test of riding
  took it for a bug that the horse was gone.

## The database

- **Look how much a column holds.** A room has five characters for its wallpaper, in both structures, and what is longer is an error. Whatever is used up
  for it has to be in the same transaction, or it is gone for nothing.
- **Try every query on both structures.** The older one lacks columns and keys, and has `NULL` where the newer has a value.
  A column without a default there fails on an insert that leaves it out.
- **Change numbers in the database by how much, not to how much** where two things may write to them, and say in the `WHERE`
  what it was. Effects are ended that way, so that one is never ended twice.

- **A setting whose name ends with something of its own is only described in `example/config.ini`.** One with a fixed name has a line
  there. A test holds the two together: `cargo test -p polaris-server --lib` after any new setting.
- **Append to `tests/database/schema.sql`, do not sort it.** A table with a foreign key has to come after the one it points to.

## Rooms

- **Give a thing one owner of the truth.** A horse knows its rider, and nobody else keeps that. Putting it under the rider once a
  cycle covers walking, rollers and wired at once, where the emulator does it in each place by itself.
- **Look for every way in.** People move by walking, leaping, rollers, wired, teleporters and by being shown out. A new
  rule about where they are has to hold for all of them.
- **Look for every way something changes hands.** Staff give rooms to somebody else, and what is rented runs out. Whatever goes by
  whose a room or a thing is has to hear of both.
- **What cannot be reached is still what it is.** A table of another room that had changed there was taken for a plain
  variable, and boxes read a zero of it. Ask what something is apart from whether there is a way to it.
- **Odd behaviour is often what the emulator does.** Whoever stops at the bar of a fence is only sent on if the square beyond is
  no part of the fence. Read the Java twice before tidying it.

- **Plan by the time a thing was due, not by when it is done.** A puck whose next step was counted from when the last one was
  taken falls behind with every late cycle. The timetable sets its clock to each thing's own time while that is done.
- **A test of what happens between cycles has to ask the room as a worker does.** Calling `tick` alone runs all of it at the
  end of the cycle, and hides the order. `cycle` in `tests/suite/room/games.rs` asks `due` and calls `reach` first.

- **Somebody can be in the next room before the last one has let them go.** What a room gives back when they leave comes too late for
  whatever the next one is told of them. The kit of a team was worn there until the hotel gave their own look back itself,
  in `step_out`.
- **Copy the order of a Java `HashMap` where a client sees it.** The parts of a figure are put together in that order. Run the
  emulator's own class on a few long examples; one short example can be right by chance.

- **Leave counting to whoever keeps the count.** What the hotel remembers of how far somebody is runs behind while a step is on its
  way. "Up to so much" is settled in the transaction, where it cannot count twice.

- **Ask who is looked up before something counts.** The emulator gives some achievements to a user it has to find in the hotel first, and
  others to a number, which waits for them. The names say nothing of which it is; the call does.

- **A file that says when something is counted is better than its name.** "Find a hand item" is not counted for a machine that hands out
  drinks, and "use a teleporter" not for an arrow in the same room. Search for every place that names the goal, and test those that
  do not count too.

- **Give the emulator what cannot be read as well.** A habbicon without a number is sent without a picture and not with the one it was given,
  which nobody saw until its own class was asked about each kind of reward, the broken ones too.

- **Let the emulator answer from the same rows.** Its own SQL ran over `market.sql`, and ours over the same file, for hundreds of searches. That compares what is
  found, in which order and how it is sent at once, where reading two long queries side by side compares nothing. Count days from today in such rows, or the answers are good for one day.

- **Let both do the same things in the same order.** `collect.txt` holds a hotel's rows, what people then did, and what each was told in between. One file
  tries the SQL, the rules and the packets at once, and where it goes wrong first says after what.

- **Rebuild a library's arithmetic from its source, one operation at a time.** Java2D rounds edges, slants and shares each in a way of its own. A few hundred random
  cases of a single operation say at once which one is wrong. With whole pictures alone one would still be guessing.
- **Compare whole things after that, in hundreds, and look at one.** The last mistake in drawing photos was six points in one of 200. And a picture has to be
  looked at once, as two empty ones are the same as well.

- **When a list of packets no longer fits, look up the order first.** The tests that name everything a client is sent on its way into a room failed over
  the soundboard's packet, and they were right: it had to come after the furniture and the badges (`sendRoomExtras`), not before them.

- **Compare what other subjects made as well.** The packet of a badge had been in use for months with two of its levels swapped. No golden file had a badge
  that two people had, until that of polls. Where a number is looked up by ranges, a test names both ends of each.
- **Look at everything in one query.** A test that opened a connection for each of nine tables after each of thousands of steps used up all ports of the machine, and
  then every test failed with "server disconnected", not only that one. That passes after a minute. The `Fixture` keeps its connection open since, for as many recordings as there are.
- **Play a recording against the whole server.** For RCON the emulator got thousands of odd requests at a real database, and the hotel gets the same ones. That found what reading had missed five times over: what Java calls blank, a row
  that is written twice, somebody without settings who got another look all the same.
- **Looking can change something.** To ask how often somebody can spin the wheel begins their new day. Asking that after giving spins to somebody who is away took their first day from them; the recording showed it. Before calling a
  function that only seems to read, see what it writes.
- **What a new thing begins as is decided in one place.** In the emulator every new copy of a piece goes through `ItemManager.insertItem`, which also gives a piece that comes in colours its first one. Reading only what calls it does not show that.
- **The same thing done another way finds what the first test did not ask.** Rooms from the shop had been copied for months when a website was to give them too. The new recording looked at what the bots in them say, and each line has an end behind it.
- **`tables.scores[&1]` in a test that waits panics when it looks too early**, and takes the whole table with it. Use `get(&1).copied()` in `keeps` for what is not there from the start.
- **What the hotel tells somebody and what their room tells them race.** A command that whispers goes by way of the room, and a packet of the
  hotel goes straight. A test that waits for one and then the other passes alone and fails on a busy machine. Read until both have come.
- **A setter may do more than set.** `Room.setHideWired` also takes every box away for whoever is in the room. Follow what a command calls to its end,
  also when it is named after a field.
- **A test that something is refused needs its twin that is allowed.** Every loan was refused in a test because its offer was on no page, so the four that
  ought to be refused passed as well. Do the allowed one last, with the same setting.
- **A test must not draw lots.** One of the recycler failed once in forty times, for a level it had left without a prize. Give what is not to be drawn no
  chance at all.

## Working on it

- **Check the commit, not the folder.** Run `check.sh` and `test-db.sh` on a commit in a worktree of its own, side by side. That takes
  about ten minutes, and the next piece can be begun meanwhile. Push when both are through.
- **Clippy is not all of it.** A public doc comment that links to something private only fails in the documentation step
  of `check.sh`.
- **Name a setting where it is read.** A test looks for `settings.flag("…")` and its like in the source and holds `example/config.ini` to it. A
  helper that is given the name hides it.
- **Format before editing by script.** `cargo fmt` moves lines, and a replacement that looks for the old ones stops halfway. Look
  at what was changed before going on.
- **Golden files are the owner's to upload.** Make the answers with the emulator's classes, keep them elsewhere, and hand
  them over.
- **Compare with the emulator as it is now.** Classes that were compiled before the last pull answer for the source of that day. Compile the ones
  that are asked from the source (`javac -sourcepath … -Xprefer:source`), into a folder of their own.
- **Say what was compared.** "Read from the Java and tested" is less than "compared with the emulator's own classes", and
  neither is "tried in a client". Write down which it is.
- **After a packet for whoever comes into a room, run all of `--test hotel`.** What is told at the door is compared packet by packet in tests of
  other subjects, which a run of the new tests alone does not show.
- **A recorder has to fail when it does not compile.** `javac … | grep … || true` hid an error, and the class of the last time answered on. Look at
  `${PIPESTATUS[0]}`.
- **Random requests in long rows find what chosen ones do not.** The shop was changed some thousand times in both, and compared after every one: what was told,
  what is in the database, and what is kept. The last few differences only showed with the third seed. Try several, and each over both structures.
- **Empty is not the same as nothing in both structures.** Many texts that may be `NULL` in the new one may not in the old one, and the columns
  stand in another order. Name columns, also in a test.
- **Tests that wait for a recording are run by nobody.** Three of them had been failing for days: one recording was older than the emulator, one test compared with a sign Java trims away, and one hotel
  gave everybody their respects of the day. After a pull of the emulator, and before a hand-over, play all of them again with `--ignored`.
- **Compiled classes of the emulator can be older than its source.** Have the compiler prefer the source (`-Xprefer:source`) when something is recorded.
- **`gif` takes some small laced pictures for cut off that are whole.** `frame_points` in `crates/photo/src/decode.rs` reads one in one go and puts the rows in order itself.
- **Run a new recording with several seeds before trusting it.** That fault, and one in Java's own reader, only showed in some.
- **Java draws a picture larger by adding up steps that are a little too short**, so that where a point is right between two it is the first of them. Asking Java for a handful of sizes and printing
  where it differs said so within a minute.
- **`ring` uses a secret key for an agreement once.** For a key that lasts, as that of the hotel for encrypted requests, there is `p256`.
- **What the emulator makes of a secret can be made here too**, even with Java's own random numbers: they always go on the same way from the same beginning. It is worth it, or a hotel that moves
  over has another key than before.
- **Look at which port a handshake belongs to before porting it.** The key exchange with RSA and RC4 encrypts the bytes of the socket itself, so it can only ever have worked on the emulator's
  second port, for clients that are no web page. In front of a WebSocket it would have garbled the WebSocket as well.
- **With TLS a write is not sent until it is flushed.** `write_all` alone did for a bare socket.
- **A test that needs a certificate can write one.** Forty lines with what is there already, against twenty packages or a private key in the repository.
- **A test that leaves out who owns the room proves the wrong thing.** Who may pick up what was only ever checked in a room without an owner, and a rule that was too narrow went unseen. The replay
  against the emulator caught it as soon as the rule was right and the room was not.
- **Count what is missing by name, not by subject.** A list of headers under "chests" had one in it that has nothing to do with chests.
- **When a time is taken matters when it is held against another.** Whether a piece was added here is known by when it was written down against when the file was
  put aside. The first was taken before the work and the second within it, and now and then a second had gone by in between. It showed as a test that failed one time in ten.
- **A default is not the same in both structures.** What a recorder leaves out of an `INSERT` is something else in the old one. Name every column whose default differs.
- **Compare the settings of both, not only the requests.** Every request was read, and coming back after a dropped line was still missing, with the treasure hunt and the welcome message: none has a request of its own. A list of the settings
  the emulator reads against those in `example/config.ini` showed them.
- **A map can be copied into one of another kind.** The emulator builds its shop pages in a `HashMap` and then moves them to a fastutil map, so what is
  linked in one order is gone through in another. Look at which map is read, not at which one is filled.
- **"There is no such thing" has to be looked up as well.** These documents said that the emulator has no livecam. It has a whole one, that is only switched off; the list of its settings showed it. The same list showed a second table of settings,
  `wired_emulator_settings`, that nobody had read.
- **A class that nobody calls is not to be ported.** Some of the emulator's settings are read by code that has been replaced. See who uses it before writing any.
- **A test has to wait for what a clerk writes down or looks up**, by asking for the very line it is after: `wait_for`, not the first line there is. A client that has just logged in has no belongings yet either. Two tests failed one time in ten for
  that, and only when the machine was busy; `stress.sh`-like runs of one test, many at once, show it within a minute.
- **How a connection is set up is part of the port as well.** The emulator's pool sets what a transaction sees of others, and says why: newer versions of MariaDB refuse a locking read otherwise. None of its queries shows that. It would have come
  up here as an error now and then, in a full hotel, on one kind of server. The settings of the pool showed it.
- **A test that throws away "all there is so far" has to know that it is there already.** Entering a room is answered twice, by the room and a moment later by the hotel. On a busy machine the second part came among the next things a test
  listened for. `settle_in` waits for the last of it; `go_to` with `so_far` after it does not.
