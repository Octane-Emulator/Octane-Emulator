# Polaris-rs — architecture

A rewrite of the Polaris emulator in Rust. The existing client speaks a fixed protocol and the
existing hotel has a fixed database, so neither is up for redesign: everything here is judged by
whether the current client can talk to it unchanged.

## Why the core comes first

The Java emulator is 601 369 lines across 5 716 files, with 2 090 of them in the packet layer.
Nothing of that size gets rewritten by starting at the edges. More importantly, the one thing Rust
makes genuinely hard is exactly what sits at the centre of a Habbo emulator: `Room`, `Habbo`,
`RoomItem` and the wired handlers all reference and mutate one another, from several threads. Get
that wrong and the rewrite becomes `Arc<RwLock<…>>` on every field — the verbosity of Rust with
none of its guarantees, plus deadlocks. So the ownership model is decided before anything is built
on top of it.

## What the reference implementation already settled

Read out of the Java before writing any Rust, because these are contracts, not choices:

| Thing | Value | Where |
|---|---|---|
| Frame | `[u32 BE length][u16 BE header][body]`, length excludes itself | `GameByteFrameDecoder`, `GameByteDecoder` |
| Max frame | 417 792 bytes (320×320×4 camera image + 8 KiB) | `GameByteFrameDecoder` |
| Strings | `u16` byte count, then UTF-8, malformed replaced not refused | `ClientMessage.readString` |
| Booleans | one byte, true only when exactly `1` | `ClientMessage.readBoolean` |
| Doubles | IEEE 754 big-endian, raw bits | `ServerMessage.appendDouble` |
| Header range | 11 … 10 322, 752 incoming | `Incoming.java` |
| Room tick | every 500 ms | `RoomCycleService.CYCLE_MS` |
| Room placement | `roomId mod workerCount`, one worker per room, 2…16 workers by default | `RoomCycleService.workerOf` |

That last row is the find that shapes everything. The Java already guarantees that **a room only ever
runs on one thread**, and its own comment says why: "A room always runs on the same worker, picked by
its id, so a room that lags only holds up the rooms on its worker". The design is already an actor
model — it is just enforced by convention, and every `synchronized` block in the room code (1 015 of
them across the codebase) is insurance against that convention being broken.

## The ownership model

Rust can make that guarantee structural instead of conventional.

- A **room is owned, not shared.** Its state lives in the shard worker that owns it and is reached
  only through `&mut Room` inside that worker's tick. There is no `Arc<Room>`, no lock, and no way
  for another thread to hold a reference — the borrow checker refuses it rather than a code review
  catching it.
- **Everything else talks to a room by message.** A session that wants to walk, speak or place furni
  sends a command down an `mpsc` channel to the room's shard; the shard applies it at the top of the
  next tick, in order. This is what the `synchronized` blocks were protecting, expressed as a queue
  instead of a mutex.
- **Sessions are owned by one thread**, the hotel's, which hears of everything they do in one queue. A
  room pushes packets back to a client by handle, never by touching its session.
- **Shared immutable data** — furnidata, catalogue, element definitions, localisation — is loaded
  once and held behind `Arc<…>` with no interior mutability. Sharing is free when nothing writes.
- **Cross-room traffic** (messenger, groups, hotel-wide announcements) goes through a router actor
  rather than letting one room reach into another.

What this buys, concretely: a deadlock becomes unrepresentable, a data race becomes a compile error,
and a slow room still only delays the rooms on its own shard — the same isolation the Java aims for,
now guaranteed.

What it costs: a command that wants an immediate answer needs a reply channel instead of a method
call, and some of the Java's "reach across and read that room's field" conveniences have to become
explicit requests. That is the price, and it is paid once, in the core, rather than everywhere.

## Layering

Each crate may only depend on the ones above it.

| Crate | Holds | Status |
|---|---|---|
| `protocol` | frame codec, body reader/writer, headers | **done**, 45 tests, byte-exact against Java |
| `runtime` | shard workers, room ownership, tick loop | **done**, 20 tests |
| `net` | policy probe, rate limiting, keepalive, WebSocket transport | **done**, 63 tests; TLS not yet |
| `session` | who may connect, and what must hold before a login counts | **done**, 39 tests |
| `game` | rooms, units, items, wired | floor, walking, running rooms, plain furniture, chat, bots, pets and the first wired **done**, 466 tests |
| `persistence` | MariaDB access, migrations | **done**, 40 tests |
| `badge` | guild badge codes and their pictures | drawing **done**, 8 tests; no guilds yet |
| `server` | the hotel: sessions, accounts, going to rooms, the queries | logging in, rooms, the navigator, making, setting and deleting rooms, rights, kicks, bans and mutes, walking, furniture, chat, bots, pets, the first wired and the first commands **done**, 412 tests |

`protocol` has no runtime, no sockets and no state on purpose: it is reusable by tools and testable
exhaustively, and a packet bug can be reproduced without starting a server. `net` is being built the
same way round: its rules — which connections are policy requests, which packets are dropped, when a
quiet connection is hung up on — are pure decisions over a clock and a counter, written and tested
before any socket exists. These are the rules a hostile client probes, and a rule that can only be
exercised by opening a connection is a rule that will not be tested properly.

What the connection layer has to honour, read out of the Java pipeline:

| Thing | Value | Where |
|---|---|---|
| Transport | WebSocket, binary frames, aggregated | `WebSocketChannelInitializer` |
| Max WebSocket payload | 500 000 bytes, above the 417 792 game frame ceiling | `MAX_FRAME_SIZE` |
| Policy probe | first byte `<` answers the Flash cross-domain policy and closes | `GamePolicyDecoder` |
| Keepalive | ping every 30 s, close after more than 60 s of silence | `IdleTimeoutHandler(30, 60)` |
| Per-kind limit | 11 of a kind pass per window, the twelfth is dropped | `GameMessageRateLimit` |
| Global limit | 51 pass per window; the four room-entry packets are exempt | `GameMessageRateLimit` |
| Drop ceiling | more than 200 drops in one second closes the connection | `packet.rate.limit.disconnect_after` |

The room-entry exemption is the one to keep in mind when touching any of this: it was added because
the global limit swallowed a room-load request and the player got a black screen until they left the
room. Three of those rules have an off-by-one or a window wider than it looks, and all three are
reproduced and documented at the field they affect rather than tidied.

## Fidelity discipline

Every group badge, every room and every user is stored as data the current client already renders,
so a "cleaner" rule silently changes the live hotel. The rule for this rewrite is therefore:
**reproduce the behaviour, document the quirk, do not fix it in passing.** Where the Rust genuinely
deviates it is called out in the API docs, and only ever to refuse something the reference
implementation would have put on the wire corrupted — never to change a value a client can see.

Fidelity is checked, not asserted. While a module is being ported, the emulator's own classes are
compiled unmodified and run over made-up input, and what they answer is written to a golden file under
that crate's `tests/golden/`. The tests named `fidelity` hold the Rust to those files. A golden file is
never edited by hand: that would hold the port to nothing.

The Java is a scaffold and leaves the repository when its module is finished; the answers stay. The
last commit that has it is `6122213`, where CI also ran it and got every golden file back unchanged.
The classes came from Polaris at `59b821d`, and every one of them is the same on its `dev` branch, which is
what the rewrite follows from there on: `main` is behind it. To ask the emulator something new, or to see
whether a later version of it answers differently, take `tools/java-oracle/` from there:

```bash
git worktree add ../polaris-rs-oracle 6122213
```

What the hotel tells its clients, in `crates/server/tests/golden/packets.txt`, came the same way from
`dev` at `3b10d6a`: the composers were the emulator's own and only what they ask was made up. Its
opening comment says what every field is, which is all it takes to ask the same again. So did
`inventory.txt`, `chat.txt`, `commands.txt`, `bots.txt` and `pets.txt` beside it, `furnished_rooms.txt`,
`furniture_kinds.txt`, `chat.txt`, `orders.txt`, `bots.txt` and `pets.txt` in `game`, and `badges.txt` in `badge`.

**The rewrite is at `7dcb420` of `dev`.** Whatever could be asked again was, there and at `3b10d6a`: nothing
had changed but that there is a kind of furniture more. The composers behind `packets.txt`, the handlers and
composers behind `navigator.txt`, `estate.txt`, `settings.txt` and `regime.txt`, and the classes behind
`badges.txt` are the same in both. Deleting a room takes it out of competitions there, and so it does here.

