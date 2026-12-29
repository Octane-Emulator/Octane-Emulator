//! Rooms where wired goes off, played again.
//!
//! `tests/golden/wired_moves.txt` is what happened in rooms of the emulator, running, while two people
//! walked about and clicked furniture that set boxes off. It begins with the furniture there is:
//!
//! - `furniture`: its number, its behaviour, its width, length and height, whether things can be put on it,
//!   people can walk on it, sit on it and lie in it, and how many states it has. The ways it can face may
//!   come last, or `-` if they are not known.
//!
//! Each room then has these lines:
//!
//! - `room`: its number, its floor and the row its door is in;
//! - `item`: a piece in it, with its number, what it is, where it lies and how high, which way it faces and
//!   its state, or `-` if it has none;
//! - `box`: a box, with its behaviour, where it lies, and what it is set to as the database has it;
//! - `bot`: the square and the height a bot stands at that goes nowhere by itself;
//! - `>`: what somebody does, who is the owner of the room if their number is `0`. The bot has number `2`.
//!   So many cycles follow a walk as its last number says, and one follows a click;
//! - `*`: what everybody is told of it, and `+` what they are told in the cycle after a click. Squares and
//!   people are put together, each with what was said of it last. Furniture that slides has, one after the
//!   other: the sort, the square it is moved from and the one it is moved to, the heights, its number, the
//!   way it faces, how long it takes, how long it has been on its way, and what it moves along with.
//!   Somebody who goes along with it has their number with a `u`, how they move, the way their body and their
//!   head face, and how long it takes;
//! - `=`: a piece that is not as it was before, with its square, its height, its direction and its state.
//!
//! `tests/golden/wired_throws.txt` is the same with boxes that move furniture together, along curves and
//! through the air, and with furniture of which it is known which ways it can face. The client of the first
//! person there understands all of it, and that of the second only what furniture does. Besides it has:
//!
//! - `* 5110`: what is about to move otherwise than usual. It says whether it is people, the shape of the way,
//!   how much of that there is, how many squares further it is seen to go, and who or what it is.
//!   Somebody who turns has the sort `3`, their number and the way their head and their body face.
//!
//! `tests/golden/wired_finds.txt` is of selectors and signals. Two antennas are in every room, `80` and `81`,
//! and other lines say what is told there:
//!
//! - `> use`: somebody touches an antenna;
//! - `0 2704` and `1 2704`: a message that one of the two reads, whose it is, and the message;
//! - `* 1453`: the state of each piece that got another one, boxes that light up or go out included. Of an
//!   antenna there is nothing else, for nobody keeps its state when a signal goes through it.
//!
//! `tests/golden/wired_pushes.txt` is of what is done with people. What was told before anybody did anything is
//! left out there. The messages are written as those above, and besides them there is:
//!
//! - `* 1167`: the effect somebody has on them from now on, and how long it takes to show;
//! - the pieces `90` and `91`, which another box toggles whenever somebody walks onto something, or off it.
//!
//! `tests/golden/wired_values.txt` is of variables, with the messages and states of the one before it:
//!
//! - `list`: in some of the rooms, what the client of the owner is told of all variables there are before anybody
//!   does anything, byte by byte, when it knows of none;
//! - `~`: what a variable is for something from now on, if it is one that is remembered. It says which box
//!   makes it, for whom or what, its number or `-` if none goes with it, and at which second it was got and
//!   changed last, or `gone`. The room has always had what it has, and `0` is written there.
//!
//! `tests/golden/wired_facts.txt` is of what there is to know of everything without a box having made a variable of
//! it, and of what else goes by variables: what is found by them, what falls, and how far and how high things
//! go. It has all the lines of the one before it and of the one about people, and besides them:
//!
//! - `person`: somebody's number, whether they are `M` or `F`, their score, whether they are in the club, and
//!   their favourite group;
//! - `* 1453`: the states that are told together, packet by packet, and `* 2376` one that is told by itself;
//! - `* 3207`: a piece that slides the way things on a roller do, with its number, both squares and both
//!   heights;
//! - `* 1474`: what somebody holds from now on.
//!
//! `tests/golden/wired_phrases.txt` is of what messages have written into them, of what is caught of what people
//! say, and of what is worked out of variables. It has the lines of the one about variables, and besides them:
//!
//! - `> say`: somebody says something, which is the rest of the line. One cycle follows.
//!
//! `tests/golden/wired_posts.txt` is the same with stacks that send things through Links and others that something
//! comes out of one for. The Link `93` hears itself, so that all of it comes back to the room it was sent in, and
//! nothing hears the Link `94`. What has gone through a Link comes out once the room is done with what it was doing,
//! and before anybody does anything else.
//!
//! `tests/golden/wired_commons.txt` is the same with rooms that go by the variables and texts of another. Nobody is
//! there, and what it offers is written down before everything else:
//!
//! - `there`: a box of the other room, with the number of that, and the rest as with `box`;
//! - `has`: what somebody has of a variable there, or the room itself if their number is `0`, written as after `~`;
//! - `> share`: the other room has given a variable to somebody or the room, or has taken it away. It says which, whose
//!   it is and what it is for them now, whether they have got it, whether its number is greater (`1`), less (`2`) or
//!   the same (`3`), and what that was before.
//!
//! What such a variable is after `~` is what the room takes it for that goes by the other.
//!
//! `tests/golden/wired_lists.txt` is the same with rooms that keep tables of numbers. What is in one is after `~` how many
//! rows it has, or `-` if each has a place of its own, and then every row: its place, and the numbers in it by the columns
//! as they are laid out.
//!
//! `tests/golden/wired_gauges.txt` is the same with rooms where variables go by other names, and are shown beside whoever has
//! them. What is not as it was before of what somebody's client shows is after `^`, with whose client that is: what `face:`
//! an extra has, or by the extra, the variable, whether a person or a piece has it and which, its number, what it goes from
//! and to if that is said of it, and the words that go with it. There is one more thing to do in them:
//!
//! - `> pick`: the owner picks up a box. One cycle follows.
//!
//! `tests/golden/wired_casts.txt` is the same with rooms where boxes have bots and a pet do something, or wait for a bot to
//! get somewhere. The bots have the numbers from `2` on. Besides the lines of those before it there is:
//!
//! - `resident`: a bot, with its number in the hotel, its name, whose it is, its square and its height;
//! - `pet`: the pet, with its number, its name, its square and its height, and `^ pet` the square it has set out for or is on
//!   when that is another than before. What else it does is its own affair;
//! - `* 1446`, `* 1036` and `* 2704`: a line that is said, shouted or whispered, by whom, how wide its bubble is, whether
//!   that says who it is, and the line. What the second person hears of it is after a `1`;
//! - `* 2233` and `* 1631`: the dance somebody does from now on, and a gesture;
//! - `* 374`: a bot that looks different now, with its name and what it wears.
//!
//! `tests/golden/wired_doubles.txt` is the same as the first with rooms where boxes put doubles of furniture down and take
//! them away, and have furniture find its way to people and to other furniture. The doubles are called `d0`, `d1` and
//! so on in the order they come in, for the emulator uses up a number for one that has no place. Besides the lines of
//! the first there is:
//!
//! - `* 1534` and `* 3776`: a piece that is new, or as it is now, with its square, its height, the way it faces, its state,
//!   whose it is and, if it is new, what they are called;
//! - `* 1451`: the doubles that are gone, by whom, and whether they have run out;
//! - `* 1992`: a box has not done its part, which is told once in a while;
//! - `* 1453`: the states that are told together.
//!
//! Of boxes nothing of that is written down.
//!
//! `tests/golden/wired_vistas.txt` is of what conditions ask about the time and about furniture, and of what effects change
//! about how things look. It has the lines of the one about facts, and besides them, after the number of whoever is told it:
//!
//! - `5109`: how much is seen of furniture, each piece with its number, whether it hangs on a wall, how many hundredths of it
//!   are seen, whether clicks go through it, how it is drawn on its way there, and how long that takes;
//! - `9468` and `1684`: furniture, or people, and how they shine; and `3664` people, and how little is seen of them;
//! - `> know`: somebody's client says that it understands the first of these;
//! - `> arrive`: somebody else comes in, who has the number `2`. `1826` and `1454` is what they are told of all furniture and
//!   of all people that look otherwise than they are.
//!
//! `tests/golden/wired_habbicons.txt` is of rooms where boxes go by the habbicons people show, wait for them, and have
//! people show some or none. It has the lines of the one about facts, and besides them:
//!
//! - `> show`: somebody shows a habbicon of theirs, by its number. One cycle follows;
//! - `* 9410`: the habbicon somebody shows from now on, or `0`.
//!
//! `tests/golden/wired_watched.txt` is of boxes that write something down, or look first whether everything there is to move
//! can go where it is to. It has the lines of the one about facts, and what the monitor of the room has of it:
//!
//! - `$`: how much work there has been in the room so far;
//! - `!`: what has come up since the line before it, the last first, with its name, how grave it is, the number and the name
//!   of the box it is about, and why.
//!
//! `tests/golden/wired_shots.txt` is of what variables say of furniture that has been thrown and is on its way, of the colour of
//! furniture that comes in several, and of what boxes have people wear. It has the lines of the one about facts, and besides them:
//!
//! - `offered`: the effects the hotel lets boxes give in any room;
//! - `tint`: the colour a piece has at the beginning, if it has been given one;
//! - `* 181`: the colour a piece has from now on, and which it is.
//!
//! `tests/golden/wired_tools.txt` is of somebody in the creator tools, in rooms like those with tables and like those where
//! variables go by other names. It has the lines of those, and besides them:
//!
//! - `held`: what user `999`, who is not there and whom nobody knows, has of a variable from before, written as after `~`,
//!   where they are user `9`;
//! - `> tool`: somebody wants something in the creator tools, by the number of the packet and all that is in it. `room` is
//!   the number of the room, `u0` that of the first person there, and texts come last;
//! - `0 2704 tool`: what they are told of it, by the number of the packet. Of all variables there is only how long that is
//!   and a digest of it, but for the first time in some of the rooms, where all of it is there. `room` and `u0` stand for
//!   the same as above, and `look` for how somebody looks.
//!
//! `tests/golden/wired_ranked.txt` is of people who look at boards beside variables, in rooms like those with tables. It has the
//! lines of the one about the creator tools, where `2833` is what somebody wants with a board, `1494` all boards there are
//! and `3979` the rows of one: whose each is, what it says, and `look` for how somebody looks.
//!
//! In which order several people are moved at once the emulator leaves to chance. Those that follow each other are
//! put in the order of their numbers in that one before they are compared.
//!
//! What chance decides is not in them: the emulator did everything several times, and a room ends where one
//! of them came out differently. Nor does anybody make for the square the bot is on.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use jiff::tz::TimeZone;
use polaris_game::furniture::wired::{
    BoxKind, Held, Holder, Moments, Offer, Rows, Setup, SharedId, Table, Wardrobe,
};
use polaris_game::furniture::{
    Articles, Drawing, Facings, FloorItem, Kind, Mount, Nature, Owner, Spot,
};
use polaris_game::room::bot::{Bot, Lodger};
use polaris_game::room::chat::{Emotion, Line, Voice};
use polaris_game::room::pet::{Lodging, Needs, Pet, Words};
use polaris_game::room::profile::{Gender, GroupRole, Profile};
use polaris_game::{
    Arrangement, Arrival, Client, Command, Definition, Delivery, Departure, Direction, Ears, Entry,
    Face, Gesture, Item, ItemId, Keeper, Keys, Layout, Ledger, Loan, MonitorRules, MonitorWish,
    Pace, Pocket, Position, Presence, Rights, Room, Rules, Settings, SharedNews, Sway, TableEntry,
    Told, Understanding, VariableEntry, VisitId, WiredCommand, WiredPass, WiredRules,
};
use polaris_protocol::{Packet, PacketReader};
use polaris_runtime::{Room as _, RoomId, Tick};
use polaris_server::account::Account;
use polaris_server::furniture::palette;
use polaris_server::sample;
use polaris_server::wired::stored;

