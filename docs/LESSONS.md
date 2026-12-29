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
  - It asked for the same thing over and over until the answer was right. What comes more than eleven times in two seconds is
    dropped, and on a slow machine it came to that. Wait `BETWEEN_QUESTIONS` in between.
  - It asked for something out of the inventory before that was loaded. Ask with 3150 and wait for 994 first.
  - The hotel itself told of two things in changing order. That is a bug, and not one of the test: the room has to
    show what has changed before it tells the hotel that something is used up.
- **The store of the tests has to do as the real one does.** It was stricter once, and a right feature failed. When a method
  of `Store` gets a test in `tests/hotel/`, give the SQL behind it one in `tests/database/` as well.
- **Whatever sets boxes off may change what is told next.** A packet that was made before a box had its turn, and is sent after it, says what is not so any more: that
  somebody sleeps whom the box has woken, or stands where it has moved them from. Tell first, or make the packet once the boxes are through, whichever the emulator does.
- **A packet more for whoever comes in is one more in several places.** `INSIDE` in `tests/hotel/rooms.rs` lists them, and `of_rules` in
  `tests/suite/room/stage.rs` has to be able to read it, or hundreds of tests fail at once for that one reason.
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
- **A room that is closing is still listed, but hears nothing any more.** Commands to it are dropped without a word. Furniture that was
  made for one meanwhile was with its owner from then on, for nothing. Whatever comes back from the database for a room has to ask
  whether that is closing, and not only whether it is there.
- **Leave out before counting.** "A hundred at a time" was taken off the list first, and what always stays was skipped after that. With
  enough of the latter at the front nothing ever went back.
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

- **Ask what ends a thing when what usually ends it never begins.** The hotel closed a room when the last visit was over. One that was opened
  for a program had none, so that it was never closed for the hotel: it could not be deleted, and whatever was sent there later was lost. A room now
  says itself that it is gone, however it ends (`Books`).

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

- **Forbid what clients send, and not only what is called the same.** Whoever tried a room out could still use everything in it: `Command::Use` was refused, and the hotel
  sends `Command::UseAt`. The tests used the first. When something is refused, look at which commands come out of `hotel/`, and try each.

- **See whether something may be done before working on it.** The words of a window were looked through on the hotel's thread, and only then did the room find that
  whoever had sent it might not set any, or that it was far too long. With a long list of words one packet held everybody up for seconds. Whatever takes longer
  the more somebody sends belongs behind the checks of rights and lengths.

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
- **What the recorder left behind can be read back.** Rooms of an older recording had the same numbers in the test database, and the emulator loads somebody's
  rooms when they log in. It walked by the settings of those. Give each recording numbers of its own.
- **Record the same room twice, and with several seeds.** The first eighty rooms with games agreed, and the next eighty showed three more differences. Go on until a
  fresh seed shows none.
- **Read back what was written.** The emulator turns "at least level 1" into "more than 0" when it reads an old box, writes that, and reads it as "more
  than 1" the next time. A recording that only sets boxes does not show it: write what was read, and read it again.
- **A condition that is asked must not change anything.** Whoever may pass once is let by when the stack goes off, not when the condition is met, for
  another condition beside it may not be. Give asking and doing two functions, and test the stack that ends up doing nothing.
- **Write down what somebody has done before anything comes of it.** A chair was put down under somebody, who sat, and wired moved it for that. The room wrote
  down the move, and after it where the chair had been put. Whatever wired hears of may change what one is holding a copy of: enter it first, and look again after.
- **What must not be lost when a room goes belongs in its `Drop`.** A room is not always asked whether it wants to close: a command, housekeeping or the
  end of the hotel just takes it away.
- **What is looked up once may have to stay so.** The emulator reads the variables a throw goes by when a stack first throws something, and keeps them for the
  rest of it. Reading them for each effect came to the same for months, until there were variables that say where the last throw has got to. When something new
  can change halfway, look again at whatever is read more than once.
- **Ask a second time as the emulator does.** What it refuses has changed some of a box by then, and the next try fails for another reason. A recording in which something is
  tried twice shows that, and takes it for a difference in the rules.
- **A room that is recorded runs.** Boxes that wait for a time went off between putting them down and asking what they are set to, and moved the furniture. Put what goes off by itself
  where nothing else lies.
- **What is done for one box can be done for three hundred at once.** Every box that was set had all variables of the room worked out anew, each with everything on its square, which
  nobody notices by hand. With a code for a whole room it held up the room and its neighbours for over a second. Look up what is asked for, and count what is looked at in a test instead of
  measuring how long it takes.
- **Record what waits for something new, and not only the new thing.** Triggers that wait for a habbicon were the first in any recording to wait for a variable that is there by itself. They showed that what an effect changes after a delay
  is heard at once, and that signals come after everything else, which held for all such variables and had never come up.
- **Lock before the first look.** In MariaDB the first plain `SELECT` settles how a transaction sees everything from then on, also what somebody else writes while it waits for a row. A code from the shop was looked up first and its
  user locked after that, so it was used up for a habbicon they had bought meanwhile. `hold` in `purse/table.rs` comes before anything is read; a test has two of them wait behind a third connection, one after the other.
- **Break what a test is for, and see it fail.** The test that a habbicon counts as a line passed without that rule, for it noted how many had been shown and expected nothing of the number.
- **Look at who does things in a recording.** The account that had always been used pays nothing in the shop, as staff do, so that a whole recording of purchases said nothing of prices. A copy of the database is the place to change such
  things, and to have only the rows that are asked about.
- **Only one recorder at a time.** Two of them write into the same rows, and the port of the second is taken, which its log says and nobody reads. What came out had been changed halfway through and looked like a fault.
- **A test must not draw lots.** One of the recycler failed once in forty times, for a level it had left without a prize. Give what is not to be drawn no
  chance at all.

- **Play the whole router, and not only the calls behind it.** The requests of programs were recorded with made-up rooms and a clock that stands still, so
  that every header counts, down to how much is left to whoever asks. That showed which of two counts an answer says when the room refuses it.
- **A year has other clocks in another file.** What a time in 1901 is by the clocks of Amsterdam depends on which list of time zones a program
  has. Leave numbers that stand for such times out of a recording.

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