The golden files have since been renamed after what is in them, and their opening comments shortened;
the answers are the same.

## Quality gates

Enforced in `Cargo.toml` at workspace level and in CI with `-D warnings`:

- `unsafe_code = "forbid"` — no exceptions anywhere.
- `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented` denied in library code; tests opt
  out explicitly, because an assertion is supposed to panic.
- `indexing_slicing` denied — a malformed packet must not be able to panic the server, so buffers
  are read through `get()` and slice patterns.
- `cast_possible_truncation`, `cast_possible_wrap`, `cast_sign_loss` denied — the bugs this rewrite
  is meant to leave behind are mostly sign and width mistakes in the packet layer.
- `missing_docs` on, `clippy::pedantic` on.

## Where async stops

The game core is synchronous: a room cycle is ordinary work on state one thread owns, and making it
`async` would buy nothing and cost the borrow checker's help. A hotel's sockets are the opposite —
thousands of them, nearly all idle, which is the one shape a thread each is wrong for.

So the two live on different sides of one seam, and the seam is the `net` crate's public surface. A
consumer writes through `Outbound`, an ordinary `Send + Sync` handle, and reads `ConnectionEvent`s
from an ordinary `std::sync::mpsc` channel. No `async fn` reaches the game, and no room's state
reaches the runtime. The only things that cross are a queue of bytes and a queue of events.

Two consequences worth stating, because both are decisions rather than accidents:

- **Dropping every `Outbound` closes the connection.** A consumer that turns a session away, or
  whose session is torn down, needs no separate close. It also means a connection nobody can write
  to cannot sit there holding a socket.
- **A client that cannot keep up is closed, not buffered for.** The write queue is bounded; past it
  a write fails with `Backlogged` and the connection is asked to close. An unbounded queue is a
  server one slow client can exhaust, and a client that far behind is not playable anyway.

Deliberately not here yet: TLS, the optional WebSocket crypto handshake (`crypto.ws.enabled`, off by
default in the reference implementation), and the HTTP side-services its pipeline also carries —
auth, the CMS API, badge and profile images, stats. Those are a web server's work that happens to
share a port, not the game transport, and mixing them in would make the transport harder to reason
about than it needs to be.

## The front door

Everything a client says at the door is attacker-controlled: the address it appears to come from,
the release it claims to be, the ticket it offers. So `session` is written the same way round as the
other two — pure decisions, tested exhaustively, no socket and no database behind them.

| Thing | Value | Where |
|---|---|---|
| Connections per visitor | 20 | `ws.connections.per_ip` |
| Failed logins before a block | 10 in 5 minutes, blocked for 10 | `login.sso.*` |
| Failure table size | 100 000 visitors | `GameConnectionLimits.MAX_ENTRIES` |
| Ticket length | 128 characters (a 512 guard is checked first and never bites) | `SecureLoginEvent` |
| Client release | `NITRO-3-6-0` by default, shape-checked before comparison | `ClientReleaseGuard` |
| Login checks, in order | encryption, release, ticket, already-logged-in, block | `SecureLoginEvent` |

Three things in here are worth knowing before changing any of it.

**An IPv6 client is counted as a whole /64.** An IPv6 line comes with one, and moving within it is
free, so counting per address would let any such client reset its counters at will. Rust lets this be
said properly: a visitor is built from an `IpAddr`, so the reference implementation's "the string
itself when unparsable" case cannot arise, and an IPv4-mapped address is unwrapped so the same
person is not counted twice depending on how the server listens.

**The failure table is bounded, and eviction prefers the unblocked.** It is keyed by something the
client chooses, so an unbounded one is a server that enough addresses can exhaust. Evicting a block
would be worse than not tracking it: a blocked visitor could clear their own block by connecting
from enough other addresses to push their entry out. An entry serving no block always goes first.

**A trusted proxy that forwarded no address leaves a connection uncounted.** It is a gap, and a
deliberate one: the alternative is counting every client behind that proxy as a single visitor,
which would cut the hotel off from all of them at once.

Whose ticket it is, and everything that follows from knowing, needs a database, and is in `server`.

## Where the settings come from

[`config`](../crates/server/src/config.rs) reads the emulator's `config.ini`, in the same way as Java reads its
`.properties`. As there, what is in `emulator_settings` goes before the file. A test holds `example/config.ini`
to the settings the server asks for, and to what it takes without them.

| | The emulator | Here |
|---|---|---|
| The environment | `DB_HOSTNAME` and its like, instead of the whole file | `POLARIS_DB_HOST` and its like, each before the file |
| Letters outside ASCII | Latin-1 | UTF-8 |
| Connections | 25 to 100 in its example | 10 to 50 unless the file says so |

Not here yet: TLS to the database, `db.params`, `wired_emulator_settings`, and the settings of what is not
here itself.

## The hotel

`server` joins the layers. Five kinds of thread work in it, each owns what it works on, and none waits
for another:

| Who | Owns | Is told | Tells |
|---|---|---|---|
| the network's tasks | the sockets | packets to write | the hotel: opened, a packet, closed |
| the hotel's thread | every session: who is in, and where | all of it, in one queue | the desk, the rooms, the clients |
| the desk's clerks | a database connection each | a question | the hotel, with the answer |
| the studio | nothing | furniture whose drawing nobody has looked at yet | the piece itself, which ways it can face |
| the rooms' workers | the rooms | who comes, walks and goes | the clients, and the hotel when somebody has left |

**The hotel's thread never asks the database itself.** A slow query would hold up everybody. It hands
the question to a clerk and goes on; the answer comes in through the same queue as everything else, by
which time the client may have gone, or asked for another room. So an answer names what it answers, and
one that is no longer wanted is thrown away.

**What is written about one user is written in order.** Questions about the same user go to the same
clerk. Without that, somebody who logs in twice in a row could be written down as gone after they were
written down as in.

**A room opens once its furniture is known.** Whoever comes to a room that is not open waits while a
clerk reads what is in it, and so does everybody who comes meanwhile. If it cannot be read, nobody gets
in: a room that opened empty would have people put things where others already are.

**A piece of furniture is always in one place.** It is in somebody's inventory, on its way into a room,
or in a room, and only the hotel's thread moves it on. A request to put something down takes it out of
the inventory there and then, so asking twice puts down one; the room answers that it stands or that it
was refused, and if the room goes before it has answered, everything on its way there goes back. The same
holds for bots and pets.

**Everything about furniture, bots and pets is written by one clerk**, in the order it happened. When the
hotel closes, the rooms go first and what they still had to say is written after them.

**The crate is laid out by subject.** An account, a room, furniture, bots, pets, chat and a session
each keep together what they are, what a client is told of them and how they are read from the database. A
new subject is a new folder.

**How a connection is closed says whether to come back.** The client reconnects by itself after any close
but one with code 1000. That one is for whoever should stay away: a ticket nobody knows, a ban, a login
from elsewhere. A database that does not answer and a hotel that is closing are neither of them the
client's fault, and it is left to try again.

Where it differs from the reference implementation, and on purpose:

- **A ticket is used up by whoever gets in with it**, in one statement. Of any number of clients that
  offer the same one at the same moment, one gets in.
- **A ticket has to match exactly.** The column it is in ignores case and accents; comparing them again,
  byte for byte, does not.
- **Somebody turned away by maintenance is told so with the client's own disconnect reason**, where the
  emulator shows an alert.

Not here yet: ringing a doorbell and having somebody answer, the queue of a full room, permissions
given to one user, and going on with a session after the connection was lost. The last one shows: the
emulator puts the ticket back for a while when a line drops, so its client gets in again by itself. Here
the ticket is spent, and whoever loses their connection has to load the page again.

## The navigator

How people find a room. [`browse`](../crates/server/src/navigator/browse.rs) decides what a tab shows and
what a text finds, and asks for rooms by naming a shelf: *those of the groups they are in*, *what this text
finds*. A clerk fetches them. So the rules can be held to the emulator's without a database, and the
queries to a real MariaDB without a hotel.

**How many people are in a room is for the hotel to say**, not for the database. It goes along with the
question. It is written to `rooms.users` as well, as websites show it and a text finds the busiest first.

