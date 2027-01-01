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
  there. A test holds the two together: `cargo test -p octane-server --lib` after any new setting.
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
- **`tables.scores[&1]` in a test that waits panics when it looks too early**, and takes the whole table with it. Use `get(&1).copied()` in `keeps` for what is not there from the start.
- **What the hotel tells somebody and what their room tells them race.** A command that whispers goes by way of the room, and a packet of the
  hotel goes straight. A test that waits for one and then the other passes alone and fails on a busy machine. Read until both have come.
- **A setter may do more than set.** `Room.setHideWired` also takes every box away for whoever is in the room. Follow what a command calls to its end,
  also when it is named after a field.
- **A test that something is refused needs its twin that is allowed.** Every loan was refused in a test because its offer was on no page, so the four that
  ought to be refused passed as well. Do the allowed one last, with the same setting.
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
- **Two people can port the same thing under two names.** Two branches both had videos, events, badges, gestures and giving oneself furniture, and git
  merged most of it without a conflict. After a merge look for a header number that is read twice, a table that is written from two places and a packet that is made twice,
  keep one of each, and have the other's callers go through it.
- **A merge that compiles can still have a query twice in itself.** A join and a table had been added by both sides at different places, so git kept both. Only the database tests
  showed it. Run them over both structures, and replay every recording, before a merge is pushed.
- **Two questions to the database under two keys are answered in either order.** What a client has to hear one after the other is asked for in one piece of work. Running one part of the
  tests of the hotel four times at once showed it in half of the runs, where the whole of it had passed three times.
- **When the emulator moves on, a recording may be what is wrong.** What a mannequin puts on somebody no longer agreed, because the emulator had changed it. Read its changes first, and record again
  from the newer version instead of changing the Rust back.
- **Record what waits for something new, and not only the new thing.** Triggers that wait for a habbicon were the first in any recording to wait for a variable that is there by itself. They showed that what an effect changes after a delay
  is heard at once, and that signals come after everything else, which held for all such variables and had never come up.
- **Lock before the first look.** As MariaDB has it by itself, and wherever `db.pool.transaction_isolation` says so, the first plain `SELECT` settles how a transaction sees everything from then on, also what somebody else writes while it waits for a row. A code from the shop was looked up first and its
  user locked after that, so it was used up for a habbicon they had bought meanwhile. `hold` in `purse/table.rs` comes before anything is read; a test has two of them wait behind a third connection, one after the other.
- **Break what a test is for, and see it fail.** The test that a habbicon counts as a line passed without that rule, for it noted how many had been shown and expected nothing of the number.
- **Do so again after a merge.** The tests of the lock passed without any lock, as transactions had come to see what others are through with; they ask for `REPEATABLE READ` now (`store_that_sees`). And nothing failed without the
  order in which signals are heard, for in all recordings somebody speaks, and a line keeps its signals back anyway.
- **Look at who does things in a recording.** The account that had always been used pays nothing in the shop, as staff do, so that a whole recording of purchases said nothing of prices. A copy of the database is the place to change such
  things, and to have only the rows that are asked about.
- **Only one recorder at a time.** Two of them write into the same rows, and the port of the second is taken, which its log says and nobody reads. What came out had been changed halfway through and looked like a fault.
- **A test must not draw lots.** One of the recycler failed once in forty times, for a level it had left without a prize. Give what is not to be drawn no
  chance at all.

- **Play the whole router, and not only the calls behind it.** The requests of programs were recorded with made-up rooms and a clock that stands still, so
  that every header counts, down to how much is left to whoever asks. That showed which of two counts an answer says when the room refuses it.
- **A year has other clocks in another file.** What a time in 1901 is by the clocks of Amsterdam depends on which list of time zones a program
  has. Leave numbers that stand for such times out of a recording.

- **Whatever somebody was told while their line was down is lost, and nobody says so.** They were still in their trade when they came back, and the other had changed what was on the table meanwhile. Their client
  showed the old offer. For anything that goes on without somebody, ask what they see when they are back, also if it has ended by then.
- **What is on its way from one place to another is in neither.** A ticket is gone from the database before its player is in the hotel, and whoever asked both in turn was told by both that they had never heard of it. The one that
  has begun with something has to say so, and have whoever asks wait.
- **A list of where things are may leave some out that everybody finds all the same.** The list of what is in which bundle has the back of the hair for less than half of all hair. Clients load the bundle for the front and find both, so
  nobody ever saw what was missing. Count what a list names against what is really in the files.
- **That something is written down does not mean that it holds.** The switch for trying rooms out is part of a text that is kept for the client. The emulator reads that text when somebody comes in and leaves the switch off on purpose, in
  a line that is easily taken for the usual beginning of a field.
