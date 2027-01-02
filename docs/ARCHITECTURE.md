# Octane-Emulator — architecture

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
| `net` | policy probe, rate limiting, keepalive, WebSocket transport, web requests | **done**, 78 tests; TLS not yet |
| `session` | who may connect, and what must hold before a login counts | **done**, 39 tests |
| `game` | rooms, units, items, wired | floor, walking, running rooms, plain furniture, chat, bots, pets and the first wired **done**, 1520 tests |
| `persistence` | MariaDB access, migrations | **done**, 40 tests |
| `badge` | guild badge codes and their pictures | drawing **done**, 8 tests; photos have them on |
| `photo` | what a client says is on a photo, and the picture of it | **done**, 20 tests |
| `server` | the hotel: sessions, accounts, going to rooms, the queries | logging in on a web page and with a ticket, a forgotten password and changes to an account, rooms, the navigator, making, setting and deleting rooms, rights, kicks, bans and mutes, friends and what they write to each other, money, trading, the shop, buying in it, vouchers, the club, gifts, deals and whole rooms, groups, looking after the hotel, walking, furniture, chat, bots, pets, the first wired and the first commands **done**, 2088 tests |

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
git worktree add ../octane-oracle 6122213
```

What the hotel tells its clients, in `crates/server/tests/golden/packets.txt`, came the same way from
`dev` at `3b10d6a`: the composers were the emulator's own and only what they ask was made up. Its
opening comment says what every field is, which is all it takes to ask the same again. So did
`inventory.txt`, `chat.txt`, `commands.txt`, `bots.txt` and `pets.txt` beside it, `furnished_rooms.txt`,
`furniture_kinds.txt`, `chat.txt`, `orders.txt`, `bots.txt` and `pets.txt` in `game`, `badges.txt` in `badge`, and `scenes.txt` in `photo`.

**The rewrite is at `7dcb420` of `dev`.** Whatever could be asked again was, there and at `3b10d6a`: nothing
had changed but that there is a kind of furniture more. The composers behind `packets.txt`, the handlers and
composers behind `navigator.txt`, `estate.txt`, `settings.txt` and `regime.txt`, and the classes behind
`badges.txt` are the same in both. What has changed up to `a78e959` was read, and is here.
Deleting a room takes it out of competitions there, and so it does here. The rooms with wired in which a client is given the list of all variables were
recorded again at `841c57a`, as there are three more on it. Nothing else in them is different, but for the numbers of the rooms in `wired_commons.txt`.

The golden files have since been renamed after what is in them, and their opening comments shortened;
the answers are the same.

**Some questions are not answered, and that is the emulator's as well.** Whoever asks for the settings of a group from elsewhere than its room or
without running it (1004), for the settings of a room without rights in it (3129), or for a talent track that is off or that there is not (196)
hears nothing, there and here. No packet that every client reads says why, and a group or a track with nothing in it would be a lie. A client
has to stop waiting by itself.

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
- **A client that cannot keep up is closed, not buffered for without end.** What waits for a client is counted in bytes, not in packets,
  and may be 16 MB (`MAX_WAITING`); past it a write fails with `Backlogged` and the connection is asked to close. It is also closed when it
  takes nothing for ten seconds. The emulator has only the second of these. A bound on packets looks like the same and is not: a room with
  1500 people has thousands of small things to say within a cycle, and everybody in it was cut off for that.
- **What waits is written together.** Up to 256 packets go into the socket before it is flushed once, so a full room does not cost a system
  call for each packet and client.

### Keeping what is said to oneself

A hotel can speak TLS itself: with `ssl/cert.pem` and `ssl/privkey.pem` where it runs, pages connect with `wss` and nobody comes in without. A certificate that is of no use is reported, and
the hotel opens without TLS, as the emulator does. [`wire`](../crates/net/src/wire.rs) has it.

Where something else ends TLS, or nobody has it, the hotel and the client can agree on a key of their own (`crypto.ws.enabled`, off by default). [`cipher`](../crates/net/src/cipher.rs) says how that goes. The
hotel says hello first; once the client has answered, each message is sealed with AES-256-GCM. A client that asks for the subprotocol `octane-ws-v2` gets a key and a count for each way, so that
nothing is heard twice. With `crypto.ws.signing.enabled` the hotel signs its half with a key that is made up once, kept in `emulator_settings`, and told at `GET /api/auth/server-key`.

| | The emulator | Here |
|---|---|---|
| A client that never answers the hello | is pinged in the open, and let go after a minute | is let go after half a minute |
| When it counts as connected | once it has been told hello | once there is a key |
| `crypto.ws.enabled` | is looked at for each connection | when the hotel opens |
| Clients that are no web page and come in over a port of their own (`game.tcp`), with the older key exchange (3110 and 773) | are served, encrypted if it has been given keys (`enc.*`) | are not: there is no such port. Whoever asks for a key that way is shown out, as the emulator does without `enc.enabled` |

`golden/seal.txt` in `net` holds 200 keys to sign with, as the emulator writes them, 200 agreements and 2,400 messages it sealed or opened: all are read, opened and sealed the same. The emulator in
turn took 50 keys and signed hellos made here. TLS and the whole exchange are tested over a real socket. Nobody has tried it in a real client.

The other things its pipeline carries over HTTP are a web server's work that happens to share a port, and are in `server`. `/api/client-plugins`, where the client asks for the scripts of plugins, is always an empty list.

## The front door

Everything a client says at the door is attacker-controlled: the address it appears to come from,
the release it claims to be, the ticket it offers. So `session` is written the same way round as the
other two — pure decisions, tested exhaustively, no socket and no database behind them.

| Thing | Value | Where |
|---|---|---|
| Connections per visitor | 20 | `ws.connections.per_ip` |
| Connections of an address that are not the game's yet | 32, of trusted proxies any number | `ws.http.connections.per_ip`, [`caller.rs`](../crates/net/src/caller.rs) |
| Silence on one of those before it is closed | 30 seconds | `ws.http.read_timeout_sec` |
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

## Logging in on a web page

The client's own page asks a few things over HTTP before anybody is in, on the port the game is on. `net` looks at
what a connection asks first: a WebSocket goes on as a game connection, and anything else is a web request, of
which there may be several. [`web`](../crates/net/src/web.rs) has how they are read and which page may read the
answer; [`reception`](../crates/server/src/reception/mod.rs) has what is answered.

| Asked | What comes of it |
|---|---|
| `GET /api/health`, `/api/maintenance`, `/api/public-settings` | whether the hotel is there and open, and what the page needs to know |
| `GET /api/auth/news`, `/api/auth/room-templates` | what is new, and the rooms somebody can begin with |
| `POST /api/auth/login` | a ticket for a name and a password, and a token to ask for things with |
| `POST /api/auth/remember`, `/refresh` | the same without a password, for a page that was to be remembered |
| `POST /api/auth/sso-token`, `/token/renew` | a token for somebody who came in another way, or has one that is nearly over |
| `POST /api/auth/logout` | the end of all of it, and of being in the hotel |
| `POST /api/auth/register`, `/check-username`, `/check-email` | a new account |
| `POST /api/auth/forgot-password`, `/reset-password` | a link by mail, and another password for whoever has it |
| `POST /api/auth/change-password`, `/change-email`, `/change-username` | the same account otherwise, for somebody who shows their token and knows their password |

A request has a thread that may wait, at most `auth.http.pool.size` of them at a time. The hotel waits for none of
them: what they have to know from it, such as whether it is closed, is an `Enquiry` among its messages.

**A token to come back with is good once.** Each is exchanged for the next. When one comes back that was used
already, somebody has a copy, and all that followed on that login ends.

**Another password or name ends everything else.** All tokens, tickets and remembered pages are over with it. After
another password the page that asked gets a new token; after another name everybody has to log in again, and who is in
the hotel is shown out. So is whoever is in when a forgotten password is replaced, or when the staff gives somebody another:
that may well be somebody who has found out the old one.

**Mail and Turnstile are other people's servers**, and may be slow or away. Letters wait for a postman with a thread
of their own, so nobody waits for a mail server. Turnstile has 8 seconds, and when it does not answer nobody is let
in. Both speak TLS through `rustls`, with the certificates of Mozilla's list.

**The tokens are the emulator's.** They are signed with the same secrets from `emulator_settings` and say the same,
so a page that was remembered there is remembered here.

| The emulator | Here | Why |
|---|---|---|
| refuses to renew when the database fails, and a page forgets who it was | says that something is wrong | the page can try again |
| does not know a ticket (`/sso-token`) from when it is used up until its player is in | has whoever asks then wait for that moment, and says no only when none of the lines it was offered on gets in | a page that is told that its ticket is nobody's throws the player out |
| makes an account without the room or the money when that fails | makes none, and somebody can try again | an account is made whole or not at all |
| takes a body in pieces (`chunked`) | asks for its length | no browser sends one like that |
| counts web connections from one address (`ws.http.connections.per_ip`) | does not | each is let go when it asks nothing for 30 seconds |
| ends what was remembered in a second step after another name | does all of it at once | nothing can be left good in between |
| leaves whoever is in the hotel there after a forgotten password was replaced, or the staff gave another | shows them out, and their ticket brings nobody back | an account that was taken over stayed with whoever had it |
| keeps a link for a forgotten password good for its hour after another password or address | ends it | whoever can still read the old mail could take the account back |
| leaves a ticket that was put back for a lost connection in the database when the hotel closes before it is over | voids it | it was good for as long as nobody logged in, days later as well |
| says `Server error.` of a new password of more than 72 bytes | says that it is too long | nobody could tell what was wrong |
| finds a link for a forgotten password in whatever case it is written | wants it as it was mailed | it stands in for a password |
| stops asking a mail server or Turnstile for a while when they keep failing | asks every time | each has its own limit on how long it may take |
| signs with a secret in memory when it cannot be written down | lets nobody log in until it can | nobody would be known after a restart |

A token, the cookies, what counts as one address or one account, passwords and which page may read an answer were
compared with the emulator's own classes. The rest was read from it and is held by tests over a real connection.

Mail and Turnstile were tried against servers of the tests' own, never against real ones.

### Requests that are encrypted by themselves

The client can encrypt each request it sends (`X-Nitro-Api: 1`), and have the files it begins with encrypted, whether or not there is TLS. [`whisper`](../crates/server/src/whisper/mod.rs) stands in front of
the reception for that: it reads what was asked, has it answered as ever, and encrypts the answer. It is on unless `nitro.secure.api.enabled` or `nitro.secure.assets.enabled` says otherwise, as in the
emulator. What changes something carries the time, a word that is used once, and what it is for, so that it cannot be sent again or to another address.

The hotel's key follows from `nitro.secure.master_key`, and is the same as the emulator makes of that. That took Java's `SHA1PRNG`, which is twenty lines in [`key`](../crates/server/src/whisper/key.rs).

| The emulator | Here | Why |
|---|---|---|
| reads its settings for each request | when the hotel opens | as with all that belongs to web pages |
| says which character is wrong in what is no base64 | says that one is | no page can do anything with it |
| reads JSON that is not quite right | does not | no client writes that |
| hands on what it reads of a file that is almost JSON (names without quotes) as JSON | hands it on as it is | the client cannot read the file without encryption either |

`golden/whisper.txt` has 300 secrets, 60 keys of pages, 3,000 requests whole and broken, and what became of some 270 questions for files, all from the emulator's own handlers. Two more recordings
with other chances agreed as well.

### How the hotel is doing

`/api/emustats` ([`gauges`](../crates/server/src/gauges/mod.rs)) tells whoever holds `acc_emustats` who is in, which rooms are open and what they take, how busy the connections to the database and to clients
are, and whether anything is wrong. The hotel says what it knows and has its rooms asked; the page waits for their answers, on a thread that may. What was found out is good for a second.
Who hides is left out, and where somebody is who does not want to be followed is not said, except to those with `acc_can_stalk`. A hotel whose database has no `acc_emustats` shows it to nobody.

Every name is there that the emulator has, so that the client's window works. What some of them hold is something else, as there is no Java here:

| | The emulator | Here |
|---|---|---|
| Memory | what Java has set aside, uses and may use | what the whole program uses, and what the machine has |
| Threads | those of Java | those of the program, which only Linux tells; 0 elsewhere |
| `persistence`, `persistenceOperations` | what is written down | all that the database is asked from the hotel's thread, reading as well |
| `scheduler` | the threads for everything | the threads the rooms are on, and how many cycles those that are open have run |
| What Java throws away, holding clients up when it is too busy, no longer asking outside when that fails | counted | 0, as nothing here does it |
| Wired: `wired`, `wiredTopRooms`, `tickables`, delays | counted | empty, and belongs to wired |

`golden/gauges.txt` has 60 judgements of how it is doing, 80 series of waits, 40 lists of who may be seen, and the whole page name by name.

## Where the settings come from

[`config`](../crates/server/src/config.rs) reads the emulator's `config.ini`, in the same way as Java reads its
`.properties`. As there, what is in `emulator_settings` goes before the file, and before both goes what is in
`wired_emulator_settings`, of which only names count that begin with `wired.` or `hotel.wired.`. A test holds `example/config.ini`
to the settings the server asks for, and to what it takes without them.

| | The emulator | Here |
|---|---|---|
| The environment | `DB_HOSTNAME` and its like, instead of the whole file | `OCTANE_DB_HOST` and its like, each before the file |
| Letters outside ASCII | Latin-1 | UTF-8 |
| What it is called | Polaris, in `:about`, for programs it asks and as the sender of mail | Octane, but for what the client or the database goes by |
| Connections | 25 to 100 in its example | 10 to 50 unless the file says so |

The settings of wired are in a table of their own, `wired_emulator_settings`. One that is not there is looked for among the others.

**The way to the database** is encrypted as `db.ssl.mode` says: never (`disable`), whoever is there (`trust`), or only if its certificate is good
(`verify-ca`, `verify-full`). `auto` takes `disable` on this machine and `verify-full` to any other. Of `db.params`, which is meant for Java's driver, only `sslMode`, `useSSL` and
`serverSslCert` are looked at, and they go first.

**A transaction** sees what others have done by then, `READ COMMITTED`, unless `db.pool.transaction_isolation` says otherwise. It is no matter of taste: MariaDB 11.6 and later refuses to lock a row that somebody else has changed since it was
read, and several of the hotel's transactions read first and lock afterwards. A connection keeps the statements it knows from one use to the next, and somebody who waits for one gives up after `db.pool.connection_timeout_ms`.

**A statement that takes a quarter of a second or more** is reported, as the emulator does it: how long it took, whether it went well, how busy the pool is, and the statement without the values in it, with a number to tell it by
([`slow.rs`](../crates/persistence/src/slow.rs)). `db.slow_query.*` says from when on and how much of it. What is left of a statement was compared with the emulator's own in 4000 cases (`slow.txt`). With a number outside of
what is allowed the emulator does not open; here the nearest one is taken.

**The pool is the hotel's own** ([`pool.rs`](../crates/persistence/src/pool.rs)), as the one of the driver keeps whatever it has made for good. The connection that was used last is used first, so that the others are left alone
when it is quiet. One that nobody has needed for `db.pool.idle_timeout_ms` is closed as long as `db.pool.minsize` are left, one that is older than `db.pool.max_lifetime_ms` is closed as soon as nobody has it, and whoever has had
one for `db.pool.leak_detection_ms` is reported once, with the place in the code that took it. What makes no sense in these is put right by the rules of the emulator's own pool. One that the server has closed is noticed when it is taken.
`db.pool.validation_timeout_ms` is not read: how long the server may take to say that a connection still works is up to the driver.

## The program

`octane` opens the hotel in three steps: it finds `config.ini`, reaches the database, and takes its address.
Only then does it mark everybody as offline, so that starting it a second time does not touch the people in the
hotel that is open already. Before the settings are read from it, the database is [brought up to date](#bringing-it-up-to-date).

Where somebody is watching it shows a console: what it is doing, what is wrong and what to do about that, and
the emulator's commands `info`, `rconcommands`, `thankyou` and `stop`. It never closes by itself while there is something to read. Where nobody is, because its input
or output is no terminal, it only reports, and ends with an error when it cannot go on. Two of the emulator's are not here: `interactions`,
which lists the names of its classes, and `test`, which does nothing.

It listens for whoever wants it closed (Ctrl-C, or `SIGTERM` as a service or a container is stopped with) from before it opens, and closes at once if it is
not open yet. In a container it is the first program there is, for which the system throws away what nobody listens for.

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

**What changes faster than it is written down is written down once.** A lamp that wired switches twenty times a second is saved as it is, not as
it was twenty times. `Desk::note_change` puts changes on a sheet until a clerk gets to it, the last one of each piece and each variable, and they are
written in transactions of 500. If one of them cannot be, they are tried one at a time. Anything else that is asked by the same key closes the sheet, so it
finds what was noted before it and nothing after. The emulator marks a piece as changed and saves it with its room some time later; here less is lost when it stops
unasked.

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
That clerk does nothing else, so nobody who logs in waits for a room that is being emptied. What there is a great deal of at once, as when somebody picks up
all of a room, is written in transactions of 500; if one of them cannot be, its pieces are tried one at a time, and one that is refused does not keep the others
from being written. The emulator saves them one at a time.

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

### Coming back after the line has dropped

Whoever loses their line ([`returning`](../crates/server/src/returning/mod.rs), [`hotel/returning.rs`](../crates/server/src/hotel/returning.rs)) stays where they are for `session.reconnect.grace.seconds`
(30), wearing effect `session.reconnect.effect.id` (170), and their ticket is good once more, unless they have a newer one. Whoever comes with either goes on: the client is told so and in which room, and
puts nothing up anew. After that they are gone; the ticket is good for two minutes at the least. Saying goodbye, being shown out and coming in somewhere else with another ticket are no lost line.

**They are known by the connection they came on first.** What comes in on the new line is taken as if it came on that one, so that a purchase or a trade that was under way goes on. The room is given another line to
write to; the visit stays the same.

With `session.recovery.enabled` everybody also gets a token when they come in, of which the database keeps a hash (`session_recovery_tickets`). When the hotel closes, the tokens of those who are in are good for
`session.recovery.ttl.seconds`, once, for whoever comes with a ticket that is not.

| | The emulator | Here |
|---|---|---|
| Somebody comes with the ticket of a line that is still open | the line is closed, the ticket put back, and then looked for | the same, and one that is quicker than the ticket is put back is let in as well |
| The same, in a hotel that waits for nobody | the line is closed, and nobody is in any more | whoever is in stays, and the ticket is no good |
| A line drops while its ticket is being looked up | they are let in all the same, and waited for after that | they are not let in, and their ticket is put back, so that they can come with it again |
| Somebody banned for their address or machine wants to come back | they are gone at once | they are refused, and gone when the time is over |

`golden/returning.txt` has 60 greetings with their tokens, 80 tokens that may be none, and how long a ticket is good.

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
`popular`; and categories for higher ranks are shown to everybody, though they cannot be opened.

| | The emulator | Here |
|---|---|---|
| Rooms in a category | those it has in memory: the hotel's own, those whose owner is in, and whatever else somebody has looked at of late | the hotel's own, those whose owner is in, those with people in them and those with something on |
| Rooms with something on, and staff picks | only those in memory | all there are |
| Hidden rooms in a list that is opened by itself (`popular`, `official-root`, `categories`, `highest_score`), and for a text in the tabs `official_view` and `roomads_view` | are shown to everybody | hidden from those who may not see them |
| Hidden rooms in the lists of older clients, but for a text | are shown to everybody, those of friends as well | hidden from those who may not see them; one's own, one's favourites, visits and rooms with rights stay as they are |
| Hidden rooms among the most popular, and in a category | take the places of others, and a category with nothing else is shown empty | take none |
| Going to any of the hotel's own rooms | may pick a hidden one, which lets nobody in and says nothing | picks none that is hidden from who asks |
| More rooms than fit in one packet | are sent | the busiest are, as many as fit |
| Hidden rooms among staff picks | gone for everybody once somebody has looked who may not see them, until the navigator is read again | hidden from those who may not see them |
| Popular rooms | are up to a second old | are as they are |
| Where the window is | is written down together with somebody's statistics | at once |
| What a text finds for older clients | is kept for as long as the hotel is open, or until 200 others have been found by people of that rank | is looked up each time |
| A search that could not be written down | is listed until they leave | is not listed |

Older clients ask for one list at a time ([`older`](../crates/server/src/navigator/older.rs)): what is popular, their own, where friends are, what a
text finds, what the hotel lists itself, tags, and a room by its number or name. `golden/older.txt` holds 1,600 of those requests to the emulator's
own handlers over a database, in 40 hotels. Where the names of rooms tell small from capital letters, as the newer structure of the database has it, so
do those of these lists that ask it; the old structure does not.

Plugins that change what is found are not here, and will not be: they are written in Java.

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
| A room whose group is gone | cannot be deleted | can be |
| A room without any floor plan | can be deleted | cannot be: it is not a room to this hotel |

Plugins that hear of a new room are not here.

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
| The ticket about a category that is not theirs | names the category by where it is in the emulator's memory | by what it is called |
| Whoever did nothing for longer than the new time | never falls asleep | falls asleep at once |

Whether the pets of others may eat is kept and shown, and does nothing in the emulator either.

### Papers

Wallpaper, floors and what is outside the window are furniture until they are put up ([`papers.rs`](../crates/server/src/hotel/papers.rs)). Then the room has
them in its record, the piece is gone, and everybody in the room sees it. Whoever has rights in a room may put them up and take them off, and what is taken off does not come back.
A room without a paper says `0.0`, but clients that are in it are told the number of what they show in a new room (`201`, `111`), as the emulator does.

| | The emulator | Here |
|---|---|---|
| Putting a paper up | shows it, and saves the room and takes the piece away later | shows it once the room has it and the piece is gone, both in one transaction |
| A paper whose number is longer than the five characters a room has for it | is used up and shown, and not saved | stays with whoever has it |
| A rented paper | is put up, and stays there for good | stays with whoever has it, who is told why (`room.paper.rented`) |
| A piece that is not theirs any more in the database | is put up all the same | is taken out of their inventory, and nothing is put up |

The packet is held to the emulator's own class. The rest was read from the Java and tested over a real connection and in both structures of the database.

Nobody who [tries a room out](#the-creator-tools) puts anything up. Nobody has tried it in a real client.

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

Plugins that may stop it are not here.

## Before the door of a room

Ringing the bell, and waiting while a room is full. Both are in
[`hotel/door.rs`](../crates/server/src/hotel/door.rs). Whoever does either is at the front of the hotel, and
the hotel notes for which room. The lines themselves are [`Lines`](../crates/server/src/room/line.rs), which
know neither rooms nor clients, and are held to the emulator's own through some thousands of random events.

A place that comes free is held for half a minute for whoever is first in line. Their client is told to go
there, and asks for the room like any other. If they do not come, the next one is sent. For that the hotel's
thread wakes up by itself; nothing else in it goes by the clock but the time it closes at.

What looks odd and is the emulator's: whoever is sent into a room with a bell or a password has to ring or
know it all the same; whoever is let in by the bell of a full room waits in line and cannot leave it; those who
wait only to watch get in like the others, as there is no watching; whoever has rung is told that nobody
answers as soon as the last person who could has gone, but stays where they are; and those behind somebody who
leaves the hotel only hear that they have moved up with the next change.

| | The emulator | Here |
|---|---|---|
| Somebody goes from a full room straight to another | nobody is let in for them until somebody else leaves | the next in line is |
| A full room is read anew | those in line are sent there at once, before those who were in it | they get what is left half a minute later |

## Friends

A friendship is two rows, one for each of the two, with what only they decide: the heading they keep the
other under, and what the other is to them. Whoever is in the hotel has their half in
[`FriendList`](../crates/server/src/friend/mod.rs). Whether a friend is in, and in a room, is not kept
anywhere: the hotel looks each time it tells somebody, in [`hotel/friends.rs`](../crates/server/src/hotel/friends.rs).

Everything that is written about friendships goes through one key at the desk, whoever it is about, so that
two people who say yes to each other at once become friends once. Whoever says yes to many is counted as the
answers come: when their own list is full, the rest go on waiting.

What looks odd and is the emulator's: friends are told twice when somebody leaves the hotel from a room; the
motto of a friend stays what it was when one came in; people who are no friends are all shown as men and
without a motto in a search; the staff's talk is a friend with the number -1, who is always in; and a hotel
that does not set `hotel.messenger.search.maxresults` finds nobody. Names are
looked for in small letters: a database whose `users` table tells those from capitals, as that of
`Old_setup/export.sql` does, finds nobody whose name has any.

| | The emulator | Here |
|---|---|---|
| Two people say yes to each other, or one to many, at once | each does so on their own thread, with locks between them | one after another |
| A new heading | the client is told after the database has it, on its own thread | the same, but others may be told of the heading as number 0 in between |
| A search that nobody has made lately | that thread waits for the database | the hotel goes on, and the answer comes when it is there |

The friend bar shows them what the emulator tells it: achievements, quests and events. It knows of games as well, but nothing in the emulator tells of them.

## What friends write to each other

There are two ways, and both write into the same conversations
([`friend/letter.rs`](../crates/server/src/friend/letter.rs)). A line in the console (3567) is kept for whoever
is away, and handed over when their client asks for it. A letter (4902) goes into a conversation, is read again
later, and has a number of the client's that comes back with what became of it.

Before there were conversations there was only the log, `chatlogs_private`. Whoever opens their console has
conversations made of it, once in twelve hours. One without letters is read from the log, and the first letter in
it takes the last 500 lines along. Every hour what is older than 30 days is thrown away, and what is
beyond 500 letters in one conversation: a thousand at once, and whatever else is asked of the database in between.

A line is in its conversation before the other hears of it, who may look at once. What somebody asks about
conversations is answered in the order they asked, as it all goes through their own key at the desk.

What looks odd and is the emulator's: a friend who hides that they are in gets a line at once, and whoever wrote
it is told that it waits for them; a letter goes to nobody who is away but is in the conversation; and a word that
mutes does so for what is written to friends, and not for what is said in a room.

| | The emulator | Here |
|---|---|---|
| A command in the staff's talk, typed in no room | some work | none does |
| Somebody comes in just as a line is kept for them | either they hear it at once or it is kept | the same, but decided once the line is in its conversation |
| A line in the log | is written some time later, with others | at once |
| What is too old or too much | at most a thousand of each go in an hour, so where more is written there is ever more of it | goes until there is none left |
| What is too much in a conversation | is found by holding every letter against all that came after it, which takes seconds | is found by counting, which takes a moment |

A letter can be a [habbicon](#habbicons) (type 4), of which only the number is sent and which whoever sends it has to have. The log has its name, as
`:name:`.

## Money

What somebody has is in their [`Purse`](../crates/server/src/purse/mod.rs), but only the database knows it for
certain. Whatever is to change is asked of it, and it does all of that or nothing: the balance, and a line in the
books, `logs_economy`, that says who had what done to whom and why. Clients are told what the books say. Each line
has a number that only goes up, so that of two answers the later line stands, whichever is heard first.

Two who pay each other at once are locked in the order of their numbers, so that neither waits for the other.
Furniture that is given up for money goes and is paid for in one step, and is only taken by whoever it belongs to.

What looks odd and is the emulator's: credits are currency -1 in the books and are told with ".0" behind them; a
client is told of all currencies when duckets change; `:points` takes any number for a currency, and `:masspoints`
only those the hotel shows; a room of people is given duckets and points with the texts for the whole hotel; and
what somebody loses is something they have received, below zero.

| | The emulator | Here |
|---|---|---|
| Money of somebody who is in the hotel | in memory, and written into the books after it | in the books first, and told then |
| Furniture in a room that could not be exchanged after all | stays in the room | goes to whoever has it |
| Exchanging something in a room | the squares under it are told of | the squares of the whole floor are |
| `:points` with currency -1 | the client is told of a currency -1 | it is told of its credits |

What plugins may do to a payment is not here.

## Trading

Two people in a room swap furniture. The hotel has the table between them, in
[`trade/`](../crates/server/src/trade/mod.rs), as it has what everybody owns; the room only says who goes by the
number a client clicked on and what rights both have, and shows that they trade.

What is on the table stays in its owner's inventory, marked as being on its way somewhere, as something is that is
being put in a room. So it is lost with nothing: whoever leaves simply still has it. Once both have accepted and
confirmed, it is in neither inventory until the database has done all of it or nothing.

What looks odd and is the emulator's: whoever has just come in has to wait ten seconds before they begin a trade;
when something is not there any more, the client is told the number of the unit where it is told that of the user
otherwise; and confirming looks the same to the client as accepting.

| | The emulator | Here |
|---|---|---|
| The order of what somebody gets | any | that in which it was put on the table |
| A trade that cannot be finished, while one of the two leaves | the room waits for it | they are gone, and what is theirs is there when they come back |
| `:tradelock` on somebody who is in the hotel | is saved when they leave | is saved at once |
| What a trade of many things asks of the database | two things for each of them | two things for every 500, so that nobody waits for it |
| An offer of so much, with so much written on it, that telling of it takes more than 4 MiB | is told, at any length | is not taken, and whoever makes it is told what is on the table: nobody accepts what they cannot see |
| Somebody has confirmed, and then either of the two says that they do not accept it after all | they have confirmed still, so that the other can finish the trade without them | both have to confirm once more when both have accepted again, which is what their clients ask them |
| Somebody comes back in the middle of a trade after their line had dropped | hears nothing of it, so what they see may be gone from the table | is told who they are and of the whole trade as it stands: that it is open, what is on the table, who has accepted, and that both are to confirm if so. What they had confirmed counts no longer, as they are asked again |
| Such a trade has ended meanwhile | nobody says so, and its window stays | they are told how, and that their furniture has to be asked for again. That holds for as long as their ticket does, so also for whoever comes back after the hotel has given them up. It is told again whenever they come back, until their client has answered a ping that went out later: harmless to one that has heard it, as it shows no trade then |

What somebody accepts counts for what is on the table and nothing else: any change to it takes back what both had accepted and confirmed, also of
somebody who is away. The packet for accepting does not say what is accepted, here nor there: one that crosses with a change counts for what is on the table by then, and
only confirming, which is asked for after that, has anything change hands. A client that gives a trade up when its line is back (it calls it off as soon as it is in) ends the trade that it is being told of. So does
one whose page was loaded anew and that goes into its room once more, for going into a room calls off a trade.

What people trade by contracts with chests is wired, and is described there.

## The shop

What there is to buy is read once and kept, in [`shop/`](../crates/server/src/shop/mod.rs): pages, offers, the
numbers of limited editions that are left, and what is in front. A page is opened by asking a `Shop` that is put
together already, so opening one costs no query. `:update_catalogue` reads all of it again and swaps it in one go.

It is held to the emulator in two ways: a small shop with one of everything that is odd
([`shop.sql`](../crates/server/tests/database/shop.sql)), and once, by hand, everything the emulator says of its own
default shop, some 11 000 offers on 770 pages.

What looks odd and is the emulator's, and is therefore reproduced in
[`order.rs`](../crates/server/src/order.rs): offers on the same place of a page, and rank inherited from a page
above, go by the order of its hash maps. Players see that order.

| | The emulator | Here |
|---|---|---|
| What somebody buys | is written down, paid and handed over in one transaction for furniture, badges, effects, bots and pets, and in steps with refunds for anything mixed | is always one transaction. Mixed purchases keep their own name in the books |
| Somebody who cannot pay after all | is told that it failed | is told what they lack |
| How many limited copies somebody bought today | is counted while they are in, and read when they come | is counted by the database when they buy one |
| Where a draw is for a copy | everybody is asked at once | one after the other, and the next is asked when the database has answered |
| The numbers of a limited edition | shuffled, or highest first | shuffled, or lowest first |
| An offer without end that says some were sold, as one that was limited before | is left out of the shop | is sold. There are 14 in a new hotel, all on pages for staff |
| A limited copy that is sold while the shop is read again | is in the shop again, as one that is left | is not. Should its number come up all the same, the buyer gets the next one, or hears that there are no more |
| An offer with nothing in it, as its furniture is gone or its effect is only for the other gender | is paid for | is not sold |
| An effect somebody has for good, or an offer of several badges of which they have all | is paid for once more | is not sold |
| Several of a badge, an effect for good or a bubble at once | are all paid for, and one is had | are one, and one is paid for |
| Several pets at once | may be more than somebody may have | may not |
| What somebody bought lately | is kept while they are in, and is read when they come | is read when they open the page |

Buying is in [`hotel/buying.rs`](../crates/server/src/hotel/buying.rs), and begins with everything that can be told at
once. What is in the offer is made into a list of [`Good`](../crates/server/src/shop/purchase.rs)s, and
[`till.rs`](../crates/server/src/shop/till.rs) has the database make all of them and book the price, or neither. What
somebody has changes only when it says so. The number of a limited copy is taken before that and put back if nothing
comes of it. Many pieces are looked up together once all of them are made, as everything else that changes hands waits meanwhile: a hundred take 10 ms instead of 61. What somebody who buys something is told is held to the emulator's own packets.

### Changing the shop from within it

Whoever has `acc_catalogfurni` changes the shop in their client: a page or an offer at a time (10050 to 10066), or all of it at once as SQL in what the
client calls the studio (10067 to 10080). Both are in [`studio/`](../crates/server/src/studio/mod.rs). A request is looked at without the database first
(`wish.rs`), and is then done in one transaction (`work.rs`; `overhaul.rs` for documents and taking back). What the rules of the shop are is in `judge.rs`.

Everybody works on the same count of changes. A client says at which count it last looked, and is refused when somebody changed the same thing since. Every
change is written down in `catalog_manager_history` with what was there before, so that it can be taken back. Something that is asked twice under the same
name is done once.

The SQL that is accepted is not SQL that is run: `sql.rs` reads the few statements an export is made of, and refuses anything else.

What is saved about an offer is in the shop at once. Of a page only whether it is listed and can be opened is: another name, another place, a new page or one
that is gone show after `:update_catalogue`. Both are the emulator's.

A text of a page may have some HTML. The emulator has it cleaned by Jsoup; [`html.rs`](../crates/server/src/studio/html.rs) does the same on top of
`html5ever`, which reads HTML as browsers do. Of 100 142 random texts 7 came out otherwise.

It is held to the emulator in two ways: `studio.txt` has what the emulator's own handlers told, left in the
database and had in their shop after each of some thousand requests, over both structures; `html.txt` has what Jsoup keeps of some thousand texts.

| | The emulator | Here |
|---|---|---|
| A limited offer that was deleted and is brought back | has no numbers left until the shop is read again | has them at once |
| Offers on the same place of a page, after a change | go by where its lists put them | may go in another order until the shop is read again |
| Half of a surrogate in a text (`&#xD800;`) | is kept | becomes `�` |
| `\r` within an attribute | is kept | becomes `\n` |
| Scripts within `<svg>`, a doctype within a table, `<noscript>`, more than 512 tags within each other | are read as Jsoup does | are read as a browser does |
| Packed documents | are packed by Java | have other bytes, and the same content |