**A text is looked for in two ways**: in the database for all rooms, and in memory for those of one tab.
The emulator has both, and so has this. A test runs a couple of hundred texts through both.

What looks odd and is the emulator's: `roomads_view` folds up with `official-root` and `favorites` with
`popular`; a tab that is opened by itself hides nothing; and categories for higher ranks are shown to
everybody, though they cannot be opened.

| | The emulator | Here |
|---|---|---|
| Rooms in a category | those it has in memory: the hotel's own, those whose owner is in, and whatever else somebody has looked at of late | the hotel's own, those whose owner is in, those with people in them and those with something on |
| Rooms with something on, and staff picks | only those in memory | all there are |
| Hidden rooms among staff picks | gone for everybody once somebody has looked who may not see them, until the navigator is read again | hidden from those who may not see them |
| Popular rooms | are up to a second old | are as they are |
| Where the window is | is written down together with somebody's statistics | at once |
| A search that could not be written down | is listed until they leave | is not listed |

Not here yet: putting something on, picking them as staff, the lists older clients ask for (`SearchRooms*`, `RequestPopularRooms` and their
like), rooms by the ids of another hotel, and plugins that change what is found.

## Having rooms

Making a room and being rid of it, calling one home, one's favourites, and liking those of others.
[`Wish::check`](../crates/server/src/room/estate/mod.rs) decides whether somebody may have the room they
ask for, without a database, and is held to what the emulator's own handler answers. Whether they have too
many already is asked by the clerk that makes it, so that nobody gets one more by asking twice at once.

**A room that is deleted is closed first.** From the moment its owner asks, nobody gets in, whatever was
looked up before. Once everybody is out, one clerk gives each thing back to its owner and deletes the room
after that. The same clerk writes down all that is moved, so nothing can be put away twice. If something
goes wrong halfway, what was given back stays given back and the room is still there, to be deleted again.

What looks odd and is the emulator's: notes on the walls are not given back; blanks at the ends of a name
count towards its length, but not towards there being enough of it; any number can be called home, whether
there is such a room or not; somebody with too many favourites is not told so; and most of what is wrong
with a wish is not answered at all, since a client would not have let it be asked.

| | The emulator | Here |
|---|---|---|
| What somebody calls home | is written down when they leave | at once |
| A room whose group is gone | cannot be deleted | can be, as there is no group to delete first |
| A room without any floor plan | can be deleted | cannot be: it is not a room to this hotel |
| Trying to delete a room of somebody else | makes a ticket for the moderators | is only written to the hotel's log, until there are tickets |

Not here yet: quests and plugins that hear of a new room.

## How a room is set

The window in which an owner names their room, says whom it is open to and who may do what in it.
[`SettingsForm::apply`](../crates/server/src/room/settings/mod.rs) goes through what they send in the
emulator's order and says what the room is like then, or what is wrong. It needs neither a database nor a
room that is open, and is held to what the emulator's own handler answers to the same bytes.

**Nobody is told before it is written down.** Every client in the room asks for the room again as soon as it
hears that something has changed, and is answered from the database. The room itself gets one
[`Revision`](../crates/game/src/room/revision.rs) with all that matters to whoever is in it, and those at its
door go by the new settings as well. What a room is listed under goes the same way.

What looks odd and is the emulator's: a room that exists may be for 200 people and a new one for 250; what is
wrong with a tag may only show with the one after it, and then no tag is named; a tag that belongs to the
staff is told apart by its capitals; whoever is not in the club may only go back to walls and a floor of the
usual thickness; a time that is switched off is kept; walking under furniture only begins or ends on a square
once something on it changes; and turning pets away sends home all but the owner's, who are there already.

| | The emulator | Here |
|---|---|---|
| A room the emulator does not have at hand | cannot be looked at or set | can be, like any other |
| A room whose group is gone | still tells its number, and has admins to choose | has no group |
| A category that is not theirs | makes a ticket for the moderators | is only written to the hotel's log, until there are tickets |
| Whoever did nothing for longer than the new time | never falls asleep | falls asleep at once |

Not here yet: letting in who waits for a full room when more fit in, which comes with the queue. Whether the
pets of others may eat is kept and shown, and does nothing in the emulator either.

## Who may do what in a room

Rights given and taken, and people shown out, banned and muted. Who may do that to whom is
[`Party`](../crates/server/src/room/regime/mod.rs), which needs neither a database nor a room that is open,
and is held to what the emulator's own handlers do in thousands of cases. What comes of it is in
[`hotel/regime.rs`](../crates/server/src/hotel/regime.rs).

**Whatever is to outlive the room is written down first.** Rights and bans go to the clerk who writes about
that room, one after another, and only his answer changes anything or is told to anybody. For as long as the
room is open it keeps what has become of people since it opened, so that whoever was looked up before a ban,
and comes in after it, stays out all the same.

What looks odd and is the emulator's: whoever is not in the room can only be given rights by a friend, and the
room only hears of it if its owner is in the hotel and is their friend too; furniture goes back to whoever
loses their rights if they are in the room, and to everybody who had any if all rights are taken at once; the
hotel's staff can be banned by nobody, but only whoever tries to kick them is told so; a mute is only noticed
on speaking; "for ever" is ten years; and nobody is told when nobody is banned.

| | The emulator | Here |
|---|---|---|
| The lists of who has rights and who is banned | are in no particular order | go by name |
| Rights or a ban that could not be written down | hold until the room closes | do not come about |
| Somebody who is muted in a room | may still be when it is empty and somebody comes back | can speak once the room has closed |
| Whoever is banned while their client puts the room up | gets in | is turned away |
| A ban of somebody whose rank goes anywhere | is lifted when they come to the door | does nothing to them, and stays on the list until it ends |

Not here yet: the Kick Wars switch, with which everybody may show out everybody; the height people build at,
which their client is told with their rights; achievements for it, plugins that may stop it, and mutes by
wired.

## The database of a hotel that already exists

Two structures have to work: the one the emulator's migrations leave, and the one of a hotel that has run for
years, in `Old_setup/export.sql`. The database tests run over both. Where they differ, the emulator's own
queries and ours come to the same: over the old one, a room is only found by its owner's name when that is
typed with the same capitals.

A hotel moved to this server arrives with its data, a schema built by 278 Flyway migrations, and a
`flyway_schema_history` table recording them. That history is the only record of what has been done
to it, so how it is read is the decision with the most at stake in the project: get it wrong in one
direction and migrations re-run against live data, in the other and a healthy hotel refuses to
start.

Versions are timestamps, `V20261224160000__description.sql`, as the reference implementation's are.
Sequential numbering is the obvious scheme and the wrong one for a project with branches — two
people both write migration 279, both are right, and one has to rename theirs and everything that
referred to it.

**Flyway's fingerprints are not reinterpreted.** This crate's are its own, and it cannot reproduce
Flyway's for the migrations Flyway applied. Reimplementing that algorithm from documentation was
rejected: it could not be verified against a real Flyway-migrated database from here, and a wrong
guess means either re-running migrations on a live hotel or refusing to start a healthy one. An
existing history is instead *adopted* — its versions are taken as applied, with no fingerprint
recorded, because recording one that was never checked would be a lie shaped like a guarantee.
Migrations applied from here on carry one.

**What the fingerprint normalises is decided by what a checkout does, not by taste.** Carriage
returns are dropped, because the same file is `\r\n` on a Windows checkout and `\n` on a build
machine, and without this, moving between them invalidates every migration at once — whose obvious
remedy, switching the checking off, is the worst available outcome. Trailing blank space is
ignored, because editors add and remove a final newline freely. Nothing else: whitespace inside the
file may be inside a string literal that reaches the database.

**MariaDB does not roll DDL back**, so a migration of five statements that fails on the third has
applied two of them and there is no undo. A history row written only on success would leave that
database looking untouched by a migration that half happened, and the next startup would run the
whole thing again over the half already there. So the attempt is written first and marked
successful afterwards; a row that is not marked successful stops the next startup instead. There is
a test against a real server that proves the no-rollback claim rather than assuming it.

**A migration file is sent whole, not split on semicolons.** Splitting SQL is a trap — a semicolon
inside a string literal, or a `DELIMITER` block around a trigger, and the file is cut in the wrong
place. Sending it whole needs the server's permission to accept several statements per request.