use crate::screen::{self, Screen};
use crate::tools;

const MOVES: &str = include_str!("../golden/wired_moves.txt");
const THROWS: &str = include_str!("../golden/wired_throws.txt");
const FINDS: &str = include_str!("../golden/wired_finds.txt");
const VALUES: &str = include_str!("../golden/wired_values.txt");
const PHRASES: &str = include_str!("../golden/wired_phrases.txt");
const POSTS: &str = include_str!("../golden/wired_posts.txt");
const COMMONS: &str = include_str!("../golden/wired_commons.txt");
const LISTS: &str = include_str!("../golden/wired_lists.txt");
const CASTS: &str = include_str!("../golden/wired_casts.txt");
const GAUGES: &str = include_str!("../golden/wired_gauges.txt");
const DOUBLES: &str = include_str!("../golden/wired_doubles.txt");
const FACTS: &str = include_str!("../golden/wired_facts.txt");
const PUSHES: &str = include_str!("../golden/wired_pushes.txt");
const RANKED: &str = include_str!("../golden/wired_ranked.txt");
const TOOLS: &str = include_str!("../golden/wired_tools.txt");
const VISTAS: &str = include_str!("../golden/wired_vistas.txt");
const WATCHED: &str = include_str!("../golden/wired_watched.txt");
const SHOTS: &str = include_str!("../golden/wired_shots.txt");
const HABBICONS: &str = include_str!("../golden/wired_habbicons.txt");

/// The numbers of the boxes in a room. Which light they show is of no matter where things come and go.
const BOXES: std::ops::RangeInclusive<i32> = 500..=600;

/// The names of the two who walk about.
const NAMES: [&str; 2] = ["Prova", "Altra"];

/// When a room with variables opened, in seconds since 1970.
const OPENED: i64 = 1_800_000_000;

/// How many clicks of one person the emulator takes in a second. All of a room took it less than that.
const CLICKS: usize = 5;

/// What a recording is of, and has written down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Subject {
    /// Where furniture goes.
    Moves,
    /// What messages are read, and which states furniture gets.
    States,
    /// Where people and furniture go, and what people read.
    People,
    /// The same as with states, and what variables are for whoever has them.
    Values,
    /// All of it together.
    Facts,
    /// The same, with what bots say and do where they do it.
    Casts,
    /// Where furniture goes, and what comes and goes.
    Doubles,
    /// Where people and furniture go, what people read, and what the monitor of the room has of it.
    Monitor,
}

impl Subject {
    /// Whether each packet with states is written down by itself, and not the last state of each piece.
    const fn keeps_states_apart(self) -> bool {
        matches!(self, Self::Facts | Self::Casts | Self::Monitor)
    }
}

/// What somebody has heard: of each square and each person the last, and of furniture everything.
#[derive(Debug, Default)]
struct Heard {
    squares: BTreeMap<String, String>,
    people: BTreeMap<i32, String>,
    /// What has moved or is about to, packet by packet.
    moves: Vec<String>,
    /// The states that furniture has got.
    states: BTreeMap<i32, String>,
    messages: Vec<String>,
    /// What the monitor has.
    monitor: Vec<String>,
    /// What was told of the variables there are.
    list: Listing,
    /// What their client shows beside people and furniture.
    screen: Screen,
    /// Whether there is a bot, which was in the room before anybody and so has the first number.
    has_bot: bool,
    /// How many there are, and how many pets.
    bots: i32,
    pets: i32,
    /// The square a pet is on, or that it is stepping onto.
    pet_at: String,
    /// What it is written down for.
    subject: Option<Subject>,
    /// Whether they are being told something in the creator tools, and whether they have asked for somebody by the number
    /// they go by in the room.
    is_in_tools: bool,
    asks_by_unit: bool,
    /// The doubles that were seen, in the order they came in.
    doubles: Vec<i32>,
}

/// The variables a client is told of, which may come in several packets.
#[derive(Debug, Default)]
struct Listing {
    /// The number that all of them have together.
    digest: Vec<u8>,
    count: u32,
    /// Each of them, byte by byte.
    all: Vec<u8>,
}

impl Listing {
    fn note(&mut self, body: &[u8]) {
        let (digest, rest) = body.split_at(4);
        // Whether it is the last packet, and how many there are no more.
        let (count, all) = rest[5..].split_at(4);
        self.digest = digest.to_vec();
        self.count += u32::from_be_bytes(count.try_into().unwrap());
        self.all.extend(all);
    }

    /// The bytes of a packet that has all of them.
    fn whole(&self) -> String {
        let count = self.count.to_be_bytes();
        let parts = [&*self.digest, &[1, 0, 0, 0, 0], &count, &self.all];
        parts.concat().iter().fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").unwrap();
            hex
        })
    }
}

impl Heard {
    /// The number the recording has for somebody.
    fn number(&self, unit: i32) -> i32 {
        if self.subject == Some(Subject::Casts) {
            // The bots were there before the people, and come after them there.
            return match unit - self.bots {
                before if before < 0 => unit + 2,
                pet if pet < self.pets => PET,
                person => person - self.pets,
            };
        }
        match (self.has_bot, unit) {
            (true, 0) => 2,
            (true, person) => person - 1,
            (false, person) => person,
        }
    }

    fn keeps_states_apart(&self) -> bool {
        self.subject.is_some_and(Subject::keeps_states_apart)
    }

    /// What somebody says, and how the bubble looks.
    fn note_line(&mut self, header: u16, body: &mut PacketReader<'_>) {
        let who = self.number(body.read_i32().unwrap());
        let text = body.read_string().unwrap().into_owned();
        body.read_bytes(12).unwrap();
        body.read_string().unwrap();
        body.read_i32().unwrap();
        for _ in 0..7 {
            body.read_string().unwrap();
        }
        let width = body.read_i32().unwrap();
        let is_anonymous = i32::from(body.read_bool().unwrap());
        body.read_i32().unwrap();
        // What pets say is theirs to say.
        if who != PET {
            self.moves
                .push(format!("{header} {who} {width} {is_anonymous} {text}"));
        }
    }

    /// What a bot does, or somebody because of one.
    fn note_cast(&mut self, header: u16, body: &mut PacketReader<'_>) {
        match header {
            1631 | 2233 => {
                let who = self.number(body.read_i32().unwrap());
                let what = body.read_i32().unwrap();
                self.moves.push(format!("{header} {who} {what}"));
            }
            374 => {
                body.read_bytes(8).unwrap();
                let name = body.read_string().unwrap();
                body.read_string().unwrap();
                body.read_bytes(16).unwrap();
                let figure = body.read_string().unwrap();
                if !NAMES.contains(&&*name) {
                    self.moves.push(format!("374 {name} {figure}"));
                }
                // Where they are is told of otherwise.
                body.read_bytes(body.remaining()).unwrap();
            }
            _ => self.note_line(header, body),
        }
    }

    /// Something is told in the creator tools, or of a board.
    fn note_tool(&mut self, header: u16, body: &mut PacketReader<'_>) {
        let by_unit = self.asks_by_unit;
        let told = tools::told(header, body, |unit| self.number(unit), by_unit);
        self.messages.push(format!("2704 tool {header} {told}"));
    }