- **What cannot be told must not have happened.** A packet that was too long was noted in the log and dropped, and the change it told of stood. In a trade somebody could give their things for what was no longer on the table. Where two agree on
  something, make the packet first, and do nothing if there is none. Try each list with as much in it, and as much written on each piece, as the database holds.
- **Whoever is asked again has not answered yet.** A yes was taken back, and that it had been for good was kept beside it. The clients asked both once more, and one of the answers was there already. Whatever has a client ask anew has to let
  go of the earlier answer.
- **Told is not heard.** What was said on a line that dropped a moment later was taken for known. A client has heard something once it has answered what it was asked after that; until then it is kept.
- **A test with the store in memory says nothing of what is read from the database.** The switch for trying rooms out was mended and tested, and with the old line back in `table.rs` every test passed still. Put the fault back where it was, and not only somewhere on the way.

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
- **"Not here yet" grows old.** Of a dozen such lines some had been done long ago, and others were small gaps that nobody had come back for. Go through them when a subject they wait for is finished.
- **A piece on loan has two numbers, and an `ItemId` may hold only one of them.** What a box has picked is the hotel's number alone, so whether something is on loan is asked of the item that is found, not of the
  number it was found by. Packets write `shown()`, and whatever a client names goes through `know_items`.
- **What triggers hear and what the monitor says are two things.** That a deal came to nothing was noted along with telling the triggers, so whatever they were not to hear of was missing from the monitor as well.
- **The rooms of the wired tests take five boxes to a stack**, and leave out the rest without a word. A message that is never whispered may just be the sixth.
- **Count what waits for a client in bytes, and try it with real sockets.** The queue held 256 packets. No test ever had more than that at once, and the first crowd of 1500 lost all but two of its clients within a second.
- **A limit hides what is behind it.** Of 7000 boxes the emulator lets 200 go off in a second, so a room full of them looked fine. Only without the limit could be seen that each stack had its own packets and each switch of a lamp its own
  `UPDATE`, in a queue without an end.
- **After making something faster, count again.** Packets were gathered in one place while another sent them off after each stack; the time was a little better and the number of packets was the same to the last one. The number told.
- **How long ago something was is another number tomorrow.** A recorded answer had in it how long a rank was over that ended in 1970, in lots of 28 hours. It held for the first day.
- **Run both over the same thing and compare what is left.** The migrations were right by every test that was written for them; a dump of both databases showed within a minute that a trigger had another `sql_mode`. The emulator uses one connection for
  all of its migrations, and what the first of them says holds for the rest.
- **What the tests go over has to be held against what it stands for.** `schema.sql` was to be what the emulator's migrations leave, and in five columns it was not. Now a test makes that database and compares the two.
- **A build folder grows without an end.** After some days it was 56 GB, and the compiler gave up with an error that says nothing of a disk but in its last line. `cargo clean` and `CARGO_INCREMENTAL=0` for the large suites.
- **A check on a class in the Java counts for what is made from that class too.** `InteractionTeleport.class.isAssignableFrom` takes in the tile for the
  club, and a list of names here had left it out, so it was sold alone and led nowhere. Look up who extends a class before writing its names down.
- **A new name is not done until the tests over a database have run.** `cargo test` was green after the rename, for those tests pass without a database. One of them compared the name of the server with a recording.
- **What comes before the check counts too.** `InteractionOneWayGate.onClick` calls `super.onClick` before it looks where somebody stands, and that alone tells wired. Read what a method inherits, not only what it adds.
- **An address has more than one spelling.** Java writes `2001:db8:0:0:0:0:0:1` and Rust `2001:db8::1`. Whatever is looked up by a text that the emulator wrote has to be tried in its spelling as well.
- **Who says that a word may be said is not who may say it.** "May write any word" was taken for every text somebody writes. In the emulator it holds for the motto of a bot and nowhere else. Look at who asks for a permission, not at its name.
- **A room that is to be copied has to have written down what it holds.** Bots and pets were where they had been when the room was opened. Whoever reads what an open room keeps asks it first, and goes on when the
  token it was given is let go of (`once_written_down`): that happens when the room has written and also when it is no longer there, so nobody waits for ever.