That permission is what turns one SQL injection anywhere in the hotel into a script, so the first
version of this crate withheld it from the pool the game reads through, and said so in a comment.
The test written to prove it failed against a real server: **this driver asks for that permission on
every connection it makes and offers no way to decline it.** It is set unconditionally when the
connection is made, and the one method that takes extra capabilities lists it among those it refuses
to touch. The comment was false, and only a real server was going to say so.

What does hold is the other half. A statement sent with its values apart from its text is prepared
first, and a prepare accepts exactly one statement whatever the connection is allowed to do — so a
value that arrives from a player cannot become a second statement, because it never reaches the text
the server parses. That is made structural rather than conventional: the pool hands out a connection
type that offers the parameterised calls **and nothing else**, so writing a query by pasting a value
into its text is not something a caller can forget not to do, it is something the type does not let
them write. Migrations use a separate connection that can send whole files, and nothing a client
sends reaches it. Three tests hold this: that a prepared statement refuses a second statement, that
a value shaped like `x'); DROP TABLE mottos; --` is stored rather than run, and that the migration
connection does take a whole file.

**Out-of-order migrations are refused**, matching the reference implementation, which leaves
Flyway's `outOfOrder` unset. With timestamped versions this does happen — two branches, the older
merging second — and the migration has to be renamed. That is a nuisance; running it after a later
one has already run means running it in an order no database will ever see again.

The tables themselves are the emulator's, and grew as it did. [`DATABASE.md`](DATABASE.md) has the ones this
server is to have in their place, which it does not use yet.

## The floor of a room

A room's shape is a string its hotel stores: one character a square, rows separated by a carriage
return, a digit for that height, a letter for ten plus its place in the alphabet, `x` for no floor.
Sixty of these ship with the reference implementation and every hotel has built more on top of them,
so the reading of that string is a compatibility surface as real as the wire format — and it has
quirks. They are kept, each named where it is kept, because a room whose floor quietly changed
height is a worse surprise than a room that keeps doing what it always did:

- A character that is none of the above comes out at **height nine**, because the reference
  implementation adds ten to the character's place in the alphabet and something not in the alphabet
  has place minus one.
- A row of the wrong length is **no floor at all**, the whole row. One shipped model, `the_den`, has
  a row of twenty where its other forty-five are sixteen, with bytes below a space in it — so a
  hotel running the reference implementation has that hole in its floor today, and the room works
  only because the row is thrown away. The quirk cannot be fixed without changing a room that
  people have been building in for years.
- A door takes **the height of the square in front of it**, which is what makes a door set into a
  wall stand level with the room. Where there is nothing in front to take a height from, the door is
  left as the model wrote it — `custom_model`, whose door is on a wall with another wall beside it,
  depends on that.

Three things are refused rather than carried over, because each leaves a room nobody can enter and
nothing saying why: a model with no floor in it, a model whose door is outside it and which has no
open square to fall back to, and a model larger than 256 squares a side. The last is not a defence
against an attack — a model is hotel data — but against a typo: nothing real comes near it, while a
row length with an extra digit would otherwise ask for an allocation measured in gigabytes.

**The stacking height a tile sends to the client is held to the emulator's own code.**
`tests/golden/heights.txt` is what its `StackHeightCode` answered, and it settled one decision
outright: heights are kept in
floating point, as the reference implementation keeps them, rather than counted in the 256ths the
wire format uses. Counting in 256ths would be exact and would make comparisons exact; it was
rejected because furniture heights arrive as decimals and are added up as decimals, so three items of
0.3 reach the client as 230 there and would reach it as 228 here. Two 256ths is visible when
furniture is meant to line up, and nothing about being more exact makes a hotel's furniture sit where
its builder put it.

## Walking

Two halves: `walking/search.rs` finds the way, `walking/unit.rs` takes it one step a cycle.

**The paths are the emulator's, square for square.** The golden file has what the emulator's own
`GridSearch` found across 616 rooms made up at random: walls, seats, steps, people
standing about, squares the walker may override, and every combination of the room's settings. The
Rust has to find the same path in each. Three things in there are worth knowing:

- **A diagonal costs eleven against a straight step's ten.** The emulator also has a fourteen, which
  is what a diagonal measures, but only code nothing calls any more reads it.
- **The climb onto a seat is measured to where the unit was sent, not to the seat.** For somebody
  clicking a chair that is the same square. It differs only on a seat the walker may override,
  passed on the way to somewhere higher; it is kept, and named in the code.
- **Somebody by the door does not stop a path being planned, but does stop the step.** The search
  makes an exception within two squares of the door and the step makes none, so a unit sets off and
  stops short if they have not moved on by the time it gets there.

**The search owns its working state**, where the emulator reuses one set of buffers per room behind a
lock and its searches take turns.

**There is no clock.** The emulator gives up after 25 milliseconds and the unit stays where it is, so
whether a click works can depend on how busy the machine is. A search ends on its own: each square is
expanded at most once, and a floor has at most 65,536.

**A unit is told to the clients as where it was and where it is stepping to.** `Unit::announce` hands
out that record and moves on where the next one starts from, so one call serves the whole room. Two
details of the emulator's packet are settled rather than copied: statuses come in a fixed order,
where the emulator walks a hash map whose order changes from run to run, and stopping a unit drops
its path, where the emulator keeps the old squares and could walk them after a roller moved it.

What stands on the floor reaches the walkers through `walking/surface.rs`: how high a square is, and
whether somebody can walk, sit or lie there. Riding is not here yet.

## A running room

`Room` is the floor, the people on it and the rules, and the first thing here that a shard can run. It
is driven by commands, such as `Enter`, `Walk` and `Place`, and by its own cycle, and answers by sending
packets to the `Client` of everybody in it. `Client` is a trait, so the room knows nothing of sockets,
and its tests read what each client heard.

**What the clients are told is the emulator's, byte for byte.** Every packet a room sends is compared
with whole frames written by the emulator's own composers.

**A visit has a number of its own.** Commands name the visit and not the user, so a request still on
its way from a connection that has been replaced, its goodbye above all, cannot touch the user's new
visit.

**A visit ends in one place.** Whatever the reason, the square is freed, the others are told and the
client hears why. If the room itself goes, because it was closed or because it panicked, the client is
dropped, and the drop is what the session has to listen for.

Where this differs from the emulator, on purpose:

| Thing | The emulator | Here |
|---|---|---|
| Order of turns in a cycle | a hash map's | the order people came in |
| Clicks over the limit of fifteen a second | the last is kept and answered in place of the next one, so the unit goes to the older of the two | the last is kept and answered at the next cycle |
| Being asleep | a flag, and also a number of cycles that ignores the room's own setting | one flag, which is what the clients were told |
| Clicking a seat that a bot or a pet is on | somebody walks up next to it and stops there | they stay where they are, as when a person is on it |
| Leaving by the door | 500 ms after the step | at the next cycle, which is the same 500 ms without a second clock |
| A model with an uneven row, `the_den` | the client is told the floor is 15 wide where it is 16, and reads it out of step | the true width |

An empty room asks its shard to close it after half a minute. Not here yet: teleporters, signs, the place people have among those with
most badges, which their client is told is none, and the reading of the client's own packets, which
comes with joining this to `net` and `session`.

## Furniture

`furniture/` in `game` knows what a thing is, where it may stand and what stands where. It says nothing
to anybody: `room/furnishing.rs` takes the requests, tells the clients, and enters in the room's
`Ledger` whatever has to outlive the room.

**What becomes of a room is the emulator's.** The golden file has rooms the emulator ran, in which two
people put down, moved, turned, used and picked up things at random and walked about among them, with
every packet about furniture and people that either was sent. The Rust is asked the same and has to
answer the same.

**Some six hundred behaviours come down to a few questions.** The catalogue names one for every piece.
`Kind` answers, for each, whether it can be walked on, who is offered to use it, what of its state is
shown and what using it does; the answers are held to the emulator's for every name it knows. Most of the
names stand for games and other machinery that is not here yet. Such a piece stands where it
should and can be moved, and does nothing when it is used.

**Its drawing says which ways a piece can face.** Nothing in the database does. The files the clients fetch
hold it, and a hotel that has them names their folder in `furni.directions.assets_dir`, or in the camera's
setting for the same. A thread of its own, the studio, looks into the drawing of a piece the first time a room
opens with one or somebody comes in who has one, and notes it with the piece. People then put it down facing one
of those ways, and wired turns it from one to the next. Without the folder, and for a piece whose drawing says
nothing, everything faces every way and is turned by quarters.