    fn note(&mut self, packet: &Packet) {
        let (frame, _) = polaris_protocol::frame::decode(packet.frame())
            .unwrap()
            .unwrap();
        let mut body = PacketReader::new(frame.body);
        let header = packet.header().get();
        if self.subject == Some(Subject::Doubles) && self.note_double(header, &mut body) {
            return;
        }
        match header {
            558 => {
                for _ in 0..body.read_u8().unwrap() {
                    let (x, y) = (body.read_u8().unwrap(), body.read_u8().unwrap());
                    let height = body.read_i16().unwrap();
                    self.squares
                        .insert(format!("{x:02},{y:02}"), height.to_string());
                }
            }
            header @ (374 | 1036 | 1446 | 1631 | 2233 | 2704)
                if self.subject == Some(Subject::Casts) =>
            {
                self.note_cast(header, &mut body);
            }
            1640 => {
                for _ in 0..body.read_i32().unwrap() {
                    self.note_status(&mut body);
                }
            }
            1167 => self.note_numbers::<2>(header, &mut body),
            1474 | 9410 => self.note_numbers::<1>(header, &mut body),
            3207 => self.note_roll(&mut body),
            1453 => self.note_states(&mut body),
            181 => self.note_colour(&mut body),
            2376 => {
                let [id, state] = [(); 2].map(|()| body.read_i32().unwrap());
                if self.keeps_states_apart() {
                    self.moves.push(format!("2376 {id} {state}"));
                } else {
                    self.states.insert(id, state.to_string());
                }
            }
            header if tools::is_told(header, self.is_in_tools) => self.note_tool(header, &mut body),
            header if tools::HEADERS.contains(&header) => return,
            // What somebody is told of this who comes in is only written down of whoever does last.
            header @ (1454 | 1684 | 1826 | 3664 | 5109 | 9468)
                if matches!(self.subject, None | Some(Subject::Facts)) =>
            {
                self.note_looks(header, &mut body);
            }
            header @ screen::FACES..=screen::READINGS_GONE => {
                let mut screen = std::mem::take(&mut self.screen);
                screen.note(header, &mut body, |unit| self.number(unit));
                self.screen = screen;
            }
            2704 => {
                let who = self.number(body.read_i32().unwrap());
                let text = body.read_string().unwrap();
                self.messages.push(format!("2704 {who} {text}"));
                return;
            }
            2498 => {
                self.list.note(frame.body);
                return;
            }
            5101 => self.note_monitor(&mut body),
            3776 => {
                let id = body.read_i32().unwrap();
                self.moves.push(format!("3776 {id}"));
                // How it is comes after that, and is written down by itself.
                return;
            }
            5110 => {
                let count = body.read_i32().unwrap();
                let ids: Vec<i32> = (0..count).map(|_| body.read_i32().unwrap()).collect();
                let [shape, amount, beyond, kind] = [(); 4].map(|()| body.read_i32().unwrap());
                let ids = ids.into_iter().map(|id| match kind {
                    0 => id.to_string(),
                    _ => format!("u{}", self.number(id)),
                });
                let ids = ids.collect::<Vec<_>>().join(",");
                self.moves
                    .push(format!("5110 {kind} {shape} {amount} {beyond} {ids}"));
            }
            3999 => {
                let count = body.read_i32().unwrap();
                let entries: Vec<String> = (0..count).map(|_| self.movement(&mut body)).collect();
                self.moves.push(format!("3999 {}", entries.join(" ; ")));
            }
            _ => return,
        }
        assert_eq!(
            body.remaining(),
            0,
            "there is more of {}",
            packet.header().get()
        );
    }

    /// Somebody, and some numbers about them.
    fn note_numbers<const N: usize>(&mut self, header: u16, body: &mut PacketReader<'_>) {
        let who = self.number(body.read_i32().unwrap());
        let numbers = [(); N].map(|()| body.read_i32().unwrap().to_string());
        self.moves
            .push(format!("{header} {who} {}", numbers.join(" ")));
    }

    /// What a piece of furniture is called.
    fn piece(&mut self, id: i32) -> String {
        if !ItemId::new(id).is_double() {
            return id.to_string();
        }
        let known = self.doubles.iter().position(|&double| double == id);
        let place = known.unwrap_or_else(|| {
            self.doubles.push(id);
            self.doubles.len() - 1
        });
        format!("d{place}")
    }

    /// What comes and goes, and how it is. Says whether it was that.
    fn note_double(&mut self, header: u16, body: &mut PacketReader<'_>) -> bool {
        let said = match header {
            1451 => {
                let count = body.read_i32().unwrap();
                let gone = (0..count).map(|_| body.read_i32().unwrap());
                let gone: Vec<i32> = gone.collect();
                let mut gone: Vec<String> = gone.into_iter().map(|id| self.piece(id)).collect();
                gone.sort();
                let by = body.read_i32().unwrap();
                format!("{} {by} {}", gone.join(","), body.read_bool().unwrap())
            }
            1453 => {
                let count = body.read_i32().unwrap();
                let mut states = Vec::new();
                for _ in 0..count {
                    let id = body.read_i32().unwrap();
                    assert_eq!(body.read_i32().unwrap(), 0);
                    let state = body.read_string().unwrap().into_owned();
                    if !BOXES.contains(&id) {
                        let state = if state.is_empty() { "-" } else { &state };
                        states.push(format!("{},{state}", self.piece(id)));
                    }
                }
                if states.is_empty() {
                    return true;
                }
                states.sort();
                states.join(" ")
            }
            1534 | 3776 => {
                let number = body.read_i32().unwrap();
                let id = self.piece(number);
                body.read_i32().unwrap();
                let [x, y, way] = [(); 3].map(|()| body.read_i32().unwrap());
                let z = body.read_string().unwrap().into_owned();
                body.read_string().unwrap();
                body.read_bytes(8).unwrap();
                let state = body.read_string().unwrap().into_owned();
                let state = if state.is_empty() { "-" } else { &state };
                let [_, _, owner] = [(); 3].map(|()| body.read_i32().unwrap());
                let name = if header == 1534 {
                    format!(" {}", body.read_string().unwrap())
                } else {
                    String::new()
                };
                if BOXES.contains(&number) {
                    return true;
                }
                format!("{id} {x} {y} {z} {way} {state} {owner}{name}")
            }
            1992 => body.read_string().unwrap().into_owned(),
            _ => return false,
        };
        self.moves.push(format!("{header} {said}"));
        true
    }

    /// A piece that slides as if it was on a roller.
    fn note_roll(&mut self, body: &mut PacketReader<'_>) {
        let way = [(); 4].map(|()| body.read_i32().unwrap().to_string());
        assert_eq!(body.read_i32().unwrap(), 1, "one piece goes somewhere");
        let id = body.read_i32().unwrap();
        let heights = [(); 2].map(|()| body.read_string().unwrap().into_owned());
        assert_eq!(body.read_i32().unwrap(), -1, "there is no roller");
        let (way, heights) = (way.join(" "), heights.join(" "));
        self.moves.push(format!("3207 {id} {way} {heights}"));
    }

    /// The colour that some pieces have from now on.
    fn note_colour(&mut self, body: &mut PacketReader<'_>) {
        assert_eq!(body.read_i32().unwrap(), 1, "it is one colour");
        let count = body.read_i32().unwrap();
        let ids = (0..count).map(|_| body.read_i32().unwrap().to_string());
        let ids = ids.collect::<Vec<_>>().join(",");
        let [red, green, blue] = [(); 3].map(|()| body.read_i16().unwrap());
        self.moves.push(format!("181 {red},{green},{blue} {ids}"));
    }