- **What a command does, wired does not hear of.** The emulator's commands set a dance or a thing in the hand themselves, past the code that tells the boxes. Two tests here had been written the other way round.
- **Read the order of two statements as if it were a rule.** A pet sits down before it is turned to whoever brings it, and who sits does not turn; the other way round it looks right and is wrong.
- **Open an empty hotel now and then.** A query that is itself a setting was empty in a new one, and the hotel complained each time it opened. Every test had something in that place.
- **A program tells on another thread what it does there.** A test that listens for its own thread alone waits for ever for what the pool says.
- **Whoever writes to itself never hears that all others have gone.** The hotel's thread holds a sender to its own inbox, so a test that ended left its hotel and all of its workers behind. After some 770 tests the machine that checks every
  push had no threads left, and all that came after failed at once with "Connection reset by peer". It never showed on a larger machine. When many tests fail together, look at what they share and at how many threads there are.
- **What is written down in a moment is not there at all before.** A test that waits for a number to be right has to put up with its entry being absent: `get`, not `[...]`.
- **What waits for different rooms does not come back in the order it was asked.** Somebody who chose two gifts one after the other got the second now and then, and a test that failed
  one time in 25 was right about it. What may happen once only is taken note of when it is asked for, and not when it is done.
- **Look at a profile before saying what is slow.** A full room was thought to be busy telling everybody everything. Six tenths of it went into finding the way, and most of that into looking all over the floor for a way to
  squares that somebody stood on. What can be known from the target alone is asked first, and whether a step would be of any use before whether it may be taken. The old search was run beside the new one over 4.5 million questions to
  see that nobody walks any other way.
- **A list that stops at the first thing that is refused loses the rest.** Three thousand pieces out of a room were written down one at a time, each with a wait for the disk, while every purchase in the hotel waited behind them for two
  seconds. If one was refused, those after it were in the room again once the hotel had been restarted. Many of a kind go in one transaction, and one at a time only if that fails. Copying a room looked worse and was not: it had been
  in a single transaction all along.
- **A number that nothing has yet is not harmless.** A new hotel had seven pages that sell rooms 50 to 56, and no rooms. That looked like offers that do nothing. The fifty-second room somebody made would have been for sale to everybody
  for 30 credits, with a copy of everything in it. Whatever names something by a number it is to get later has to be let go of before anybody can make it.
- **What somebody is owed must not hang on a thing that somebody else has.** Sales were read together with what was sold. As soon as the buyer had made credits of it, the seller was owed nothing any more, and no test noticed, for in all of
  them the buyer kept what they had bought. An inner join is a condition: ask what is no longer found once the other row is gone.
- **A future does nothing until somebody waits for it.** The hotel said that it was open, read what it needs for some tenths of a second, and only then began to listen for whoever wanted it closed. A release was given up over it: the hotel
  was asked to stop in between, as the first program of a container, where a signal nobody listens for is thrown away. Whatever must not be missed is listened for before anybody is told that they may ask.
- **A hotel's tables do not all compare texts alike.** Nobody could enter a room in one: `room_models` was `utf8mb4_unicode_ci` and `rooms` `utf8mb4_general_ci`, and MariaDB takes no question that holds a text of one to that of the
  other. The emulator's migrations leave such tables as they are, so there are more of those hotels. The tests never saw it, as both of their databases happened to match there. Now each table in them compares in another way, which
  brought up three more.
- **What a file says is only heeded where it is asked.** The hotel read `sellable` in `FigureData.json`, and asked for it only of clothing that some furniture holds, as the emulator does. What was marked sellable and in no furniture
  everybody could wear. The question has to be asked of everything somebody wears, not of what another list already took for sold.
- **Two ways of doing the same thing drift apart.** A single piece was picked up with everything that comes of it, and everything at once by a list of its own, where half of that was missing: a box that somebody had just broken went, and
  its prize with it. The same was true of furniture that wired moves and that somebody moves by hand: a plate stayed down with nobody on it. The emulator has one `onPickUp` and one `onMove` for that. When something has several ways in,
  lay them side by side, line by line, and let one helper do what they have in common.
- **A test must not stand on the edge of a minute.** An offer had been put up exactly ten minutes ago, and how many minutes it had left was right only once a second had gone by. It failed one day, when a machine was quicker than that. Put a
  time that is counted from now in the middle of what it is rounded to.
- **A key that looks like its own may be somebody else's.** Friends, groups, the pads of the soundboard and the log of chests each had a constant for their key at the desk, and all four were the same number, so each waited for the
  others, and all of them for the hourly cleaning. Before taking a number, look at which are taken; and what may take long goes in small parts, for others to come in between.
- **Taking something back takes back all that rests on it.** Somebody who had confirmed a trade and then took back that they accept still counted as having confirmed, so the trade went through without them. When a step is undone, go
  through everything that was only said because of that step. The same goes for what belongs to whoever has a thing: a promise ended when its statue was traded, and not when it was sold, which is the other way for it to change hands.