Where this differs from the emulator, on purpose:

| Thing | The emulator | Here |
|---|---|---|
| Two pieces on a square that reach equally high | whichever comes last out of a hash set is on top, and that may change when the room is opened again | the one with the higher number |
| Turning a piece that may not stay | it is turned before that is known, and stays turned | nothing changes |
| A piece turned to a direction in between | all of its squares count for some rules, its corner for others | always all of them |
| Picking something up | the heights of its squares are sent twice | once |
| A drawing nobody has looked at yet | is waited for for 50 milliseconds, or as long as `furni.directions.wait_ms` says | is not waited for: the piece faces every way until it is known |
| What the drawings said | is kept for as many pieces as `furni.directions.cache_size` says | is kept with every piece |

Not here yet: the way a piece usually faces, which `furnidata` says; dimmers, vending machines, teleporters, gifts, games, stickies, the height people build at,
and the countdown of what is rented.

## Talking

What somebody says is worked out in two places, by who knows what:

| Where | Decides |
|---|---|
| `chat/` in `server` | whether they are muted or say too much, what the filter leaves of it, the smiley in it, and the bubble |
| `room/chat/` in `game` | who is near enough, who does not want to hear it, whose own words are taken out of their copy, and which way heads turn |

**A line is written down before anything is done to it**, for the log is wanted most for the lines nobody
got to read. Only whoever is muted is not listened to at all.

**What is heard is the emulator's.** Two golden files hold it. One has rooms in which people of every kind
talk, shout and whisper at every distance, with every packet each of them was sent. The other has lines
made up from filtered words, look-alike letters, colours and smileys, with what the emulator let through
of each, and which letter it takes every sign of Unicode for.

**What there is to know about chat is read once**, when the hotel opens: the words, the bubbles and the
texts, beside the catalogue. Commands have it read again. A room's own words come with its furniture, before it opens.

Where this differs from the emulator, on purpose:

| Thing | The emulator | Here |
|---|---|---|
| The room in the log | where the speaker is when the log is written, a moment later; none at all if they have left | where it was said |
| Lines said of late, which flooding is judged by | one is forgotten whenever the room's clock strikes | one is forgotten a second after it was said |
| A filtered word with capitals in it | never found | found, however it is written |
| A line cut to length in the middle of an emoji | ends in half of one | ends before it |
| A copy with somebody's own words taken out | loses the line's colour | keeps it |

Not here yet: mentions; furniture that listens; tents and places that mute; the ticket and the notice to staff
that a reported word raises; and changing the words of a room or one's own.

## Commands

A line that begins with a colon and a word the hotel knows is something to do, and not something to say.

| Where | Holds |
|---|---|
| `command/` in `server` | the 63 instructions there are, the words that mean them, how a line is taken apart, and what clients are told |
| `hotel/command/` in `server` | what comes of each: what people do, what they are told, how order is kept, and what is run |
| `room/order.rs` and `room/survey.rs` in `game` | what a room has somebody do, and what somebody can ask of it |

**What an instruction is and what it is called are two things.** The words are texts of the hotel, so
another hotel has others, and several for one instruction. There are English ones for where a hotel has
none. The permission an instruction takes is fixed, and may be held everywhere or only where one has
rights.

**A line that is a command is not in the chat log**, whether it could be done or not, but it counts as
one said when there are too many. It is written down apart, for the ranks that have what they type
written down, with whether it was done. A few are not for everybody although they hold the permission,
such as `:moonwalk` outside the club: those are said aloud, as in the emulator.

**A room is asked by handing it a question.** `:coords` sends a closure that is given what stands on a
square and says what to tell whoever asked, so a room need not know any text of the hotel, and nobody
waits.

**A room that is loaded again closes first and opens afterwards.** Whoever was in it is shown out, all that
was still to be written is written, and only then are they sent back. Whoever comes to the door
meanwhile waits there.

`commands.txt` holds how lines, lengths of time and announcements are read, and the packets; `orders.txt`
in `game` those of a room. Beyond that, two clients did the same 129 things in both hotels and were
told the same, but for this:

| Thing | The emulator | Here |
|---|---|---|
| `:dance` in a hotel without a word for it, as its own database is | is said aloud | dances |
| The bubble of an answer | mostly the hotel's, now and then the asker's own | the hotel's |
| That somebody stops typing | told twice | told once |
| `:chatcolor` without a number | only written down | the client is told as well |
| Somebody who is summoned | is put in the room, and once more when their client comes to it | is let past the door when their client comes to it, within half a minute, unless they are banned |
| Somebody who is kicked again while they walk to the door | has longer to get there | has not |
| Somebody who has lain down by a command | can no longer turn, nor lie on a bed as others do | can |
| Somebody who dances and does nothing else | never falls asleep | falls asleep once they stop |
| Effects and things to hold with a negative number | are worn and held, whatever that is | are none |
| The mute of a room | stays with the room for as long as the emulator keeps it at hand, with people in it or not | ends when the room closes |
| `:lay` where there is no room to lie | is said aloud | does nothing |
| `:about` | speaks of the shop, the memory in use and where to report mistakes too | speaks of who is there and for how long |

Not here yet, and said aloud until then: what gives and takes money, badges and furniture; rollers; bans, `:userinfo`, and what else is the moderators'; `:mimic`, `:transform` and `:control`; what
has the shop and other unwritten parts read anew; and stopping trades before the hotel
closes, as there are none.

## Bots

A bot is a unit in a room that belongs to somebody who need not be there.

| Where | Holds |
|---|---|
| `room/bot/` in `game` | what a bot does: strolling, saying its lines, serving, telling who has called, and being put down, taught and taken back |
| `bot/` in `server` | whose bots there are, what may be made of one, and how that is written down |
| `hotel/bots.rs` in `server` | what comes of what people ask of them |

**A trade is all there is to tell one bot from another.** A barkeeper listens for what it has and brings
it. A doorman tells the owner of the room who has called since they were last in the hotel. The rest have
none. A bot in the database whose kind nobody knows is left out of its room and stays as it was.

**A room does not know who has called.** It says that its owner has come to a doorman; the hotel looks up
who has called and hands the room what to say, ready to be said.

**A room has luck of its own.** Where a bot strolls to, what it says and when are drawn from a seed the
room is given when it opens. A test gives it one and knows what is coming.

`bots.txt` in `game` holds what a room says of its bots, and `bots.txt` in `server` what becomes of seven
hundred things to say, sent by clients that mean well and by others. Beyond that, two clients did the same
73 things in both hotels and were told the same, but for this:

| Thing | The emulator | Here |
|---|---|---|
| A bot that is to look like its owner | everybody is told twice | told once |
| A bot that has never had anything to say | has one line with nothing in it | has none, and the client offers to write some |
| Markup in a motto that is written as something else, such as `&lt;b&gt;` | is markup once it is read | is taken out as well, as it is from a bot's lines |
| `:update_bots` | answers nothing | says that it is done |
| `:emptybots` with the name of somebody else, for whoever may not do that | does away with their own bots | is refused |
| A bot that stays where it is, just put down | walks to whoever it serves until the room is loaded again | hands things over from where it stands |
| A bot that has been moved | strolls around where it was | strolls around where it is |
| A barkeeper that cannot get to somebody | goes on holding what they asked for | hands it over if it is near enough, or puts it away |
| A word to order by, in another script than the Latin | never heard | heard |
| A "yes" to a doorman with nobody to tell of | is answered with a list of 0 visits | is not answered |
| Dates by the pattern hotels come with, `yyyy-mm-dd HH:mm` | have the minute in place of the month, by the clock of the machine | have the month, by the clock of the hotel |

Not here yet: Frank, who has a conversation to hold and stands about like any other bot; bots that wired
has talk, walk or follow somebody; and buying one, as there is no shop.

## Pets

A pet is a unit in a room, as a bot is, and has a mind of its own.

| Where | Holds |
|---|---|
| `room/pet/` in `game` | what a pet does: what it feels, says and learns, whether it does as it is told, how it does each trick, and what it does with bowls, nests and toys |
| `pet/` in `server` | whose pets there are, what every kind of animal is like, and how that is written down |
| `hotel/pets.rs` in `server` | what comes of what people ask of them |