    /// How something looks to them.
    fn note_looks(&mut self, header: u16, body: &mut PacketReader<'_>) {
        let numbers = |body: &mut PacketReader<'_>, layout: &str| {
            let numbers = layout.chars().map(|field| match field {
                'b' => i32::from(body.read_bool().unwrap()).to_string(),
                _ => body.read_i32().unwrap().to_string(),
            });
            numbers.collect::<Vec<_>>().join(",")
        };
        let count = |body: &mut PacketReader<'_>| 0..body.read_i32().unwrap();
        let who = |id: i32| match header {
            1454 | 1684 | 3664 => self.number(id),
            _ => id,
        };
        let (veil, glow) = ("ibi", "iiiii");
        let told = match header {
            5109 => {
                assert_eq!(numbers(body, "ii"), "1,1", "of this version, and this room");
                let all = count(body).map(|_| format!(" {}", numbers(body, "ibibii")));
                all.collect::<String>()
            }
            1454 | 1826 => {
                let mut told = String::new();
                for (what, layout) in [("veil", veil), ("glow", glow)] {
                    for _ in count(body) {
                        let id = who(body.read_i32().unwrap());
                        write!(told, " {what},{id},{}", numbers(body, layout)).unwrap();
                    }
                }
                told
            }
            _ => {
                let ids = count(body).map(|_| who(body.read_i32().unwrap()).to_string());
                let ids = ids.collect::<Vec<_>>().join(",");
                let layout = if header == 3664 { veil } else { glow };
                format!(" {ids} {}", numbers(body, layout))
            }
        };
        self.messages.push(format!("{header}{told}"));
    }

    /// What the monitor of the room has.
    fn note_monitor(&mut self, body: &mut PacketReader<'_>) {
        self.monitor.push(format!("$ {}", body.read_i32().unwrap()));
        // The rules, and what each thing there is came up for last.
        body.read_bytes(4 + 1 + 14 * 4).unwrap();
        for _ in 0..body.read_i32().unwrap() {
            for _ in 0..3 {
                body.read_string().unwrap();
            }
            body.read_i32().unwrap();
        }
        for _ in 0..body.read_i32().unwrap() {
            let [trouble, level] = [(); 2].map(|()| body.read_string().unwrap());
            body.read_i32().unwrap();
            let [why, name] = [(); 2].map(|()| body.read_string().unwrap());
            let id = body.read_i32().unwrap();
            // The bot goes by its number, which is another here.
            let why = why.replace("#0", "#2");
            self.monitor
                .push(format!("! {trouble} {level} {id} {name} {why}"));
        }
    }

    /// Where somebody is, and what they do there.
    fn note_status(&mut self, body: &mut PacketReader<'_>) {
        let who = self.number(body.read_i32().unwrap());
        let mut record = String::new();
        for _ in 0..2 {
            write!(record, "{} ", body.read_i32().unwrap()).unwrap();
        }
        write!(record, "{} ", body.read_string().unwrap()).unwrap();
        for _ in 0..2 {
            write!(record, "{} ", body.read_i32().unwrap()).unwrap();
        }
        let statuses = body.read_string().unwrap();
        let mut statuses: Vec<&str> = statuses.split('/').filter(|s| !s.is_empty()).collect();
        statuses.sort_unstable();
        if who == PET {
            let step = statuses.iter().find_map(|s| s.strip_prefix("mv "));
            let at = step.map_or(record, |step| step.replace(',', " "));
            let at: Vec<&str> = at.split(' ').take(2).collect();
            self.pet_at = at.join(" ");
            return;
        }
        self.people.insert(who, record + "/" + &statuses.join("/"));
    }

    /// The states of furniture that are told together.
    fn note_states(&mut self, body: &mut PacketReader<'_>) {
        for _ in 0..body.read_i32().unwrap() {
            let id = body.read_i32().unwrap();
            assert_eq!(body.read_i32().unwrap(), 0);
            let state = body.read_string().unwrap();
            let state = if state.is_empty() { "-" } else { &state };
            self.states.insert(id, state.to_owned());
        }
        if self.keeps_states_apart() {
            let states = std::mem::take(&mut self.states).into_iter();
            let states: Vec<_> = states.map(|(id, state)| format!("{id},{state}")).collect();
            self.moves.push(format!("1453 {}", states.join(" ")));
        }
    }

    /// One of the movements in a packet of them.
    fn movement(&mut self, body: &mut PacketReader<'_>) -> String {
        let sort = body.read_i32().unwrap();
        let mut entry = vec![sort.to_string()];
        if sort == 3 {
            entry.push(self.number(body.read_i32().unwrap()).to_string());
            entry.extend([(); 2].map(|()| body.read_i32().unwrap().to_string()));
            return entry.join(" ");
        }
        entry.extend([(); 4].map(|()| body.read_i32().unwrap().to_string()));
        entry.extend([(); 2].map(|()| body.read_string().unwrap().into_owned()));
        let is_somebody = sort == 0;
        if is_somebody {
            let who = self.number(body.read_i32().unwrap());
            entry.push(format!("u{who}"));
        }
        for place in 0..if is_somebody { 4 } else { 6 } {
            let number = body.read_i32().unwrap();
            entry.push(if place == 0 && !is_somebody {
                self.piece(number)
            } else {
                number.to_string()
            });
        }
        // What goes along with somebody ends with a one and who they are.
        if let [.., along, with] = entry.as_mut_slice()
            && !is_somebody
            && along == "1"
        {
            *with = self.number(with.parse().unwrap()).to_string();
        }
        entry.join(" ")
    }

    /// The lines of the recording that say the same.
    fn lines(self, sign: char, subject: Subject) -> Vec<String> {
        let together = |header: &str, parts: Vec<String>, between: &str| {
            let all = parts.join(between);
            (!all.is_empty()).then(|| format!("{sign} {header} {all}"))
        };
        let squares = self.squares.iter();
        let squares = squares.map(|(at, height)| format!("{at},{height}"));
        let people = self.people.iter();
        let people = people.map(|(who, record)| format!("{who} {record}"));
        let states = self.states.iter();
        let states = states.map(|(id, state)| format!("{id},{state}"));
        let moves = self.moves.iter().map(|said| format!("{sign} {said}"));
        let mut lines: Vec<String> = moves.collect();
        match subject {
            Subject::Moves
            | Subject::People
            | Subject::Facts
            | Subject::Casts
            | Subject::Doubles
            | Subject::Monitor => {
                lines.extend(together("558", squares.collect(), " "));
            }
            Subject::States | Subject::Values => {
                lines.extend(together("1453", states.collect(), " "));
            }
        }
        lines.extend(together("1640", people.collect(), " ; "));
        lines
    }
}

#[derive(Debug, Clone, Default)]
struct Ear(Arc<Mutex<Heard>>);

impl Client for Ear {
    fn send(&self, packet: &Packet) {
        self.0.lock().unwrap().note(packet);
    }

    fn left(self, why: Departure) {
        panic!("somebody left: {why:?}");
    }
}

#[derive(Debug, Clone, Default)]
struct Pages(Arc<Mutex<Vec<Entry>>>);

impl Ledger for Pages {
    fn enter(&self, entry: Entry) {
        self.0.lock().unwrap().push(entry);
    }
}

/// The furniture the recording begins with.
fn definition(words: &[&str]) -> Definition {
    let [
        id,
        behaviour,
        width,
        length,
        height,
        allows,
        states,
        ways @ ..,
    ] = words
    else {
        panic!("not furniture: {words:?}");
    };
    let ways = ways.iter().flat_map(|ways| ways.split(','));
    let ways = ways.filter_map(|way| way.parse().ok());
    let facings = Facings::new(ways.map(Direction::from_rotation), None);
    let allows = |what: usize| allows.as_bytes().get(what) == Some(&b'1');
    Definition {
        id: id.parse().unwrap(),
        sprite: 1,
        name: "piece".to_owned(),
        title: format!("piece{id}"),
        mount: Mount::Floor,
        width: width.parse().unwrap(),
        length: length.parse().unwrap(),
        height: height.parse().unwrap(),
        heights: vec![0.0],
        allows_stacking: allows(0),
        allows_walking: allows(1),
        allows_sitting: allows(2),
        allows_lying: allows(3),
        is_invisible: false,
        states: states.parse().unwrap(),
        kind: Kind::of(behaviour, "", ""),
        service: polaris_game::furniture::Service {
            colours: if *behaviour == "recolorable" {
                palette("piece")
            } else {
                Vec::new()
            },
            ..polaris_game::furniture::Service::default()
        },
        drawing: Drawing::of(facings),
    }
}

fn piece(id: &str, definition: &Arc<Definition>, place: [&str; 4], state: &str) -> FloorItem {
    let [x, y, z, rotation] = place;
    FloorItem {
        item: Item {
            id: ItemId::new(id.parse().unwrap()),
            definition: Arc::clone(definition),
            owner: Owner {
                id: 2,
                name: "Prova".into(),
            },
            borrower: None,
            state: if state == "-" { "" } else { state }.to_owned(),
            limited: None,
            rented_for: -1,
            allows_underpass: false,
            stage: polaris_game::furniture::Stage::default(),
            leads_to: None,
            crest: None,
            colour: None,
            video: None,
            growth: None,
            chest: None,
            scores: None,
            window: None,
        },
        position: Position::new(x.parse().unwrap(), y.parse().unwrap()),
        rotation: Direction::from_rotation(rotation.parse().unwrap()),
        z: z.parse().unwrap(),
    }
}

/// A piece the way the recording writes it down.
fn in_words(position: Position, z: f64, rotation: Direction, state: &str) -> String {
    let state = if state.is_empty() { "-" } else { state };
    let Position { x, y } = position;
    format!("{x} {y} {z:?} {} {state}", rotation.rotation())
}

/// A room of the recording as it begins.
struct Scene {
    layout: Option<Layout>,
    /// All that lies in it, boxes included.
    floor: Vec<FloorItem>,
    /// What the boxes are set to.
    boxes: Vec<(ItemId, BoxKind, &'static str)>,
    bots: Vec<Lodger>,
    pets: Vec<Lodging>,
    /// The two who walk about.
    persons: [Account; 2],
    /// What the owner's client is told of variables, if that is written down.
    list: Option<&'static str>,
    /// The effects boxes may give in any room.
    offered: Vec<i32>,
    /// What somebody has who is not there.
    held: Vec<(Keeper, ItemId, Held)>,
    /// The room that it goes by, if there is one.
    other: Other,
}

/// What the room that another goes by has.
#[derive(Default)]
struct Other {
    room: i32,
    floor: Vec<FloorItem>,
    boxes: Vec<(ItemId, BoxKind, &'static str)>,
    held: Vec<(ItemId, Keeper, Held)>,
}

impl Other {
    /// What a room is to know of it that has some of its variables be one of its own.
    fn loan(&self, references: &[(ItemId, SharedId, Holder)]) -> Loan {
        let arrangement = Arrangement::new(self.floor.clone(), [], false);
        let setups = read_boxes(&self.boxes, &arrangement);
        let ids = setups.keys().copied();
        let offer = Offer::of((self.room, 2), ids, &arrangement, |id| setups.get(&id));
        let held = self.held.iter();
        let held = held.map(|&(item, keeper, held)| (self.shared(item), keeper, held));
        Loan {
            offers: vec![Arc::new(offer)],
            variables: references.iter().map(|&(_, of, _)| of).collect(),
            held: held.collect(),
            tables: Vec::new(),
        }
    }