Answers here may be longer than the 417 792 bytes of other packets, up to 16 MiB. Not tried in a real client.

### Changing furniture from within it

Whoever has `acc_catalogfurni` can look for furniture in their client and change it (10040 to 10049): what the database says of it, and what the client's own
file calls it. The first is in [`refit/`](../crates/server/src/refit/mod.rs); the file, or the folder of them that it may be, is in
[`gamedata/`](../crates/server/src/gamedata/mod.rs).

Where the file is comes from `furni.editor.renderer.config.path` (the client's own configuration), from `furni.editor.asset.base.path` or from
`items.furnidata.path`, in that order. It may have remarks and last commas, and may be one file or a folder with a `manifest.json` that lists `core`, `custom`
and `seasonal` ones. An address on the web is read, and cannot be changed.

A change leaves everything else in the file as it stands, remarks included. The file is put aside first (`.bak.<when>`), and nothing is written when too much
of the furniture would be gone by it. Taking back goes through what was put aside, one change of one piece at a time, and removes a piece only if
`furnidata_edit_log` says that it was added here. When a name is another one afterwards, everybody hears of it (10047), and so they do when somebody changes the file by
hand while the hotel is open.

It is held to the emulator by `refit.txt`: what its own handlers told, wrote into the files, put aside and left in the database after each of some thousand requests, with
files made at random and over both structures.

| | The emulator | Here |
|---|---|---|
| What a client sends as JSON | is read by a parser that forgives much | has to be JSON |
| A file that somebody changes by hand | is noticed by the system, and pieces are shown with it at once in the editor | is looked at once a second, and shown when it has been left alone for `items.furnidata.watch.debounce.ms` |
| A changed or removed piece | is taken over by itself | has all furniture read again, which is the same to everybody |
| The names of the real hotel | may be of any length | may be 64 MiB |

Not tried in a real client.

## The club and vouchers

[`club/`](../crates/server/src/club/mod.rs) knows who is in the club, and in the builders' club, until when, and for
how long they have been in all. What the clubs offer is read with the shop. Paying for it is one transaction, as buying
is. Every ten seconds it is looked whose time is over.

Every 31 days there is a gift to choose from the page for them. On payday ([`payday.rs`](../crates/server/src/club/payday.rs))
everybody in the club gets something for having stayed and something back of what they have spent. What they are due
is written down for all of them in one transaction, together with when the next payday is. Only then are those in the
hotel paid, and the others when they come in. When it is next is kept in the database, so the server must be the only
one that works on it.

A voucher ([`voucher/`](../crates/server/src/voucher/mod.rs)) is looked up in the database whenever somebody hands in
its code, and what it is good for is given in one transaction with the line that counts it.

| | The emulator | Here |
|---|---|---|
| Vouchers | are read with the shop, so a new one is good after `:update_catalogue` | are read when they are handed in, so a new one is good at once |
| A voucher for something that cannot be had after all | is counted, and that is taken back | is not counted |
| A code that is used up and handed in once more | takes every code with it that differs only in its capitals | goes alone |
| Somebody in the club twice over | is in either of the two | is in the one that ends last |
| Payday, when nobody can read how long it is to the next | is every ten seconds, for ever | is not held, and that is reported |
| Payday, when something goes wrong half way | has been for some, and is held again for all | has been for nobody, and is held again |
| Money of a payday in a currency somebody can have no more of | is gone | waits until they can |
| Paydays that have gone by without being held, with the hotel closed or an old date in its settings | are all held, ten seconds after each other, and whoever stayed is paid for each | are one, and the next is the first that is still to come |
| A deal to stay in the club for less | can be bought, and given to anybody, by whoever asks for its number on the page of the club | is only for those whose time is nearly over |
| Whoever wants to stay in the club before that | is offered the deal, and refused it | is offered what the club costs otherwise |
| That there are gifts to choose | is told to those who are out of the club as well, who can choose none | is told to those who can |
| A gift of the club | is counted before it is made and given back when it is not | is counted and made in one transaction |
| Somebody whose club time was written off before it was over | has been in it until it was written off | counts as having been in it to the end |

Clothes that are only for the club stay on when it is over, unless `hotel.users.clothingvalidation.onhcexpired` has them made over.

## The builders' club

[`lending/`](../crates/server/src/lending/mod.rs) and [`hotel/lending.rs`](../crates/server/src/hotel/lending.rs) lend furniture. What somebody has on loan is
in a room and nowhere else: it never comes into an inventory, and is gone once it is picked up. The table `builders_club_items` says on whose account it is and
in which room. Whoever owns the room borrows for themselves. Whoever runs the group of a room borrows for the head of that group, when both are in the club.

Anybody may have 50 pieces, somebody in the club 500, or 1000 or 1500 once they have joined for one or three months at once, and what they have bought on top of
that. Whoever is not in the club can only build while nobody else is there, and their room is hidden for as long as there is anything on loan in it. What it was
before is kept in the database. That is looked at whenever something is put down or taken away, when the owner comes in, joins or is out of the club.

In a room a loan goes by a number of its own, from 2147418112 on, so that a client can tell it from furniture somebody has. `ItemId` holds both numbers: the
one of the database to find it by, and the one clients are shown. Loans have those numbers in the order they are read in, and what is put down has the next.

What clients are told, how much anybody may have and what becomes of how open a room is were compared with a recording of the emulator (`lending.txt`). Who may
borrow where was read from the Java and tested.

| | The emulator | Here |
|---|---|---|
| Lending | writes the piece and that it is on loan one after the other, and undoes the first when the second fails | writes both in one transaction |
| Whoever leaves the room while something is being written for them | cannot, as it all happens at once | does not have it, and it is written off again |
| A piece on loan that is in no room, after something went wrong | stays in the database, and counts for whoever has it | is written off when the room is opened next |
| The numbers of loans, once 65536 of them were put down in a room without it closing | begin again and pass over what is taken | begin again |
| How much somebody has on loan after a room was deleted | is told at once | is told when they ask or build next |
| How somebody stands after their rank or the index of the shop | comes right behind it | comes once the database has answered |

Wired knows that something is on loan (`@type` is 1, `@id` the number clients have, and its owner is the club), and may change the colour of a piece that has a sort of its own
for each, such as `chair*3`. Which colour that is, is in the files of the client; `Hues` in `furniture/hues.rs` is shared by the hotel, which mixes it anew
when the shop, the furniture or those files change, and all rooms. The piece becomes another one of the same family that the club lends too and that is
like it in everything else. Only loans do.

| | The emulator | Here |
|---|---|---|
| Which colours there are and what the club lends | is read again once a minute | is known as soon as the hotel has read it |
| Whether two pieces work the same way | is whether the class of the emulator is the same | is whether the room makes the same of them |

Nobody has tried any of it in a real client.

## Gifts

Somebody buys something for somebody else. It is an order like any other ([`gifts.rs`](../crates/server/src/hotel/gifts.rs)),
but what is made goes into a box ([`parcel.rs`](../crates/server/src/shop/parcel.rs)) and belongs to nobody until that is
opened. What is in the box, how it looks and what its card says is its state
([`gift.rs`](../crates/game/src/furniture/gift.rs)). Whom it is for is looked up in the database, so whether they can be
given it is only known then; what does not depend on them is told before. Time in the club is not wrapped: whoever gets
it is in the club at once.

A box is opened in a room ([`room/gift.rs`](../crates/game/src/room/gift.rs)). One called `present_wrap` bursts for a
second and is seen for five more, and any other is gone at once. The room only says that it is open. The database then
takes the box away and gives what is in it to its owner, in one transaction. The first thing that comes out has its
number negated for the client, until it is put down.

| | The emulator | Here |
|---|---|---|
| What wrapping costs when `hotel.gifts.special.price` is not set | is shown as 2, and is 0 | is 2, as is shown |
| The pause between two purchases | is one for buying and giving | is one for each |
| What comes out of a gift first | is any of what is in it | is what was put in first |
| What is in a gift, and its box | are saved one by one, so both or neither may be left | change hands in one transaction |
| A gift whose number of things cannot be read | fails when it is opened, and is stuck after that | is not opened, and can be picked up |

Furniture of a guild cannot be given, which is the same in the emulator.

## Deals

A deal is an offer of the shop that the hotel holds out to everybody in a window of its own, for a price of its own and so
many times each ([`deal.rs`](../crates/server/src/shop/deal.rs), [`deals.rs`](../crates/server/src/hotel/deals.rs)). There is
one at a time: `hotel.targetoffer.id` says which when the hotel opens, and `:promoteoffer` holds out another until it closes.
How often somebody has had it is looked up in the database whenever they are shown it or want it.

| | The emulator | Here |
|---|---|---|
| Paying | is for all they ask for first, and what is not delivered is given back | is for what they get, in one transaction with it |
| How often somebody has had one, and how they left the window | is saved when they leave the hotel, and so is lost in a crash | is saved at once |
| What the books call it | `economy.api.credits`, as anything a plugin takes | `catalog.purchase` |
| A deal of which something cannot be made half way | leaves them with what was made before | leaves them with nothing, and nothing is paid |

## The marketplace

[`market/`](../crates/server/src/market/mod.rs) knows what an offer is and what it costs, `market/table.rs` finds and changes offers, and `hotel/market.rs` says what comes of
them. The seller names a price and the buyer pays a hundredth more, rounded up. An offer is up for two days, and is still the seller's to take back after that. What is for
sale belongs to nobody (`-1`) until it is sold or taken back, so what was promised on a statue is over once it is up.

**A sale is one change in the database.** The offer is marked as sold, the thing changes hands and the buyer pays, or nothing of it. Whoever comes second finds the offer
sold and is pointed to the cheapest other one of the same. The seller is not paid then: what they have earned waits until they fetch it.

**Whoever is here has their own offers with them** (`Stall`), read with everything else they own. A sale changes it for a seller who is here, and one who has it wrong is told what the database says.

Collectibles, whose names begin with `nft_`, are sold beside that if `hotel.marketplace.nft.enabled` says so. They cost emeralds, are found by name and not by offer, have a
time and a limit of their own, and the seller is paid at once, less what the hotel keeps. Private offers (`hotel.marketplace.private.enabled`) are for one person alone and on no list.
With `marketplace.tokens.enabled` it costs a token to put something up, and tokens cost credits.

A search for nothing in particular is answered from memory for a minute, until something is sold, put up or taken back.

| | The emulator | Here |
|---|---|---|
| What a search for nothing is answered with | is forgotten when a change begins, so a search meanwhile can bring the old list back | is forgotten when the change is done |
| The order of somebody's own offers | is by chance | is by number |
| Putting something up, taking it back | is told of along the way | is told of once it is written down |
| Something that is not the seller's in the database any more | is put up for sale all the same | is not |
| How something sells, when that cannot be read | half of an answer | no answer |
| Something that was sold, and that the buyer has used up, thrown away or put in a chest before the seller came back | is not found, so the seller is never paid for it | is paid for. It counts for what they have earned, and is not on their list, for nobody can say what it was |
| What somebody has sold for more than they can have, which is 2 147 483 647 | is not paid for at all, however long they wait | is paid for as far as it fits, and the rest once they have spent some |
| Putting up many things at once | is a change in the database for each | is one change. It is all put up, but for what is not theirs or lacks a token, or none of it |
| Somebody's own offers | are read when they come in | are read with their belongings, and whoever asks sooner is told as soon as they are |

What is told, the commission, what the hotel keeps, and what is found for 607 questions over the same rows are held to the emulator's own classes, over both structures of the database.

Nobody has tried any of it in a real client.

## Crafting

On some furniture, which the database calls an altar, other things are made of what people have. [`craft/`](../crates/server/src/craft/mod.rs) has the recipes and knows what comes of what,
and [`hotel/crafting.rs`](../crates/server/src/hotel/crafting.rs) what is done with it. The room only says what stands there. Something is made by its recipe, of whatever they have of it, or by laying things on
the table, which is how secret recipes are found out. What goes into it is used up, what comes of it is theirs, one less is left of what can only be made so often, and what they have found out is kept: all of that or
none of it, in one transaction. `:update_catalogue` reads the recipes again.

What looks odd and is the emulator's: anybody can use a table from anywhere in the room; a recipe that takes something that is no longer in the catalogue is made without that; what is listed twice for
a recipe counts once; and the same thing laid down twice counts twice while it is only weighed, and is refused once something is to be made of it.

| | The emulator | Here |
|---|---|---|
| How many of something can still be made, where several tables have its recipe | is counted for each table, so that more are made than there are | is counted once, by the database |
| That number, when recipes are read again or the hotel closes | is written over what the database has | is only ever taken from there |
| A recipe of which something comes that is not in the catalogue | the table does not open for whoever knows of it | is left out |
| How many recipes are within reach of what lies there, for somebody who knows some | depends on where these are in the emulator's memory | is how many they do not know |
| What there is of a recipe, if that is not enough | is said to be new, and to be read again | is left alone |

What comes of what, and the packets, are held to the emulator's own classes, over its own 246 recipes. The rest was read from the Java and tested over a real connection and in both structures of the database.

Nobody has tried it in a real client.

## The recycler

People give so many things at once and get a box for them, in which a prize is already. [`recycler/`](../crates/server/src/recycler/mod.rs) has the prizes and draws them, and
[`hotel/recycler.rs`](../crates/server/src/hotel/recycler.rs) is what is done with it. How good a prize is, is drawn first: the best level is tried first, each with a chance of its own, and what is on none of
them is of level 1. Of that level any prize is as likely as another. It is furniture, or a bubble to talk in, which the box has below zero. Nobody gets a bubble they have.

What they give, what they pay and the box are one transaction, and so are what is in a box, the box and the bubble when it is opened. That is asked for by the same request as opening a gift, by its owner, where they
have rights. The room keeps the box where it is until the database has done it.

What lies on the table of a trade, or is on its way to a room, is still in the inventory and cannot be taken out of it. So whoever is to give something up is asked for it with `Inventory::at_hand`, and not with `get`.

What looks odd and is the emulator's: a level that has no prizes makes the exchange fail when it is drawn, so its chance has to be 0; how rare level 1 is, is told and never used;
`hotel.ecotron.enabled` is only for the pages in the shop, and `hotel.catalog.recycler.enabled` for whether it takes anything.

| | The emulator | Here |
|---|---|---|
| When a prize is drawn | after they have paid, who get it back if there is none | before anything is taken |
| Until when somebody waits | is counted from when it is done | is counted from when they ask, and not at all if nothing comes of it |
| A bubble that cannot be written down | is lost with its box | stays in it |
| The box of a hotel | is looked for when it opens | is looked for each time |

What is drawn and all packets are held to the emulator's own classes. The rest was read from the Java and tested over a real connection and in both structures of the database.

A chest that is given or used up, here or at a table for crafting, gives back what it holds to whoever gave it, once the box or what is made is theirs. The emulator does that before, so that
the chest is empty even if nothing comes of it. Nobody has tried it in a real client.

## Collectibles

Somebody has tokens, each the so-manieth of a product, of which there may be only so many. [`collectible/`](../crates/server/src/collectible/mod.rs) has the rules, among them what somebody is worth with
what they have (`Collector`), and [`hotel/collectibles.rs`](../crates/server/src/hotel/collectibles.rs) is what is done with it. Tokens are bought for emeralds, given for a whole set or a level, made of furniture for
stamps, found in boxes, given by the staff with `:givecollectible`, and passed on all at once for a fee in silver. All of these but the last are a `Way`, and go through `Store::collect`.

A product can stand for furniture, a badge, an effect or clothing, and whoever comes by it gets that as well (`hotel.collectibles.deliver_items`). Clothing can be worn as long as one has the token, and some
products are whole looks. What somebody looked like before is kept with the look they put on, and what they wear of it is told only while they still look like that.

The same token earns a set or a level once, whoever has it: passing it on does not earn that again (`collectible_claim_assets`). Everything is off unless `hotel.collectibles.enabled` says otherwise, and is then not
answered at all.

What looks odd and is the emulator's: whoever may not trade hears that passing on failed, also while everything is off; whoever asks about somebody else's wallet is told it is empty, or nothing at all; and
somebody who claims the reward of one level gets those of all.

| | The emulator | Here |
|---|---|---|
| Paying, the token and what it stands for | one after the other: who paid for what has just run out gets it back, and the ledger has two lines | one transaction, so nothing is written down |
| Furniture that is given up for something | is deleted afterwards | goes in the same transaction, and has to be theirs and where they say |
| Rented furniture that a relic could be made of | becomes one, which is theirs for good | stays what it is, as with everything else furniture is given up for |
| A claim that comes to nothing | leaves a row that says 0 | leaves none |
| A token of a product that is gone | can make a packet fail | is left out |
| A token given by a name with other capitals | is written down as it was typed | is written down as the product is called |

What is found in the database, what comes of doing hundreds of these things after one another and all packets are held to the emulator's own classes, in both structures of the database. The rest was read from the Java and
tested over a real connection.

Nobody has tried it in a real client.

## Habbicons

Small pictures that somebody owns, shows over their head for six seconds and sends to friends. They come in collections, and whoever has all of one can claim another for that. [`habbicon/`](../crates/server/src/habbicon/mod.rs) has the rules:
an `Album` is all of them as somebody stands with them, a `Deed` is what they want done, and the album says what comes of it. The table module does that in one transaction, and
[`hotel/habbicons.rs`](../crates/server/src/hotel/habbicons.rs) says who is told. The hotel remembers none of it: whoever asks is answered from the database, as in the emulator, but for what is read of somebody as they come in.

**A habbicon counts for its collection as soon as it can be claimed**, which one that costs nothing can by anybody. So a collection of such ones is complete before anybody has done anything, and what there is for it cannot be given to
them either: they are said to have it.

**They come from several places.** The window for them sells single ones and collections (9462, 9463), the ordinary shop has offers with one, and with those vouchers, deals and boxes of wired have them as well. They are prizes for tasks and on tracks, and a
website gives them (`givehabbicon`). All but the window go through `Good::Habbicon` or `give_within`. Whoever has one already gets nothing for it as a prize, and has taken that all the same; in the shop they keep their money.

**Showing one** (9417) is refused to whoever may say nothing, and counts as a line where a flood of lines is dropped (`hotel.chat.flood.mode`). It is written down as used before the room hears of it. Everybody sees it (9410), wired hears of it, and it counts for
`USE_HABBICON`. Boxes have people and bots show any there is, whether that is theirs or not, and pets none. Whoever comes in later does not see it. "Wired" says what variables make of that.

What is new is told with the client's list of new things (2103). The client says once somebody has looked (2343 for some, 3493 for all of a kind). That is written down of habbicons. Of furniture the emulator remembers it as long as somebody is in and does
nothing with it, so nothing comes of it here.

What looks odd and is the emulator's: whoever holds `acc_infinite_credits` pays in the window for habbicons and not in the shop; the client is told of a lock on the account and that the purchase failed; and why it failed is a number of its own, of which the first
means a badge everywhere else.

| | The emulator | Here |
|---|---|---|
| A bubble to talk in that is said to be sold with a habbicon | keeps whoever has it from buying the habbicon, and is given to nobody | does neither |
| A habbicon somebody shows as they go to another room | is seen in the one they leave | is seen in neither, if they have left by the time it is written down |
| Somebody whose habbicons cannot be read as they come in | comes in | does too, and it is in the log |
| A habbicon as a prize that cannot be written down | is lost, and the prize counts as taken | leaves the prize to be taken again |
| What somebody types to a friend that has nothing but blanks around a number | the hotel takes any digits Unicode has | only plain digits are a number |

`habbicons.txt` is what the emulator's own classes made of 967 things done one after the other in 80 hotels with collections at random: each packet, what is written down after it and what is left of the money. It is played over connections, and at the
database in both structures. `habbicon_albums.txt` has 1,560 deeds in 60 hotels, done by the emulator's own service: with it goes the whole window for habbicons after some of them, and the packet about a single one. They are done at the database in both
structures. Nobody has tried it in a real client.

## The soundboard

Pads that everybody in a room hears. The owner says whether a room has them, for everybody or only for those with rights. [`soundboard/`](../crates/server/src/soundboard/mod.rs) has the pads and who may press which when, and
[`hotel/soundboard.rs`](../crates/server/src/hotel/soundboard.rs) what is done with them. Whoever comes in is told of the pads for their rank, and so is everybody in a room with them once the pads or who may press them change.

Somebody waits between any two pads for as long as their rank says (`soundboard_cooldown_seconds` of `permission_ranks`, a minute where it says less than nothing), and before the same pad again for as long as that one says, but
never less than a second. Whoever is muted, or in a room that is, hears that the pad cannot be pressed.

Whoever has `acc_soundboard_manage` changes the pads and their order, of which there may be 500. Each change is written down in `logs_soundboard` with how it was before and after, in the same transaction.

`:update_soundboard` goes through a folder (`soundboard.sync.*`, [`folder.rs`](../crates/server/src/soundboard/folder.rs)): sounds in it are given names the client can find, are added to the client's list, `SoundData.json`,
and get a pad each. The list is written anew only when something is added, with what it was kept beside it.

| | The emulator | Here |
|---|---|---|
| How loud somebody wants the pads | is kept when they leave | is written down at once |
| A `SoundData.json` that is almost JSON | is read as far as that goes | is refused, and nothing is touched |
| A number in that file | is written back as it was spelled | is written back as the number it is: 1.5 for 1.50 |

Which addresses and names will do, what files are called and what becomes of a folder, who may press what when, every packet, and what hundreds of changes leave in the database and its log are held to the emulator's own
classes, the last in both structures of the database. The rest was read from the Java and tested over a real connection.

Over RCON the pads are only read again, there as here. Nobody has tried it in a real client.

## Polls

A room may have a poll, `poll_id` of `rooms`, that whoever comes in is asked to take part in. [`poll/`](../crates/server/src/poll/mod.rs) has the polls and what is said to them, and
[`hotel/polls.rs`](../crates/server/src/hotel/polls.rs) what is done with them. Whoever has answered anything of it, or did not want to, is not asked again. Whoever answers the last question and has answered all the others gets
the poll's badge, or hears that they have it. The last is the one of those everybody is asked that comes last in the table's order. Questions that only follow on an answer do not count.
`:setpoll` gives the room a poll and `:update_polls` reads them again. `:setpoll 0` takes the poll away.

`:wordquiz` asks everybody in the room something that they say yes or no to, for a minute or as many seconds as its last word says, of 5 to 3600. The room keeps that itself ([`room/quizzing.rs`](../crates/game/src/room/quizzing.rs)):
everybody hears each vote and, when the time is over, how many there were. A vote comes as an answer to poll 0.

| | The emulator | Here |
|---|---|---|
| A question whose choices cannot be read (`name:text;name:text`) | keeps the hotel from starting | is left out, and the log says which |

What is read from the tables, every packet, what thousands of answers leave in the database and who gets a badge for them are held to the emulator's own classes, in both structures of the database. So is a room that is
asked one thing after another. The commands were read from the Java and tested over a real connection.

Nobody has tried it in a real client.

## The wheel of fortune

A window in which somebody spins a wheel: `wheel.free_spins_per_day` times for nothing each day (of UTC), and otherwise with spins they have won, or bought for `wheel.spin_cost`. [`wheel/`](../crates/server/src/wheel/mod.rs) has
what is on it and what each slice gives, and [`hotel/wheel.rs`](../crates/server/src/hotel/wheel.rs) what is done with it. Those for nothing go first, and are not kept until the next day. Of the others somebody keeps 10,000 at most.
A slice gives credits, another currency, furniture, a badge, more spins or nothing, and the wheel stops at it as often as it weighs beside the others. The last fifty who have spun are shown to everybody, whatever they got.

Whoever has `acc_wheeladmin` changes what is on it. What they take off stays in `wheel_prizes`, with `enabled` 0. They can do so with `wheel.enabled` at 0 as well, when nobody can spin.

How often somebody can spin is in the database alone and looked up each time, so whatever a website writes there counts at once.

| | The emulator | Here |
|---|---|---|
| A spin and what it gives | are written down one after the other | are one transaction: what cannot be written down has not been spun for |
| A new wheel of which one slice cannot be written down | has the others | is not there, and the old one stays |
| How often somebody can spin | is kept in memory until they leave | is looked up |
| A slice that gives points of currency -1 | gives credits, and the client hears of 0 of a currency -1 | gives credits, and the client hears of those |
| How many have a badge that is written in other letters somewhere | leaves them out | counts them |

Every request, all that comes of it for the client, and what thousands of them leave in the database are held to the emulator's own classes, with their wallets and inventories, in both structures of the database. By which slice
the wheel stops is up to chance there: it was read from the Java and tested by itself.

Nobody has tried it in a real client.

## RCON

The hotel's own website (the CMS) has the hotel do things: give people money, alert, mute and ban them, change their rank and so on. It connects to `rcon.host` and `rcon.port` from an address in `rcon.allowed`, sends one JSON object
`{"key": what, "secret": rcon.secret, "data": {...}}`, is answered with `{"status": number, "message": text}`, and is let go. The names, the numbers and the texts are the emulator's, so a website that works with that one works with this.

[`rcon/`](../crates/server/src/rcon/mod.rs) takes the connections and makes an `Order` of what was sent, which needs nothing of the hotel. [`hotel/rcon/`](../crates/server/src/hotel/rcon/mod.rs) carries it out on the hotel's own thread: whoever is there
sees it at once, and of whoever is not only the database is changed.

What comes with an order is read as leniently as the emulator does it: a number may be a text and the other way round, and of several things that are wrong the one is said whose field comes first in the alphabet.

These are there: `alertuser`, `banuser`, `changeroomowner`, `changeusername`, `disconnect`, `epicpopup`, `executecommand`, `forwarduser`, `giveroomad`, `friendrequest`, `giveachievement`, `giveachievementscore`, `givebadge`, `givebadgedisplay`, `givebot`, `givecatalogitem`, `givechatstyle`, `givecollectible`,
`givecredits`, `giveeffect`, `givefurni`, `givegroupmembership`, `givehabbicon`, `givemarketplacetokens`, `givenickicon`, `givepet`, `givepetitem`, `givepixels`, `givepoints`, `giveprefix`, `giverecipe`, `giverespect`, `giverewardtrackpoints`, `giveroom`, `giveroomrights`, `givetemporaryrank`, `givetrophy`, `giveuserclothing`, `givewheelspins`, `givewiredreward`, `hotelalert`, `housekeeping`, `ignoreuser`,
`imagealertuser`, `imagehotelalert`, `livecamticket`, `modifysubscription`, `modticket`, `muteuser`, `progressachievement`, `reloadcontent`, `sendgift`, `sendroombundle`, `setmotto`, `setrank`, `staffalert`, `stalkuser`, `takecredits`, `takepoints`, `talkuser`, `unbanuser`, `updatecatalog`, `updateitems`, `updatesoundboard`, `updateuser`, `updatewheel` and `updatewordfilter`.

| | The emulator | Here |
|---|---|---|
| `rcon.disabled_commands` with `setrank` | does not stop `set_rank`, which is the same | stops both |
| `giveeffect` and `giveachievementscore` for somebody who is there | are written down when they leave | are written down at once |
| `givewheelspins` for somebody who comes in while it is written down | tells their client | they see it when they go to the wheel |
| `givecollectible` when the token can be written down and what it stands for cannot | gives the token, and says `offline, item failed` | gives neither, and says that it failed |
| What a wired box in a copied room remembers | is written anew | is as it was, but for the numbers that change |
| `sendgift` when the box that is drawn is a piece that comes in colours | writes the colour over the present, which is lost | keeps the present |
| `updateuser` with nothing (`null`) for a look | changes the rest and says that it failed | says that it failed, and has changed nothing |
| `modticket` with more than the database holds | says that it is done, and the call is only there until the hotel closes | keeps as much as fits |
| The settings, read again | are looked up each time, so open rooms follow | are followed by rooms that open from then on; addresses, thread counts and what else is settled at the start stay as they were |
| `updateitems`, `:update_items` | reads the furniture | reads the shop, recipes, prizes, clothing and talents with it, as those point at it |
| `reloadcontent` when the database does not answer | says for most things that it is done | says that they could not be read |
| `housekeeping` with `hotel.reload` that fails | names a class of Java | says what could not be read |
| `executecommand` for somebody who is in no room | tries, and what comes of it depends on the command | says that the command failed |
| Somebody who connects and does not say anything whole | may stay | is let go after 30 seconds |
| `givecredits`, `givepixels` and `givepoints` for somebody who is there, when it cannot be booked | says that it is done, so a website does not give back what was paid for it | says that it failed, as for somebody who is not there |
| The hotel has not answered after 30 seconds | is waited for | lets the website go without an answer: it may still be done, and a website that hears that it failed would give the money back |
| Something after the object that was asked | is another thing that is asked | is not looked at |
| What is not quite JSON, such as names without quotes | is read | is an invalid request |
| A number that is taken as a text | stays as it was written | is written as short as it can be: `1e2` is `100.0` |
| `RCON_HOST`, `RCON_PORT`, `RCON_ALLOWED` and `RCON_SECRET` of the environment | go before the settings | are not looked at |
| Permissions that `updatesoundboard` or `:update_all` read again | hold for whoever comes in from then on | hold for everybody at once |
| `forwarduser` | shows the hotel view and then sends them on | sends them on, and their client leaves by itself |
| `rcon.secret`, `rcon.disabled_commands` and `rcon.rate_limit.*`, once they are changed | the first two hold at once | hold once the hotel is opened again |
| `stressstart` in a hotel that has too much to do already | is refused | is begun |

About 8,200 requests, right and wrong ones, were sent to the emulator's own classes with nobody in the hotel. The answer to each, and what it leaves in the database, are the same here, in both structures of it. Only what looks a room up was
stood in for there. What people see who are in the hotel was read from the Java and tested over real connections, and so was how often somebody may ask.

Furniture is given as plain single copies, whatever it is: a teleporter comes without the other one. That is how the emulator does it.

`giveroom` copies a room with all that is in it ([`room/replica`](../crates/server/src/room/replica/mod.rs)), wired boxes included, and those then work on the copies: what a box remembers has the numbers of other furniture in it, and they are told by the
names of their fields. Pets, those with rights, the score and furniture of a limited number stay behind. `sendroombundle` gives what the shop sells, for nothing.

`housekeeping` is the window of the staff without the window ([`errand.rs`](../crates/server/src/rcon/errand.rs) reads the 31 things it can ask, [`housekeeping/site.rs`](../crates/server/src/hotel/housekeeping/site.rs) answers what only a website asks). Both go the same way: an `Operator` has a
`Seat`, which is somebody's window or a website that waits, and only the last step differs. A website may do everything, and what it does is written down under the name `All-in-1 Manager`.

`executecommand` has somebody type a command. What may be typed for them is in `rcon.execute_command.*`: those that change the hotel or give things away are not, until somebody allows them there.

`updatecatalog`, `updateitems`, `updatesoundboard`, `updatewheel`, `updatewordfilter` and `reloadcontent` have the hotel read what a website has changed, as `:update_items`, `:update_config` and the window's own buttons do. Rooms that are open have their furniture changed under them, and go on
([`rcon/reading.rs`](../crates/server/src/rcon/reading.rs)).

`giveroomad` has there be an event in a room, or go on for longer; "Events in rooms" says how they work.

`stressstart`, `stressstatus` and `stressstop` have a room filled to see how much it carries; see "Filling rooms to measure". They are unknown unless `stress.enabled` is on.

`givewiredreward` has a wired box give somebody a prize, as if it had gone off for them ([`rcon/luck.rs`](../crates/server/src/hotel/rcon/luck.rs)). They have to be in the hotel, in whatever room. The room of the box is opened for it if it is not, is asked
what there is to win (`WiredCommand::TellOfPrizes`), and closes again. From there it goes the way of every other prize: the same limits hold, and the same window tells them. The website hears only whether they have won. This was read from the Java and tested, not compared.

Nobody has tried it with a real website.

### The same over HTTP

A website can also ask at `/api/cms`, on the port the game is on ([`website`](../crates/server/src/website/mod.rs)). `cms.api.enabled` turns it on, and `cms.api.allowed` says from where: addresses, and networks such as `10.0.0.0/8`. Everything else is in the table
`emulator_api`, which is read again every 15 seconds, so a key can be changed while the hotel is open; `cms.api.keys` has `id|secret|scopes` for each website. A website signs who it is, when, a word it says once and what it asks with its secret, which is never sent. What it may
ask is `*`, a group (`economy:*`) or one order. The orders are those of RCON and go the same way, and the answer is the same, with a status of HTTP that fits it. `GET /api/cms` tells what there is, and `/api/cms/commands` what a key is for.

| | The emulator | Here |
|---|---|---|
| `::1` in `cms.api.allowed`, as it is unless somebody says otherwise | is no address anybody has: Java writes it in full | is this machine |
| Something else than a text for the name of an order | ends the connection | is no name |
| A page in a browser that may read the hotel's answers (`ws.whitelist`) | may not read these | may, if it can sign |
| What a key may do in a second (`rate_limit.*`), once it is changed | holds for who has not asked for ten minutes | holds at once |
| The hotel has not answered after 30 seconds | is waited for | is 504, which is not 500: it may still be done |

`golden/website.txt` has some 1,200 orders against scopes, 1,500 signed requests, right and wrong ones, each sent twice, and addresses, from the emulator's own classes. The way from there to the hotel is tested over real connections. Nobody has tried it with a real website.

## Rooms for sale

A page of the shop with the layout `room_bundle` stands for a room, and whoever buys on it gets one like it: how it looks,
the furniture in it and, with `bundle.bots.enabled`, the bots
([`bundle`](../crates/server/src/bundle/mod.rs), [`bundles.rs`](../crates/server/src/hotel/bundles.rs)). The badges among the
offer's contents come with it. `:bundle` puts the room somebody is in on a page of its own. What the offer says is in the
room is looked up when the page is opened. A `wf_xtra_var_web_api` box is not copied, and nothing is that a guild owns or
there are only so many of: the copy is an ordinary one.

| | The emulator | Here |
|---|---|---|
| `%username%` in the name of a room that is sold, or in what is said of it | stays in that of every copy | is the name of whoever buys it, and what is then longer than the database holds is cut off. The same goes for the rooms somebody can begin with who makes an account |
| Paying | comes first, and is given back when there is no room | is in one transaction with making the room |
| Somebody who has as many rooms as they may | is told before they pay, by a count from before | is told by a count in that transaction |
| The order of what is in the room | is by chance, and another after each start | is by the numbers of the furniture |
| Buying one with the page of what was looked up (-1) | sells the furniture in it as an offer | is refused |
| A page for a room there is not, as the seven that a new hotel has for rooms 50 to 56 | sells whichever room gets the number later, with all that its owner has in it | is closed for good when the shop is read, and is for no room |
| A page that sells a room of somebody whose rank has no `acc_supporttool` | is like any other | is told of in the log whenever the shop is read, and is for sale: it may be meant |

## Events in rooms

Somebody pays for an event in a room, which the emulator calls a promotion and the shop a room ad: for two hours the room is
found under events in the navigator, and whoever is in it sees what is on and for how long
([`event`](../crates/server/src/event/mod.rs), [`events.rs`](../crates/server/src/hotel/events.rs)). They are sold on the page
with the layout `roomads`, to the owner, whoever has rights and those who run the group of the room. Buying one where there is one has it go on for
two hours longer and changes nothing else. Friends hear of a new one, and whoever has it gets the badge in
`room.promotion.badge`. The title and what is said go through the word filter.

The room keeps it in its `RoomRecord`, and `Hotel.events_at` is when the next one ends.

Kept as they are there: the list of rooms to have one in leaves out those with an event only while there are people in them; an
empty text is allowed, and an empty title is only refused for one that is changed, which keeps the old; in a room of a group, whoever may only build there
can buy an event while they are in it.

`golden/events.txt` holds what clients are told and how texts are cut, 1,124 of them, and `golden/rcon_events.txt` what comes of 705
requests for `giveroomad`. Both agree. What happens when somebody buys, changes or ends one was read from the Java and is
tested, not compared.

| | The emulator | Here |
|---|---|---|
| Paying, the event and the badge | are written one after the other | are one transaction |
| `rooms.promoted` | is written when the room is saved for something else | is written at once |
| Changing an event in a room that nobody is in | works while the room is still in memory | is answered as for a room that is not open |
| An event that is over | is noticed in the cycle of its room | is noticed by the hotel, within a second |

A box of wired has an event begin as well (`EventRecords::advertise`), for two hours, unless there is one.

## Groups

What the emulator calls a guild. What there is to know about one is read whenever somebody asks, so the hotel holds
no list of them. It only holds what goes with something it has anyway: the group of an open room, the groups somebody
who is there is in, and the one they show.

Everything somebody may do is a function over the database in [`affairs.rs`](../crates/server/src/guild/affairs.rs):
it looks up what it has to know, sees whether they may, writes it down and says what has come of it.
The hotel has them done at its desk under one key, so that nothing about any group changes between the looking and the
writing. Then [`hotel/guilds.rs`](../crates/server/src/hotel/guilds.rs) tells everybody whom it concerns, and looks
again at the rights of those in the group's room.

Which groups are shown in a room, and what everybody there is in its own group, is the room's to say
([`room/group.rs`](../crates/game/src/room/group.rs)).

Asking others to join is in [`guild/invitation`](../crates/server/src/guild/invitation/mod.rs), with the window that
lists the groups there are. Whoever was asked joins however the group is set. How often somebody may ask, and be
asked, is only remembered while the hotel is up.

Forums are in [`guild/forum`](../crates/server/src/guild/forum/mod.rs). What somebody asks about one is a function that
gives back what they are to be told, one after the other, so that all of it can be held to what the emulator's own
handlers answer: every rank, under every rule, about threads in every state.

What is done about groups goes one after the other, for the whole hotel. What somebody only looks up in a forum, or has
read of it, does not wait for that and holds nobody up: it goes in the order of what they ask themselves.

What looks odd and is the emulator's: colours a group cannot have are refused as if its name were wrong; whoever runs
every group in the hotel still has to be in one to put somebody out of it; whoever is refused by a group that is full is shown it once more; and the
threads of a forum that is switched off can still be listed.

| | The emulator | Here |
|---|---|---|
| The groups somebody is in, in their list | are in no particular order | go by number |
| Paying for a group, making it and giving it its room | are one after the other, and the money may be gone for nothing | are one transaction |
| Two who do something about a group at once | may both be let into the last place, or undo each other's change | go one after the other |
| Somebody who is put out of a group while they are not in the hotel | goes on showing it with their name, and cannot stop as they are not in it | shows none, and neither does whoever was put out by the emulator |
| A badge from long ago whose code has parts of four digits | cannot be changed any more, as the window for it does not open | is taken apart like the others |
| Somebody asks twice at once whom they may ask only once | may both go through | go one after the other, so the second is told that they have been asked |
| Threads that are pinned, or in which something was written in the same second | are in no order among each other | have the one in which something was written last first |
| The forums in a list, and how much is unread in one | may be up to half an hour and five minutes old | are as they are now |
| The forums most people are in | count visits of this week that it has seen, or that were written down when it started | count those who came for the first time or have read them this week |
| A forum that only those who run the group may read | counts as unread for everybody in the group, for good, as they cannot read it; and their list says how much is in it and who wrote last | is no news to those who may not read it, and is listed without what is in it |
| A post and how many there are | are written down one after the other, the count much later | are one transaction |
| A colour of a group that the hotel does not have any more | leaves whoever is in it without a list of their groups | is told as none |

What plugins may do about any of it is not here.

## Achievements

An achievement counts one thing somebody does, and has levels that take more and more of it. Whoever gets to one is paid for it, has
points for it, and has its badge in place of the one of the level before.

| Where | Holds |
|---|---|
| `achievement/` in `server` | what there is, which levels a step leads to, the packets, and the tables |
| `hotel/achievements.rs` | what somebody has done comes in here, and what came of it is told from here |
| `room/feat.rs` in `game` | what a room says when somebody has done something that may count |

**The database counts.** `Hotel::achieve` takes a name and a `Step`: so much more, or up to so much. The hotel's copy of how far
somebody is only serves to list it and to leave out what comes to nothing. The rest is one transaction in
`achievement/table.rs`: how far they are, the money, the points and the badge, or none of it. Two steps at once can
therefore not both lead to the same level, and `UpTo` never counts twice.

**What counts is said where it happens**, by `feat` in the room and by `achieve` in the hotel, each with the emulator's own name for it:

- furniture somebody has put down, notes left and got, fireworks, the stone, things struck and broken (`items_crackable` says what
  for), hoppers for a costume, music that plays, equipment to work out on (`hotel.furni.gym.achievement.<name>`)
- games: rounds, points, tiles, power-ups, goals, and time on ice, skates and grass
- pets: feeding, scratching, levels, and jumps over fences
- guests in one's room, once a minute, if `hotel.rooms.deco_hosting` is on
- in the hotel: rooms of others that somebody comes into for the first time since they came, friends, gifts, pets and discs bought, months in
  the club (`subscriptions.hc.achievement`), whoever is kicked, muted and ignored, and the settings of a room looked at

**Some of it is only for who is there.** The emulator asks for whoever is in the hotel before some of these, and gives a number to
others, for which it waits. `Feat::waits` tells these apart.

**Time on a rink is counted by the minute, over rooms.** A room says for how many seconds somebody has skated, and the hotel keeps
what is left of a minute until it closes.

**Citizens and helpers** (`talent/`, `hotel/talents.rs`) become so by what they achieve. `achievements_talents` says how far somebody has to
be for each level of the two tracks, and what they get for it: furniture, badges, days in the club, and the right to trade. The hotel looks
whether somebody has got to another level when they come in, when they get further with an achievement and when they open the window. The
database puts them there from the level the hotel knew of, with all rewards or none, so nobody has a reward twice. All of it is only there
with `hotel.talenttrack.enabled`.

**Somebody promises on a statue** to get to the next level of something in time (`promise/`, `hotel/promises.rs`). The promise is in
`achievement_resolutions`, one to a statue, and is made, kept and forgotten there. The statue only has engraved what clients show of it,
and until when it holds (`furniture/promise.rs` in `game`), so it shows by itself that a promise was broken. The room knows whose the
statue is, and says so before the hotel does anything. Getting to a level keeps every promise of that at once, wherever the statues are.
A statue that somebody else gets is as good as new, unless its promise was kept.

**A client says what only it can know**: that somebody has seen a setting or done the quiz about safety (`session/activity.rs`). It may
say so as often as it likes, so each of these counts once.

**What is done for somebody who is away waits**, in `users_achievements_queue`, and counts when they come. How long they have been
here, on how many days in a row they have come and how long they are known are counted when they come as well, and the
first again every five minutes.

**Only the hotel knows the names.** A room says that somebody has done a thing by an `Entry::Feat` with the emulator's name for it. If the
hotel has no such achievement, or has it switched off, nothing happens.

| | The emulator | Here |
|---|---|---|
| A level that the books say was paid, and is worth something else by now | fails, and somebody never gets past it | is not paid again, and the rest goes on |
| Somebody whose points would be more than the column holds | never gets to a level again, for everything about it is undone | gets to it, and has as many points as there can be |
| The levels of everything, told to whoever comes in | in the order of a hash table | by their numbers |
| The tasks and rewards of a level of a track | in the order of a hash table | as the database lists them |
| A level or a piece in `achievements_talents` that is no number | keeps the hotel from opening | puts the level out of reach, or is left out |
| What somebody may promise on a statue | in the order of a hash table | by the numbers of the achievements |
| A broken promise whose statue is picked up, and one whose statue is gone | is deleted at once | counts for nothing, and is deleted when somebody next looks at a statue |
| Somebody who opens the window of a track while they are rewarded | waits for the database | is shown it once that is done |

The packets are held to the emulator's own classes, those of talents and statues as well. The rest was read from the Java and tested.

### What people look like and say of themselves

[`looks/`](../crates/server/src/looks/mod.rs) checks a figure somebody sends, keeps it, and has the looks in their wardrobe. A figure
that is none is reported as a forgery. What is `sellable` in the client's `FigureData.json` is only for those who have it, and what is not is for
everybody. Of what that file does not know, clothing that some furniture holds is only for those who have that; `hotel.users.clothingvalidation.clubsets` has the hotel mind what is for the club as
well, and keep looks only for those in it. That file is looked at when somebody wants to wear something that depends on it, at the desk and not on
the hotel's thread, and is read again once it has changed. Whoever is refused is shown what they look like.

A motto goes through the filter, and nothing happens when it stays what it was.

`golden/looks.txt` holds 1,228 answers of the emulator's own classes: figures, data of figures with comments and errors in it, what is not
somebody's own, and wardrobes. All agree.

| | The emulator | Here |
|---|---|---|
| A figure with blanks around it that is longer than there is room for | worn, and not kept by the database | none |
| Clothing that is `sellable` in `FigureData.json`, and that no furniture holds | worn by everybody | worn by nobody who does not have it as a collectible |
| `:mimic` | goes by the furniture alone | goes by `FigureData.json` as well, and counts collectibles |
| An account made with a figure that has something sold in it | wears it | looks as `register.default.look` says |
| `FigureData.json` that is split into many files | not found | read, as the client does |
| Two looks at one place of a wardrobe, as an old database may have | whichever comes last | the one that was written last |

`items.figuredata.path` says where the client's `FigureData.json` is, as a file, as an address on the web, or as the folder it is split into. Without it the hotel looks beside what the client knows of
furniture, wherever that is, for the file and then for a folder `figuredata`. Without either sold clothing has to be somebody's own, which the hotel says as it starts. One on the web is fetched while the hotel opens.

#### Making clothes over

With `gamedata.figuredata.url`, which is the client's older `figuredata.xml` as a file or an address, and one of
`hotel.users.clothingvalidation.on…`, what people wear is made over so that all of it is for them
([`looks/pattern.rs`](../crates/server/src/looks/pattern.rs)): as they come in, dress, copy somebody, use a mannequin or the gate of a
changing room, or once their time in the club is over. What is not for them is left off, or is something plain where nobody goes without. A room that
has a mannequin or a gate asks the hotel first then (`Settings::fitted`), so nobody sees what is not for them.

What looks odd and is the emulator's: the parts come in the order of a hash map, whether something was changed or not; a colour that
nobody can pick any more stays, and one that is not said at all is the first there is.

`golden/pattern.txt` has 60 files that are made up and what becomes of 4,800 figures by them. All agree.

| | The emulator | Here |
|---|---|---|
| A file that cannot be read | turns all of it off, and what was known before is half gone | turns all of it off |
| `:update_config` | reads the file again if it is another one | reads it again |
| Somebody who hands a team's clothes in as they leave a room | keeps them on | has their own again, as they were |

With `hotel.catalog.clothing.unlock_on_purchase` clothing that is bought goes into somebody's wardrobe in the same transaction, once of each, and what it came as
is gone. The emulator tells them of an empty list of new furniture then; here it says nothing of furniture.

### The window about somebody

[`profile/`](../crates/server/src/profile/mod.rs) has what others see of somebody: who they are, their groups, how far they are, and what they
have picked for around their picture. The database is asked for all of it, and what the hotel itself knows of somebody who is there goes over
it. A profile that is hidden is the same packet with the counts, the groups and the last visit left out, but for whoever it is about and the
staff with `acc_supporttool`.

What can be picked is in `infostand_backgrounds`: with nothing in it anything can be, and otherwise only what is there, by rank, club or
ambassadors. Whoever sends something else keeps what they had. A colour of somebody's own is a number with 1 above its 24 bits.

Whoever is blocked leaves the room of whoever does it, as they could not come in any more. How somebody likes their client
([`session/profile.rs`](../crates/server/src/session/profile.rs)) is written down as they change it.

`golden/portraits.txt` holds 4,540 answers of the emulator's own classes: windows, whom people have a feeling for, what comes of picking, and how each
preference is taken. All agree.

| | The emulator | Here |
|---|---|---|
| What there is to pick | is read when it starts | is read each time |
| Preferences | most are written down when somebody leaves | are written down at once |
| A preference that nothing was changed by | is not always written | is |


### Taking another name

[`naming/`](../crates/server/src/naming/mod.rs) has what a name can be, and paying to be allowed another one. A name is looked at first and taken after
that, and only the one that was looked at can be taken. Whoever says their own again has used what they were allowed as well. The rooms
somebody owns, their place in the list of who is there, their friends and everybody in the room hear of it at once; what they had said before
keeps the name it was said under.

`golden/namings.txt` holds 674 answers of the emulator's own classes: names that can be had and that cannot, how many days are left, and what comes
of paying. All agree.

As in Habbo, the name somebody had can be kept for them (`users.name_change.reserved_names`, 0 by default): nobody else takes it in the hotel,
through a website or with a new account, until they let it go. Once as many are kept as can be, they cannot pay for another name before they do.
A change that was given to them goes through all the same. `users_reserved_names` has them, and those of an account that is gone are free.

| | The emulator | Here |
|---|---|---|
| The name somebody had before | is free at once | can be kept for them |
| Paying | is given back when the permission cannot be written down | is one change with the permission |
| Taking a name, with rooms and the log of it | are changes by themselves | is one change |
| Somebody who says their own name again in a room | hears it alone | everybody there does, and nothing is different for them |

### People who are new

[`newcomer/`](../crates/server/src/newcomer/mod.rs) has what the hotel does for them. A client is told at the door how new somebody is. The tour
begins in the first room that is theirs or public, points at eleven things, and goes on where it was left. After it comes a gift,
if the hotel gives any: a piece of furniture or a room like another. Somebody whose account was made by a website chooses a look and
a room when they first come in, and is asked again until they have answered. Where their mail goes can be said in the client once.

`golden/newcomers.txt` holds 995 answers of the emulator's own classes: how new somebody is, 150 tours of six steps each, and addresses. All agree.

| | The emulator | Here |
|---|---|---|
| How far a tour is | is written down when somebody leaves | is written down at each step |
| The gifts there are | are read when the hotel starts | are read when they are held out and when one is taken |
| What somebody can begin with | comes among the first things a client is told | comes when the database has answered, a little later |
| A gift that cannot be made, such as a copy of a room that is gone | counts as the one they had | does not, and they can choose another |
| Where mail goes | is kept from when somebody came in | is looked up when it is asked, so that what a website has changed counts |

### What names are dressed up with

[`finery/`](../crates/server/src/finery/mod.rs) has the texts before a name, the icons beside it and the order these stand in. The database is
what is true: whatever somebody asks is answered from what it has then, in the turn of that person, so nobody buys twice at once.
[`rules.rs`](../crates/server/src/finery/rules.rs) says who can have what, and what it costs.

A text is made up by whoever pays for it, bought from the shop, or given by the staff (`:giveprefix`, `:listprefixes`, `:removeprefix`) or by a
website (`giveprefix`, `givenickicon`). It has at most as many letters as the hotel says, a colour for all of it or for each letter, and no word
of the filter in it, however it is written: accents and signs that nobody sees are taken out before it is looked at. Words that are kept for
the staff only they can give. What is bought is worn at once, but for an icon, and everybody in the room sees it.

The place somebody has among everybody by how many different badges they have goes with them into a room. It is asked for once a minute at most,
and nobody waits for it: the first who comes in has none.

`golden/finery.txt` holds 6,912 answers of the emulator's own classes: what is refused and why, what is paid, and what clients are told of it all. All agree.

| | The emulator | Here |
|---|---|---|
| What is not paid after all | is stored, and taken out again | is not stored: paying and having are one change |
| An icon that the database has and the hotel does not | is bought, and refused by the database | is theirs already |
| The settings a client is told | each is asked of the database by itself | all are of one moment |

### Pictures that people put on their profiles

A banner of 1280 by 220 points and a background of 1280 by 1380. The client cuts them to size and sends them to `/profile-images/upload` ([`likeness`](../crates/server/src/likeness/mod.rs)); it is written
anew as a JPEG, so that nothing else that was in the file is kept. A banner may also move: then the client sends the GIF and where somebody has put it, and each picture of it is placed here
([`strip`](../crates/photo/src/strip.rs)), at half the size. Somebody keeps the last six of each kind (`library`, `select`), and can have two colours with a card over them instead (`style`).
`options` says what of the gallery somebody may pick, and why not the rest. Staff take pictures down with `:profileimage` and in their own window.

| | The emulator | Here |
|---|---|---|
| The file, its row and who shows it | one after the other | the row and who shows it go together, and the file goes again when that fails |
| A laced GIF of four rows or fewer | loses rows: Java's own reader mixes them up | is seen as in a browser |
| The colours of an animated banner of more than 256 | are chosen by Java | are chosen otherwise, as near |
| Folder, pause and what is on | are read again now and then | when the hotel opens, as with all that belongs to web pages |

`golden/likeness.txt` has 43 pictures that move, placed in all sorts of ways, whose points are all exactly the emulator's; pictures that stay, which come within what two JPEGs of the same differ; and
what of them is refused.

### Badges that people draw

Somebody draws a badge of 40 by 40 points in the client, which sends it to `/api/badges/custom` with what it was let in with ([`emblem`](../crates/server/src/emblem/mod.rs)). It becomes a GIF in the folder that
`users_custom_badge_settings` names, a row in `user_custom_badge` and a badge of theirs, for the price in that table. Somebody may have five and do five things a minute. Drawn anew it has another
code, so that no client shows the old one. `/api/badges/custom/texts` has what all of them are called, for clients to put with their texts.

`/api/badges/leaderboard` says who has the most badges, the most of each rarity, and has achieved the most ([`standing`](../crates/server/src/standing/mod.rs)). It is made at most once every 15 seconds.

| | The emulator | Here |
|---|---|---|
| Paying, the row and the badge | one after the other, and money is given back when the row fails | all of it or nothing |
| Somebody who has too little | is charged before the file is written | the file is written first, and goes again |
| A picture that is only grey | becomes lighter: Java reads grey otherwise than colour | stays as it is. No client sends one |
| Somebody draws one anew twice at once | may lose the badge | has the last of them |
| A file with a wrong checksum | is read | is not |
| An error of the database when the codes of badges are read | leaves the texts empty until the hotel opens again | is one, and it is asked again |

`golden/emblems.txt` has 180 pictures whole and broken with every point the emulator makes of them, texts, codes, and the lists of 12 crowds, from its own classes.

### Badges that people wear

[`insignia/`](../crates/server/src/insignia/mod.rs) has the badges somebody has, whoever gave them. A client sends five places with a code or
nothing at each; what is no badge of theirs, is there already or is for a place that is taken is passed over, and a place that is none has the whole choice passed over.
Everybody in the room sees what is worn from then on. Whoever comes in loses the badges of ranks that are not theirs, which are known by
the codes the ranks have.

`golden/badges.txt` holds 1,270 answers of the emulator's own handler and composers. All agree.

| | The emulator | Here |
|---|---|---|
| The badges somebody has | in the order of a hash set | in the order they came |
| How many people have a badge | as it was up to a minute ago | as it is |
| A badge that is thrown away | is gone for a client before it is in the database | is gone for both, or for neither |

### The front of the hotel

Whoever is in no room sees what the hotel puts in front ([`front/`](../crates/server/src/front/mod.rs)): a scene with who has done best, and up to
six slots of which staff change five, one of which can ask people to choose. What a slot does is JSON that staff write; the hotel adds how many
have chosen what, when it ends and what is sold next, and leaves the rest and its order as it was. The older front is here as well: news, a list of
what is going on, the bonus rare, the countdown and badges that can be asked for by name. `:update_hotel_view`, `:update_all` and RCON read all of it again.

What everybody works for is in [`goal/`](../crates/server/src/goal/mod.rs): how far they are, who did most, what somebody has won and still has to fetch,
and the badge for being in at the same time. The hotel only shows how far a goal is. Nothing in the emulator adds to it, so what people do for one is written into the
database from outside.

`golden/front.txt` holds 1,190 requests to the emulator's own handlers over a database, in 35 hotels. Both structures of the database give the
same, packet for packet; long packets are kept in it as a digest.

| | The emulator | Here |
|---|---|---|
| A choice in front, or something won, that cannot be given | counts as given | can be made or fetched again |
| The front, when the database does not answer | is empty from then on | stays as it was |
| Times without a zone | are in the zone the machine is in | are in `hotel.timezone` |
| JSON of a slot that breaks the rules of JSON a little | is read all the same | is left out, as other JSON is |
| `:update_all` | reads everything in turn | reads the settings first, and the rest as one piece of work |

Not here yet: a goal that begins while the hotel is open is only seen once it opens again, which is the same in the emulator. Nobody has tried it in a real client.

### The calendar

A calendar ([`calendar/`](../crates/server/src/calendar/mod.rs)) has a door for each day, and it opens in the window of whoever comes in while it runs. A door
can be opened on its day and, where doors close again, up to two days later. Behind it is one of the rewards for that day, or else one of
those for no day: money, a badge, a piece of furniture, time in a club, or all of them. That a door is open and what was behind it are
written down in one transaction. A door that stays closed is answered as well, with the calendar as it is now. `:calendar`, `:update_calendar`, RCON's
`reloadcontent` and the offer of the day for the seasonal catalogue are here too.

`golden/calendar.txt` holds 1,870 answers of the emulator's own classes, in 70 hotels, over both structures of the database.

| | The emulator | Here |
|---|---|---|
| A reward that cannot be given | leaves the door open, and whoever opened it without the rest of it | leaves the door closed |
| Time in a club that is neither of the two there are | is written down, and means nothing | is nothing |
| Doors that were opened | are read when somebody comes in | are looked up when they are to be shown |

In the old structure of the database nobody can have the same reward of a calendar twice, whatever the day, which is the same in the emulator. Nobody
has tried it in a real client.

### Treasure hunts

Furniture that is hidden in rooms ([`treasure`](../crates/server/src/treasure/mod.rs), [`hotel/treasure.rs`](../crates/server/src/hotel/treasure.rs)): `treasure_hunts` says what there is for whoever finds it all,
`treasure_hunt_items` what is hidden. Both are read when the hotel opens, and only then. A client asks for nothing: whoever clicks a piece that is in their room has found it, if they have the points for
achievements it takes, of which there may be fewer for the club. What they get is written down together with the find. The first who is through is made known to everybody. A hotel without the tables has no hunts.

`golden/treasure.txt` has 40 hotels with 1200 clicks, everything that is said and given for each, and what is left in the database.

### Guides and guardians

Whoever has the tool goes on duty with it ([`guide/`](../crates/server/src/guide/mod.rs)). A guide is offered those who ask for help, for a minute each,
until one takes them; the two talk until either has had enough, and the newcomer says whether they would recommend the guide. What became of it goes into
`guide_tours`, which the staff's window lists. A report of a bully goes to up to five guardians, who read what was said in the room and vote; without
enough votes more are looked for, and in the end moderators get it.

`Guides` decides all of it without knowing the hotel: it is told who does what and what time it is, and answers with effects. Alarms (an offer or a call
runs out, a round ends, more guardians are looked for) wake the hotel's thread. `golden/guides.txt` holds more than 5,000 answers of the emulator's own
manager and handlers to it.

What looks odd and is the emulator's: guardians who are busy count towards the five; whoever goes on duty again in the middle of a case can no longer vote
in it; a guardian who lets a call run out after that case was decided loses whichever one they have been called for since; somebody who logs in again can
report again at once.

| | The emulator | Here |
|---|---|---|
| Which guide is asked first | whichever its table has first | whoever has been on duty longest |
| Guardians for a case that is decided | are still looked for every three seconds, and called for nothing | are not |
| A hotel without the settings `guardians.*` | takes 0 for each, so that a case is over at the first vote | takes what its migrations write there |

Not here yet: nothing. Nobody has tried it in a real client.

### Competitions between rooms

For a while people enter a room of theirs, and then others vote for the ones they visit ([`contest/`](../crates/server/src/contest/mod.rs)). What one
asks of a room and when it runs is in `room_competitions`; nobody can set that from the hotel. `contest::answer` decides everything over the
database, and `golden/contests.txt` holds 3,600 answers of the emulator's own handlers to it.

What looks odd and is the emulator's: each page of the list has the rooms with the most votes first, but within a page the navigator puts the busiest
first; somebody who may vote no more today can still be told that they may, with no votes left; the goal of a hall of fame sends the number of a user
where a room's belongs, so a number that is no room in it is looked up as a user.

| | The emulator | Here |
|---|---|---|
| Changes to a competition in the database | are seen within a minute | are seen at once |
| Furniture in a room of theirs that nobody has opened | is not there, so that room is passed over when something is asked for | is there |

Not here yet: nothing. Nobody has tried it in a real client.

### Making songs, and games played elsewhere

People can make songs of their own ([`composer/`](../crates/server/src/composer/mod.rs)). Somebody pays for an empty one and gets a disc of it, all in
one transaction; they change it as often as they like, and when they do away with it the discs of it they have with them go too. The settings are
`trax.editor.*`. `golden/composing.txt` holds 2,740 answers of the emulator's own editor over a database, with what was charged and what was
written on each disc.

What looks odd and is the emulator's: discs of a song that is gone stay where they are if they are in a room, in a jukebox or somebody else's, and
the text on a disc keeps the name and the length the song began with.

| | The emulator | Here |
|---|---|---|
| Two orders for a song at once | can both be let through when there is place for one | the second waits for the first |
| A disc that cannot be made | has been paid for, and there is a song without a disc | nothing is paid and there is no song |
| A song changed while it plays | is as long as it now is from the next time the room asks | is as long as it was until its disc is put in again |

The hub of games ([`arcade/`](../crates/server/src/arcade/mod.rs)) is empty: the hotel has no game of its own, and answers so. A client is told at login.
Somebody can also ask to be taken to any room under the hotel's own headings that is not full.

Four things a client can ask are only ever answered by extensions of the emulator, of which there are none here: talking to a bot (10211, 10212) and
the channel for extensions (10201) are read and left unanswered, and 1371 is answered with an empty list.

Nobody has tried any of it in a real client.

### Videos in a room, and translations

People can watch `YouTube` together in a room ([`cinema/`](../crates/server/src/cinema/mod.rs)). Its owner says whether that is done there, whoever has
rights puts something on, and it goes when they leave. The hotel only passes on what is on and who is watching; it is the clients that show it.
Screens, which are furniture, have nothing to do with it.

The picnic show of the New Year ([`picnic.rs`](../crates/server/src/picnic.rs)) is passed on in the same way, and is not in the Java: with
`:picnicshow` the owner of a room, or staff from level 4 up in any room, have the clients of everybody in it play a minute of fireworks (10332 asks,
10331 tells). Whoever comes in during that minute is told how long it has been on, and sees the rest. Nothing of it is stored.

A line of chat can be translated ([`translation/`](../crates/server/src/translation/mod.rs)). **It goes to Google for that**, by its page for everybody,
unless `translate.google.enabled` is 0, which it is not to begin with. Two threads do the asking and 32 texts can wait for them, so the
hotel waits for nothing. No test asks Google itself.

`golden/talk.txt` holds 3,744 answers of the emulator's own classes, its translations asked of a server of the test's own.

What looks odd and is the emulator's: the names of languages are English, whatever language they are wanted in; a room keeps what is on for as long as
it is open; whoever leaves hears that what they had put on is no longer on.

| | The emulator | Here |
|---|---|---|
| A number where Google should give a text | is passed on as it was written, such as 7.50 | is passed on as 7.5 |

A box of wired puts one on as well. Nobody has tried any of it in a real client.

### Raids

A room looks out for raids ([`raid/`](../crates/server/src/raid/mod.rs)): many people it does not know who come within a minute, or a crowd of newcomers
who say a lot within ten seconds. With its protection on, whoever takes part is shown out or banned for a while, and people like them can be kept
out for as long. With it off the owner is told, with a link to where they can turn it on. Those with rights, friends of the owner and staff who
cannot be shown out are never taken for raiders. `raid::Watch` decides all of it and knows no clock and no connections; the hotel
([`hotel/raid.rs`](../crates/server/src/hotel/raid.rs)) asks it at the door and for every line, and does what it says.

`golden/raids.txt` holds more than 4,000 answers of the emulator's own manager in 60 rooms, with a clock that is set.

What looks odd and is the emulator's: what somebody says counts even if they are muted; what those who are trusted say counts towards a raid if they
came as strangers, though nothing comes of it for them; somebody who is shown out at the door counts as a stranger afterwards, however often they have been there; a room counts as
visited once somebody was at its door, even if it was full.

| | The emulator | Here |
|---|---|---|
| How a room is protected | is looked up when somebody first comes to it, while they wait | is looked up with the rest about the room |
| The end of a raid that is not written down yet | can be lost | comes after its beginning, always |

Nobody has tried it in a real client.

### Small windows

What has little to do with anything else is in [`sundry/`](../crates/server/src/sundry/mod.rs): the looks somebody can begin with, what rarities
are worth, the two quizzes, what Discord may be told, things that are had for nothing, in which rooms somebody's furniture stands and taking it
back from there, the tool for giving oneself furniture, and an ambassador who warns somebody or goes to them.

Rarities are worth what the shop asks for them. The first offer counts, so the order in which the emulator goes through its pages shows. Once
they are up, that is the order of a map of another kind than the one they were linked in, which looking for an offer to rent goes by as well.

`golden/sundry.txt` holds 1,921 answers of the emulator's own classes, those with a database over both structures of it.

What looks odd and is the emulator's: something that is not to be had for nothing counts as had; a first look at a quiz shows no questions to
whoever has to wait, and says no more; notes on a wall are counted among what comes back from a room, and stay.

| | The emulator | Here |
|---|---|---|
| Something for nothing | the furniture is made first, then the pet and the badge, each by itself | all of it is given in one transaction, or none |
| Taking furniture back from a room nobody is in | opens the room for it | is done in the database |
| Taking it back from a room somebody is in | says how much it was once it is back | says so at once, and it follows |
| The tool for giving oneself furniture | can stop halfway | gives all of it, or none |

Nobody has tried any of it in a real client.

### A hotel's habits

Small choices of a hotel about how it treats people, in [`habits.rs`](../crates/server/src/habits.rs) and `hotel/habits.rs`: what somebody
reads who comes in (`hotel.welcome.alert.*`), in which of two windows they are told something that is for them alone (`hotel.alert.oldstyle`),
whether the staff read in their chat who has used a word that is reported (`notify.staff.chat.auto.report`), whether visits are written
down (`hotel.room.enter.logs`), and two jokes (`easter_eggs.enabled`): whoever says "i am a pirate" sings of it, a line at a time and dressed
for it, and whoever makes "crickey!" their motto is a crocodile to those in the room, until somebody comes in who sees a person. Rooms go by
`hotel.rooms.auto.idle`, `hotel.room.public.doortile.kick` and `custom.stacking.enabled` as they open.

Whoever comes in for the first time is given three searches in the navigator to begin with, once.

| | The emulator | Here |
|---|---|---|
| Somebody sings where nobody may speak | says nothing at all | is dressed as a pirate, and is not heard |
| Whoever sings is in a team of a game | sings in the bubble of pirates | in that of their team |
| A crocodile in no room | is told so in a bubble nobody can see | is told nothing |
| `hotel.rooms.auto.idle` or `hotel.room.enter.logs` is nowhere in the database | counts as off | counts as on, as its database has it |

What the emulator reads and nothing in it goes by is left out: `pet.behavior.*`, `pet.stats.*`, `pet.threshold.*`,
`pet.breeding.timeout_seconds`, `hotel.navigator.sort.ordernum` and `hotelview.promotinal.points`. These are checked by tests of this
project only, and nobody has tried them in a real client.

### What people have earned

The window for earnings ([`earnings/`](../crates/server/src/earnings/mod.rs)) has twelve rows. Some hold what the hotel owes somebody: what they
have sold on the marketplace, paydays of the club, and the credits wired gives them. Two are opened by getting further: every so many points for
achievements, and every level of a talent. The rest give what the settings say, once in so many seconds. A row says whether it can be collected,
when it can be again, and what is in it. What somebody collects is written down and handed over in one transaction. Somebody in the hotel is told at
once when a sale, a payday, their score or their level puts something in a row.

The window asks the database in a question of its own ([`hotel/earnings.rs`](../crates/server/src/hotel/earnings.rs)), so the hotel's thread waits for nothing.

`golden/earnings.txt` holds 852 answers of the emulator's own classes, in 60 hotels with settings by chance, over both structures of the database.

What looks odd and is the emulator's: the step from a score of nothing counts as one; a row says after it was collected how it stands then; a payday in
a currency there is not is collected and gives nothing; a badge is given once however many steps there are.

| | The emulator | Here |
|---|---|---|
| A reward that cannot be given | stays written down as collected, for somebody to look into | is not written down, so it can be collected once it can be given |
| Sales the database is busy with | can be collected twice at once | are left out until it is done |
| Whether there is something new after a change | is worked out on the spot | is asked of the database, and told after that |

Credits that wired hands out of a chest or by a contract go into the row they belong to, if the window is on and has that row. Whoever gets them has the mark for something new,
and nothing in their purse until they collect it. Nobody has tried it in a real client.

### What people throw away

Furniture goes from an inventory by as many pieces as a client shows in one pile, up to a thousand, or not at all: a poster only with others of
its picture, a group's furniture with that of the same group, a seed with those as rare. A limited or rented piece goes alone. `:empty` does away
with all of it. A chest goes with others only if they are empty and have no name, and whoever throws it away has what was in it. If that cannot be given to them the chest
stays, where the emulator deletes it and gives what was in it back at its next start.

## Quests

A quest is something to do so many times, for a reward. `quest/` has what holds for them and no more: which one of a campaign is next, what
is open today, what clients are shown. `hotel/quests.rs` is what comes of it. They are read from `quests` when the hotel opens, and how far
somebody is comes with their account, from `users_quests`.

**Somebody is on one quest at a time**, and only that one counts. A campaign goes on with the first quest they have not completed; what has
ended is skipped, and what has not started has to be waited for. Those of the day are in no campaign, and start over after midnight in
Greenwich. Whether the time of a quest is over is looked at when its client asks something and when something counts, and not by a clock.

**A room says what somebody does, and not what for.** It enters an `Entry::Strove` with one of the `Goal`s (`room/goal.rs` in `game`), and
`Hotel::strive` sees whether they are on a quest for it. What happens outside rooms calls `strive` itself. The database has both names a
goal goes by, the emulator's and that of official clients. A quest whose goal nobody knows is left out.

**What there is for a quest is given in one transaction** with writing down that it is completed. Members of the club get twice the duckets.
What the database has as completed stays so: whoever comes back before that is written down is remembered as still being on the quest, and gets nothing for it a second time.
One of the day can be completed again once it was taken on a later day.

Some of what counts is less than one would think, as in the emulator: talking when somebody else is in the room, be it a command, nothing at
all or a line that a mute keeps from being heard; using something if that changes it, but not dice; an arrow if it leads to another room,
and a hopper never; a drink from furniture that gives one to whoever is beside it, and not from a machine one walks up to.

| | The emulator | Here |
|---|---|---|
| The reward for a quest | is given beside writing it down, and can be lost without the other | both are done or neither |
| Somebody who cannot be paid | has completed it | is still on it |
| How far somebody is cannot be read | they are shown nothing done, and can take nothing | they do not get in, as with the rest of their account |
| A database without `starts_at` and `ends_at` | cannot be used | has quests that are always there |
| What cannot be given at once | waits in `users_pending_rewards`, and is tried again; this is written down beside the rest | the same for prizes, all in one transaction; a quest is not completed until its points can be paid |

The packets are held to what the emulator's own manager answers, for people who are at different points. What counts was read from the Java and tested.


## Tasks of the day and reward tracks

Both hear of the same goals as quests, in `Hotel::strive`, and everything of them counts at once, whether somebody has asked for it or not.
[`task/`](../crates/server/src/task/mod.rs) has the tasks of a day, which start over at midnight in Greenwich, and
[`track/`](../crates/server/src/track/mod.rs) the tracks, on which tasks earn points and points are good for prizes. What there is for
either is a [`Reward`](../crates/server/src/prize/mod.rs): money, a badge, furniture, a habbicon, a bot or a pet.

**A task of an earlier day can be taken the reward of for a week.** Clients know tasks by a number, so such a one goes by a number that says the day as well.

**A level of a track is paid for once.** Beside how often somebody has done a task it is kept what the most of that was, which is what levels go
by, since wired can set the first back. Whoever pays for more of a track gets what there is at once, what they have missed of
the levels for those who pay, and more for each level from then on. That is what they have done by the time it is paid for, so what they do meanwhile is not lost.

**A prize is given in one transaction** with writing down that it was taken. The hotel remembers it at once, so nobody can ask for it twice, and
forgets it again when it could not be given. The database is asked as well, for whoever comes back quickly may be let in before it is written down.

Staff with `acc_rewardtrack` change tracks in a window of the client. `track/edit.rs` says what may be changed to what, in the emulator's words. After
each change the tracks are read again and everybody is shown them. A task that is about something else from then on starts over for all,
and what is taken away is forgotten by all. `:reloadrewards` reads the tracks again and `:rewardpoints` gives points or takes them.

| | The emulator | Here |
|---|---|---|
| The reward for a task or a prize | is given beside writing down that it was taken, and that is set right when it fails | both are done or neither |
| More of a track | is paid for first, and then written down | both are done or neither |
| Tasks of earlier days | are shown in the order of a hash set | are by their days, then their numbers |
| How far people are on tracks, when those are read again | is read again as well | is what the hotel knows, but for what was taken away |
| How far somebody is cannot be read | nothing counts, and the window is empty | they do not get in, as with the rest of their account |
| Furniture that is looked for, when there are more than thirty pieces | is any thirty of them | is those with the lowest numbers |

The packets are held to what the emulator's own managers answer, with each kind of reward there is and for people who are at different points.


## The camera

[`camera/`](../crates/server/src/camera/mod.rs) knows what a photo is and how often somebody may take one, `camera/picture.rs` reads and writes pictures, and
`hotel/camera.rs` says what comes of them. A client that has drawn the picture itself sends it as a PNG; any other sends what there is to see, for the
hotel to draw. `camera.render.mode` says which of them the hotel wants, and what is sent is known by its first bytes.

**Taking a photo is limited for a user, not for a visit.** There are some seconds between two and fifty in a day, and neither is forgotten when somebody leaves.
Nor is when they last published one (`camera.publish.delay`): coming in again would be a way around the wait.
A photo that was no good costs its turn. One that this hotel does not take in at all does not, since the client could not have known.

**The last photo somebody took is theirs for as long as they are here.** They can buy it, as often as they like, publish it and enter it into the competition, but
only in the room it is of. It is a piece of furniture whose state says when it was taken, where, by whom and where its file is, as `camera.extradata` puts it. The name of
the file is all that says whose photo it is, so whoever took it is to blame when somebody reports it.

Pictures that clients have drawn are read and written by a clerk of the desk, not on the hotel's thread. Their size is looked at before anything is unpacked.

### Photos the hotel draws

The official client sends every wall, floor and drawing in sight by its name, with where it is, and [`photo`](../crates/photo/src/lib.rs) makes the picture. It is drawn with the
files that clients fetch themselves (`camera.render.assets.*`), and without any of those the hotel draws nothing. `photo` knows neither the hotel nor the network.

[`camera/darkroom.rs`](../crates/server/src/camera/darkroom.rs) has threads of its own for it. Only so many photos wait for them, only one of each user, and whoever comes with one more is told
that the camera is busy, which costs no turn. What a room looks like behind its walls and what its wallpaper is goes along, so no thread ever asks a room. Before anything is
drawn it is looked at whether the client may be believed: how long it is, packed and unpacked, how much there is of everything, that it is of the room they are in, and that it is
sealed as the client does that. How to seal one is no secret, so it only keeps out who sends just anything.

**What is slanted is where the photo is hard.** Walls and floors are drawings that are turned, and the emulator has a library do that whose rounding shows in every point. So
`area.rs` finds edges as that library does, `turn.rs` steps through a slanted drawing with its fractions, and `ink.rs` mixes with its shares of 255. Thousands of made-up shapes were
compared, and then a thousand whole photos: all points of all of them are the same. `scenes.txt` has a hundred of those.

**Whoever stands in a doorway is wider than the door.** Things are drawn from the back to the front, which does not do for them. So a wall with holes is drawn once more after everything else,
then what is behind it within its holes, then who stands in one, and then what is before the wall (`doorway.rs`). Who that is has to be guessed from the names and places of drawings, as the emulator does.

**A picture from elsewhere is an address that a client has said**, and anybody can write a client. [`camera/fetch.rs`](../crates/server/src/camera/fetch.rs) looks a name up once, asks nobody in the hotel's own
network unless `camera.render.fetch.allowed_hosts` names them, goes nowhere it is sent on to, and gives up in time. A picture that is not to be had is a block in the colour the client says it has on the whole.

What looks odd and is the emulator's: a background toner is taken for another colour than clients show, since its numbers are given to something that wants them between nought and one; a column on a
wall that ends has only its first drawing; and `overlay` adds up.

| | The emulator | Here |
|---|---|---|
| Buying a photo | takes the money, makes the furniture, writes its number into it, and gives the money back when one fails | all of it is done or nothing |
| Publishing a photo | takes the money, and gives it back when it cannot be published | the same |
| How long there is between two photos somebody publishes | is forgotten when they leave, so logging in again is a way around it | is remembered until the hotel closes |
| A photo with sixteen bits to a colour, or in shades of grey | is written as it came | is written with eight bits and in colour, as it looks |
| The folder of the pictures for the navigator | is made at the start, and its name has to end with a slash | is made when it is needed, with or without one |
| The back of the hair, and sleeves, that the list of what is in which bundle leaves out | are missing on photos | are looked for in the bundles that have something else with the same number, as clients have loaded the bundle of the hair or the shirt |
| Pictures from elsewhere on photos | anything Java reads | PNG, GIF and JPEG; a JPEG may differ by a shade, and grey ones are as they look |
| How long pictures from elsewhere may take | one that is begun in time may take all of `camera.render.fetch.budget_ms` once more | all of them together take no longer than that |
| A drawing that was not there, and a list of what is in which bundle that is written anew | is not looked for, or read, again until the hotel is opened anew | is looked for again within two minutes; the list is read again with the next photo |
| A GIF that only has the part of it that there is something of | is that part, stretched | is all of it, as clients show it |
| A room with more than 64 planes in sight, or a floor of more than 32 by 32 squares | has no photo, or a floor without a pattern | may have 512, and has the pattern up to 64 by 64 |
| A photo in the room of whoever reports it | is looked for in the room | is looked for in the database |
| A picture that is being written | is there half until it is done, and two of one room at once are mixed up | is written beside the old one and takes its place once it is whole |

What clients are told, what the furniture says, who took it, what is done with what a client sends, and the small photo are held to the emulator's own classes. So are photos the hotel draws.

Nobody has looked at a photo in a real client yet.

### The livecam

Whoever is on the hotel's website can watch a room without being in the hotel ([`livecam`](../crates/server/src/livecam/mod.rs), [`hotel/livecam.rs`](../crates/server/src/hotel/livecam.rs)). The website asks for a ticket with
`livecamticket`, and a client that logs in with it is let in as nobody: it is told which room is on (10325), may go to that one, and is shown what a guest would see. All see the same room. `hotel.livecam.rotate.seconds` later it is the turn of the
next one in the table `livecam_rooms` that anybody may go into. A room with a doorbell or a password is off within a second, and one that nobody is in is opened and kept open as long as it is watched. Everything else a viewer asks is ignored; whoever
asks more than 300 things in a turn is cut off.

What happens in the room goes to them as it does to everybody in it, but what is said is put into made-up words of about the same length, the same ones each time, and what is whispered or said in a tent is left out
([`room/filming.rs`](../crates/game/src/room/filming.rs)). The room does it, so that the words themselves never leave it. Nobody in the room is told that it is watched.

The words, the lines that are said with them and what is on are compared with the emulator's own in 1850 cases (`livecam.txt`). Whose turn it is, tickets and what a viewer is shown are checked by tests of our own only.

| | The emulator | Here |
|---|---|---|
| A room that is looked up for it | holds up everybody who watches until it is loaded | is looked up aside. The one before stays on until then |
| How long a made-up word is, for a word with marks that are no letters by themselves, as in Hindi | counts the letters | counts those marks as well |

## Looking after the hotel

Whoever is bothered calls for help, and moderators see to it. [`moderation/`](../crates/server/src/moderation/mod.rs)
knows what a call is, what moderators go by, and what is due to whom; `hotel/tickets.rs` has the calls, `hotel/sanctions.rs`
what is done to people, and `hotel/moderation.rs` what is looked up.

The calls nobody is done with are read once and kept by the hotel, so two moderators can never take the same one.
What somebody is to be done to is looked up first, whether they are in the hotel or not, and is only judged once their
rank is known. What was done is written down by the clerk who writes about them, so whoever looks at their records at once finds it.

Whoever holds `acc_supporttool` does all of that. With `modtools.permissions.per_action` each thing takes a permission of its own
(`moderation/permits.rs`), and what is due to somebody takes that of what it is.

There are two ways to what is due. A topic names a preset: a warning, a mute or a ban. In a hotel with
`hotel.sanctions.enabled` it gets worse step by step instead, for as long as somebody is on probation. Somebody who
comes in has what is still left of it. A call about something that is not for moderators is answered by itself after half a
minute, unless one of them has taken it.

Whoever does not agree with what came of their call appeals, once and only if nothing was done. The call is back with the
moderators then, with `[Appeal]` before its text, and how they close it answers the appeal. It does not keep somebody from
calling for help about something else meanwhile. A ban for ever is for the computer as well, if it is known which one that is, and
for the user alone if not. A trade lock ends in a hotel without steps too. With `modtools.caution.opens_habbo_way` the client
shows the rules once somebody has read a warning.

A client that asks for what it has no button for makes a call for help about its own user, by "Scripter". So does a
word that is to be reported, by "Automatic WordFilter". Both have topic 28, for what nobody has reported.

What looks odd and is the emulator's: nobody is told that a kick or a warning failed because of the other's rank, but only
that it was not done; a warning needs somebody who is here, where a mute does not; a step's mute is a second short;
and what was said is marked as evidence only when it really is in the log.

`watch.txt` holds what the emulator's own classes write of all of this.

| | The emulator | Here |
|---|---|---|
| The text of a call that is longer than its column, as it may be in an older database | the call is lost when the hotel restarts | is cut to what fits |
| Whoever is at the highest step | is told nothing, since the next is not there | is told that the next is the same |
| How somebody stands in a hotel without steps | nothing is sent | that nothing counts against them, unless they are muted or may not trade just now. Warnings, and what is over, do not count, though clients say that their record is clean. To whoever is muted or may not trade nothing is sent: the packet could say so, but clients would put the same clean record above it |
| A second call while the first is being written down | makes two | is ignored |
| Lifting a ban whose reason fills its column | fails, since the remark no longer fits in front, and the ban stays | the reason is cut to what fits |
| Somebody muted by a step, who was let speak again | is muted again as soon as they come in | may speak |

The background toner, notes, badge displays and furniture put where there is no floor make such calls by themselves, when a client asks for what it never would.

## The staff's own window

Staff look after the hotel from a window in the client too: headers 9100 to 9133, 34 of them.
[`housekeeping/`](../crates/server/src/housekeeping/mod.rs) knows what the window shows and what is covered in it, and
`hotel/housekeeping/` has what is done: to people (`people.rs`), with what they have (`economy.rs`), to rooms (`rooms.rs`), to
the hotel (`desk.rs`), the sheets (`sheets.rs`), and closing for maintenance (`closing.rs`).

Whoever uses it needs `acc_housekeeping`, and for each part of it the permission of that part. While it is locked down, only
those of the highest rank get in. Nobody does anything to somebody who is not below them, but for those of the highest rank
among each other. That is looked at by the clerk who also does it, in one go, so that nothing changes in between.
What is done is answered with 9201 and written into `housekeeping_log` with the address it came from.

What takes a moment goes on in `Message::Housekeeping`, which carries what is to happen with the answer. No other subject
needs that: here there are thirty small things that each ask one question.

| The emulator | Here | Why |
|---|---|---|
| looks at who may do something, and then does it | the same clerk does both | nobody changes rank in between |
| takes the most people there were today and ever from its own count | says how many there are | nobody counts that yet |
| says `Polaris 4.1.0` | says `Octane` | it is not that version |
| takes all furniture out of a room for "Kick all", and leaves the people | shows the people out, but for its owner and staff, as `:kickall` does | that is what the button says, and what it asks before it does it |
| deletes a room at once | says so once everybody is out and it is gone | the room is owned by its shard |
| suggests a punishment for a ticket by the sanctions of the moderation tool alone, which mutes, kicks and bans from the window are not | has a sheet `user.punishments` that counts all of them | otherwise it suggests the first step for ever |
| lets the ranks that are over end wherever they are | looks once more before it does | they may have been given anew just now |

Whether the hotel is closed is said here or with `:maintenance`. The window counts down first, tells everybody how
long it is, and then sends home whoever is below `hotel.maintenance.min_rank`; the command only lets nobody else in.

Compared with the emulator's own classes: every packet of it, with 176 answers. What each action decides, and in which order, was
read from the emulator and is held by the tests over a real connection. It was not compared by running both.


## The database of a hotel that already exists

Two structures have to work: the one the emulator's migrations leave, and the one of a hotel that has run for
years, in `Old_setup/export.sql`. The database tests run over both. Where they differ, the emulator's own
queries and ours come to the same: over the old one, a room is only found by its owner's name when that is
typed with the same capitals.

A hotel moved to this server arrives with its data, and most often with the history of what has been done to it, in
`flyway_schema_history`. How that is read is the decision with the most at stake in the project: get it wrong in one
direction and migrations re-run against live data, in the other and a healthy hotel refuses to
start.

### Bringing it up to date

[`upgrade/`](../crates/server/src/upgrade/mod.rs) does this before anything else is read, as the emulator does. The emulator's 302 files are in
[`database/emulator/migrations/`](../database/emulator) and go into the program when it is built; three more are written in Java there, and here in
`upgrade/coded/`: the permissions of Arcturus, what is in the chests of wired, and the levels of the boxes that write into the log.

| What the database is | What is done |
|---|---|
| nothing is in it | all of them are run: a new hotel |
| it has a history | those that are not in it, also if they are older than others that are |
| that of a hotel, without a history | it is taken over up to where all is there that they make; what is there beyond that is written down as run, and what is gone is made again |
| anything else | nothing: the hotel does not open, and says what it lacks |

**The history is the emulator's own**, line for line as Flyway writes it and with the same sums, so either of the two can open the hotel after the
other, as long as the old ranks are there (see below). It is refused if one of its migrations is not known here, is not what it was, or has failed. After all of them the database is held to
`database/emulator/contract.json`, the emulator's list of what the hotel needs, but for the table `permissions`.

**The old table `permissions` goes** ([`upgrade/old_ranks.rs`](../crates/server/src/upgrade/old_ranks.rs)). The emulator takes it apart into `permission_ranks` and `permission_definitions`, and then leaves it where it is, with whatever websites still write
into it. Here it is dropped once the migrations are done, with a copy of the database made first. What only a website shows of a rank (`hidden_rank`, `job_description`, `staff_color`, `staff_background`) is taken over if the new table has nothing of its own there. It stays, and it is said
why, as long as somebody has a rank that is only in it, `permission_definitions` is empty, or Octane-CMS has not had its migration 84, before which it reads this table. Migrations of the emulator that still name it get a stand-in for it, with the ranks and nothing of what they may do, that
goes afterwards. **The Java emulator does not open such a hotel any more**, for it holds the database to its whole list: to go back, put the copy back.

**What a migration has done is seen by the tables and columns it makes.** The emulator reads that out of the text by patterns, some of them odd, and
the same ones are used here: what they find in each of the 305 was compared.

**The database is copied first**, unless there is nothing to do or nothing in it. `mariadb-dump` does that, and the hotel does not open without a copy unless
`db.migrations.backup.enabled` is off. One that fails is not tried again by itself: MariaDB cannot undo what was done to a table, so somebody has to
put the copy back or set it right, and then say `--migrations=repair`. The other arguments are in the documentation of `main.rs`.

| | The emulator | Here |
|---|---|---|
| The folder for copies | is below where it is started | is beside `config.ini` |
| The old table `permissions` | stays | is dropped once nothing needs it |
| A chest whose text cannot be read | is empty from then on, and the text is gone | is empty as well, and its text is left for somebody to look at |

Both were run over the same six databases, and what they had in them afterwards was compared as `mariadb-dump` writes it, with the histories: a new one, the hotel in
`Old_setup/export.sql`, one with old chests, ranks and boxes in it as they were before the three in code, the same without what Polaris added to
Arcturus, one without a history that had lost tables and a column, and one whose history had lost lines, before and after `--migrations=reconcile`.
Nothing was different but the moments that are written down. Each could then be opened by the other, which was before the old ranks went. A copy was put back, and was the same as before.
No real hotel has been brought up to date with it yet.

**Whether what is in it goes together** is looked at each time the hotel opens, once it is up to date ([`upgrade/audit.rs`](../crates/server/src/upgrade/audit.rs)): rows that belong to nobody, by the emulator's list in
`database/emulator/integrity.json` and by the keys the database has, and rows that are there twice. Nothing is changed. What is found is said, with all of it in `logging/database-integrity-audit.json`; with
`db.integrity.audit.mode=strict` or `--integrity=strict` the hotel does not open. After that it is said which indexes are missing (`upgrade/indexes.rs`, `indexes.json`), which only makes it slow. One that the emulator's list does not have is added by the hotel itself after the migrations, if it is not there and `db.migrate.on_startup` is not off: `items(user_id, room_id)`. A hotel that has run for years can be without, and then goes
through the furniture of everybody whenever somebody comes in. Both were run beside the emulator's own classes over two
databases with rows in them that go wrong in every way that the lists have, a new one and that of the old hotel: 67 and 66 things found, all the same to the last example, and the same indexes.

| | The emulator | Here |
|---|---|---|
| The report | is in `logging`, below where it is started | is in `logging`, beside `config.ini` |
| Furniture that is for sale, a disc in a jukebox, and what is written down of a sale | are taken for rows that go wrong, each time the hotel opens | are as they should be, and not said. Furniture of nobody that is not for sale still is |
| An old hotel without an index on whose furniture something is | stays slow, and nothing is said | gets one when it opens |

**What is over is cleared away** when the hotel opens, as the emulator does it: mutes and bans of rooms that have ended, favourites that are no longer there, and effects that have run out while nobody was in (`begin_anew`).

### The hotel's own migrations

The rest is about [`persistence`](../crates/persistence/src/lib.rs), which runs migrations of this project's own with a history of its own. The hotel has none yet:
they are for the tables in [`DATABASE.md`](DATABASE.md).

Versions are timestamps, `V20261224160000__description.sql`, as the reference implementation's are.
Sequential numbering is the obvious scheme and the wrong one for a project with branches — two
people both write migration 279, both are right, and one has to rename theirs and everything that
referred to it.

**Its fingerprints are its own**, and not Flyway's. That one is known by now, and `upgrade/` uses it for the emulator's migrations; for new
ones there is no reason to. An existing history is *adopted* — its versions are taken as applied, with no fingerprint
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

**Out-of-order migrations are refused**, other than the emulator's, which are run whenever they are missing. With timestamped versions this does happen — two branches, the older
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
whether somebody can walk, sit or lie there. Somebody on a horse walks one higher (`Bond` in `walking/unit.rs`).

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
| Leaving by the door | 500 ms after the step | at the next cycle, which is the same 500 ms without a second clock |
| A model with an uneven row, `the_den` | the client is told the floor is 15 wide where it is 16, and reads it out of step | the true width |

**Whoever asks for the room they are in comes back to where they are**, looking as they do at the door, if that square can be walked on (`Command::KeepPlace`).
Whether they walk fast, leap or are unseen is over all the same: that lasts for one visit.

An empty room asks its shard to close it after half a minute. 

### Dancing, waving, signs and respect

What somebody does for the others to see is a [`Gesture`](../crates/game/src/room/gesture.rs). Whether they may is settled before it gets to the room: dances 2 to 4, and
blowing a kiss, laughing and three more, are for the club. A wave ends a dance, and going to sleep does as well. A sign is told with the next cycle and is
gone after it, without that being told: the client takes it down by itself. Up to 10 it is also a vote for every `vote_counter`
that is open, once for everybody until somebody opens it again.

Respect takes three steps, as the room knows who is there and the hotel who may: `Command::WantToRespect`, `Entry::Respects`,
and `Command::Respected` once it counts ([`gestures.rs`](../crates/server/src/hotel/gestures.rs)). With `hotel.talent.show.enabled` only who is on a
stage is respected in a room that has one, and only while enough people are there. Somebody can buy their respects of the day back with
duckets. Everybody has them again every `hotel.refill.daily` seconds, by what `hotel.refill.daily.last` says in `emulator_settings`, where the emulator keeps it too.

`golden/gestures.txt` holds 4,200 things people do in 60 rooms and what everybody is told of each, from the emulator's own handlers, and 389 smaller answers. All agree.
Which of several statuses of a person comes first is by chance there; here a sign comes after what they may do. Buying respects
back and the end of the day were read from the Java and are tested, not compared.

| | The emulator | Here |
|---|---|---|
| Respects that are given and received | are written with everything else that is known of both | are added to what the database has |
| Paying for respects and having them | are two steps, and the money goes back when the second fails | are one transaction |
| The end of a day | is looked for every ten seconds | is looked for when it is due |

Boxes of wired wait for what people do this way (`room/gestures.rs` remembers it for them), and the tags somebody has are shown to whoever asks for them.

### Floor plans that people draw

Whoever holds `acc_floorplan_editor` draws a plan of its own for a room of theirs. What is wrong with it is found in
[`drawing.rs`](../crates/server/src/room/drawing.rs) before the room hears of it; what is in its way is for the room to say
([`redrawing.rs`](../crates/game/src/room/redrawing.rs)), which takes the furniture out first if it is to. Then it is written down,
and the room is closed and opened again for everybody in it, as by `:reload`.

`golden/plans.txt` holds 3,000 plans for 120 rooms with furniture in them, right and wrong ones, sent to the emulator's own handler: what is said, what is taken out and
what is kept. All agree but for which square is named first when several are left out of a plan, which is by chance there.

| | The emulator | Here |
|---|---|---|
| Squares with furniture on them, for the one who draws | misses some of a piece that begins on a square another piece covers | are all of them |
| A new plan for a room that has one of its own already | is written while the room is being opened again, which may still find the old one | is written first |
| Furniture that is in the way | goes piece by piece | goes at once, as with `:ejectall`; notes stay on the walls and gifts that are being opened stay as well |

## Furniture

People pick up what is theirs in any room. Whoever has rights that are more than decorating as a member of the group may also pick up what is somebody else's, which goes back to them; but what is
the owner's only the owner may, and staff who hold `acc_anyroomowner`, to whom it all becomes theirs. Several things can be picked up at once (10017), up to a hundred. A box of wired that has a variable
for good is passed over then, as nobody is asked first. Picked up alone, their client asks (3488), and what they answer comes with the request the second time.

`furniture/` in `game` knows what a thing is, where it may stand and what stands where. It says nothing
to anybody: `room/furnishing.rs` takes the requests, tells the clients, and enters in the room's
`Ledger` whatever has to outlive the room.

**What becomes of a room is the emulator's.** The golden file has rooms the emulator ran, in which two
people put down, moved, turned, used and picked up things at random and walked about among them, with
every packet about furniture and people that either was sent. The Rust is asked the same and has to
answer the same.

**Some six hundred behaviours come down to a few questions.** The catalogue names one for every piece.
`Kind` answers, for each, whether it can be walked on, who is offered to use it, what of its state is
shown and what using it does; the answers are held to the emulator's for every name it knows. All of
the emulator's names are known. A name that is not stands for plain furniture, which can be moved and does nothing
when it is used.

**What works by itself is a chore.** Dice, colour wheels, machines that hand something out and one-way
gates take their time over it. `room/chore.rs` and `room/passage.rs` keep what they still have to do and
look at it once a cycle; what is picked up is forgotten there. `room/tread.rs` is what comes of stepping
onto something: plates that go down, tiles that count or hand something out, and effects that last
as long as one stands there. Wired hears of a step first, as in the emulator. These were read from the Java and
tested here; the two were not run side by side.

**A room has its light, and a dimmer shows it.** The three presets belong to the room and are read with its
furniture. `room/dimming.rs` switches the dimmer, sets it and hangs it up, one to a room; what a client may ask of
the light is checked by the hotel, which reports to moderators whatever its own window cannot send. What clients
are told was compared with what the emulator's own classes write, and the rest was read from the Java.

**A teleporter knows its partner, and the hotel knows where that is.** `room/journey.rs` takes people through booths,
tiles and arrows, a step a cycle. If the partner is not in the room, the room asks the hotel by its `Ledger`;
`hotel/teleporters.rs` looks it up behind whatever is still being written down of furniture, sees whether they may
go there, and answers. When they set off the room says so again, and they go to the other room as anybody does who is asked to
come, except that they come in on the teleporter. `hotel.teleport.locked.allowed` says whether locks count; where a hotel does not say,
they do not, as in the settings the emulator comes with. All of this was read from the Java; the two were not run side by side.

**A hopper leads somewhere else each time.** `room/journey/hopper.rs` takes whoever stands before one and uses it. The room
always asks the hotel where to, which picks any other of the same kind of furniture that is listed in `items_hoppers` and
in a room open to everybody, be it the same room. As in the emulator nobody gets by one into a room that is locked to them, and
`hotel.teleport.locked.allowed` is of no account. The shop only lists a plain `hopper` there, which is the emulator's as well: one for
the club or for a costume is never led to, and so leads nowhere, until somebody adds it to that table by hand. This was read from the Java; the two
were not run side by side.

**A gate turns people away at the last moment.** Nobody finds a way around one that will not open for them: they walk
up to it and stop there, as in the emulator. So [`room/gate.rs`](../crates/game/src/room/gate.rs) looks a step ahead of
everybody each cycle, and tells the walker which squares it will be turned away from. Whoever is turned away has still
stepped off what they stand on, which costs them the effect of a pool, for one, and has wired hear of it; that is
the emulator's too. What opens for somebody (the club, their groups, `acc_guildgate`) comes with them into the room and is sent again
whenever it changes.

**Furniture of a group knows its group.** A copy is read with the badge and the colours of its group, and shows them for as long as
there is one. When those change, everything of the group that is anywhere comes to look like it, and the room of the
group sees it at once. Such furniture is only sold to who is in the group. The one that opens the forum gives the group
one. What clients are told of it, and which costumes a gate lets through, was compared with what the emulator's own
classes answer; how people walk through gates was read from the Java.

**A note is stuck on a wall in a way of its own.** `room/sticking.rs` has it. Whoever has rights sticks one there, writes on it
and may write on it again. Whoever has none can leave one where there is a pole for that: they write on it once, it gets any
colour but yellow, and from then on it belongs to the owner of the room. What a note says stands behind its colour in its state.
Everybody in the room is told of the colour, and of the words only when they read it. A note is never picked up, only torn
off, and is deleted then; a photo as well. `:multi` opens the same window for up to ten commands at once, where whatever
cannot be done is passed over in silence.

**People build at a height of their own.** [`room/building.rs`](../crates/game/src/room/building.rs) keeps for everybody how high above the floor
they put things down, and whether what they put down may be walked under. It also sets the tiles that say how high the next
piece comes to stand, taking along whoever and whatever is on them, and puts a piece exactly where the client says. Who may pick a
height is for the hotel to say: whoever has rights in the room and `cmd_buildheight`. It tells clients so behind everything it
tells them of their rights. `building.cmd_buildheight.min_height` and `max_height` say how far that goes. The packets were
compared with what the emulator's own classes write, and the rest was read from the Java.

**What is rented is counted down where it is.** The database has when it runs out; a room and an inventory have how many
seconds are left. Every half a minute whoever has it takes away what has run out, and only then does the row go, unless the
rent has been put off meanwhile. Renting something for longer, or having it for good, costs what the shop asks for just one copy, and is paid and
written down in one step ([`hotel/renting.rs`](../crates/server/src/hotel/renting.rs)). The price was compared with what the emulator's own class writes, and
the rest was read from the Java.

**Some furniture shows what people put there.** A colour behind the room, clothes on a mannequin, a badge, a picture, two names
on a lock: all of it is kept in the state of the piece, and every sort has a way of its own to write it down and to tell it.
[`furniture/details.rs`](../crates/game/src/furniture/details.rs) has those, and says what may be set; `room/adorning.rs` is what people do with it.
What clients are told, what may be saved, and what somebody looks like in the clothes of a mannequin were compared with what the
emulator's own classes answer. How two people lock something together was read from the Java.

**Some furniture decides something for the room.** Switches close the list of who is here to visitors, turn off the camera, wired, or
leaving by the door, have wired boxes or what is out of sight not be seen, keep people from handing each other
things, or let everybody show everybody else out. Three pieces do so for a part of the room: in one nobody is heard, in another those who are named
may build, and a third hides what is there. [`room/ruling.rs`](../crates/game/src/room/ruling.rs) has them. The room looks at
what stands in it each time it asks, rather than keep who rules what. Whoever comes in is told of all of it, and everybody is told
again when a switch is used, put down or taken away. The packets were compared with what the emulator's own classes answered.
What people hold can be put away and given to somebody else, which belongs to it ([`room/handing.rs`](../crates/game/src/room/handing.rs)).

**Its drawing says which ways a piece can face.** Nothing in the database does. The files the clients fetch
hold it, and a hotel that has them names their folder in `furni.directions.assets_dir`, or in the camera's
setting for the same. A thread of its own, the studio, looks into the drawing of a piece the first time a room
opens with one or somebody comes in who has one, and notes it with the piece. People then put it down facing one
of those ways, and wired turns it from one to the next. Without the folder, and for a piece whose drawing says
nothing, everything faces every way and is turned by quarters.

**Rollers turn once in so many cycles** (`room/rolling.rs`), as the room says, or its switch if there is one. All of
them look at the room as it was before the turn, one after the other in the order in which the emulator's hash map
gives them, because that decides who gets the last free square. One takes along whatever stands on it and at most one
person, to the square in front of it, and lifts nothing. Somebody who was taken along steps on what is there once the
clients have shown it.

**What people strike until it breaks** (`room/cracking.rs`) holds what `items_crackable` says. The room counts the
blows and draws what is in it, and the hotel writes that down together with the end of the thing itself, so that
neither is lost nor there twice. Only then does the room show it. Until then nobody picks it up, and it stays when the room is
cleared or the area it was built in closes.

**What is gone once it is used** (`room/spending.rs`) stays in the room until the hotel has written down what became of
it, and nobody picks it up meanwhile. That is boxes with a pet in them, and clothing: `clothing/` knows the list `catalog_clothing`, which gets
what only the furniture says of it when the hotel opens, and what is in whose wardrobe.

**A box with a pet in it** (`furniture/parcel.rs`) is known by its name, or by what the catalogue says of it: which animal,
and what that lies in. Whoever uses it is asked for a name, and its owner gives one. The room looks whether a pet may be
there, the hotel draws which it is (`pet/parcel.rs`) and writes the box off and the pet and its nest down in one go, and
then the room shows them. If a nest does not fit, its owner has it with them.

**What goes by its neighbours** (`room/neighbours.rs`): pools of water have an edge wherever no other water of their kind is
beside them, which is a bit in their state for each of the twelve squares around; what floats knows whether there is water
everywhere under it; the head of a totem takes the colour of the legs it is on. It is looked at when a room opens and
whenever such a piece comes, goes or is moved. A pet that can swim (`pet_actions.can_swim`) is seen to while it is in water.

**With a trick of their own** (`room/curios.rs`): fireworks, which go off for whoever is beside them or has rights and are
loaded again after as many milliseconds as `customparams` says; pyramids, which open and shut as rollers turn; the stone that
its owner hews at in the helmet of a viking; a whole totem, and boxes with an effect. The last two let their owner *have* an
effect: the one of a totem is theirs, which `effect/table.rs` writes down, and the one in a box they only wear. A box stays shut
for whoever has its effect, or cannot wear it now, as on a horse.

**What does something with whoever steps onto it** (`room/snares.rs`): a trap that is not in state `0` holds people for
`hotel.item.trap.<name>` milliseconds; on a slope one has a snowboard; equipment to work out on is for one at a time, who faces
as it does unless `hotel.furni.gym.forcerot.<name>` is off; a tile gives the effect that is set in it, or takes it away, if it
is not for a higher rank; and a way out has the client go to the room it leads to, if one's walk ends on it.

**What is heavy** (`room/heavy.rs`): a box that everybody can push one square further from where they are straight beside it,
and a cannon. That is lit from beside its fuse and goes off a moment later. Whoever is on the three squares in front of it and
is not the owner, nor somebody nobody can send away, is out of the room.

**Spaces that people rent** (`room/letting.rs`, `hotel/letting.rs`): the state of a space is `tenant:until`. Whoever is in the
club rents one for `hotel.rentablespace.days`, and only one at a time. They may then put what is theirs in it, move it there and
use it, without rights in the room. When the rent is over, when whoever has the space or the room ends it, or when the space is
taken away, they have back what they had in it. Others are not kept off a space: only wired does not hear of their stepping
onto it, as in the emulator. The room looks every second whether a rent is over.

**Furniture in any of several colours** (`room/colouring.rs`): a copy keeps its colour beside its state, and both are written down as
`state|red,green,blue`. Whoever has rights gives it another that it comes in, and with it, if they ask for that, whatever else in
the room is of the same colour, of the same kind, or both. After giving more than one another colour they have to wait two seconds.
Which colours a piece comes in is Habbo's own list (`furniture/palettes.properties`). Otherwise it is used as anything plain is; if it
has heights, it is lifted with whoever is on it, and not while something else is.

**A jukebox** (`room/music/`, `music/` in `server`): a room has one that counts, however many stand in it. The room keeps the discs that
are in it and what plays; which song is on a disc, how long it lasts and its notes the hotel knows, from `soundtracks`. A disc
goes from the hands of whoever puts it in to the room and back the way furniture does, so it is never in two places. When the
room closes it is written down which disc plays and how far it is, and there it goes on. If the jukebox is taken away and there
is another, that one takes its place, and the room asks the hotel for what is in it.

**Screens with videos** (`room/screens/`, `video/` in `server`): the room keeps which video of which playlist is on, for as long as it is
open, and goes on to the next when one is over. `youtube_playlists` says which playlists there are for which sort of screen, or
for one screen. What is in them the hotel asks YouTube, with the key in `youtube.apikey`, on a thread of its own when it opens
and whenever staff want it. The key never gets into a log. No test asks YouTube itself.

**Plants** (`room/plants.rs`): one grows a step each time somebody waters it who has a watering can and stands beside it, if it is
thirsty again, and is dead once nobody has for a day. How far it is and when it was watered last is in `item_plants_data`, for
its times go on while the room is closed. Only in a room is anything known of it: it starts anew when it is put down, and nothing
is left of a dead one that is taken away. How often each sort grows is in `item_plants`.

**What two people open together** (`room/mystery.rs`, `hotel/mystery.rs`): a mystery box and a key of its colour, of two people
who are both there. Whoever clicks first asks, and the other answers within a minute. Both then have something of
`mystery_box_prizes`, which names what the shop sells, and box and key are gone, all in one transaction. Without something for
both nothing is used up. A trophy with nothing on it, or a crackable called `mysterytrophy`, gets what its owner writes.

Where this differs from the emulator, on purpose:

| Thing | The emulator | Here |
|---|---|---|
| Two pieces on a square that reach equally high | whichever comes last out of a hash set is on top, and that may change when the room is opened again | the one with the higher number |
| Turning a piece that may not stay | it is turned before that is known, and stays turned | nothing changes |
| A piece turned to a direction in between | all of its squares count for some rules, its corner for others | always all of them |
| Picking something up | the heights of its squares are sent twice | once |
| A dice that was rolling when its room closed | is saved as rolling, and nobody can roll it again | shows the side it had before |
| Setting a dimmer | the first two presets change places each time the room is saved | they stay where they are |
| Presets of a dimmer beyond the three | are told as well, in a packet that says there are three | are left out |
| A preset with a number in it that is none | an error while the room is loaded | is as in a new room |
| A teleporter whose partner is in nobody's room | clients are told that it leads nowhere, until it is told of again | clients are told of the partner |
| Coming by a booth in another room | its door opens and shuts while the client still puts up the room | it does so once they are in |
| An open booth | anybody can walk into it | only whoever opened it |
| Leaving halfway through a teleporter | it may stay open or flashing | its door shuts |
| A hopper that is picked up before it has sent somebody away | they cannot walk any more until they leave the room | they are free to go |
| Somebody on their way to the door because they are kicked who uses a hopper | is taken by it | goes on to the door |
| Being taken by a booth onto a tile that takes people | it takes them on at once | it does so when somebody steps onto it |
| How long a teleporter takes | as many half seconds, which begin at any time | whole cycles |
| Putting down a one-way gate or something that changes at random | its state is told before clients have heard of it | only the piece itself is told |
| Somebody a gate turns away | clients are told twice at once that they stand still, and once more a cycle later | they are told once at once, and once more a cycle later |
| Somebody whose time in the club is over | is turned away by its gate from that second | is turned away once the hotel has looked who is out of the club |
| Furniture of a group with a colour that the hotel does not have any more | cannot be told of, and nor can the room it is in | is told of without that colour |
| How long the text on a note may be when the hotel does not say | nothing at all | 366 signs, as in the settings it comes with |
| A drawing nobody has looked at yet | is waited for for 50 milliseconds, or as long as `furni.directions.wait_ms` says | is not waited for: the piece faces every way until it is known |
| Setting a tile that says how high things stand | the heights of its squares are sent twice | once |
| Something rented for longer whose owner puts it down or picks it up at the same moment | may keep its old time until the room is opened again | has the new time wherever it is |
| An area in which nobody is heard, switched by hand | is saved the next time something else has it be | is saved at once |
| Discs in a jukebox that is thrown away, recycled or made into something | are gone, though nobody has thrown them away | go back to whoever has put them in; those lost before, and those in one whose rent is over, do when the hotel opens |
| A client that asks about many songs | is told in one message, however long | is told in several, for clients take only so much at once; the same song once |
| A song with more notes than a client can be told | spoils the answer for the others | is left out |
| A playlist of which `YouTube` says nothing when all are read again | is gone from the screens | is as it was, unless it is not there any more |
| A playlist added to a sort of screen that has it | is shown twice, though the database refuses it | is there once |
| A build area that is no longer there, or no longer reaches somewhere | gives back what belongs to those who can build in it, whom it looks up by name | goes by the name of whose furniture it is |
| Everybody may show everybody out (`conf_kickwars_enable`) when the first comes in | is in what they are first told of the room | is told right after, once the room is open and has looked |
| A mannequin nobody has dressed | is saved as wearing nothing the first time anybody is told of it, and from then on told a little differently | is told the same each time, and saved when somebody dresses it |
| The colour behind a room in a state that is none | nobody can be told of the piece | is told as in a new one |
| What is paid for renting something longer | is taken before the new time is saved, which can fail | both happen or neither does |
| Several things before a roller where `hotel.room.rollers.norules` is on | whether people are let onto them goes by which comes first out of a hash set, up to the first roller | goes by them from the lowest number up |
| Something that is broken when the room closes | what was in it still comes to stand there | what was in it goes to its owner |
| A set of clothing in the list that is no number | keeps the hotel from opening | is left out |
| A box with a pet in it, when the database fails halfway | is gone or there twice | is as it was |
| How rare a seed is that does not say so | is drawn when it is first read, and written down | follows from its number, as often each, and is the same without being written down |
| Water that a roller moves | has the edges it has had where it was, until something beside it changes | has those of where it is now |
| How long somebody has had an effect on | is written down when they leave | is written down when one begins or is over |
| An effect that is over while its owner is in no room | is noticed when they do something with it, or come into a room | is noticed when it is over |
| An effect that has run out and is had again from a totem | is taken away, and has to be asked for once more | is there anew at once |
| Equipment that is moved from under somebody | never lets them turn again in this room | lets them turn as soon as they are off it |
| Somebody who has left a room while a mystery box waits for them | is told when that is over | is not told |
| What a space nobody rents says of who does | `Unknown`, or nothing if its rent has ended since the room was opened | always `Unknown` |
| Somebody who rents a space in a room they have rights in comes in | is not told of those rights | is told |
| Two spaces rented by one person at the same moment | both are theirs | only one is |
| Somebody who gave several things another colour and goes to another room | has to wait there as well | does not |
| How far along a song is | to the millisecond | to the half second, for that is how often a room looks |
| A playlist that staff add, in the newer of the two structures | is said to be added, but the database refuses it, as nobody says at which place | is written down at the first place |
| The playlists of a screen | in the order YouTube answered | in the order the database has them |
| A plant that has just been taken away | shows in an inventory how far it was, until its owner logs in again | is as it will be once it is put down |
| A box that is pushed | slides at the end of the cycle | slides at once |
| Clothing in a piece that is gone by then | is had all the same | is not |
| `clothing_on_walk` that holds no clothes, such as the `0` an older database has everywhere | is put behind everybody's figure as `.0` | does nothing |
| What rollers have moved | is saved with the next thing that has the piece saved, or when the room closes | is saved every half minute, all at once, and when the room closes |
| What the drawings said | is kept for as many pieces as `furni.directions.cache_size` says | is kept with every piece |

**Furniture can dress people.** Whoever goes to a piece and stops there wears what its `clothing_on_walk` says, in place of what they had of the same sort, unless they
have come back to the square they were on just before. It is kept, unless they have a kit for football on: then it is what they wear once that is off.

Not every step onto something is told to wired. Toys, trampolines and trees are nothing to those who cannot use them, and nests, fields for games, mannequins and eggs never
are, as in the emulator.

The background toner has a joke of the emulator's: whoever sits on the floor wearing effect 1337 and uses it has the colour behind the room run through all there are, twice a
second, for a little over eight minutes.

**The effects somebody has** are in `effect/closet.rs` of `server`. They are told of them as they come in, wear one from room to
room, and take it off again. One that lasts for a while begins when it is first worn, and goes on whether it is worn or
not. What comes with a rank (`room_effect`) is there for as long as the rank is, and is put on by itself. What
`:enable` puts on goes before all that. This was read from the Java and tested, not compared with the emulator's own classes.

Nothing is missing that the emulator has a behaviour for.

## Games

`room/games/` of `game` has the games people play in teams. What they have in common is in `mod.rs` and `side.rs`: who is in which
team, what they have scored, and whether a round is going on. Clocks (`clock.rs`) begin and end the rounds of every game a room
has. Battle Banzai is in `banzai.rs`, what a team closes in on the field in `field.rs`, the puck in `ball.rs` and its teleporters
in `hop.rs`. Freeze is in `freeze.rs`, and what somebody has who plays it, such as lives and snowballs, in `fighter.rs`.

**Football and tag have neither teams nor clocks.** A ball rolls as the puck does (`ball.rs`), at the paces of `football.rs`; the
one that is dribbled and shot has rules of its own (`dribble.rs`). A goal counts on the boards of its colour. The gate of a team
(`kit.rs`) has people wear its kit until they go through it again or leave the room, and that is not written down. Pets run
after a ball in `pet/footballing.rs`. Tag on grass, ice and roller skates is in `tag.rs`: whoever is it touches somebody by
turning to them, and a room has one who is it for every pole.

**A room can be woken between its cycles.** A puck takes a step every 150 ms, and a cycle is 500 ms. `room/timetable.rs` holds
what a room is to do at which thousandth of a second. A worker asks a room when the next thing is due (`Room::due`), and wakes it
then (`Room::reach`) if that is before the next cycle. A room without anything on its timetable costs nothing by it. What
is due does not wait for the cycle nor hold it up, and it is done in the order of its time even if the worker was late.

**Whoever plays is known to be playing.** The room says so to the hotel (`Entry::Plays`), which lets nobody change their effect
meanwhile: that is the colour of their team. They speak in the bubble of their team as well. What everybody has scored is
written into `room_game_scores` once a round is over.

**Wired has a game of its own** (`Sport::Wired`), with neither field nor gates: whoever a box puts in a team is in that, and a
round of it begins whenever a clock is started. Boxes put people in the teams of Battle Banzai and Freeze as well
(`teams.rs`). They give somebody points, which count for them and for their team, or give them to a team by itself, and
that nobody hears of (`scores.rs`). Blobs give points to whoever runs over them and come back with the next round
(`blobs.rs`). Clocks are started, stopped, set back and halted by boxes, and those that count up can have any time put on
them, to the half second. When wired starts one, its first second is over with the second cycle after that.

**Boards show who was best** (`furniture/highscore.rs`, `games/boards.rs`). When a round is over, every such board in the room gets a
`Mark` for each team with anybody left in it: what it has scored, or how long the round was. The name of a board says which
marks it shows, by what measure, and whether it begins anew every day, week or month where the hotel is. Whatever it will never
show again is dropped, but for the best and the worst of each team, as conditions ask for the best there ever was. The marks go with
the board into an inventory, a chest or another room (`items_highscore_data`), and with the names of those who are on it.

**What wired does about a game is done in the middle of it.** That a round begins or ends, that somebody wins, loses or scores
and that a clock comes to a time is told to wired at once (`happen_at_once`), as the emulator does it. So whoever has won is
still in their team when boxes hear of it, and a box can start the clock again that is just being stopped.

| | Emulator | Here |
|---|---|---|
| A puck with nowhere to go | is asked where it goes until the thread gives up | lies still where it is |
| The tiles of Battle Banzai | are gone through by a pool of threads, whose size and queue are settings | are gone through at once; those settings are not read |
| A score that is not of a player, but of the room | is that of Battle Banzai once a clock has been started, even where Freeze is played | the same |
| A setting for Freeze that is not in the database | is nothing, so that nobody stays frozen | is what the emulator's own database has |
| Somebody who is out in Freeze and goes to another room at once | loses the effect they have there | keeps it |
| A snowball that lies there when a round ends and another begins | bursts in that, and whoever threw it has one more than the others | does nothing |
| Somebody who is out in Freeze and plays again within a few seconds | is taken to an exit all the same, can walk even if they are frozen, and loses the colour of their team | plays on |
| The squares a snowball bursts over | come in any order | from the middle outwards, one way after the other |
| Pets that play football | are five at most in the whole hotel, and one that leaves while it plays is counted for ever | are five at most in a room |
| The kit of a team | is saved as what somebody looks like, and put right when they leave, so that a crash has them keep it | is not saved |
| A ball to dribble that is picked up while it rolls | rolls on, unseen | stops |
| Leaving the room from the square of a ball | kicks it | leaves it where it is |
| A trigger that waits for a score, for somebody who plays tag | goes off once for as long as the room is open | goes off whenever they come to that score |
| A ball that has nowhere to bounce to | is asked where it goes over and over | lies still |
| What is planned for a clock, a round or a puck | is a task each in the hotel's scheduler | is on the timetable of the room, and gone with it |
| A round of the game of wired | began in 1970, so that what boxes give or wait for "once a round" is had once for as long as the room is open | begins when it does, and so does every count of what comes once a round |
| The scores of such a round, written down | began at 0 | began when it did |
| How Battle Banzai and Freeze do, for boxes that ask while rounds of both go on | is that of whichever comes out of a map first | is that of Battle Banzai |
| A blob whose points have wired take its finder out of their team | stays where it is, and can be had again | is gone |
| Who scored what in a round, if another begins at once | is written down by another thread, which may take it for that one | is written down as it was when the round was over |
| Boards for the best scores | are sent again to everybody after every minute and a half, and thousands of times a second right before midnight, as a pause is meant in seconds and taken for thousandths | are once, when a day begins |
| A week, on such a board | begins on the day it does in the country of the machine | begins on Sunday, as it does if the machine says nothing |
| How long a round of the game of wired was, on such a board | is counted from 1970 | is counted from when it began |
| A team that had not won and is given points by wired | is taken to have won until the hotel starts again | is for good |
| More people given points as one team than fit in `user_ids`, which is about seventy | stay on the board until the hotel stops | stay until the room closes |
| Putting down such a board | warns in the monitor for wired that there is no clock in the room, be there one or not | does not |
| The rounds that go on in a room with a clock that counts up, when the hotel stops | are written down if that is quicker than people leaving their teams | are not, as people leave first; they are if only the room is closed |
| What a clock that counts up remembers when it is picked up: half a second, and whether it has gone or was set | is kept until it is loaded again | is forgotten |
| The time a clock is set to, if it is moved in a room that was opened since | is forgotten, and there is nothing on it when the room opens again | is kept |
| The state of a clock, for boxes that compare states or put them back | is what was on it when it was last set, and putting it back changes nothing | is what it is set to, and is not put back |

What people do in Freeze, football and tag, and with pucks and teleporters, was read from the Java and tested, not compared with
the emulator's own classes. Clocks, teams, scores and the field of Battle Banzai were, together with wired: see `wired_rounds.txt`
under "Wired". Nobody has played any of it in a client.

A panel that ranks
whoever has a variable (`wf_xtra_var_leaderboard`) has nothing to do with boards, and is among [the creator tools](#what-the-creator-tools-do-with-variables).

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
| A colour for those outside the club, written as `@r@red@ed@`, or as `@r@` and `@pink@`, which the client reads as well | is shown, as five tags are taken out once | is taken out, as often as it takes |
| Lines of which the filter leaves nothing | count for nothing, however many there are | count as much as those that are said |
| Somebody who goes on using a word that is reported | is reported for each line | is reported once a minute at most; every line is in the log |

**Tents and furniture that talks** (`room/chat/furniture.rs`): what is said or shouted in a tent is heard only in it, and shown as a
whisper to staff outside who may read it. A whisper goes as far as ever. Furniture that has something to say, such as a parrot,
says one of its lines when somebody talks near it, as if they had said it themselves. In which bubbles it hears people is in
`chat_bubbles`; what it says is in the hotel's texts and how much there is of it in the settings, both by its name.

**The words of a room and one's own** ([`words.rs`](../crates/server/src/hotel/words.rs)) can be changed while people talk. The owner of a room
says what nobody says in it, up to 200 words, and is answered nothing; whoever has rights sees them. Everybody has 100 of their own, which only
they do not read. A word has 25 letters at most, and one's own is trimmed twice, once before it is told and once before it is kept.
`golden/words.txt` holds 1,214 answers of the emulator's own handlers to words of every kind.

| | The emulator | Here |
|---|---|---|
| The words of a room, when its owner looks | in the order of a hash set | in the order of the database, and new ones last |
| A word of which the 25th letter is half an emoji | has a question mark in its place when it is told | ends before it |

### Naming somebody

Whoever is named with an `@` in what is said aloud hears of it wherever they are, and finds it later in a list ([`mention/`](../crates/server/src/mention/mod.rs)).
One of a few words names the room, all friends or everybody; the last two need a permission. The room says what has been said,
since only it knows whether wired has kept it from the others, and which bots and pets have a name that is not a user's. The words
are told to a client at the door, with how long texts may be.

`golden/mentions.txt` holds 1,133 deeds of the emulator's own manager on a database: lines of all kinds, and looking at, reading and throwing away what
came of them. The same on both structures of the database comes to the same, packet for packet.

| | The emulator | Here |
|---|---|---|
| Who hears of a line that names more people than it may | the first of a map | those with the lowest numbers |
| How soon somebody may name people again, when all of them are away | counts from before the database is asked | counts from its answer |
| A name of a room or a line that is cut within an emoji | ends in a question mark | ends before it |



## Commands

A line that begins with a colon and a word the hotel knows is something to do, and not something to say.

| Where | Holds |
|---|---|
| `command/` in `server` | the 142 instructions there are, the words that mean them, how a line is taken apart, and what clients are told |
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
| `:empty` with the name of somebody else, for whoever may not do that | does away with their own things | is refused |
| `:points` with `-1` for the kind | gives credits, whoever may not give those | names the kinds there are, as it does for any that the hotel does not have |
| `:tradelock` with one's own name, which everybody may type in the emulator's own database | lets somebody trade again whom the staff has kept from it | is refused, but for the highest rank |
| `:setpoll 0`, which its own texts say is for no poll | says there is no such poll | takes the poll away |
| `:wordquiz` with nothing but a number | asks the room nothing at all, for so many seconds | says how it is typed |
| `:control` without a name, after whoever was led has left | says that nobody is led any more | says nothing |

The staff give badges, ranks, presents and time in a club (`hotel/command/bestowing.rs`, `enrolling.rs`) and call out to the hotel
(`calling.rs`). What a website may order as well goes the same way as its orders do. `:plugins` says that there are none, as there can be none here.
What these say was read from the Java and tested, not compared with a recording.

They also look like others or like animals, go out of sight and have others do things (`hotel/command/disguising.rs`, `room/guise.rs`), and copy
rooms, keep them as templates and hide their wired (`copying.rs`). These too were read from the Java and tested, not compared with a recording.
How that works:

- Who is out of sight, looks like an animal or leads somebody stays so until they leave the room, and the room keeps it.
- Whoever leads somebody has them walk, turn, dance and wave, and does none of it themselves. Nobody gets on in an achievement or a quest by being led.
- `:furnidata` has furniture that is used told about instead. The room answers where it is and in what state, and the hotel writes the text.
- Hidden wired goes out of sight for everybody at once and is left out for those who come in later. When it is shown again the boxes come in as few packets as
  they fit in; the emulator sends one for each sort of box, also when it has none.
- `:copyroom` and `:setroom_template` do all or nothing, in one transaction. What is limited is left out of a copy.

**Somebody may have a value of their own for a permission**, for good or until some time, and it comes before that of their rank (`permission/`,
`hotel/permissions.rs`). `:perm` sets, takes away and lists them, says why somebody may do something, lists what was done and lends a rank for a while. The rank
an account holds is that of the hotel with their own values laid over it, so whatever asks a rank need not know of them. What `:perm` explains was compared
with a recording (`perms.txt`), with three differences:

| The emulator | Here |
|---|---|
| tells a client that a value is over within a minute after it is | tells it when it is over |
| reads somebody's values again when they are asked for and more than five minutes old | reads those of everybody in the hotel again every five minutes, and tells them when a website has changed one |
| sends permissions in the order of its hash table, and those somebody has only themselves last | sends them all by name |

Somebody on a horse who types `:teleport` or `:fastwalk`, or for whom `:enable` is typed, has nothing come of it and is told nothing, as in the emulator. The room says who rides (`Entry::Rode`).

`:test` (with `debug.mode`) and `:debugload` (with `debug_load`) are for those who work on the server, and are off unless the settings say so.

## Filling rooms to measure

To see how much a room carries it can be filled with bots, furniture, rollers and stacks of wired that nobody owns and nothing writes down (`room/load/` in `game`,
`stress/` and `hotel/stress.rs` in `server`). A program asks for it over RCON, says how much of everything, and hears what the room took for its cycles while it went on;
`stress.*` in the settings says how much there may be. `:debugload` fills the room somebody is in with furniture and bots, and `:debugload clear` empties it.
Where everything goes was recorded from Java's own way of shuffling, and is the same.

| | The emulator | Here |
|---|---|---|
| A server that has too much to do already | refuses a run | begins it |
| Filling a room | goes on in parts, between which others have their turn | is done in one go, within the room |
| The numbers of what is put there | are negative, and the hotel's | are the room's own |
| A run that is stopped once it has ended | leaves the rollers of the room standing still | does nothing |
| What the squares are like after a run | is what it was before | is worked out again |
| `:debugload` twice | gives the second the numbers of the first | gives it others |
| A room that closes | leaves the run going | ends it |
| How much memory there is | is what Java has set aside | is what the process has |

As in the emulator, clients that are there are not told when the furniture of a run is gone.

### Without a hotel

Two programs measure what a machine carries. They write nothing down and need no database. The first has rooms alone, the second a crowd over real
WebSockets, with the clients in a process of their own:

```bash
cargo run --release -p octane-game --example load -- crowd 1500        # one room; a quarter walks and an eighth talks in each cycle
cargo run --release -p octane-game --example load -- wired 7000 free   # half of them triggers that go off every 50 ms
cargo run --release -p octane-game --example load -- hotel 50 100      # so many rooms with so many people
cargo run --release -p octane-net --example crowd -- 1500
```

On four processors, of the 500 ms there are for a cycle:

| | Takes |
|---|---|
| 1500 people in one room | 36 ms, at worst 48 |
| 7000 boxes, as much of it as the emulator allows | 4 ms |
| 7000 boxes, all of which go off: 70000 times a second | 152 ms, at worst 161; 8800 packets for 20 people, where one for each stack were 1.4 million |
| both at once | 253 ms, at worst 271 |
| 50 rooms with 100 people | 0.2 ms each, never late |

Whether a line carries it is another matter: with all 7000 boxes going off a client is sent about 1.2 MB a second.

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
who has called and hands the room what to say, ready to be said. It looks from the last visit back to the first
that counts, a page at a time: asked for the last ten by when they were, the database sorts all a busy room
ever had, which took 0.86 seconds of 400,000 and takes a few milliseconds now.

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
| Furniture a bot is moved onto or off by hand | does not notice, so a plate stays down under nobody | notices, as when the bot walks |
| A barkeeper that cannot get to somebody | goes on holding what they asked for | hands it over if it is near enough, or puts it away |
| A word to order by, in another script than the Latin | never heard | heard |
| A "yes" to a doorman with nobody to tell of | is answered with a list of 0 visits | is not answered |
| Dates by the pattern hotels come with, `yyyy-mm-dd HH:mm` | have the minute in place of the month, by the clock of the machine | have the month, by the clock of the hotel |

### Frank

The mascot (`frank`, [`room/bot/escort.rs`](../crates/game/src/room/bot/escort.rs) in `game`) serves like a barkeeper, and has an answer to some words (`bot_chat_responses`). Whoever asks to be let out is shown out: he goes to the door,
or waits a second and a half where he cannot, and is back as soon as they are gone. All he can be taught is to turn.

What looks odd and is the emulator's: whatever anybody says keeps him busy for the better part of a second, however far off they are, and whoever says something meanwhile is told so in a whisper, once in five seconds. He turns
back to where he was looking before he has handed something over. Somebody who runs the room is shown out like anybody else.

| Thing | The emulator | Here |
|---|---|---|
| Two of his words in one line | either answers | the first that is written down answers |
| After somebody has asked him for something | looks every 750 milliseconds whether he is there, for 30 seconds | looks every second, as that is as fine as the time of a room is, for as long |
| A word with an accent at its beginning or end | is never heard | is heard |
| Frank, once somebody has moved or turned him, by hand or in the creator tools | goes back to where he was before | stays as he is |
| Something under him as he is put back at once | does not notice | notices |

`golden/frank.txt` has 60 ways to write down what he says, and what he makes of 1500 lines.

A bot's menu can have a conversation in it (10211 and 10212) that somebody has written a plugin for. The emulator has none of its own, and does nothing without; nothing is what is done here.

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

**What is on its way counts as there.** The emulator does one thing after the other, and here the room and the
hotel see to things at the same time. So a box or a seed that the hotel is making a pet of counts for how many
there may be in the room, and a pet or bot that somebody has asked for counts for how many they may keep, until
the room says by `Entry::Fetched` that it has seen to that. A pet that is made while its room closes goes to
its owner.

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
| Somebody who gets on a horse | goes to the first free square around it | goes to the nearest that is straight beside it, as for scratching it |
| Where a horse and its rider are | is told in two packets | is told in one |
| A saddle taken off a horse | is made before the horse loses it | is made afterwards, so that nobody waits; if the database fails, it is lost and that is reported |
| A saddle whose furniture the hotel no longer has | can never be taken off, or is any other saddle if nobody knows which it was | is any other saddle in both cases |
| A pet whose kind the hotel knows nothing of | is a dog | is drawn as what it is, and can do nothing |
| Moving a pet onto a square somebody is on | puts it there | is refused |
| A pet that is moved onto furniture | stands at the height of the floor, in it | stands on it |
| Furniture a pet is put down on, moved onto or off by hand, or taken from | does not notice: a tile goes on counting it, and a pet out of the water goes on swimming | notices, as when the pet walks |
| Telling a walking pet to do something for which it stops | has it do so while it walks on | has it stop |
| A pet that is told to play dead | looks as it did, as what shows it is taken away again at once | lies there as if it were dead |
| A pet that rolls over, or lies down with no nest there | gets up at the next cycle | lies there until it is done |
| The end of a trick | is seen at the pet's next step | is seen when it ends |
| Furniture that comes or goes under a pet | leaves it at the height it was at, until it walks | takes it up or down, as it does people |
| Renaming somebody else's pet to a name that will not do | is told that it is not theirs | is told that the name will not do |
| Names with signs such as `²`, `½`, `Ⅷ` and `ⓐ` | are refused | are names |
| `:emptypets` with the name of somebody else, for whoever may not do that | does away with their own pets | is refused |
| `:mutepets`, and how many more pets somebody may scratch today | are written down once they leave | are written down at once |

Where bots may not walk, pets do nothing at all, as in the emulator.

**What horses wear is furniture** (`room/pet/attire.rs`, and `pet/attire.rs` in `server`). A saddle, a dye or a cut of the mane is used up
on a horse of one's own, whether it is in the room or not. What it does is in its name and, for some, in
`customparams`. A dyed horse keeps its marking. A saddle comes back when another takes its place or when it is
taken off. This was read from the Java and tested, not compared with the emulator's own classes.

**Whoever rides is who walks** (`room/pet/riding.rs`). The horse knows its rider, and that is all there is to it: each cycle, after
everybody has taken their step, it is put under them, one lower, whatever it was that moved them. While it is ridden it has no
turn of its own. Riders neither sit nor lie down, walk no faster than others, wear nothing but what the saddle gives them,
and teleporters do nothing with them.

**Fences are for horses** (`room/fence.rs`). To everybody else their squares are taken. A rider who comes straight at one has the bar
taken out of their way, so that the step after it goes over two squares while the horse jumps; one who comes at it from
aside knocks it. Somebody who stops at the bar is only sent on if the square before or behind it is no part of the
fence, as those squares count as taken there too; that is so in the emulator. Riding and fences were read from the Java
and tested, not compared with the emulator's own classes.

**Monster plants are pets that grow** (`room/pet/monster.rs`, `gardening.rs`). One comes out of a seed that its owner uses, the better the rarer the seed was
([`pet/seedling.rs`](../crates/server/src/pet/seedling.rs)). It takes half an hour to be grown, in seven stages, and dies three days after somebody last
treated it or gave it water or light. How far it is goes by when it was planted and is never written down. Potions grow it, bring it back or let it breed
again; a dead one can be made into compost. Two that are grown breed once: whoever has only one of them asks whoever has the other, and each gets a seed that
is as rare as their plant.

**Two animals of a kind breed in a nest** (`room/pet/breeding.rs`). Their owners tell them to. Once both are in it, the owners are asked for a name, with how
likely each kind of young is, which goes by the parents' levels (`room/pet/odds.rs`). The nest is gone when the young one is there.

**A pet retires** for a price, for good, where the hotel offers it (`pets.retirement.enabled`, `pets.retirement.credits`).

`golden/monsters.txt` holds every body and colour of a plant with all the packets about it, how plants grow, the chances for every two levels, and the other
packets of breeding and retiring, as the emulator's own classes made them. How a seed's luck and a young one's breed are drawn was read from the Java and
tested, not compared, as the emulator draws them from numbers nobody can set.

| Thing | The emulator | Here |
|---|---|---|
| The nest two breed in | is deleted as soon as there is a name, two seconds before the young one is made | is gone when the young one is written down, both or neither; if the database fails, the nest stays |
| A plant's death | is seen to again at every cycle | is told once |
| A pet that leaves a nest | leaves the nest in the state it was in now and then | leaves it empty |
| Telling a pet in a nest that it is free | leaves the nest counting it for one of the two | frees its place |
| Seeds, compost and young ones | are made before the database has them | are there once it has |
| What it costs to have a pet retire, if that fails | is paid back afterwards | is never taken |

Pets that can swim do, and toys are walked on by those who play with them.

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

**The room keeps an eye on it** (`room/wired/monitor/`). It reckons how much work each stack is, counts that in windows of a
second, and what waits, and measures how long stacks take. Whatever is too much, or cannot be, is noted with the box it is about: work
there is no time for, effects that cannot wait any more, stacks that take too long, a room that has been busy for a while, what
is too deep in the middle of something else, a variable or a number beside somebody more than there may be, a deal that came to
nothing, furniture that cannot be placed. So is what a stack has looked for and not found, once for each time it goes off, since otherwise nobody
who builds can tell that from a trigger that has not gone off. The last 200 lines are kept while the
room is open, or as many as fit into one packet. How long
something takes is only ever told, and nothing is decided by it, so that a room does the same each time. A hotel can have wired stopped in a room for some
minutes when too much comes of it, which everybody there is told, and staff wherever they are; no more is done until that is
over. What people do too often is only not done, for a room is not theirs to stop.

**Boxes write down lines for whoever builds** (`room/wired/noting.rs`), as grave as it is said and with the names of those they
are about. They go into the same log.

**A stack can move all of its furniture or none** (`room/wired/foreseeing.rs`). A condition asks each effect beside it where its furniture would
go, and is only met if all of it could. What one effect would have moved goes on from there for the next, but nobody makes
room for anybody else in this. If chance decides which way something goes, it is settled then, and it does go that way if it
goes at once. For an effect that waits it is decided anew by then, as in the emulator, so that it may not fit after all.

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
and hears of nothing else. What a variable says of how long it takes, how far it is seen to go or how high its curve is, it is asked
once each time the stack goes off, when something first goes by it. The first piece is where it goes by then, with what stands on it,
so that a variable that says where it is speaks of its new place. What people go by is asked before they move.

**A piece that is thrown is there at once, and variables say where it is seen.** `shots.rs` remembers of each piece how it was thrown last: from
where to where, when, and how many people and pieces stood on every square between. Out of that comes how many squares are behind
it, whom and what it has come past, where it is and how high, and that it flies. The extra says which of these are told. All but
that it flies is known until the piece leaves the room. Twice a second, as long as anything flies, the room looks at what triggers can wait for, and has them go off:
for each piece that has come to another square, and for each that has landed. Nobody has done that, and it has happened on no square, so a
selector around whoever did it has nothing to look around.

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
it is done, with those it signals itself, when the second hears anything. All else that a stack has wired hear of comes
before its signals. When time has a stack go off, or an effect that has waited, what it
sends arrives at once, in the middle of it, and so does what becomes of a variable that is there by itself. What a signal has a stack say to people is read after the line that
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
have are on the client's list, and nothing has them.

Two of those that can be changed go by what there is to choose from. Furniture that comes in several colours gets the one nearest to what is asked for,
a hundred pieces in a second at most in one room. What a box has somebody wear can only be put on them and never reckoned with, and
has to be something boxes offer in that room; zero takes it off, and leaves alone what they put on themselves.

**More is worked out of a variable by the boxes beside it.** One says at how many points somebody gets to which level, one
takes a time apart into years, hours and the rest, and one says what numbers are called. Levels and parts of a time are
variables like any other: they are on the client's list, conditions ask for them and triggers wait for them. Nobody keeps
those either. Few can be set, and that sets what they are worked out of: a number that is a time has an hour more, for one. Each has a
number that says which it is and of what box, high above those furniture has. `part.rs`, `levels.rs`, `calendar.rs` and
`captions.rs` in `furniture/wired/variable/` hold what they are, and `variables/news.rs` tells triggers of them.

**A variable can be a whole table.** Its box says how it is laid out: up to eight columns with names, and either rows that
follow one another or places that may be empty. An effect puts rows in, takes them out and has them trade places, a condition
asks for what is in them, and an extra marks one of them for the rest of its stack. The boxes for other variables do for
these as well, if they say which row and column they mean. The number of a row may itself be a variable, or that of a marked
row, and all that belongs to one person or piece goes by what that one has. `furniture/wired/table/` holds a table and all
that can be done with one, and `room/wired/variables/tables/` who has which.

Rooms and clerks are handed the same table, and it is only copied to be changed while any of them still has it. The room says
with it which rows may have changed, and only those are written down. A table that rooms share is told of as a whole, and
what is told of last counts for all of it; the hotel compares that with what it was told of before, and has the rows written
that are others. Rows that nobody can make out are left as they are in the database, and nothing takes their place.

A mark holds on to its row and not to its place. What is read of it is what is so by then, wherever the row has gone, and of
one that has been taken out there is still to know that there was one.

**A variable can go by another name.** An echo is one more name for a variable or for something there is to know, and what is
done to it is done to that. Triggers that wait for either hear of both. A pointer stands for whichever variable the number of
an occasion says. Boxes look that up when they go off. An effect that gives, takes or changes a variable only does so by one if
it waits: one that does not does nothing.
`variable/alias.rs` has what they are, and `room/wired/variables/aliases.rs` what comes of them.

**Variables are drawn beside whoever has them.** An extra says how, and to whom. The room keeps what each client shows and
tells it what is different, so that nobody is told of what they may not see or know already. It looks once in a cycle, and
once before that when somebody has just done something. How such an extra looks goes with the variable to other rooms, if both
say so. `gauge/` holds what there is to draw, and `room/wired/gauges.rs` who is told of what.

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
are the same. What is done with the view of people comes last of all, and taking hold of it is the first of that. `order.rs` has the rules. In a stack that goes in order, those with the same delay go off
together, and what a signal had along is gone for those that wait.

**Bots and pets do what wired says** (`room/wired/bots.rs`). Bots are taken or walk to furniture, talk to everybody or to
somebody, bring people something to hold, go after them, put on other clothes and dance. Pets walk to furniture they can get to.
Whom that is about goes by a name, or by what selectors and signals have found. Whatever a bot is about to say, wired hears
first, be it a line of its own, a greeting, or one that wired has it say, and may keep it to itself. Only what a doorman
has to tell it does not hear, as in the emulator. Two triggers wait for bots:
one for a bot that steps onto furniture, and one for a bot that gets to somebody, whom the other boxes on that square can then be
about. A barkeeper gets to people as well.

**What comes of a line's signals follows the line.** Whether others hear a line is settled first, and what it does at once comes
before they do. The signals that it has stacks send wait until it has been heard. Those that time
has sent do not: they arrive at once. A line that is a command nobody hears but wired.

**Boxes give people things, and take badges from them** (`room/wired/gifts.rs`): a badge, credits, duckets, diamonds, any
other currency, respect, and points for what they have achieved. The room only says so in its ledger, and the hotel gives
it. A box with prizes says how likely each is, how many there are in all, and how often anybody may win. Who wins what is settled
where it is written down, in one transaction with what they win ([`handout`](../crates/server/src/handout/mod.rs)): a prize that cannot be had
is not won, and two who are there at the same moment do not both get the last. Only whoever holds `acc_superwired` may set such
boxes. A hotel can let anybody set them, but never those with prizes. However often a box goes off, there is one errand at a time
for each person and thing: what comes meanwhile is added up and written down with the next.

**Chests keep coins or furniture** (`furniture/chest/`). What is in one belongs to nobody and goes wherever the chest does. A
[`Chest`](../crates/game/src/furniture/chest/mod.rs) is shared by the room it stands in and the hotel. The room knows who may
look into it, give to it or take from it, who is looking into it right now, and what everybody sees of it
(`room/chests.rs`). Whatever goes in or comes out is somebody's before or afterwards, so the room only says who wants what,
and `hotel/chests.rs` does it. What comes out is out from the moment it is asked for, so nobody else gets it as well, and
goes back if the database does not have it. What goes in is in there once the database says so, and until then there is
room left for it. In the database either is one transaction with what somebody has afterwards ([`chest`](../crates/server/src/chest/mod.rs)).
Whoever puts something in lays it on a counter first, and says twice that they mean it. A chest is worth as much as what is
in it, so nothing is lost with one: what has run out, or was deleted by something that knows nothing of chests, leaves what
was in it to its owner.

**Boxes give people what is in chests** (`room/wired/chests.rs`), out of those that belong to whoever has the box, that wired
may do something with and that are not locked. Conditions ask how much is in each of them, or how much there is of each sort in all of
them together, and want it of every one or of any. An extra counts what is of some sort
for the boxes beside it. Wired moves the lid of a chest whose owner has left that to it. All that was put in and taken out is
written down for whoever may see what boxes are set to, and an owner is told of it if they want to be, or once they are back.

**Contracts say what people give and get** (`furniture/wired/contract/`): one of several prices, and what is given back for it,
once, so many times or as often as somebody likes. A bespoke one stands for whatever furniture or variables it points to in
that moment. An effect has people deal by one, with chests of its own. The room (`room/wired/contracts.rs`) finds out who is to
deal by what and hands that on as a `Proposal`; if they need give nothing it takes what they get out of the chests itself. The hotel
(`hotel/contracts.rs`) puts them before the same counter as anybody who fills a chest. Only what is asked for goes on it, and
they can agree once it is exactly that and the chests have what is given for it. What then goes where is worked out
([`Exchange`](../crates/server/src/chest/exchange.rs)) and is one transaction in the database: all of it, or nothing. Nobody is turned
away because a chest is full, for what there is no room for goes to its owner. The room hears of what has come of it, and has the
triggers go off that wait for that. Another effect has somebody stop, and if the next has them deal by something else their client
shows that in its place. Clients have a window of their own for contracts, which shows a
[`Draft`](../crates/game/src/furniture/wired/contract/draft.rs) of those that fit in there, and the usual form is for all others.

**Boxes get people further in the hotel** (`room/wired/progress.rs`): with achievements, on reward tracks, with quests and tasks
of the day, and into groups or out of them. The room says in its ledger who is to get how far with what, and the hotel does it as if they
had done it themselves ([`hotel/progress.rs`](../crates/server/src/hotel/progress.rs)), as long as they are still in that room. An
effect gives somebody one step of any achievement. The other effects, which say how far, do nothing unless the hotel lets them:
`hotel.wired.achievements.*` and `hotel.wired.reward_tracks.*` say whether they may, what they may do something with, and how
much of each somebody gets in a while, whichever rooms that comes from ([`Policy` and `Rations`](../crates/server/src/wired/progress.rs)).
A room has to name an achievement as well, by an extra. Open rooms hear of it when the settings,
the quests or the tasks are read again (`WiredCommand::Learn`). What a box takes back on a track can always be had,
and earns nothing again when it is done once more. At most fifty people get further each time.

**A quest or a task of the day can be a variable** (`room/wired/variables/pursuits.rs`). One box stands for a quest, for a row
of them or for a task: whoever is on it has the variable, and its number is how often they have done it. Nothing more is worked out
of that one. Lying beside the box of a counter it also gives that counter parts, such as how much is left of the number to be
reached, whether it stands for anything itself or not; and one for a task has a counter that people have begin at nothing every day,
for whatever goes by it. Being given the variable takes the quest, and setting it does what the quest asks for, but only where
quests and tasks say so themselves: they are those with the goal `wired`, and `goal_data` has the rooms in which wired may do that.
The room has a [`Syllabus`](../crates/game/src/room/syllabus.rs)
of all there are and the `Headway` of everybody in it, and goes by what a box makes of that at once. The hotel hears of it, does it, and
says how far they are then. Until it has answered all that somebody is waited for with, the room goes by its own.

**Boxes ask people to join a group, or put them out of it** ([`hotel/enrolling.rs`](../crates/server/src/hotel/enrolling.rs)). Only whoever has such
a box may look into it, and it is for their own groups. The room does not know those, so it asks the hotel before it shows the box or
sets it, as with boxes about other rooms. Somebody can be asked ten times in a minute by one room; beyond that its owner is told so.

**Clients are told what there is in a room** ([`environment.rs`](../crates/game/src/room/wired/environment.rs)) when they come in, and when it
changes: with which achievements one can get further there, whether clicks on people are to be told and furniture has a menu, whether
there are windows of wired, and what boxes wait for that is done in those.

**Conditions ask what people have**: badges, those they wear, credits, duckets, diamonds, and how much furniture or which. A room
finds that in the `Pocket` of each, which the hotel fills in as it changes, so nothing is asked of the database. What a box has
given somebody, or taken from them, counts there at once, so the next box goes by it. Prizes only do once they are won.

**Conditions ask who people are** (`room/wired/persons.rs`, a [`PersonCheck`](../crates/game/src/furniture/wired/person.rs)):
whether they are a man or a woman, whether they have rights, what rank they hold, whether they are in a group, what they say
about themselves, what tags they have, how far they are from the trigger, what level their achievements have got them to, and what
they are doing or have just done. Two things that ask the opposite of each other are not always one box turned round: a
bot has no rank, so it is neither of one nor not of one, and in a room without a group there are neither members nor others.
Those that ask for one of several take whoever set the trigger off, or those from one source who are also in another or go by a
name. What such boxes wrote down in the past is read as well, and so are all the names they have had.

**Some let everybody by only so often** (`room/wired/passes.rs`): once, once a day, or once in so many seconds. Each counts for
itself, and only when the stack goes off with something to do, be that only to keep a line from being heard: not when another
condition is not met, and not when it was called because something is not so. The box remembers who has been. For those that
count days and those that let everybody by once, that is written down with what the box is set to, ten seconds later at the latest
and when the room closes, be it that nobody is left in it, that somebody has it closed or that the hotel stops. Setting the box
again does not change it. A day begins where the clocks of the room say.

**People remember for a moment what they have done.** A selector finds whoever has waved or shown their thumb a while ago, five
seconds for one and two and a half for the other, and a condition sees it for two. A kiss, a laugh and a dance that ended are only
seen by what they set off in that very moment, for a trigger waits for all of these as well.

**Boxes have people wear effects, and give them tags** (`room/wired/styling.rs`). There are three boxes for effects. One gives an
effect by its number, for people, bots and pets, with how much it matters: it does not take the place of one that a box gave and
that matters more, and can leave alone whatever somebody has put on themselves. One gives those the hotel lets be given in any room
(`wired.user_effect.allowed`), or that furniture in the room gives. Or it goes by a piece of furniture, the same for all, and gives
men and women what that does. The third is for trying things, and takes any number but those the hotel does not let it have
(`wired.user_effect.sandbox_blocked`). Effects that only some ranks may wear are for nobody else, and
whoever rides keeps the one of the saddle. An effect that a box gave is known as such until somebody wears another. A bot
wears it until the room closes at most, for it is written down with the one that is its own. A tag
is written down with the account, seen by all, and what the hotel filters is filtered in it when the box is set.

**Triggers wait for what people do** ([`Happening`](../crates/game/src/furniture/wired/happening.rs), `room/wired/happenings.rs`): for
somebody to fall asleep or wake up, to begin or stop dancing, to get something into their hand, to press a key, to say their own name,
to come into a group or leave it. It does not matter how that comes about, whether by a button, a command, a machine, a bot or
another box: whatever has it happen in the room says so in one place. Two wait for what nobody does by themselves: for a dice
to come to rest, and for the room to open, which counts before anybody is in it. A key that is chosen, and whichever one is
pressed, goes by the number the client has for it. Of a group the hotel tells the room somebody is in, whichever room and group that is.

**A click on somebody is a question** (`room/wired/taps.rs`). As soon as there is a box for it, clients are told by packet 347 to
ask before they open a menu, and `room/wired/environment.rs` tells everybody again whenever that changes. Boxes can keep the menu shut and
have whoever clicked not turn to look, for that one click. A client may say twice that it was one, with two packets, and then
it still sets things off once. Whoever was clicked is somebody the other boxes can be about.

**Boxes put buttons into menus** ([`Button`](../crates/game/src/furniture/wired/menu.rs), `room/wired/menu.rs`), into those of people, bots
and pets or those of furniture. Each says on whom or what it is there and by which clauses, which ask for variables: three
at most for whether it is seen, and three for whether it works. A trigger waits for one of them to be chosen. All is looked at
again then, for a client may say that it has chosen anything. What is on a button may have things written into it like a message.

**Boxes talk to people, and for them** ([`Directive`](../crates/game/src/furniture/wired/directive.rs), `room/wired/directives.rs`). One opens a
window with a message, one keeps people quiet for some minutes, which holds as well when they come back, and one says what
becomes of their clicks, for clients to go by. One has people say something. To everybody in the source it is for them alone
to see, and to the room it is heard as far as they are, but is never a command and sets nothing off. Whoever may say nothing does not
then either, be it in the whole hotel, in the room, or because only those with rights may there. The room has to be told of all three
for that (`Command::Silence`, `Mute` and `Hush`), so in the hotel everything that mutes somebody goes through `keep_quiet` and `let_talk`, and whatever mutes a room
through `quieten`. One has people carry out a command, each as far as they may
themselves. The room only passes that on: the hotel carries it out (`hotel/dictation.rs`), if whoever has set the box may have a
box do that. What people do with themselves, such as sitting down, is for anybody who may do it, and all else for whoever holds
`acc_superwired`.

**A line can be for some only.** A box beside a trigger that waits for a line says who hears it, and what colour the mark on it has.
Nobody else gets it then, however near they are, and whoever says it always does. Where the trigger keeps the line to whoever says it,
the others that are meant are whispered it. Of a whisper boxes know that there was one, but not what was said.

**Boxes play along in games** (`room/wired/games.rs`): what they do there is a `Play`, and what they ask a `GameCheck`. Triggers wait for
a round to begin or end, for somebody to win, lose or score so much, and for a clock to come to a time. Points can be had so
many times in a round, which a box remembers for each person and game. What a team has, how many are in it, who is in which and
what time it is on a clock are variables as well. Only scores and the time can be set, and those hold at once, be there a round or not. On the
boards for the best scores a box adds points to the first mark that those people have as one team, whenever that is from, and
another wipes them all. "Games" says how that works.

**Boxes put doubles down** (`room/wired/supplies.rs`). A double is as good as the furniture it looks like while the room is open: it is
used, moved, sat on and found by selectors. But it is nobody's, nobody outside of the room knows of it, and it is gone when the room
closes. Its number says what it is, for the client knows 16384 numbers as those of doubles, and each room counts through
them by itself, so two rooms may have one with the same. `room/doubles.rs` counts them and knows from whose box each has come, and
the ledger of a room lets nothing through that is about one. No box can have one picked, so whatever goes by doubles finds them with a selector.

**Boxes supply furniture for good, too.** That is for the hotel to see to, and the room only says what it wants in a `Provision`.
Furniture that is to be made is asked for where there is a place for it, is made for whoever owns the room, and is put there
when it has come. What has no place by then is no more, and neither is any of it if the room or the hotel has begun to close. What a
box gives back goes to its owner as if they had picked it up, up to a hundred pieces at a time, not counting boxes, which stay. What people get or
lose is one transaction each, chests and what was in them included, and they keep all of it if that does not work. What is on the table of a trade or on its way to a room is not taken. `hotel/provisions.rs` has the hotel's end of it.

**Furniture finds its way to somebody.** One effect has it do so by as many squares as it is set to, around what is in its way, and
onto other furniture if it can stand there. `furniture/wired/route.rs` holds how the best way is found, which is the same in every
case, and `room/wired/approaching.rs` what a room makes of it. To look for ways is much work in a large room, so there is only so much of it in a cycle.
What has not had its turn by then has the first one the next time.

**Boxes have a room heard and seen** (`room/wired/media.rs`): one of the nine sounds of a pack that songs are made of, if something in the
room or a song in its jukebox has that pack; a video that everybody watches; and an advertisement, which is [an event](#events-in-rooms) that the navigator lists
and whoever comes in is told of. A box that goes off while there is one asks nothing of the
database. Videos are a matter of their own ([`cinema`](../crates/server/src/cinema/mod.rs)): the
owner says whether there are any, whoever has rights starts them, and when whoever has started one leaves it is over.

**Boxes treat people** (`room/wired/treating.rs`): hand them something, open a window of their client, dress them and send them to
other rooms. A look is only for as long as they stay. Their own is remembered by the room and by the hotel, be it that a box, the gate of
a team or both have dressed them, and they have it back when they leave. A look they choose themselves in between is theirs. Whoever is sent goes to
where a teleporter leads, or furniture that links rooms, or to a room by its number. They glow for a second until
their client asks for the other room like any other time, so its door decides whether they get in, and they come in where they were sent to.

**Conditions ask what time it is and how furniture is** (`hours.rs` and `place.rs` in `furniture/wired/`, `room/wired/places.rs`).
A box about the time can have clocks of its own, and goes by those of the room if it has none. From ten to five goes through
midnight, and from the 25th to the 5th is from the 5th to the 25th. How far away furniture is counts from the trigger, by the
corners of both. Of what is not near, or is not seen so well, each piece is asked by itself, so "not all" is something else there than
"none".

**Boxes change how things look** (`look.rs` in `furniture/wired/`, `room/wired/looks.rs`): how much one sees of furniture or of
people, whether clicks go through them, and how they shine. Something looks so to everybody, those included who come in later, or
only to some, and whoever sees it in a way of their own does so however it looks to the others. None of that is written down: a room
forgets it when it closes, when a piece is taken away, and when whoever saw it or was seen so leaves. Clients are told at once,
and not with what else a stack does. How much is seen of furniture is only told to those that understand it, and they hear of all
of it when they say that they do. How much of a piece everybody sees is a variable as well.

**Boxes adjust the room** (`tuning.rs`, once in either folder): they put furniture at a height or let it go from there, roll dice
that nobody is near, have the jukebox play a disc or stop, and say how fast rollers go. The last is for good. The room enters it as an
`Entry::RollerSpeed`, and it is as if somebody had typed `:setspeed`.

**Boxes show people around the room as in a film** ([`Film`](../crates/game/src/furniture/wired/film.rs), `room/wired/filming.rs`). One takes
hold of what somebody sees and one gives it back, and in between their view goes to something or along with it, shakes, or comes nearer. It
can be coloured, get dark but for a spot, and have furniture or people say something on it in large bubbles. What the
box does not let them do meanwhile they cannot: walk, say anything, use furniture. The room refuses it (`View` in `Visitor`), but for what
they say, which goes through the hotel first: that is told by an `Entry::Gagged`, as commands would be carried out otherwise and
lines counted. They are told nothing of it, since their client shows them that they cannot. All of it is with whoever is shown around, so nobody finds
anything on their view when they come in. An effect that needs somebody to be shown around who is not does nothing, and those with rights are told, now and
then. Clients draw all of it, and are told by packet 848 what to do.

**What is said on a view comes to an end** in one of five ways: somebody goes on, its time is over, the same speaker says something else, wired
closes it, or whoever has said it leaves. For each of those a box can have a variable of whoever saw it change (`variables/endings.rs`). The number
that is done with is looked up then, by what the stack was about when it was said. A client says that somebody went on or that the time is over, once, and
the room only believes it if that can be so by its own time. Whoever skips what they are shown has their view back first, with nothing
coming of what was said, and then triggers hear of it. They can if the box lets them, or if they may set boxes and are not trying the room out.
Whoever may move furniture anywhere can try a room out as well: they build as ever then, but they see what a guest sees (`tries_out` beside `is_testing`, in `room/testing.rs`).

**Furniture has windows that boxes open for people** ([`furniture/window/`](../crates/game/src/furniture/window/mod.rs), `room/wired/windows.rs`): something
to read with a button or two, a keyboard, or a question. What is in one belongs to the piece and goes along with it, into the inventory as well, and whoever may set
boxes says what that is. There is one of a group on somebody's screen at a time, and it stays as it was when it was opened, whatever becomes of the
piece's own. Whatever can be done in one has a name, which a trigger waits for, and another trigger waits for people to be done with it. What wired closes itself is
heard by neither. Keys close nothing and are never answered. In a second somebody can do twenty things in windows, and what ends one is not counted.
The hotel only looks for words it does not want in what can be kept: whoever may set no boxes, or sends in more than fits, is refused by the room without that.
It is the same with labels, and forms of whoever may set none.

**A label is a note over furniture** (`label.rs` in `furniture/wired/`, `room/wired/labels.rs`). It is kept and forgotten like a box, and a click on it does
nothing. Everybody reads it, or only those who may look into boxes, and the others never hear that it is there.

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
somebody gets to where furniture has taken them. The first is in the table of furniture, the second is the same by now, and
the third is below. `wired_throws.txt` is 201 more with groups, curves, throws and furniture that faces only some
ways. In it no large piece faces a direction in between, for the same reason. `wired_selectors.txt` holds the boxes
that find, filter, count and signal, and `wired_finds.txt` 224 rooms in which they do: what lights up, what is said to
whom, and how all of the furniture is after each click. It says nothing of how antennas are written down, which the
emulator does at one time and not at another. `wired_pushes.txt` is 141 rooms in which people are pushed, held,
seated, put on furniture and followed by it. A room ends in it where two pieces reach equally high, nobody is told to
walk to a seat, on which a bot might be, and nobody is told to lie down where there is a bed. The first and the last are in
the tables of furniture and commands, and the second is the same by now. `wired_values.txt` is 102 rooms full of variables: who has which
after every click, what the boxes show, and the list of them that a client is given. `wired_facts.txt` is 93 in which
boxes go by what there is to know of everything: every packet about states, movements, people and what they hold is in
it by itself and in its order, with furniture that falls, throws and selectors that go by variables, and signals among
all of that. A room ends in it where a box is moved off its stack, or where two pieces reach equally high.
`wired_phrases.txt` is 51 in which messages have things written into them, what is said is taken apart, and variables
have levels, times and names. `wired_linked.txt` holds the boxes that send through Links and that hear them, `links.txt`
448 things somebody asks of the window for one, and `wired_posts.txt` 59 rooms in which stacks send each other messages
and frames. In those a Link hears itself, and what comes out of it does so once the room is done with what it was doing.
`wired_shared.txt` holds the boxes that go by other rooms, set where there are five of those, and `wired_commons.txt` 59
rooms that go by the variables and texts of another, in which things happen as well. `wired_tables.txt` holds the boxes that
make tables and those that have to do with them, and `wired_lists.txt` 43 rooms that keep some, with what is in each after
every click. Nothing is shuffled there, and no box with levels or times lies beside one that makes a table. `wired_aliases.txt`
holds the boxes that have variables go by other names or show them, and those that go by such a name, `wired_panels.txt` boards beside variables and the box with keys for programs, `wired_doings.txt` those that wait for what people do and that talk to them, `wired_told.txt` in `game` what clients are told of clicks, of menus and of who hears a line, `wired_games.txt` those about games, `wired_highscores.txt` those about boards for the best scores, `wired_places.txt` conditions about the time and about where furniture is
and how, `wired_looks.txt` the boxes that change how things look and what a room does by itself, and `wired_persons.txt` those that ask who people are and those that give them effects and tags. `wired_scenes.txt` holds those that show the view of people around and those about windows. `wired_films.txt` is 45 rooms in which the first of them go off, bubbles
end in every way there is and people skip what they see: what each client is told, and what becomes of the variable. Nobody moves in it, and where chance decides there is only one thing to choose. `windows.txt` is 45 windows that somebody
sets again and again, with what is written down, shown and answered, and `labels.txt` the same of labels. `wired_sights.txt` is 75 rooms in which
nobody moves, with two people, two bots and a pet that are all kinds of things, and boxes that are asked about them or dress them:
what comes of each, and what everybody is told. It says nothing of what happens as time goes by, nor in which order several people
get an effect, which is that of a hash set. `wired_gauges.txt` is 38
rooms with them, in which some of those boxes are picked up as well: what is on either client's screen after every click,
whichever packets that took. `wired_vistas.txt` is 15 rooms with those two sorts in which both people are told how things look, and
so is a third who comes in at the end. No furniture is let go from a height there. `wired_times.txt` has what conditions about the
time say at 700 moments, by the clocks of many places. `wired_shots.txt` is 53 rooms in which a stack throws furniture and others
wait for what becomes of that, give it another colour or have people wear something, and say what variables tell of all this as it flies. In the last twelve throws and
curves go by where furniture is. In it nobody is given a direction by lot. `wired_thrown.txt` in `game` has 120 throws, with what the emulator says of each at some moments. `wired_habbicons.txt` is 11 rooms in which two people show habbicons, and boxes wait for that, go by it and have people and a bot show some. `wired_rounds.txt` is 40 rooms in which two people walk through gates and over a field of Battle Banzai, use
clocks and set off boxes for games: who is in which team, every state and time that is shown, what variables say of it, what is
written down of each round, and all that boards for the best scores show. In it no team is drawn by lot, and no clock is ordered twice by one box. `wired_bots.txt` holds the boxes that have bots and pets do something and those that wait for
bots, `wired_supplies.txt` those that put furniture in a room, take it out or have it go somewhere, that have a room heard and seen, and that treat people, `wired_doubles.txt` 54 rooms in which doubles are put down and taken away and furniture finds its way, `furniture_ways.txt` in `game` 400 such ways on floors at random, `wired_gifts.txt` those that give people something or ask what they have, `wired_progress.txt` those that get them further in the hotel, with groups (`wired_allowance.txt` is how much of that a hotel lets them, and `wired_environment.txt` what clients are told of it), `wired_chests.txt` those about chests, `wired_contracts.txt` contracts and those that go by them, `contracts.txt` 60 contracts that somebody changes in the window for them, and 120 deals with whether each piece that is offered will do, how many times there is enough and what the client is shown, `chests.txt` how 40 chests at random look, are written down and give away what is in them, with all other packets about them, `chest_log.txt` what is read of 60 things that were done with some, `prizes.txt` what 500 boxes with prizes have come to for somebody, and `wired_casts.txt` 53 rooms with up to three bots and a pet in which they do. A room ends in it where the emulator has
drawn lots, so whoever is followed there is so at the end of a corridor, with one square beside them. The emulator takes boxes and furniture out of hash sets, so when it was recorded they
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
| Furniture that is picked up and put back while a box has it picked | is picked still, until somebody opens the form of the box in the meantime | is picked still, whether or not somebody does |
| A window of a limit that is too long for a number | is over at once | is the longest there is |
| Furniture with a state below nothing | is toggled to another such | is toggled to one it has |
| Saving boxes | one pause for all kinds | a pause for each kind |
| A delay below nothing in the database | is kept by some effects | is none |
| Furniture that goes back and forth, in a text without a direction or with one or a detour there is not | is kept as it was written | sets out to the north, and waits where it cannot go on |
| Somebody whom furniture has taken along | is told of again when the time is over by the clock | is told of again in the first cycle after that |
| A bot that was put down since the room was loaded | is not taken along | is, like any other |
| A plate that takes somebody along, or a thing that has them wear something | comes up under them, and what they wear for it comes off | stays down, and they go on wearing it: they are still on it |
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
| An achievement that is finished or closed | uses up what somebody can still have of it, for nothing | uses up nothing |
| A box that says how far somebody is to be with an achievement, twice at once | may get them further than that | gets them there |
| Points for the best people of the hotel, beyond the greatest number | begin again below nothing | stay at that number |
| One step of an achievement, and putting people out of a group | is done before the next effect of the stack | is done a moment after the stack, as the emulator does with the other effects about tracks, achievements and groups |
| Furniture, texts and variables on the form of a box about a group, which has no use for them | are kept | are dropped |
| Somebody else's box about a group, with a form that is refused for another reason as well | is refused for whichever is found first | is refused because it is not theirs |
| What a quest completed by wired does for tasks of the day | is there for the next box of the stack | is there a moment later |
| What boxes have got people further with when the hotel closes | is done if there is still time | is not done any more, but for points |
| The variables that are gone from a client's list | are named in the order of a hash set | are named by the alphabet |
| A box whose table, as the database has it, nobody can lay out | cannot be set until that is put right | is as if nobody had set it, and keeps its text until somebody does |
| The table of a room | is there once somebody has made it by hand in the creator tools | is always there, with nothing in it at first |
| "At least" and "at most", for a number in a table | do the opposite of what they do for any other variable | do the same as for any other |
| A box with levels or times beside one that makes a table | has parts of that on the client's list, which nothing ever has | has none |
| A table in the database with more numbers than the hotel lets one have | is out of reach, and so are the numbers in it | is there, and gets no bigger |
| Two rooms that change one table at the same moment | do so one after the other | both do, and what is told of last counts for all of it |
| What has to become of a table, on a trigger that goes by boxes that were picked | is remembered until the hotel is started again | is not |
| A number for a table that was typed where a variable goes, and is none | is kept | is not |
| The rows that extras mark, on the client's list | are in the order of a hash set | are by the numbers of the boxes |
| A signal that an effect sends which goes off later than its stack | is seen to by another thread, at the same time as what is left of that effect | is seen to when the effect is done |
| Whoever has just been taken along or pushed between two cycles | is not told of for three quarters of a second by the clock | is not for as much from when the last cycle began |
| How much somebody is shown by wired in a while, and has it do | is counted by the clock | is counted in twentieths of a second |
| For how long somebody has the habbicon they show, for `@habbicon` | is six seconds by the clock | is six seconds counted like that, so up to half a second more or less if they have shown it by themselves |
| The habbicon that something is about, `@event.habbicon`, for an effect that waits | is forgotten by then, so the effect finds none | is the one it was about |
| When something falls, and has fallen, and when dice come to rest that a box has thrown | is by the clock | is in the twentieth of a second that falls in |
| A piece that somebody has a stack throw between two cycles, for variables | is on its way from that moment | is once the next cycle begins, by which all else counts that comes of it |
| Which of the things that are due in the same twentieth of a second comes first, a look at what flies among them | is as they come out of a hash set | is as they were planned |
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
| The number of a Link that is on loan from a builders' club and is not there | is answered as 0 | is as it was asked for |
| A room of which others use a variable | goes on by what it had when others write to it, until it is opened again | goes by what they have written |
| Writing to a variable of a room that is just being opened or closed | is refused | is not |
| A variable that another room no longer shares | is as the database has it | is what it was last |
| What a variable of another room is, for a box that has just been set to it | is known at once | is a moment later, once it has been looked up, and is not written to until then |
| A text of another room that is closed | is what it was when the box that goes by it was set | is what it is there now |
| Texts with the same name in all of a room | are taken out of a hash set, so that chance says which holds | hold by the number of their box |
| How many texts of other rooms there are to choose from | is no more than 100, of the first 500 boxes there are | is no more than 100 |
| Another name for a variable with levels or times | has parts of its own on the client's list, which nothing ever has | has none |
| A box that shows a variable and is set again | has every client forget what the others show, until that changes | leaves the others as they are |
| What shows a variable | is told a quarter of a second after it was last | is in every cycle, and once before that when somebody does something |
| A form of the first kind for what shows a variable, if it is refused | is kept until the hotel is started again | changes nothing |
| A line of a bot that has a stack send a signal | is heard by nobody, though nothing keeps it from being | is heard, like anybody's |
| A bot that is told to bring people more while it is on its way with five things | brings all of it | forgets about the first of them |
| Pets that look for a way to furniture | try every piece, for 25 milliseconds each | do so until wired has done as much as it may in that second |
| Several bots by one name | do what they are told in the order of a hash map | do in the order of their numbers |
| A selector that goes by where somebody is, on a trigger for stepping onto something | goes by the square they come from | goes by the one they step onto, as conditions do |
| Where a box finds its bots or pets, by a number that stands for nothing | is kept, and nobody is found there | is by their name |
| Badges to give, whose code is empty or too long | an empty one is given, a long one is refused by the database | are not given |
| How many have won something out of a box that has only so many prizes | is what the box says | is that, or how many it is written down for if that is more |
| How many diamonds somebody has, in a hotel where those are not currency 5 | is how much of currency 5 | is how much of the currency they are, as that is what boxes give |
| Somebody who gets the same again and again within a moment | has a line in the books for each time | has one line for what has come while the last was written down |
| Trying one's luck with a box more often than the database can answer | keeps the room waiting | does nothing beyond eight tries at a time |
| What somebody wins from a box, for a condition that is asked in the same moment | is theirs already | is theirs once the database has said so |
| Whether somebody has furniture, before it has been read after they came in | cannot be asked yet, as they are not in | is neither so nor not so, and conditions about it are not met |
| Somebody who may not have a box give prizes, and sets one | is whispered "U cannot do this." and told that something went wrong | is told that something went wrong |
| Prizes that are written wrongly | are refused in the hotel's own words, and once more in general | are refused once, in the words the hotel has at first |
| A prize that is written down and cannot be handed over | is taken off the list again afterwards | never gets onto it |
| A box under one of the names its kind had before | has a form of its own number, which no client knows | has the form of its kind |
| A variable in the row of a frame | is written down as it was sent, be it by a number alone or an old name | is by the name it has now |
| Something picked for a box about chests, about dice or about how much is seen of furniture that is not in the room any more | is kept, and shown on the form | is left out, as for any other box |
| Coins that a box gives out of a chest, if whoever gets them cannot have so many | are gone | stay in the chest |
| Making a chest larger, in a hotel where diamonds are not currency 5 | costs currency 5 | costs the currency they are, though clients say that it is 5 |
| A chest on the square of a stack, whose lid wired moves | opens or shuts whenever the stack goes off, as if it lit up | does only when a box says so |
| Making a chest larger | does so first, and then takes the money, if it can | is one with paying for it |
| What is in a chest that is gone, if it is gone for the second time | is paid for once only, be it more or less by then | is paid for each time |
| What was done with chests, while a page of it is read | may not be there yet | is there |
| A page of what was done with chests, in a room where that was very much | takes longer the more there is, up to seconds | is found by the numbers of the lines alone, and only those on it are put together |
| How often what somebody offers is enough, for a contract that asks for a certain poster and for any | may be counted as less, as the certain one goes for any | is as it is once they agree |
| Dealing by a contract | is several transactions, so somebody can have paid and get less if one fails | is one |
| A way to pay for something that asks for nothing, beside others that do | is not shown, but takes nothing and gives everything | is none |
| Two clauses of a contract about the same thing somebody gets | are looked for one by one, so that half of it may be given | are looked for together |
| Any poster, as something that somebody gets | cannot be had | is whichever has been in the chest for longest |
| Whether there is enough, in currencies other than credits, before somebody agrees | is asked of each by itself | is asked of all together, as it is once they mean it |
| Which poster coins are to be | is kept | is nothing |
| Coins for the owner of a chest that is full, while they are not in the hotel | keep somebody from paying, unless they go into the window for earnings | are theirs |
| An owner of a chest who may not trade, where that matters, while they are not in the hotel | keeps people from beginning to deal | keeps them from getting anything once they mean it |
| Whether somebody can agree, for boxes that ask | is so of an empty counter for whatever they like, and of what the chests do not have | is what their client shows |
| An effect of old that has people deal, for which chests and contracts were picked together | is sorted out once it goes off | is once it is read |
| An effect of old that has somebody stop | is as any other once it is written down | tells triggers of it even if nobody was dealing, until it is set, but not in a stack that waits for what comes of deals |
| What comes out of one chest for a deal, if it is of several sorts | is written down once for each, and its owner is told of each | is once for all of it |
| A deal nobody begins, as an owner may not trade, with several people who were to | has triggers go off once, and is once in the monitor | has them go off for each, and is in there for each |
| A reward that the database or an owner who may not trade keeps back, or a deal that is called off, in a stack that waits for what comes of deals | has triggers go off again | does not, or it might never end |
| What somebody gets out of chests while 32 such gifts are on their way to them | is one more | is nothing |
| What somebody would get out of chests, on their counter | is all of it, however much | is no more than 1000 pieces, for a packet has an end |
| What somebody has got for nothing, as they are told of it | is in the order in which the contract says it | is in that of the chests |
| Something offered under a number below zero | is what has the number above | is nothing |
| The state of a seed that somebody gets out of a chest, on their counter | is sent in a way that no client reads | is sent as in the chest |
| The numbers of doubles, of which a room has 16384 for as long as it is open | are used up by those that have no place as well, so that a box that goes off again and again soon has none left | are only used up by those that stand |
| Doubles of boards for the best scores, spaces to rent, jukeboxes, statues for what somebody has promised, and of the boxes and keys two people open together | are put down, and some have marks or money in the database under a number that every room has | are not, like those of boxes, chests and what breaks |
| How often somebody is told that a double has no place | is no more than once in five seconds, in whichever room | is as often in each room |
| Whoever owns the room, for furniture that a box makes | is not in its way, and has it as high as they build | is in its way like anybody |
| Furniture that a box makes | is there at once | is once the database has it, and is not asked for more than eight times at once |
| Furniture that a box gives somebody again and again | is made however often the box goes off | is not while it is on its way eight times |
| Which copies a box takes from somebody | are those that come out of a hash map first | are those by the lowest numbers, and limited editions last |
| Furniture on the table of a trade | is taken | is not |
| The look that a box gives somebody | is made to fit what they may wear | is as it was typed, if it is one at all, for nothing here knows which clothes there are |
| What somebody looked like before a box dressed them, if they go through the gate of a team after that | is forgotten, and what the box gave them is theirs | is theirs again when they leave |
| Somebody dressed by a box, whose profile is written down meanwhile | has that look for good if the hotel ends in between | does not |
| A box that opens a window, and that nobody has set | has clients open nothing | tells them nothing |
| Where a teleporter leads that a box sends people through | is looked up once in a second at most, and leads nowhere in between | is looked up each time |
| A delay to the thousandth of a second in the database, of a box that shows a video, advertises, sends people to a room or hands them something | is forgotten | is kept, as for any other |
| What was typed or chosen on such a form in a place that the box has no use for | is kept, and shown again | is not |
| Whether somebody is on furniture that is in a state, on a trigger for stepping onto something | goes by the square they come from, so that they never are | goes by the one they step onto, as other conditions do |
| Furniture that a box lets go from its height | is put on top of itself, and climbs each time | comes to stand where it would if it was put down anew, whatever is on it. Several pieces do so from the lowest up, and what is still to come keeps none of them up |
| The same where something there takes nothing on top of it | comes to stand on the floor | comes to stand on the highest thing below it that does take something, or on the floor. If it takes nothing on top itself either and is above such a thing, no box moves it, as in the emulator |
| Which dice a box rolls | is said by the number with which the form for it chooses the next state or the last, so that it is about what set it off once somebody has chosen | is said by where furniture comes from, and by that number if nothing else is said |
| More pieces or people that look otherwise than one packet tells of | are cut off | are told of in several packets |
| How much is seen of a piece, if a variable changes that | is shown to whoever sees it in a way of their own as well, until their client asks again | is shown to them as they see it |
| Where furniture comes from for a condition about how much of it is seen, by a number that stands for nothing | is kept, and means what set the trigger off | is what set the trigger off |
| The badge in the text of a box that asks for a gender or for rights, which was made out of the one for badges | is kept, and means nothing | is not |
| The form of the box that asks for one of several people | says of one of its two sources of people that there is none, so that a client shows another than was chosen | says both |
| A box of old that asks for level 1 at least, or the highest at most | asks for more than 1, or less than the highest, once it has been set again and the room opens anew | asks for what it did |
| Who has been let by once, or today | is written down when the room closes, or its furniture is saved otherwise | is written down ten seconds later at the latest, and when the room closes |
| A distance somebody has typed | may be any number | is no more than a million squares, which no room has |
| A tag that was typed with a `;` in it | is one until its owner comes back, and several from then on | is several from the beginning |
| More tags than the database has room for | are theirs until they leave, and are not written down, or only up to the middle of one | are not given |
| A tag with a word in it that the hotel does not want to read | is given | is filtered when the box is set, but for whoever holds `acc_superwired` |
| The effects that the furniture of a room gives, on the form of a box | are in the order of a hash set | are in the order of their pieces |
| What was typed or picked on a box for effects of the newer sort and that it has no use for | is kept | is not |
| Somebody who gets to a seat, or up from it, for a trigger that waits for that | has done so in the middle of everybody's steps | has once everybody has had their turn |
| A dance that begins or ends, and something that comes to somebody's hand, for a trigger | counts for some of the ways it can come about | counts whichever way it does |
| The menus of clients, once a box for clicks on people is put down or taken away | go by it when somebody comes in again | go by it at once |
| Whoever was clicked, on the form of a box beside the trigger for clicks on bots | cannot be chosen | can |
| What somebody says who says their own name | cannot be written into messages, nor be for some only | can, as for any other trigger that waits for a line |
| A command in what a box has somebody say to the room | is carried out as if they had typed it, whoever has set the box | is only said |
| Anything else that a box has somebody say to the room | is heard by nobody, for the box ends with an error | is heard as far as they are, without the words the room does not want |
| A window with nothing to read in it | opens | does not |
| Whoever holds `acc_nomute`, when a box is to keep people quiet | is told that they may not talk, and talks | is told nothing |
| A command that a box has people carry out | is carried out in the middle of the stack | is when the hotel hears of it, a moment later |
| The box for that in a copied room | still goes by whoever had set it | goes by whoever has the copy |
| Which group somebody comes into, for a trigger, if the database has it as no number | is that of none, and is written down as it is | is that of none, and is written down as 0 |
| What was typed or picked on the forms for who hears a line and for groups, and that those have no use for | is kept | is not |
| A clause of a button for a variable that has no name | is kept, and never met | is as if nobody had chosen one |
| What a box about windows or the view of people is about, once that furniture has left the room, and what was picked or typed on its form that it has no use for | is kept | is not |
| A number in the database that makes no sense for a box about the view of people | is sent to clients as it is | is brought to where the form would have brought it |
| People from the source that means what was picked, for such a box, which no client offers | are nobody | are whoever set it off |
| The second lot of furniture and the second variable of a box, in a copied room | are still those of the first room, and so nothing | are those of the copy |
| How long something has been said on a view, for whoever goes on with it or whose time is over | is by the clock, to a quarter of a second | is counted in cycles, and never found too short because of that |
| What a stack counts for itself, if what is said on a view goes by it and a later effect of the stack changes it | is what it has become when that is over | is what it was when it was said |
| Skipping what one is shown, doing something in a window and being done with it, for how often one person sets something off in a second | are all counted together, so that one button is two of five and the last of several is lost | are counted by themselves |
| Somebody who comes in again by another connection while their view is shown around | stands still, and their client does not say why | has their view back |
| Words on a label that the hotel does not want to read | are shown to everybody | are left out, as in a window |
| What there is in a room, once a window or a trigger that waits for one is put down, set or taken away | is told again in any case | is told again if it is something else |

The box that switches the dimmer came later, and was compared with what the emulator's class writes for it.

The monitor was compared with the emulator's own class by what it sends after rooms full of things that came up at random
(`wired_monitor.txt` in `game`). In `wired_watched.txt` rooms with boxes that write something down or look first whether furniture fits are
played again, together with how much work it was and every line in the log.

How much falls in a room and how soon, how much one packet says of looks, and whether an effect that rests goes off for somebody else (`wired.custom.enabled`) are settings of the
hotel, by the emulator's names and within its bounds. They are read when a room opens.

### The creator tools

A menu in which whoever may look into boxes looks after the wired of a room. `:wired` opens it, or their client does. The
room answers for what is in it by itself (`WiredCommand::Watch`, `ApplySnapshot`, `RollBack`, `KeepTime`), and `hotel/creator.rs` for
the rest.

**The owner says who may look and who may set**, and by which clocks boxes go. That is one row for each room in `room_wired_settings`. Once it is
written everybody in the room is told what they may do now, and so is whoever comes to have rights there or to be in its group.
The clocks change in the room as it is.

**The monitor has a tab** that asks for it twice a second: how much work there is and what the room is full of, how often
each thing has come up, everything together, or one page of the log by what is looked for. Those who may set boxes can have it cleared.

**A room can be opened again**, by whoever may set its boxes, or put back to how it was when it opened (`room/restoring.rs`), by its owner. Everything
that is still there goes back to its place and its state then; what has come since goes to where it was first put. What there is
more to than how it looks stays as it is: notes, what is written on trophies, locks that two have closed, votes, boards for the best
scores, seeds, and what is being fed or cracked.

**A box can have furniture put back as it was when it was set** (`room/wired/restoring.rs`). No trigger hears of the state it is put
back in, but whoever is on something that is moved walks off it, as whenever wired moves it.

**Somebody can try their room out** as a guest finds it (`room/testing.rs`). Their client shows them no rights, and whatever would build
something is refused before the room hears of it. It is still their room: others see so, and wired takes them for its owner.
How somebody likes the menu is a text in `users_settings` that belongs to their client, of which only this is read, and only when it is sent:
nobody tries a room out because they did when they were last here.

**The boxes of a room can be built again in another** (`furniture/wired/blueprint.rs`, `room/wired/copying.rs`). Whoever may set the boxes of
a room gets a code for all of them, and sends it in another one, or in the same. On the blueprint
that is in it a box is where it lies, counted from a corner, and the form that sets one like it. Nothing goes by a number: a box that another
has picked, or whose variable it is about, goes by its place on the blueprint, and any other piece by its name, its square and how many
of the same lie below it. The room draws it up and builds it. `hotel/blueprints.rs` has the code written and read by a clerk, has one word the forms as those
that are filled in by hand, hands over boxes out of the inventory, and looks up what forms go by outside of the room. The code itself is the emulator's
(`wired/blueprint/`), so that each reads those of the other: `OWS1:`, and JSON in gzip in base64.

A code makes nothing and allows nothing. A box is built by setting one that lies there and belongs to whoever builds, or by one out of their inventory if they
want that, which has to be put there by all the rules for that. Then it is read by `Form::read` like any form, with what holds for whoever builds: who may give prizes, whose groups
and whose other rooms, how much can be picked. The box with keys for programs is never on one. What a box has counted or remembers is not either. Somebody is told first what would become of
every box, and nothing does until they mean it.

There can be three hundred boxes on one and two megabytes of text, and anybody can send one who has a room. So nothing is worded before somebody means it, and then only the forms the room asks
for: of boxes that are there to be set, and none that is too long for its box. A room has half a second for everything in it. It looks up the one variable a form is about (`Described::one`)
and does not work out all there are for each box (`Described::all`), which is done once for a whole code that is drawn up.

A new kind of box needs nothing for this. Its `Sheet` says what is on its form, and `Form::read` what a form makes of it. If a form goes by something that only the hotel knows, as those about groups
do, it is looked up in `Hotel::look_around_for`, and `plan_copy` has to ask for it. A new way to word what is typed (`WiredCare::word`) goes into `Form::texts`.

Codes were compared with the emulator's own classes both ways (`wired_blueprints.txt`): what it writes for rooms with boxes of 346 sorts, what it makes of that code in another room before
and after it is meant, and how each box is set then. `wired_codes.txt` has what it reads of codes that somebody has made up. Nobody has tried it in a real client.

**Staff can give themselves furniture** to try something with it (`hotel/sundry.rs`), if they hold `acc_debug` and the hotel allows it (`hotel.selfdonation.enabled`), which it does
not unless it says so. It has nothing to do with wired but for the window for it, which is in this menu.

| | The emulator | Here |
|---|---|---|
| How often time may set wired off in a second (200), and signals and calls (1000) | is fixed | is that unless the hotel says otherwise: `wired.timers.per_second`, `wired.signals.per_second` |
| What wired does on time in a pulse, in a hotel that allows more than 200 a second | cannot be | is told of together, at most some 500 things at a time: states, moves and heights each in as few packets as they fit in. Furniture that only changes its state is not drawn anew then |
| Work there was no time for | leaves no time for anything else in that second | takes nothing away from what still fits. The monitor shows it all the same, as there |
| Whoever is moved by an effect and so walks onto something that has them moved again, and so on | ends when it is too deep, as here, or once so much was done | ends when it is too deep, however long |
| Stacks that call each other more than ten deep | end without a word | end, and that is noted |
| A pet that looks for its way to furniture | is not counted | is counted as work |
| Walking onto furniture, for the trigger that waits for it | is the first step onto it | is that, or each step on it if the box says so: a number on its form and `eachStep` in its text, as the client of Habbo has it. A box that does not say so looks as the emulator's does |
| Why an effect cannot wait | names the class of the box | names the box |
| How deep the room is in something, in the monitor | is what it is in the middle of just then | is nothing, as it answers between two things |
| Lines in the log that are long, in letters that take several bytes | are 200 all the same, which is more than a packet of ours holds | are fewer, from about 100 on |
| When something came up | is by the clock | is by the time of the room, which goes on by twentieths of a second |
| Who may do what, if the database cannot write it down | is shown, and then is as before without a word | is only shown once it is written, and otherwise what it is |
| What somebody may do, when they come to have rights or are in the group of a room | is told once their client asks again | is told at once, as when the room is made over to somebody or they are given another rank |
| Whoever is in a room that is opened again | is sent out, and comes back after two seconds, for which a bell or a password may stand in their way | is sent back in at once, past the door |
| What is written, counted or grown on furniture when a room is put back to how it was, but for boards for the best scores | goes back as well | stays |
| Furniture that is put back for a box that goes by place and height, if it only lies at another height | stays there | goes back |
| What hangs on a wall then | is taken for something on the floor | is only switched back |
| Whoever tries a room out, and is staff who move furniture anywhere | is shown no rights, and builds | is as well |
| Whoever tries a room out, and builds a code with boxes out of their inventory | puts them there | does not, as by hand |
| What is in a chest, in a code | is said of whatever is first in it | is nobody's business |
| The names of the other rooms of the owner, and of their texts, in a code with a box that has a text of another room | are listed | are not |
| A box that sends messages in rows through a Link, in a code | is written with thirteen sources, and refused for having more than twelve | can be built |
| Why a prize is not set that is written wrongly in a code | is that it is refused | is said as by hand |
| A box in a code that is refused twice | says why it is the second time, which may be that it was half set the first time | says why it is the same each time |
| Doubles of furniture, where a code says how many pieces of the same name are below one | count, though they are gone the next time | do not |
| The way a box out of the inventory faces, if it has no drawing for that | is the one in the code | is one it has, as by hand |
| A code in which something is said twice, or that is only nearly JSON | is read | is refused |
| A code that is refused for how far something is from the corner | can be let through by a number so low that it has no opposite | cannot |
| A box that somebody has only just put there when a code is built | is set | is not, and is said to be refused: its form was not worded yet |
| Furniture that staff give themselves, if something goes wrong in the middle | is as much as was made by then | is none |
| `hotel.selfdonation.max.amount` | is good for any number | is good for 65,535 at most, for all of it is one transaction. Whoever may have more gets that many |
| Which of several pieces with one drawing it is | is up to a hash map | is the one with the lowest number |

A number out of a table is told in a message by the name its column gives it. Why nothing has come of a deal is in the monitor of the room, if the room or the hotel is to blame and not whoever
deals, with the effect that had them deal, or with the contract once they were dealing. The hotel says so by `WiredCommand::NoteNoDeal`, apart from what triggers hear.

### What the creator tools do with variables

Whoever may look into boxes sees all variables of the room and what has them, and whoever may set boxes changes that by hand
(`room/wired/variables/tools`). `session/wired_tools.rs` reads what is asked, and the room answers all of it by itself, but for who people are
that are not there: it asks the hotel for their names and looks (`Entry::FacesAsked`), keeps them for a while, and tells whoever waits
once they have come.

- **Everything at once** (5103) goes to whoever may look, when they come in and once in a cycle when anything has changed, and at once to
  whoever has changed something. With it goes a text that says which variables boxes name, list and point to.
- **One thing** (238) says what a piece, somebody or the room has and which boxes a piece was picked for. A table is shown a page at a
  time (5111), and a number in it is typed there. Gravity is read and set for a piece by itself (5108).
- **All that have a variable** come as one list (9462) or page by page in any of six orders (9461). Clearing one takes it from people who
  are away as well, and only whoever has the box may, or staff who have every room.
- **What somebody has for good** (2933) is there whether they are or not, and can be changed (2425). Of whoever is not there no trigger hears.
- **People, pets and bots are moved** or turned from the window: whoever may set boxes moves pets, bots and themselves, and the owner everybody.

A trigger for variables can say who has to have changed one, and tells the tools, programs, boxes and other rooms apart (`Origins`).

**Boards rank whoever has a variable** (`furniture/wired/leaderboard.rs`, `room/wired/rankings.rs`). An extra beside boxes for variables of people has
everybody shown a board above some square. A client asks which there are when it comes in, and then for the rows it shows, fifty at a time; it is told of
whatever changes in the next cycle. Whoever has the variable for good is on it whether they are there or not. Nothing is written down but what the box is set to.

**Programs get at the variables of a room over the web** (`wired/api`), if the hotel has that switched on (`wired.api.enabled`). A box holds a key for reading
and one for changing things as well, which only whoever has it is shown, and has made anew (`room/wired/keys.rs`). It never changes hands,
somebody has one of them (`wired.api.max_per_user`, which only the database says) and a room one, and it is only good in a room of theirs. Requests come in below
`/api/public` on the port of the game. The hotel looks at the address, the path and the keys, and then sends a `WebCall` into the room, which does all of
a request in one go. So nobody can come in halfway through. A room that is not open is opened for whoever has one of its keys, its triggers go off
as in any other, and if nobody comes in the hotel closes it 25 seconds later (`close_lonely` in `hotel/rooms.rs`), before it would do so by itself. Whatever
is asked while it closes waits until it is open again. What is not there for programs is what is not for good, tables, and what another room lends.

What somebody does in the tools was compared with the emulator's own classes in 35 rooms (`wired_tools.txt`), and the boards in 20
(`wired_ranked.txt`), with every packet about them. `wired_web.txt` holds 360 requests over the web, right and wrong ones, and all that is said to them, with
rooms that are only made up on both sides. The document that describes the requests is the emulator's own (`wired/api/api.json`). Nobody has tried any of it in a real client.

| | The emulator | Here |
|---|---|---|
| All variables of a room | are told again up to twenty times a second, and to everybody when a box has been set | are once in a cycle, and only to whoever may look |
| A room that never had a variable | tells that there are none | says nothing until somebody asks |
| What boxes change because somebody has changed something by hand, or a program has | counts as done by hand, or by a program | counts as done by boxes |
| Who has changed a variable, in a message | goes by numbers that the client has for others | goes by the client's |
| The boxes a piece was picked for | are those that write it down under one name | are all of them |
| The times on a page of all that have a variable, and of what somebody has for good | are those of the machine | are those of the hotel's clocks |
| A number that is typed for a table of the room as if it were one number | is kept beside it, out of reach | is refused |
| Taking a table from the room by hand | takes it away | empties it |
| What is changed of somebody who is away | is known to other rooms once they are opened again | is at once |
| Looking at a shared variable again (9495) | has other rooms read it again and what is drawn of it shown again | shows again what is drawn, for they always know how it is |
| A board that has changed just when somebody comes in | is only told to them, and to nobody else until it changes again | is told to everybody |
| Rows of a board, when names or looks have changed | are looked up after ten seconds by the clock | are after twenty cycles |
| A request over the web with signs in its address that make no sense | is refused before it is counted | is counted |
| A room that cannot be opened for a program | is as if the key were wrong | is an error of the hotel's, and not held against whoever asks |
| The settings for programs | are read with every request | are read when the hotel starts, but for how many boxes somebody can have |

What a variable is changed by from the window of the emulator's client (3978), what people have who are not there, and who made a pet or a bot came with `a78e959`. There is no recording of
these: the cases of the emulator's own tests were carried over instead (`WiredObjectVariableWritesTest` and `PermanentUserVariablesTest`).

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

The camera reads the pictures from the hotel's folder (`imager.location.badgeparts`) and draws badges on photos with them.

### Pictures of them for a website

With `imager.internal.enabled` the hotel puts a picture of every badge into `imager.location.output.badges`, named after its code
([`guild/painter.rs`](../crates/server/src/guild/painter.rs)): as a group is founded or has another badge, and as the hotel opens for all that have none
yet. One thread draws them. What somebody has just made goes before those; when 500 of them wait, others are left to the client.

| | The emulator | Here |
|---|---|---|
| A badge from long ago, whose code has a digit less for each part | has no picture, and is not on photos | has one, and is |
| Parts whose folder is missing as the hotel opens | can be put right with `:update_guildparts` | need the hotel to be opened again |
| The file | is what Java makes of the picture | has the same pixels, packed otherwise |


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