**What a kind of animal can do is the hotel's, and how it is done is not.** The database says which tricks a
kind has, what they are called, when they are learnt and what they cost. A trick it names that is not
written here is heard, and nothing comes of it.

**A pet is told things by talking.** A line that begins with its name is for it, whoever says it. It
listens for the hotel's words for its tricks, and for those people have given them for themselves.

**A pet has one thing to do at a time, and what is to come of it is a list.** That it stops jumping, has
drunk or has played enough comes some cycles later. Whatever it does next takes from the list what no longer
matters, so nothing late gets hold of a pet that is long asleep.

**What pets do to a toy is not written down.** The state of a toy, a tree or a trampoline says that a pet is
at it, and is put right as soon as either of the two is gone. What is left in a bowl is written down.

**How pets feel is written down every five minutes** where it has changed, and when they or the room go.

`pets.txt` in `game` holds what a room says of its pets, and what they need for each level. `pets.txt` in
`server` holds names, words for tricks and packets. Beyond that, two clients did the same 88 things in both
hotels and were told the same, but for where pets stroll to, which is drawn, and this:

| Thing | The emulator | Here |
|---|---|---|
| Something a pet has a use for | is begun with while the pet is still stepping onto it | is begun with once it is there |
| A pet that sleeps in a nest | gets up at the next cycle, there being no bed it knows of, and sleeps on standing | goes on lying there |
| A tired pet that cannot get to a nest | stays as it is | lies down where it is |
| A pet on a trampoline | counts as jumping from then on, and no longer strolls | is free once it is done |
| A pet that cannot get to its toy any more | plays with nothing for ever | is free again |
| A pet nobody has told anything since the room was loaded | counts as told to be free, and never looks for a toy | looks for one when it is bored |
| Being told to play where the pet comes across the toy | costs more and teaches more than walking onto it does | is the same |
| A pet whose kind the hotel knows nothing of | is a dog | is drawn as what it is, and can do nothing |
| Moving a pet onto a square somebody is on | puts it there | is refused |
| Furniture that comes or goes under a pet | leaves it at the height it was at, until it walks | takes it up or down, as it does people |
| Renaming somebody else's pet to a name that will not do | is told that it is not theirs | is told that the name will not do |
| Names with signs such as `²`, `½`, `Ⅷ` and `ⓐ` | are refused | are names |
| `:emptypets` with the name of somebody else, for whoever may not do that | does away with their own pets | is refused |
| `:mutepets`, and how many more pets somebody may scratch today | are written down once they leave | are written down at once |

Where bots may not walk, pets do nothing at all, as in the emulator.

Not here yet: riding, breeding and monster plants, which are left alone in the database; what is fed to
pets and what they retire to; football and swimming; the achievements and quests that come of looking after
them; toys that only pets can walk on; and buying one, as there is no shop.

## Wired

Wired is boxes that have a room do things by itself. Those on one square work together: a trigger waits for
something to happen, conditions say whether to go on, effects do something about it, and extras change how.

| Where | Holds |
|---|---|
| `furniture/wired/` in `game` | a box by itself: which there are, what each can be set to, the form people fill in and what they are shown |
| `room/wired/` in `game` | what happens: who has set off what, the stacks, time, and how much of it there may be |
| `wired/` in `server` | what boxes are set to as the database has it, and who may look into them and set them |
| `link/` in `server` | the networks of Links: who has which, what somebody may do with them, and what their window is told |
| `commons/` in `server` | what the rooms of one owner let each other go by, as the database has it |

**What a box is set to says what box it is.** Each kind has a variant with just what can be set on one, so
nothing asks a box for what it does not have. A form is read into one of these or refused as a whole.

**One thing comes after the other.** An effect may do what another trigger waits for. That one has its turn
when all that came of the first is done. Clients are told of everything that comes of one thing at once: first which
states furniture has got and which boxes have lit up, then what moves, then what is said. What comes of the next is
told by itself. `news.rs` keeps what there is to tell until then. An effect that goes off later than the rest of its
stack and all alone is the exception, for what it does is told piece by piece.

**There is an end to it.** Two stacks can have each other go off for ever. How deep stacks call one another,
how many a chain may take, how much a room does in a second and how often one person may set something off are
all counted. What goes beyond that does not happen.

**Time goes by the room.** Boxes are set to twentieths of a second and rooms run twice in one. What falls due
in a cycle is done at its beginning, in the order it falls due, so nothing comes in the wrong order and
nothing more than half a second late.

**Furniture goes where it fits.** An effect says where a piece is to go, and `moves.rs` whether it can: not
where there is no floor or nothing can be put, and not where somebody is. Whoever is in the way has been run
into, which other boxes may wait for. A piece slides there in half a second. An extra beside the effect says how
long it takes instead, or that nothing slides, and then the piece is drawn again where it has gone. What was
moved several times in one go is told of once.

**Whoever is on it can go along.** An extra takes along those who are on a piece when it goes somewhere else,
all of them or only some, and either those it holds up or whoever is on its squares. They keep their place on
it. Without that extra they are left behind, but for a piece that goes up or down where it is: that takes
whoever is on it along, pets too. Clients are told of them in the same packet, and hear nothing more of where
they are until they have got there. Another extra says what a piece goes through, what stops it, and whether it
stays as high as it is.

**Furniture moves together.** One effect takes several pieces somewhere and keeps them as they lie to each
other; if one of them would leave the floor, none goes. The other moves each by itself, those ahead first, and
what cannot go stays. That one is called a step and takes two squares, because the emulator does.

**It can go in a curve, or be thrown.** Clients draw both, and are told beforehand of what is about to move
otherwise than straight. The extra for a throw says besides how long it takes by how far it goes, which way the
piece faces on its way, whether it is seen to go on beyond where it lands, and whether whoever set it off turns
to where it goes and hops. Not every client can draw this, so each says when it comes in what it understands,
and hears of nothing else.

**People are moved as furniture is.** They are pushed a square or several, turned, put on a piece, or have one
brought to them. They slide there in half a second or as long as an extra says, and `pushing.rs` says whether
they can: not off the floor, and not onto somebody unless an extra lets them through. Clients would have them
jump there if they heard where they are before that is over, so nothing is said of it until then, and only then
have they walked onto what is there. Whoever was walking may go on to where they were going.

**Furniture can keep up with somebody.** A piece that comes to somebody who walks goes along with every step
they take from then on, until they stop. `following.rs` keeps what follows whom.

**Whoever is held stays.** Freezing somebody puts an effect on them and has them go nowhere, whatever they
click. Wired moves them all the same, and being taken somewhere else sets them free if the box says so.

**Selectors look before anything else is done.** Each finds furniture or people, and what they find together is
what the other boxes on the square can be about. Those that add something look first, in the order they lie in,
then those that leave only some of it, and filters say last how much is left. One can be about what the others
find, wherever it lies: they look for it ahead of their turn. One can ask those of other stacks, which may ask
others again; a stack that is looking already is not asked twice. `seek.rs` holds what each finds, and
`selection.rs` how it is put together.

**A signal is something that happens.** An effect sends one through an antenna, with some furniture and people
along, and whatever listens there goes off. All that comes of one comes before the next: the first stack to hear
it is done, with those it signals itself, when the second hears anything. When time has a stack go off, what it
sends arrives at once, in the middle of it. What a signal has a stack say to people is read after the line that
had it sent, and everything else before.

**Variables belong to whatever has them.** A box makes one, for people, for furniture, for the room or for one
occasion, and says whether a number goes with it and how long it lasts. Effects give it, take it and change its
number; conditions ask who has it, what it is and since when. `room/wired/variables/` holds who has which.
A trigger that waits for a variable has its stack go off in the middle of what changes it, and not when that is
done, as with everything else. What is for one occasion is had by the stacks that go off then, those that are
called or signalled among them, and is gone when they are done. The box that makes a variable shows what has
become of it: it has a pair of pictures each for given, taken, more and less.