    const fn shared(&self, item: ItemId) -> SharedId {
        SharedId {
            room: self.room,
            item,
        }
    }
}

/// What boxes are set to that make something of what is written there.
fn read_boxes(
    boxes: &[(ItemId, BoxKind, &'static str)],
    arrangement: &Arrangement,
) -> BTreeMap<ItemId, Setup> {
    let read = |&(id, kind, text): &(ItemId, BoxKind, &str)| {
        Some((id, stored::read(kind, text, arrangement)?))
    };
    boxes.iter().filter_map(read).collect()
}

/// Whom a number is of that a recording has for what has a variable of the other room.
fn keeper(number: &str) -> Keeper {
    match number.parse().unwrap() {
        0 => Keeper::Room,
        id => Keeper::Somebody(id),
    }
}

/// What the recording says something has of a variable: its number, and when it was got and changed.
fn held(number: &str, since: &str, changed: &str) -> Held {
    let at = |seconds: &str| i32::try_from(OPENED + seconds.parse::<i64>().unwrap()).unwrap();
    Held {
        number: number.parse().ok(),
        since: if since == "0" { 0 } else { at(since) },
        changed: at(changed),
    }
}

/// A box as the recording has it.
fn laid(id: &str, behaviour: &'static str, place: [&str; 3]) -> (BoxKind, FloorItem) {
    let kind = Kind::of(behaviour, "", "");
    let definition = Definition {
        name: behaviour.to_owned(),
        title: behaviour.to_owned(),
        ..definition(&["30", behaviour, "1", "1", "0.5", "1100", "1"])
    };
    let [x, y, z] = place;
    let laid = piece(id, &Arc::new(definition), [x, y, z, "0"], "0");
    let Nature::Wired(Some(kind)) = kind.nature else {
        panic!("no box: {behaviour}");
    };
    (kind, laid)
}

impl Scene {
    fn read(catalogue: &HashMap<&str, Arc<Definition>>, lines: &[&'static str]) -> Self {
        let mut scene = Self {
            layout: None,
            floor: Vec::new(),
            boxes: Vec::new(),
            bots: Vec::new(),
            pets: Vec::new(),
            persons: [sample::account(2), sample::account(3)],
            list: None,
            offered: Vec::new(),
            held: Vec::new(),
            other: Other::default(),
        };
        for line in lines {
            if let Some(line) = line.strip_prefix("there ") {
                let words: Vec<&'static str> = line.splitn(7, ' ').collect();
                let [room, id, behaviour, x, y, z, text] = *words else {
                    panic!("no box: {line}");
                };
                let (kind, laid) = laid(id, behaviour, [x, y, z]);
                scene.other.room = room.parse().unwrap();
                scene.other.boxes.push((laid.item.id, kind, text));
                scene.other.floor.push(laid);
                continue;
            }
            let words: Vec<&'static str> = line.splitn(7, ' ').collect();
            match *words {
                ["room", _, map, door] => {
                    let door = door.parse().unwrap();
                    scene.layout =
                        Some(Layout::parse(&map.replace('/', "\r"), 0, door, 2).unwrap());
                }
                ["item", id, what, x, y, z, rest] => {
                    let (rotation, state) = rest.split_once(' ').unwrap();
                    scene
                        .floor
                        .push(piece(id, &catalogue[what], [x, y, z, rotation], state));
                }
                ["person", who, gender, score, club, group] => {
                    scene.know(who, gender, [score, club]);
                    assert_eq!(group, "0", "nobody has a favourite group");
                }
                ["has", item, who, number, since, changed] => {
                    let item = ItemId::new(item.parse().unwrap());
                    let held = held(number, since, changed);
                    scene.other.held.push((item, keeper(who), held));
                }
                ["held", item, who, number, since, changed] => {
                    let item = ItemId::new(item.parse().unwrap());
                    scene
                        .held
                        .push((keeper(who), item, held(number, since, changed)));
                }
                ["list", bytes] => scene.list = Some(bytes),
                ["offered", effects] => {
                    let effects = effects.split(',').map(|effect| effect.parse().unwrap());
                    scene.offered = effects.collect();
                }
                ["tint", id, colour] => scene.tint(id, colour),
                ["pet", id, name, x, y, z] => scene.pets.push(Lodging {
                    pet: Pet {
                        name: name.to_owned(),
                        needs: Needs {
                            happiness: 60,
                            ..Needs::default()
                        },
                        ..sample::pet(id.parse().unwrap(), 2)
                    },
                    position: Position::new(x.parse().unwrap(), y.parse().unwrap()),
                    height: z.parse().unwrap(),
                    facing: Direction::East,
                }),
                ["resident", id, name, owner, x, y, z] => scene.bots.push(Lodger {
                    bot: Bot {
                        name: name.to_owned(),
                        ..sample::bot(id.parse().unwrap(), owner.parse().unwrap())
                    },
                    position: Position::new(x.parse().unwrap(), y.parse().unwrap()),
                    height: z.parse().unwrap(),
                    facing: Direction::East,
                }),
                ["bot", x, y, z] => scene.bots.push(Lodger {
                    bot: Bot {
                        name: "bot".to_owned(),
                        ..sample::bot(77, 2)
                    },
                    position: Position::new(x.parse().unwrap(), y.parse().unwrap()),
                    height: z.parse().unwrap(),
                    facing: Direction::East,
                }),
                ["box", id, behaviour, x, y, z, text] => {
                    let (kind, laid) = laid(id, behaviour, [x, y, z]);
                    scene.boxes.push((laid.item.id, kind, text));
                    scene.floor.push(laid);
                }
                _ => panic!("what is this: {line}"),
            }
        }
        scene
    }
}

impl Scene {
    /// Says of somebody whether they are a man, and what they have reached.
    fn know(&mut self, who: &str, gender: &str, [score, club]: [&str; 2]) {
        let person = &mut self.persons[who.parse::<usize>().unwrap()];
        person.gender = match gender {
            "M" => Gender::Male,
            _ => Gender::Female,
        };
        person.achievement_score = score.parse().unwrap();
        person.club.until = club.parse().unwrap();
    }

    /// Gives a piece the colour it begins with.
    fn tint(&mut self, id: &str, colour: &str) {
        let number = u32::from_str_radix(colour, 16).unwrap();
        let [_, red, green, blue] = number.to_be_bytes();
        let id = ItemId::new(id.parse().unwrap());
        let mut floor = self.floor.iter_mut();
        let piece = floor.find(|piece| piece.item.id == id).unwrap();
        piece.item.colour = Some([red, green, blue]);
    }
}

/// A room of the recording, with both people in it.
struct Stage {
    room: Room<Ear>,
    ears: [Ear; 2],
    pages: Pages,
    /// Where the pet was when that was written down last.
    pet_was: String,
    /// How every piece is, in the order they came in.
    things: Vec<(i32, String)>,
    /// How often either has clicked.
    clicks: [usize; 2],
    subject: Subject,
    /// Which variables something has that are remembered, by the box that makes them.
    held: BTreeMap<(ItemId, Keeper), String>,
    /// What is written down of those that are tables.
    written: BTreeMap<(ItemId, Keeper), Written>,
    other: Other,
    /// The boxes that have a variable of the other room be one of this, with whose that is.
    references: Vec<(ItemId, SharedId, Holder)>,
}

/// What holds in every one of the rooms.
fn settings(articles: Articles) -> Settings {
    Settings {
        name: "m".to_owned(),
        walking: Rules {
            max_step_height: 1.1,
            diagonals: true,
            allow_walkthrough: false,
            ..Rules::default()
        },
        leave_by_door: false,
        idling: None,
        owner: Owner {
            id: 2,
            name: NAMES[0].into(),
        },
        zone: TimeZone::get("Europe/Amsterdam").unwrap(),
        // Nobody puts down what they hold there.
        hold_for: None,
        wired: WiredRules {
            zone: TimeZone::get("Europe/Amsterdam").unwrap(),
            articles,
            // All that is done in a room is counted together.
            monitor: MonitorRules {
                window: 100_000_000,
                work: 1_000_000,
                ..MonitorRules::default()
            },
            ..WiredRules::default()
        },
        ..Settings::default()
    }
}

impl Stage {
    fn set(
        catalogue: &HashMap<&str, Arc<Definition>>,
        lines: &[&'static str],
        subject: Subject,
    ) -> Self {
        let Scene {
            layout,
            floor,
            boxes,
            bots,
            pets,
            persons,
            list,
            offered,
            held,
            other,
        } = Scene::read(catalogue, lines);

        // Of an antenna and of a Link it is not written down which state they are left in, and of a box nothing.
        let is_kept = |item: &&FloorItem| {
            let nature = item.item.definition.kind.nature;
            !matches!(nature, Nature::Antenna | Nature::Link | Nature::Wired(_))
        };
        let things = floor.iter().filter(is_kept).map(|item| {
            let words = in_words(item.position, item.z, item.rotation, &item.item.state);
            (item.item.id.get(), words)
        });
        let things = things.collect();
        let arrangement = Arrangement::new(floor, [], false);
        let setups = read_boxes(&boxes, &arrangement);
        let references = setups.iter().filter_map(|(&id, setup)| match setup {
            Setup::Reference(reference) => Some((id, reference.of, reference.made.of)),
            _ => None,
        });
        let references: Vec<_> = references.collect();
        let pages = Pages::default();
        let mut settings = settings(catalogue.values().map(Arc::clone).collect());
        settings.wired.wardrobe = Arc::new(Wardrobe {
            offered,
            ..Wardrobe::default()
        });
        let room = Room::new(
            RoomId::new(1),
            layout.expect("a room has a floor"),
            settings,
            arrangement,
            pages.clone(),
        );
        let has_bot = !bots.is_empty() || subject == Subject::Casts;
        let count = i32::try_from(bots.len()).unwrap();
        let pet_count = i32::try_from(pets.len()).unwrap();
        let pet_at = pets.first().map(|pet| pet.position);
        let pet_at = pet_at.map_or(String::new(), |at| format!("{} {}", at.x, at.y));
        let ear = || {
            Ear(Arc::new(Mutex::new(Heard {
                has_bot,
                bots: count,
                pets: pet_count,
                pet_at: pet_at.clone(),
                subject: Some(subject),
                ..Heard::default()
            })))
        };
        // The second cycle there is with a bot is not one the recording has the clock go on in.
        let opened = OPENED * 1_000 - if has_bot { 500 } else { 0 };
        let room = room
            .with_wired(setups, Arc::default())
            .with_variables(held.clone(), opened)
            .with_loan(other.loan(&references))
            .with_bots(bots)
            .with_pets(pets);
        let mut stage = Self {
            room,
            ears: [ear(), ear()],
            pages,
            pet_was: pet_at,
            things,
            clicks: [0; 2],
            subject,
            held: BTreeMap::new(),
            written: BTreeMap::new(),
            other,
            references,
        };
        for (keeper, item, held) in held {
            let (_, _, words) = remembered(&VariableEntry::Kept(keeper, item, held));
            stage.held.insert((item, keeper), words);
        }
        let has: Vec<_> = stage.other.held.clone();
        for (item, keeper, held) in has {
            stage.hears(&VariableEntry::Kept(keeper, item, held));
        }
        let rights = [Rights::Owner, Rights::None];
        for (who, (account, rights)) in persons.iter().zip(rights).enumerate() {
            stage.enter(who, account, rights);
        }
        // One of the Links there is hears itself.
        stage.apply(WiredCommand::ConnectLinks(2, vec![ItemId::new(LINK)]).into());
        stage.come_to_rest(has_bot);
        if let Some(list) = list {
            let compare = WiredCommand::CompareVariables(visit(0), Vec::new()).into();
            stage.room.apply(compare);
            assert_eq!(stage.ears[0].0.lock().unwrap().list.whole(), list);
        }
        stage
    }

    /// What is remembered of a variable of the other room, by the boxes of this that have it be one here.
    fn borrowed(&self, entry: &VariableEntry) -> Vec<((ItemId, Keeper), String)> {
        let (keeper, item, words) = remembered(entry);
        let of = (self.other.shared(item), holder(keeper));
        let boxes = self.references.iter();
        let boxes = boxes.filter(|&&(_, shared, holder)| (shared, holder) == of);
        boxes
            .map(|&(id, ..)| ((id, keeper), words.clone()))
            .collect()
    }

    /// Something is so in the other room that nobody has done here.
    fn hears(&mut self, entry: &VariableEntry) {
        let borrowed = self.borrowed(entry);
        self.held.extend(borrowed);
    }

    /// The other room says what has become of a variable.
    fn share(&mut self, words: &[&str]) {
        let [item, who, number, rest @ ..] = words else {
            panic!("nothing is shared");
        };
        let (item, keeper) = (ItemId::new(item.parse().unwrap()), keeper(who));
        let (entry, told, rest) = match rest {
            [since, changed, rest @ ..] if *number != GONE => {
                let held = held(number, since, changed);
                let entry = VariableEntry::Kept(keeper, item, held);
                (entry, Told::Kept(keeper, held), rest)
            }
            rest => (VariableEntry::Lost(keeper, item), Told::Lost(keeper), rest),
        };
        let [got, kind, before] = rest else {
            panic!("it is not said what has become of it");
        };
        self.hears(&entry);
        let now = number.parse().unwrap_or_default();
        let is_lost = *number == GONE;
        let moments = Moments::of(&[
            (Moments::GOT, *got == "1"),
            (Moments::LOST, is_lost && keeper != Keeper::Room),
            (Moments::SET, *kind != "0"),
            (Moments::RAISED, *kind == "1"),
            (Moments::LOWERED, *kind == "2"),
            (Moments::SAME, *kind == "3"),
        ]);
        let of = self.other.shared(item);
        let became = Told::Became {
            keeper,
            moments,
            numbers: (before.parse().unwrap(), now),
        };
        for what in [told, became] {
            self.apply(WiredCommand::HearOf(SharedNews { of, what }, false).into());
        }
    }

    /// Lets the time go by that does before anybody does anything.
    fn come_to_rest(&mut self, has_bot: bool) {
        // Where both have come in is told together with what is done first.
        self.tick();
        if has_bot {
            // Two cycles go by there until it has settled, and what is told in them is not written down.
            self.tick();
            self.heard('*');
        }
        if matches!(
            self.subject,
            Subject::People | Subject::Values | Subject::Facts | Subject::Casts
        ) {
            self.heard('*');
        }
    }

    /// Lets one of the two in.
    fn enter(&mut self, who: usize, account: &Account, rights: Rights) {
        let ear = self.ears[who].clone();
        self.admit(who, NAMES[who], account, rights, ear);
    }

    /// Lets somebody in. The client of the first understands more than that of anybody else.
    fn admit(&mut self, who: usize, name: &str, account: &Account, rights: Rights, client: Ear) {
        self.room.apply(Command::Enter(Box::new(Arrival {
            by: None,
            visit: visit(who),
            profile: Profile {
                name: name.to_owned(),
                groups: if who == 0 { vec![5] } else { Vec::new() },
                ..account.profile(GroupRole::None)
            },
            rights,
            presence: Presence::default(),
            ears: Ears::default(),
            words: Words::default(),
            keys: Keys {
                is_in_club: account.is_in_club(0),
                ..Keys::default()
            },
            wired: WiredPass {
                may_look: who == 0,
                may_set: if who == 0 {
                    Sway::Everything
                } else {
                    Sway::Nothing
                },
                ..WiredPass::default()
            },
            pocket: pocket(who),
            headway: polaris_game::Headway::default(),
            understands: Understanding {
                bends: true,
                jumps: who == 0,
                veils: true,
            },
            muted_until: 0,
            silenced_until: 0,
            effect: 0,
            effect_for: 0,
            pace: Pace::Walk,
            welcome: Vec::new(),
            afterword: Vec::new(),
            sent: None,
            poll: None,
            client,
        })));
    }

    fn tick(&mut self) {
        self.room.tick(Tick {
            count: 0,
            skipped: 0,
        });
        self.deliver();
        self.say_who_they_are();
    }

    /// Has somebody do something, and what comes of it that goes through a Link come out again.
    fn apply(&mut self, command: Command<Ear>) {
        self.room.apply(command);
        self.deliver();
    }

    /// Has whatever has gone through a Link come out of it again, one after the other. The hotel would see to it.
    fn deliver(&mut self) {
        let is_sent = |entry: &Entry| matches!(entry, Entry::Sent(_));
        loop {
            let mut entries = self.pages.0.lock().unwrap();
            let Some(place) = entries.iter().position(is_sent) else {
                return;
            };
            let Entry::Sent(shipment) = entries.remove(place) else {
                return;
            };
            drop(entries);
            let delivery = Delivery {
                link: shipment.link,
                shipment,
                from: 1,
            };
            self.room
                .apply(WiredCommand::Deliver(Box::new(delivery)).into());
        }
    }

    /// What has been told since this was last asked, in the words of the recording.
    fn heard(&self, sign: char) -> Vec<String> {
        let [mut heard, other] = self.ears.each_ref().map(|ear| {
            let mut heard = ear.0.lock().unwrap();
            let (has_bot, subject) = (heard.has_bot, heard.subject);
            let (bots, pets) = (heard.bots, heard.pets);
            let pet_at = heard.pet_at.clone();
            let screen = std::mem::take(&mut heard.screen);
            let doubles = heard.doubles.clone();
            std::mem::replace(
                &mut *heard,
                Heard {
                    screen,
                    has_bot,
                    bots,
                    pets,
                    pet_at,
                    subject,
                    doubles,
                    ..Heard::default()
                },
            )
        });
        let of_people = |said: &&String| said.starts_with("5110 1");
        let is_said = |said: &&String| {
            let headers = ["1036 ", "1446 ", "2704 "];
            headers.iter().any(|header| said.starts_with(header))
        };
        let of_both = heard.moves.iter().filter(|said| !is_said(said));
        let understood: Vec<&String> = of_both.filter(|s| !of_people(s)).collect();
        let (said, theirs): (Vec<&String>, Vec<&String>) = other.moves.iter().partition(is_said);
        assert_eq!(understood, theirs);
        assert_eq!(heard.states, other.states);
        let mut lines = Vec::new();
        let read = [std::mem::take(&mut heard.messages), other.messages];
        let of_both = heard.lines(sign, self.subject);
        if matches!(self.subject, Subject::Moves | Subject::Doubles) {
            lines.extend(of_both);
        } else {
            let [first, second] = read;
            lines.extend(first.iter().map(|said| format!("0 {said}")));
            lines.extend(of_both);
            lines.extend(second.iter().map(|said| format!("1 {said}")));
            lines.extend(said.iter().map(|said| format!("1 {said}")));
        }
        lines
    }

    /// Somebody wants something in the creator tools, or with a board.
    fn use_tools(&mut self, who: &str, header: &str, words: &[&str]) -> Vec<String> {
        let who: usize = who.parse().unwrap();
        let unit = |who: i32| if self.has_bot() { (who + 1) % 3 } else { who };
        let (wish, asks_by_unit) = tools::wish(header, words, unit);
        {
            let mut heard = self.ears[who].0.lock().unwrap();
            (heard.is_in_tools, heard.asks_by_unit) = (true, asks_by_unit);
        }
        if let Some(wish) = wish {
            self.apply(wish.of(visit(who)).into());
            self.say_who_they_are();
        }
        self.ears[who].0.lock().unwrap().is_in_tools = false;
        let mut lines = self.heard('*');
        self.tick();
        lines.extend(self.heard('+'));
        lines
    }

    /// What came of something at once, and what in the cycle after.
    fn at_once_and_after(&mut self) -> Vec<String> {
        let mut lines = self.heard('*');
        self.tick();
        lines.extend(self.heard('+'));
        lines
    }

    /// Does what a line says somebody did, and says what came of it.
    fn act(&mut self, line: &str) -> Vec<String> {
        let words: Vec<&str> = line.split(' ').collect();
        let mut lines = match words.as_slice() {
            ["walk", who, x, y, cycles] => {
                let to = Position::new(x.parse().unwrap(), y.parse().unwrap());
                let who = visit(who.parse().unwrap());
                self.apply(Command::Walk(who, to));
                (0..cycles.parse().unwrap()).for_each(|_| self.tick());
                self.heard('*')
            }
            ["share", words @ ..] => {
                self.share(words);
                self.at_once_and_after()
            }
            ["say", who, ..] => {
                let said = line.splitn(3, ' ').nth(2).unwrap();
                let who: usize = who.parse().unwrap();
                self.clicks[who] += 1;
                if self.clicks[who] <= CLICKS {
                    let line = Line {
                        voice: Voice::Talk,
                        text: said.to_owned(),
                        emotion: Emotion::None,
                        bubble: 0,
                        colour: String::new(),
                        stirs: None,
                    };
                    self.apply(Command::Say(visit(who), Box::new(line)));
                }
                self.at_once_and_after()
            }
            ["use", who, item] => {
                let item = ItemId::new(item.parse().unwrap());
                let who: usize = who.parse().unwrap();
                self.apply(Command::Use(visit(who), item));
                self.at_once_and_after()
            }
            ["click", who, item] => {
                let item = ItemId::new(item.parse().unwrap());
                let who: usize = who.parse().unwrap();
                self.clicks[who] += 1;
                if self.clicks[who] <= CLICKS {
                    self.apply(Command::Click(visit(who), item));
                }
                self.at_once_and_after()
            }
            ["show", who, habbicon] => {
                let who = visit(who.parse().unwrap());
                self.apply(Command::Gesture(
                    who,
                    Gesture::HoldUp(habbicon.parse().unwrap()),
                ));
                self.at_once_and_after()
            }
            ["tool", who, header, words @ ..] => self.use_tools(who, header, words),
            ["pick", id] => {
                let id = ItemId::new(id.parse().unwrap());
                self.apply(Command::PickUp(visit(0), id));
                self.at_once_and_after()
            }
            ["know", who] => {
                let who = visit(who.parse().unwrap());
                let understands = Understanding {
                    veils: true,
                    ..Understanding::default()
                };
                self.apply(Command::Understand(who, understands));
                self.at_once_and_after()
            }
            ["arrive"] => self.arrive(),
            _ => panic!("nothing one can do: {line}"),
        };
        let written = self.written_down(&lines);
        lines.extend(written);
        let pet_at = self.ears[0].0.lock().unwrap().pet_at.clone();
        if pet_at != self.pet_was {
            lines.push(format!("^ pet {pet_at}"));
            self.pet_was = pet_at;
        }
        if self.subject == Subject::Monitor {
            for wish in [
                MonitorWish::Everything { clears: false },
                MonitorWish::Clear,
            ] {
                self.apply(WiredCommand::Watch(visit(0), wish).into());
            }
            let mut heard = self.ears[0].0.lock().unwrap();
            lines.append(&mut heard.monitor);
        }
        for (who, ear) in self.ears.iter().enumerate() {
            let news = ear.0.lock().unwrap().screen.news();
            lines.extend(news.iter().map(|news| format!("^ {who} {news}")));
        }
        lines
    }

    fn has_bot(&self) -> bool {
        self.ears[0].0.lock().unwrap().has_bot
    }

    /// Tells the room of those it has asked for, whom nobody knows.
    fn say_who_they_are(&mut self) {
        let mut asked = Vec::new();
        self.pages.0.lock().unwrap().retain(|entry| match entry {
            Entry::FacesAsked(users) => {
                asked.extend(users.iter().map(|&user| Face {
                    user,
                    ..Face::default()
                }));
                false
            }
            _ => true,
        });
        if !asked.is_empty() {
            self.apply(WiredCommand::HearFaces(asked).into());
        }
    }

    /// Somebody else comes in, and says what they are told of how things look.
    fn arrive(&mut self) -> Vec<String> {
        let ear = Ear(Arc::default());
        ear.0.lock().unwrap().has_bot = self.ears[0].0.lock().unwrap().has_bot;
        self.admit(2, "Terza", &sample::account(4), Rights::None, ear.clone());
        self.apply(Command::Understand(
            visit(2),
            Understanding {
                veils: true,
                ..Understanding::default()
            },
        ));
        let told = std::mem::take(&mut ear.0.lock().unwrap().messages);
        let told = told.into_iter().filter(|told| !told.starts_with("2704"));
        told.map(|told| format!("2 {told}")).collect()
    }

    /// The dice that roll by now, by what was told. Nobody writes that down, but there they have another state.
    fn rolling(&self, told: &[String]) -> Vec<i32> {
        let last = |is_it: &dyn Fn(&str) -> bool| told.iter().rposition(|line| is_it(line));
        let is_rolling = |&(id, _): &&(i32, String)| {
            let (alone, among) = (format!(" 2376 {id} -1"), format!("{id},-1"));
            let rolls = last(&|line| {
                let is_among = line.contains(" 1453 ") && line.split(' ').any(|word| word == among);
                line.ends_with(&alone) || is_among
            });
            let rests = last(&|line| line.ends_with(&format!(" 3776 {id}")));
            rolls.is_some() && rolls > rests
        };
        let rolling = self.things.iter().filter(is_rolling);
        rolling.map(|&(id, _)| id).collect()
    }

    /// What has been written down since this was last asked and was not so before.
    fn written_down(&mut self, told: &[String]) -> Vec<String> {
        let rolling = self.rolling(told);
        let mut lines = Vec::new();
        let mut changed = BTreeMap::new();
        let mut held = BTreeMap::new();
        for entry in std::mem::take(&mut *self.pages.0.lock().unwrap()) {
            let record = match entry {
                Entry::Changed(record) => record,
                Entry::Variable(VariableEntry::Tabled(keeper, variable, entry)) => {
                    let place = (variable, keeper);
                    let written = self.written.entry(place).or_default();
                    written.note(&entry);
                    // The room has all of its tables from the beginning, with nothing in them.
                    let is_news = self.held.contains_key(&place);
                    if is_news || keeper != Keeper::Room || !entry.table.is_empty() {
                        held.insert(place, written.words(&entry.table));
                    } else {
                        held.remove(&place);
                    }
                    continue;
                }
                Entry::Variable(VariableEntry::Gone(variable, _)) => {
                    let places = self.held.keys().chain(held.keys());
                    let these = places.filter(|(of, _)| *of == variable).copied();
                    let these: Vec<_> = these.collect();
                    held.extend(these.into_iter().map(|place| (place, GONE.to_owned())));
                    continue;
                }
                Entry::Variable(entry) => {
                    let (keeper, variable, words) = remembered(&entry);
                    held.insert((variable, keeper), words);
                    continue;
                }
                Entry::Shared(news) => {
                    if let Some(entry) = news.entry(None) {
                        assert_eq!(news.of.room, self.other.room);
                        held.extend(self.borrowed(&entry));
                    }
                    self.room.apply(WiredCommand::HearOf(news, true).into());
                    continue;
                }
                _ => continue,
            };
            let Spot::Floor {
                position,
                rotation,
                z,
            } = record.spot
            else {
                panic!("nothing hangs on the walls");
            };
            // The colour goes with the state there, and is told of by itself here.
            let state = record.state.split('|').next().unwrap_or_default();
            let words = in_words(position, z, rotation, state);
            changed.insert(record.id.get(), words);
        }
        for (id, was) in self.things.iter().filter(|(id, _)| rolling.contains(id)) {
            let now = changed.entry(*id).or_insert_with(|| was.clone());
            let (place, _) = now.rsplit_once(' ').unwrap();
            *now = format!("{place} -1");
        }
        for (id, was) in &mut self.things {
            if let Some(now) = changed.remove(id).filter(|now| now != was) {
                lines.push(format!("= {id} {now}"));
                *was = now;
            }
        }
        // The bot comes last there, and has a number below those of people here.
        let is_bot = |keeper: Keeper| matches!(keeper, Keeper::Somebody(..=0));
        let mut held: Vec<_> = held.into_iter().collect();
        held.sort_by_key(|&((variable, keeper), _)| (variable, is_bot(keeper)));
        for (place, now) in held {
            let was = self.held.insert(place, now.clone());
            if was.unwrap_or_else(|| GONE.to_owned()) != now {
                let (variable, keeper) = place;
                let whose = match keeper {
                    Keeper::Somebody(id @ (2 | 3)) => format!("user {}", id - 2),
                    Keeper::Somebody(999) => "user 9".to_owned(),
                    Keeper::Somebody(_) => "user 2".to_owned(),
                    Keeper::Piece(id) => format!("furni {id}"),
                    Keeper::Room => "room room".to_owned(),
                };
                lines.push(format!("~ {variable} {whose} {now}"));
            }
        }
        lines
    }
}

/// What is written where something has a variable no more.
const GONE: &str = "gone";

const fn holder(keeper: Keeper) -> Holder {
    match keeper {
        Keeper::Somebody(_) => Holder::User,
        Keeper::Piece(_) => Holder::Furni,
        Keeper::Room => Holder::Room,
    }
}

/// What is written down of a table: its rows, each as the last that was written in its place.
#[derive(Default)]
struct Written(BTreeMap<u16, String>);

impl Written {
    fn note(&mut self, entry: &TableEntry) {
        let table = &entry.table;
        let places = entry.touched.clone().unwrap_or_else(|| {
            self.0.clear();
            table.rows().map(|(place, _)| place).collect()
        });
        for place in places {
            match table.row(place) {
                Some(row) => {
                    let numbers: Vec<String> = table
                        .numbers(row)
                        .map(|(_, number)| number.to_string())
                        .collect();
                    self.0
                        .insert(place, format!(" {place}:{}", numbers.join(",")));
                }
                None => {
                    self.0.remove(&place);
                }
            }
        }
    }

    /// All of it as the recording has it: how many rows there are, if they follow one another, and then each.
    fn words(&self, table: &Table) -> String {
        let rows: String = self.0.values().map(String::as_str).collect();
        match table.layout().rows {
            Rows::Listed => format!("{}{rows}", table.len()),
            Rows::Placed => format!("-{rows}"),
        }
    }
}

/// What was to be remembered of a variable, the way the recording writes it down.
fn remembered(entry: &VariableEntry) -> (Keeper, ItemId, String) {
    match *entry {
        VariableEntry::Kept(keeper, variable, held) => {
            let number = held.number.map_or("-".to_owned(), |n| n.to_string());
            let at = |seconds: i32| match i64::from(seconds) {
                0 => 0,
                seconds => seconds - OPENED,
            };
            let (since, changed) = (at(held.since), at(held.changed));
            (keeper, variable, format!("{number} {since} {changed}"))
        }
        VariableEntry::Lost(keeper, variable) | VariableEntry::Untabled(keeper, variable) => {
            (keeper, variable, GONE.to_owned())
        }
        VariableEntry::Tabled(..) => panic!("a table is written down piece by piece"),
        VariableEntry::Gone(..) => panic!("that is of all who have it"),
    }
}

/// What somebody has in their pocket there.
fn pocket(who: usize) -> Arc<Pocket> {
    let who = i32::try_from(who).unwrap();
    let pocket = Pocket::new(5, 5);
    pocket.count(-1, 70 + who);
    pocket.count(0, 80 + who);
    pocket.count(5, 90 + who);
    Arc::new(pocket)
}

/// The number of a pet.
const PET: i32 = 8;

/// The Link that hears itself.
const LINK: i32 = 93;

fn visit(who: usize) -> VisitId {
    VisitId::new(who as u64)
}

#[test]
fn wired_moves_furniture_the_same_way() {
    let steps = replay(MOVES, Subject::Moves);
    assert!(steps > 1_000, "only {steps} steps");
}

#[test]
fn wired_moves_it_together_and_throws_it_the_same_way() {
    let steps = replay(THROWS, Subject::Moves);
    assert!(steps > 1_000, "only {steps} steps");
}

#[test]
fn wired_puts_doubles_down_and_sends_furniture_off_the_same_way() {
    let steps = replay(DOUBLES, Subject::Doubles);
    assert!(steps > 400, "only {steps} steps");
}

#[test]
fn wired_finds_and_signals_the_same_way() {
    let steps = replay(FINDS, Subject::States);
    assert!(steps > 1_000, "only {steps} steps");
}

#[test]
fn wired_keeps_variables_the_same_way() {
    let steps = replay(VALUES, Subject::Values);
    assert!(steps > 1_000, "only {steps} steps");
}

#[test]
fn wired_writes_and_catches_words_the_same_way() {
    assert!(replay(PHRASES, Subject::Values) > 500);
}

#[test]
fn wired_sends_things_through_links_the_same_way() {
    assert!(replay(POSTS, Subject::Values) > 500);
}

#[test]
fn wired_goes_by_what_is_in_another_room_the_same_way() {
    assert!(replay(COMMONS, Subject::Values) > 500);
}

#[test]
fn wired_keeps_tables_the_same_way() {
    assert!(replay(LISTS, Subject::Values) > 500);
}

#[test]
fn the_creator_tools_do_and_tell_the_same() {
    assert!(replay(TOOLS, Subject::Values) > 300);
}

#[test]
fn boards_rank_whoever_has_a_variable_the_same_way() {
    assert!(replay(RANKED, Subject::Values) > 200);
}

#[test]
fn wired_goes_by_other_names_and_shows_variables_the_same_way() {
    assert!(replay(GAUGES, Subject::Values) > 400);
}

#[test]
fn wired_goes_by_what_there_is_to_know_the_same_way() {
    let steps = replay(FACTS, Subject::Facts);
    assert!(steps > 1_000, "only {steps} steps");
}

#[test]
fn wired_has_things_look_the_same() {
    assert!(replay(VISTAS, Subject::Facts) > 150);
}

#[test]
fn wired_goes_by_what_is_thrown_and_by_colours_the_same_way() {
    assert!(replay(SHOTS, Subject::Facts) > 300);
}

#[test]
fn wired_goes_by_the_habbicons_people_show_the_same_way() {
    assert!(replay(HABBICONS, Subject::Facts) > 100);
}

#[test]
fn wired_has_bots_do_the_same() {
    assert!(replay(CASTS, Subject::Casts) > 400);
}

#[test]
fn wired_writes_down_the_same_and_looks_whether_furniture_fits() {
    assert!(replay(WATCHED, Subject::Monitor) > 200);
}

#[test]
fn wired_moves_people_the_same_way() {
    let steps = replay(PUSHES, Subject::People);
    assert!(steps > 1_000, "only {steps} steps");
}

/// What was told, with people who are moved right after each other in the order of their numbers.
fn in_order(mut lines: Vec<String>) -> Vec<String> {
    let is_bend = |line: &String| line.contains(" 5110 1 ");
    for bends in lines.chunk_by_mut(|one, next| is_bend(one) && is_bend(next)) {
        bends.sort();
    }
    let somebody = |line: &String| {
        let (_, entry) = line.split_once(" 3999 ")?;
        let entry: Vec<&str> = entry.split(' ').collect();
        match entry.as_slice() {
            several if several.contains(&";") => None,
            ["0", _, _, _, _, _, _, who, ..] => Some(who.trim_start_matches('u').to_owned()),
            ["3", who, ..] => Some((*who).to_owned()),
            _ => None,
        }
    };
    for moves in lines.chunk_by_mut(|one, next| somebody(one).and(somebody(next)).is_some()) {
        moves.sort_by_key(somebody);
    }
    for line in &mut lines {
        let Some((header, moves)) = line.split_once(" 3999 ") else {
            continue;
        };
        let mut moves: Vec<&str> = moves.split(" ; ").collect();
        let is_somebody = |entry: &&str| entry.starts_with("0 ");
        for people in moves.chunk_by_mut(|one, next| is_somebody(one) && is_somebody(next)) {
            people.sort_by_key(|entry| entry.split(' ').nth(7));
        }
        let is_turn = |entry: &&str| entry.starts_with("3 ");
        for turns in moves.chunk_by_mut(|one, next| is_turn(one) && is_turn(next)) {
            turns.sort_unstable();
        }
        *line = format!("{header} 3999 {}", moves.join(" ; "));
    }
    lines
}

/// Plays every room of a recording again, and says how much was done in them.
fn replay(golden: &'static str, subject: Subject) -> usize {
    let mut catalogue = HashMap::new();
    let mut rooms: Vec<Vec<&'static str>> = Vec::new();
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        if let Some(words) = line.strip_prefix("furniture ") {
            let words: Vec<&str> = words.split(' ').collect();
            catalogue.insert(words[0], Arc::new(definition(&words)));
        } else if line.starts_with("room ") {
            rooms.push(vec![line]);
        } else {
            rooms.last_mut().unwrap().push(line);
        }
    }

    let (mut faults, mut steps) = (Vec::new(), 0);
    for lines in &rooms {
        let begin = lines.iter().position(|line| line.starts_with('>'));
        let (scene, acts) = lines.split_at(begin.unwrap_or(lines.len()));
        let mut stage = Stage::set(&catalogue, scene, subject);
        for act in acts.chunk_by(|_, next| !next.starts_with('>')) {
            let (done, theirs) = act.split_first().unwrap();
            let ours = stage.act(&done[2..]);
            let theirs: Vec<String> = theirs.iter().map(|&line| line.to_owned()).collect();
            let ours = tools::as_told_there(ours, &theirs);
            let (ours, theirs) = match subject {
                Subject::People | Subject::Facts | Subject::Casts | Subject::Monitor => {
                    (in_order(ours), in_order(theirs))
                }
                _ => (ours, theirs),
            };
            steps += 1;
            if ours != theirs {
                let (ours, theirs) = (ours.join("\n  "), theirs.join("\n  "));
                let scene = scene.join("\n");
                faults.push(format!(
                    "{scene}\n{done}\nours\n  {ours}\ntheirs\n  {theirs}\n"
                ));
                break;
            }
        }
    }
    assert!(
        faults.is_empty(),
        "{} of {} rooms\n{}",
        faults.len(),
        rooms.len(),
        faults
            .iter()
            .take(200)
            .fold(String::new(), |all, fault| all + fault + "\n")
    );
    steps
}