- **What was read is old by the time it is used.** The shop was read again while somebody was buying a limited copy, and the copy was in the new shop as one that was left. Whoever got its number next was refused, it was put back, and the
  edition could never be sold out. When something is swapped for what the database said a while ago, look at what was on its way meanwhile, and tell "it is gone" from "it went wrong": only the second is to be put back.
- **How fast a question is depends on what the database guesses.** A page of the log of chests took more than a second, and a clever question took two thousandths of one. In a table that had just been filled, whose numbers the database
  had not counted yet, the same clever question went on for minutes. Measure on tables that nobody has analysed as well, and prefer plain questions with one way to answer them, even if the program has to do the rest.
- **What was looked at has to be what is taken.** The recycler looked whether somebody had eight things, and then took those that could be taken. What lay on the table of a trade they had, and it could not be taken, so they got a box for
  nothing, as often as they liked. The emulator takes such things out of the inventory, so there it never came up. Ask for what is to be given up in the same way as it is taken, and never let a list leave out what it could not take
  without looking at how many are left.
- **A limit has to count what is on its way.** Somebody who might keep two bots asked for ten in one go and had eleven, for each time they were counted before the last had come. The same went for boxes and seeds: a room for ten pets took
  as many as were opened at once. The emulator does one thing after the other, and so counts right without a thought. Wherever something is asked for here and answered later, count what has been asked for as well, and have an answer come
  whatever becomes of it. A test only shows this if it sends everything in one go; one after the other, it passed.
- **What was planned for later has to ask whether it is still meant.** A snowball burst two seconds after it was thrown, whichever round there was by then, and somebody who was out was taken off the field even if they played again. The
  same goes for the database: a reward was handed out because the hotel remembered that it was still to be had, and somebody who came back quickly was remembered as they had been before. Whatever happens after a while says what it was
  meant for, and looks whether that is still so. When this was found for one sort of reward, the others that are given the same way were not looked at, and quests could be paid twice for as long again.
- **A name that is copied is not a thing that is understood.** "Kick all" in the staff's window sent the furniture home and left the people, for the emulator calls `ejectAll` there, and that is about furniture. It was carried over to the
  letter, with a remark that said so, and nobody held it against what the button says and asks. When what is copied does something odd, look at what whoever presses it is told, before calling it the emulator's way.
- **A table that was replaced is still in use until it is gone.** The ranks had been moved to a table of their own, and the website went on reading and writing the old one. Staff changed a rank there, were told that the hotel used it now,
  and nothing changed. As long as both are there nobody sees it, for nothing fails. When something is moved, move everybody who uses it, look for its name in every program that is on the same database, and take the old one away.
- **Undoing something undoes every place it is kept.** A mute was in the settings and in what was done to somebody, and lifting it cleared only the first. The second put it back at the next login.
- **What holds something has to give it back when it goes.** Chests were emptied before they were recycled, and jukeboxes were not, for the discs are in a table of their own and nothing on the jukebox says so. Whenever something is done
  away with, look for every table that names it.
- **An answer that is too long is no answer.** Everything somebody asked for was put in one message, and beyond a length nothing at all was sent; whoever had collected the most saw nothing. Where a list grows with what somebody has, try it with
  as much as they can have.
- **What is hidden is hidden everywhere or nowhere.** An invisible room was left out of the tabs, and was there for whoever asked for one block of a tab by its name, typed a text in it, or used a list of an older client. The rule stood in
  each list by itself, and the emulator had put it in where somebody had noticed. Look for every way to the same thing, and have them all go through one rule.
- **What is not shown can still be asked for.** The page of the club left the cheaper offers out, and sold them to whoever sent their number. What is left out of a list has to be refused by whatever sells from it, and best by the very
  same rule: one function that both of them ask.
- **What is done once a month may be a year behind.** The date of the next payday was moved on by one month at a time, and a hotel that had been closed held them all one after another. Whatever comes back at set times has to know what
  to do about those it missed.
- **What costs nothing is done without end.** Lines that the filter hid were thrown away before anybody counted them, and so somebody could have the staff called for each of a thousand. Whatever has an effect, even one that nobody in
  the room sees, has to count towards how much somebody may do.
- **Take out until there is nothing left to take out.** Colours were taken out of a line once, and what remained of `@r@red@ed@` was a colour. Whatever is removed from a text can put together what was to be removed, so look again
  after it, and look at what the client reads rather than at what the emulator takes out.
- **No answer is not a no.** A website that waited too long was told that its order had failed, and the order could still be carried out; one that gave somebody money was told that it was done, whatever came of it. Whoever gives money
  back by what they hear needs three answers: it is done, it is not, and nobody knows. Say the third one when it is so.