**What there is to know is a variable too.** Where somebody is, what they hold, how high a piece lies, how many
people there are and what time it is where the room is: boxes read all of it as they read what a box has made.
Nobody keeps these. `variables/facts/` works out what is so when it is asked, and changing one does what it says, so
that a piece goes to the column it is given, or somebody has rights in the room. What they are called, and which can be
given, asked for or changed, is in `built_in.rs` in `furniture/wired/variable/`. Those for things this hotel does not
have yet, such as games, chests or trades, are on the client's list, and nothing has them.

**More is worked out of a variable by the boxes beside it.** One says at how many points somebody gets to which level, one
takes a time apart into years, hours and the rest, and one says what numbers are called. Levels and parts of a time are
variables like any other: they are on the client's list, conditions ask for them and triggers wait for them. Nobody keeps
those either. Few can be set, and that sets what they are worked out of: a number that is a time has an hour more, for one. Each has a
number that says which it is and of what box, high above those furniture has. `part.rs`, `levels.rs`, `calendar.rs` and
`captions.rs` in `furniture/wired/variable/` hold what they are, and `variables/news.rs` tells triggers of them.

**Messages have things written into them.** An extra has a name stand for people, furniture or a variable of theirs, and
what is written for it goes where a message has that name. What a signal or a call brings along is there as well, after
what the stack has itself. What somebody has said is written in by its own name, and whoever comes into a room where any
message does that is told. `wording.rs` holds this, once in `furniture/wired/` and once in `room/wired/`.

**What is said can be taken apart.** What somebody waits to hear may have places in it, and an extra makes a variable
for the occasion of what is said in one, as a number or by what numbers are called. Where what is said does not fit
there, nothing goes off. `catching.rs` holds how the two are compared.

**Whether a line is heard is settled first.** A trigger may keep to oneself what is said. The stacks of all that do are gone
through once for that before anything goes off, selectors and conditions included. The selectors have looked by then and
rest, so they do not light up when the stack does go off.

**Links go from one room to another.** A stack sends a message through a Link, or a frame, which is a few rows of texts and
numbers by name. The room hands that to the hotel, and `hotel/links.rs` has it come out of the others on the same network,
in whichever rooms those are, as long as the rooms are open. There it is something that happens by itself, like time:
nobody has done it. What a frame brings is written into messages by name, or becomes a variable for the occasion.
`room/wired/links.rs` holds both ends of it. A room never asks who hears a Link: the hotel tells it when it opens, and again
whenever that changes, so that one nothing hears does not even light up.

Whoever owns a Link has it on a network of theirs, and it works where they own the room or have been given rights. Everything
about networks is written and read under one key with where furniture is, so that nobody hears of a Link that has been
taken away since. Two rooms may send each other things for ever, and so everything sent says through how many Links it has come.
What waits before it is sent on begins at none again, as in the emulator, and then the limits for a second are what is left.

**The rooms of one owner share variables and texts.** A box can have a variable of another room be one of this, and a
text that holds in all of a room can be one of another. No room looks into another for that. Each tells the hotel what it
offers and which rooms it goes by, and has a copy of what those have. What it writes to a shared variable it writes to its
copy and tells the hotel, which writes it down and passes it on. `room/wired/variables/commons.rs` is the room's end of it
and `hotel/commons.rs` the hotel's. What lies with a variable goes along with it where both rooms say so: its levels, its
times and what its numbers are called.

Two rooms may write to one variable before either has heard of the other. What the hotel hears of last counts, as in the
database. For all copies to come to the same, whoever has written something is told once the hotel has it, and goes by
nothing others have written until then. While the hotel looks up what a room has begun to go by, it keeps back what becomes
of that, and tells the room afterwards. Until then the room does not write to it, for whatever it wrote would take the place
of what is there.

What the triggers of a room do at once because of something in another is not told on, or two rooms would answer each other
for ever. What they do later is, as in the emulator, and then the limits for a second are what is left.

A form for one of these boxes has on it what the other rooms of the owner offer, which only the database knows of rooms that
are closed. The room asks the hotel for that, and shows the box or sets it when it has the answer.

**Boxes choose by variables.** A selector finds what has one, or has as many as it asks for, and an extra leaves the
first of what was found in the order of one. How many a filter leaves, how high a curve goes, and how far and how fast
something is thrown can be what a variable is for whoever set it off. `choosing.rs` has the first two.

**Furniture falls if it is told to.** Wired is asked for that like for any other variable. From then on a piece goes
down whenever nothing holds it up, a moment after anything about the furniture of the room has changed, and whoever is
on it goes down with it. A piece that slides somewhere falls when it is there. `gravity.rs` has the rules.

**What a stack does to one number is put together.** The effects of a stack that go off at once each say what
they want done with a number. That is done when all have had their turn: set first, then powers, products,
quotients, remainders, sums and the rest, wherever the boxes lie. `folds.rs` holds that.

**Some effects wait for others beside them.** What a stack says to people comes after what it gives, takes and
changes, and that after what it moves and toggles, however the boxes lie on each other, as long as their delays
are the same. `order.rs` has the rules. In a stack that goes in order, those with the same delay go off
together, and what a signal had along is gone for those that wait.

**What is for good is written down at once.** The room enters it in its ledger whenever it changes, and gets it
back when it opens again. Everything of a room is read together then, also what people have who are not there.

**What a box has learnt is not what it is set to.** Which way a piece was turned that goes back and forth, and
which has moved in this cycle, is in the room's `Memory`. It is gone when the room closes or the box is set
anew.

**The database keeps the emulator's text.** A hotel finds its boxes set as they were, and can go back.

`wired.txt` in `server` holds every kind of box, set at random and with forms that will not do, by the emulator's own
classes: what was sent in, what was written down, and what somebody who opens the box is shown. `wired_movers.txt`
holds the same of the boxes that move furniture, and `wired_flights.txt` of those for groups, curves and throws.
`wired_people.txt` is of those for people, and `wired_made.txt` of those that make, change and ask for variables,
`wired_chosen.txt` of those that choose by one, and `wired_worded.txt` of those for messages, for what is said and for
what is worked out of a variable. `wired_variables.txt` has which texts name a variable, and `furniture_facings.txt`
what the drawings say and how furniture is turned by it. `furniture_wired.txt` and `furniture_restored.txt` in `game`
hold what every behaviour is to wired. `wired_moves.txt` is 168 rooms at random, in which two people walk about, some
with a bot beside them, and set off what moves furniture: where all of it goes, who goes along, and every packet about
it. It was recorded so that three things do not come up in it, because the emulator and this are known to differ
there: pieces that reach equally high, clicks on the square of a bot, and something happening in the very moment
somebody gets to where furniture has taken them. The first two are in the tables of furniture and of running rooms,
the third is below. `wired_throws.txt` is 201 more with groups, curves, throws and furniture that faces only some
ways. In it no large piece faces a direction in between, for the same reason. `wired_selectors.txt` holds the boxes
that find, filter, count and signal, and `wired_finds.txt` 224 rooms in which they do: what lights up, what is said to
whom, and how all of the furniture is after each click. It says nothing of how antennas are written down, which the
emulator does at one time and not at another. `wired_pushes.txt` is 141 rooms in which people are pushed, held,
seated, put on furniture and followed by it. A room ends in it where two pieces reach equally high, nobody is told to
walk to a seat, on which a bot might be, and nobody is told to lie down where there is a bed; all three are in the
tables of furniture, running rooms and commands. `wired_values.txt` is 102 rooms full of variables: who has which
after every click, what the boxes show, and the list of them that a client is given. `wired_facts.txt` is 93 in which
boxes go by what there is to know of everything: every packet about states, movements, people and what they hold is in
it by itself and in its order, with furniture that falls, throws and selectors that go by variables, and signals among
all of that. A room ends in it where a box is moved off its stack, or where two pieces reach equally high.
`wired_phrases.txt` is 51 in which messages have things written into them, what is said is taken apart, and variables
have levels, times and names. `wired_linked.txt` holds the boxes that send through Links and that hear them, `links.txt`
448 things somebody asks of the window for one, and `wired_posts.txt` 59 rooms in which stacks send each other messages
and frames. In those a Link hears itself, and what comes out of it does so once the room is done with what it was doing.
`wired_shared.txt` holds the boxes that go by other rooms, set where there are five of those, and `wired_commons.txt` 59
rooms that go by the variables and texts of another, in which things happen as well. The emulator takes boxes and furniture out of hash sets, so when it was recorded they
were put in the order of their numbers there as well. Beyond that, two clients did the same 59 things in both hotels
and were told the same, but for the order within one packet, and this:

| Thing | The emulator | Here |
|---|---|---|
| Effects that go off together, and stacks that are called together | go off as they come out of a hash set | go off from the floor up, and by their numbers |
| A form that ends too early | is filled up with nothing, and the box set to that | is refused, and nothing changes |
| A form that is refused halfway | may leave the box half set | changes nothing |
| A box whose text in the database cannot be read | does nothing until the room is opened again with that put right | is as if nobody had set it |
| The same furniture picked twice | is written down twice | is written down once |
| A chain that reaches 25000 pieces of furniture and people | ends there | ends by the other limits alone |
| An effect | rests for 50 milliseconds, so two things at once may count as one | goes off once for each thing that happens |
| A window of a limit that is too long for a number | is over at once | is the longest there is |
| Furniture with a state below nothing | is toggled to another such | is toggled to one it has |
| Saving boxes | one pause for all kinds | a pause for each kind |
| A delay below nothing in the database | is kept by some effects | is none |
| Furniture that goes back and forth, in a text without a direction or with one or a detour there is not | is kept as it was written | sets out to the north, and waits where it cannot go on |
| Somebody whom furniture has taken along | is told of again when the time is over by the clock | is told of again in the first cycle after that |
| A bot that was put down since the room was loaded | is not taken along | is, like any other |
| The direction of a distance of nothing | is kept | is not, as it says nothing |
| Something on a wall that is picked for a group | is moved about the floor's squares without anybody seeing it | is left out |
| The number of a variable | may be in the digits of any script | is in those from 0 to 9 |
| All furniture but some, of which a filter leaves the first | comes out of a hash set, so chance says which is first | comes by its number |
| The delay of a selector | is written down as it was sent, and means nothing | is written down as none |
| Something that an effect has happen, but for signals and what becomes of a variable | is seen to in the middle of the stack | is when the stack is done |
| Somebody who hops and sets off to walk | is told of again where they are, whether they get anywhere or not | is, if there is a way to go |
| Several people that are moved at once | are, in the order of a hash set | are, in the order they are found |
| A piece that keeps up with somebody | is told to have been on its way for as long as the clock says since their step | for nothing in the cycle of the step, and for all of it after that |
| What comes of having slid somewhere | does after so many milliseconds | does in the twentieth of a second that falls in, a whole one at least |
| The delay of a box about people, if it is below nothing or too long | is kept by some | is the nearest there is |
| Triggers of one kind that wait for the same thing | go off as they come out of a hash set | go off by their numbers |
| What somebody has for good | is read when they come in, and forgotten when they leave | is read when the room opens, and kept until it closes |
| When somebody got a variable that they are given anew | stays in the database as it was | is written there too, as it is in the room |
| What is remembered for a box that cannot be read, or that nobody has set | is deleted | is kept, in case the box is put right |
| The variables that are gone from a client's list | are named in the order of a hash set | are named by the alphabet |
| A box that makes lists or tables of numbers | works | is as if nobody had set it, and keeps its text until somebody does |
| A signal that an effect sends which goes off later than its stack | is seen to by another thread, at the same time as what is left of that effect | is seen to when the effect is done |
| Whoever has just been taken along or pushed between two cycles | is not told of for three quarters of a second by the clock | is not for as much from when the last cycle began |
| How much somebody is shown by wired in a while, and has it do | is counted by the clock | is counted in twentieths of a second |
| When something falls, and has fallen | is by the clock | is in the twentieth of a second that falls in |
| A box that is moved off its stack in the middle of what that does | takes what the extras do from the square it is on by then | does as the stack it was in |
| The first form in which boxes for messages were written down, before there were names in it | is read | is as if nobody had set it |
| That a number is to be written as it is called | is forgotten when the room opens, if there are no names for it by then | is kept, in case there are again |
| The name of a variable in the database that no box can have made, for a place in a message | is kept, and shown on the form | is as if none had been chosen |
| Furniture in a message | is called what the file with the client's texts calls it | is called what the database does |
| People in a text that a box cannot be about | are kept by some, and mean whoever set it off | are written down as whoever set it off |
| The form of the box that sends frames, which has thirteen sources of furniture | is refused, for no form may have more than twelve, so that no client can set one | is read |
| What comes out of a Link | does at the same time as what the room does otherwise | does when the room has had its cycle |
| What two effects have come from, through whichever Links | may be anything, as long as 50 milliseconds are between them | is not the same thing, or only the first goes off |
| The networks somebody has | are read once, and again when the hotel is started | are read whenever somebody asks for something, or has rights given or taken |
| More than 50 Links that hear one | are cut off in the order of a hash set | are by their numbers |
| Two networks | are called the same if their names are by any rule of upper and lower case | are if they are in small letters |
| How much goes through the Links of a room in a second | is counted by the clock | is counted in cycles |
| A text in the row of a frame that sends a number, which only a hand in the database can have put there | is shown on the form | is left out |
| The number of a Link that is on loan from a builders' club and is not there | is answered as 0 | is as it was asked for, as there are no loans here |
| A room of which others use a variable | goes on by what it had when others write to it, until it is opened again | goes by what they have written |
| Writing to a variable of a room that is just being opened or closed | is refused | is not |
| A variable that another room no longer shares | is as the database has it | is what it was last |
| What a variable of another room is, for a box that has just been set to it | is known at once | is a moment later, once it has been looked up, and is not written to until then |
| A text of another room that is closed | is what it was when the box that goes by it was set | is what it is there now |
| Texts with the same name in all of a room | are taken out of a hash set, so that chance says which holds | hold by the number of their box |
| How many texts of other rooms there are to choose from | is no more than 100, of the first 500 boxes there are | is no more than 100 |
| A variable in the row of a frame | is written down as it was sent, be it by a number alone or an old name | is by the name it has now |

Not here yet: what variables say of games, teams, trades, chests, clocks, plants that grow, furniture in colours,
hidden parts of a room, and of a throw on its way, for none of these are here; and how much one can see through
something, which wired can set. Lists and tables of numbers, variables that stand for others, and those that are drawn
beside who has them; looking into variables in the creator tools, and having them copied with a room. The button that has
other rooms look at a shared variable again, for they always know how it is. Having people walk to furniture for a scene,
which comes with the creator tools; finding whoever is in a team, or by a gesture they have just made; what bots, games,
scores, rewards and chests do; names in messages for lists; hiding the boxes of a room; and the menu for who may look into
them, which goes by what the database says.

## Guild badges

A guild's badge is stored as a code and not as a picture, so a change to how one is drawn repaints the
whole hotel. `badge` turns a code into its pixels. It knows no files, no database and no other crate: the
hotel's elements and the pictures of their layers are handed to it.

**What is drawn is the emulator's, pixel for pixel.** The golden file has what its own imager drew from
made-up layers, many of them half transparent, and what it makes of every shade in every other. The
elements are the 480 its database ships with, in `tests/shipped/`; the pictures that come with them stay
in its repository, under `Assets/badgeparts/`, and 4000 badges drawn from those came out the same.

Three things are kept because every badge in the hotel depends on them: the colours of symbols are looked
up among those of bases, a colour that cannot be read is white, and a layer that is tinted can no longer
be seen through anywhere, not even where it was half transparent.

Not here yet, and wanted once there are guilds: reading the pictures from the hotel's folder, refusing
codes with parts the hotel does not have, and writing the badges out for the client.

## One decision that needs a second opinion

The reference implementation schedules room cycles with Java's `scheduleAtFixedRate`, which never
drops a cycle: once a worker falls behind, the cycles it owes run back to back with no delay. A
cycle moves each walking unit one tile, so a backlog of ten makes every unit in the room cross ten
tiles at once — visible as a jump, and for a roller or a wired trigger as a misfire.

Dropping the backlog costs the opposite: the room runs late and everything in it happens later than
it should, but nothing happens wrongly.

Neither is free, so `ShardConfig::catch_up` makes it a setting. The default is `CatchUp::AtMost(0)`
— drop the backlog — on the grounds that a late room beats a room whose units teleport.
`CatchUp::All` reproduces the reference implementation exactly. Either way the next deadline stays
on the original grid, so a shard that runs late does not drift further late with each cycle.

This is a game-visible choice rather than an implementation detail, so it is called out here rather
than left in a doc comment.
