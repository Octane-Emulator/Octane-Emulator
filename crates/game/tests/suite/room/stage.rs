//! What the tests of a running room have in common: a small room, and clients that write down what
//! they hear.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use octane_game::room::bot::BotEntry;
use octane_game::room::pet::{PetEntry, Words};
use octane_game::room::profile::{Backdrop, Gender, GroupRole, NameStyle, Pose};
use octane_game::{
    Arrangement, Arrival, Client, Command, Departure, Ears, Emotion, Entry, Goal, ItemId, Keys,
    Layout, Ledger, Line, Pace, Position, Presence, Profile, Rights, Room, Settings, Step,
    Understanding, VisitId, Voice, WiredPass,
};
use octane_protocol::{Packet, PacketReader};
use octane_runtime::{Next, Room as _, RoomId, Tick};

mod tools;

/// Something a client was told, in words.
pub(super) type Heard = Arc<Mutex<Vec<String>>>;

/// A client that writes down what it hears.
#[derive(Debug, Clone, Default)]
pub(super) struct Ear(pub(super) Heard, Arc<Mutex<Vec<String>>>);

impl Ear {
    /// What it heard since last asked.
    pub(super) fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }

    /// How often it was told of all variables there are since last asked.
    pub(super) fn count_overviews(&self) -> usize {
        let mut told = self.1.lock().unwrap();
        let before = told.len();
        told.retain(|kind| kind != "variables");
        before - told.len()
    }

    fn note(&self, what: String) {
        self.0.lock().unwrap().push(what);
    }
}

impl Client for Ear {
    fn send(&self, packet: &Packet) {
        if let Some((words, is_usual)) = of_rules(packet) {
            // Everybody who comes in is told what rules the room, which mostly is nothing.
            let mut told = self.1.lock().unwrap();
            let kind = packet.header().get().to_string();
            let is_first = !told.contains(&kind);
            told.push(kind);
            if !(is_first && is_usual) {
                self.note(words);
            }
            return;
        }
        if packet.header().get() == 5103 {
            // Whoever may look into boxes hears of all variables whenever anything becomes of one.
            self.1.lock().unwrap().push("variables".to_owned());
            return;
        }
        let words = of_scenes(packet).unwrap_or_else(|| in_words(packet));
        // Everybody who comes in is told which groups are shown there, which mostly is none, and what looks otherwise than it
        // is.
        if words != "groups:" && !words.is_empty() {
            self.note(words);
        }
    }

    fn left(self, why: Departure) {
        self.note(format!("left: {why:?}"));
    }
}

/// A ledger that keeps what is entered.
#[derive(Debug, Clone, Default)]
pub(super) struct Pages(
    Arc<Mutex<Vec<Entry>>>,
    Arc<Mutex<Vec<String>>>,
    Arc<Mutex<Vec<(i32, Goal)>>>,
);

impl Pages {
    /// What somebody has got further with since last asked, as `who name how far`.
    pub(super) fn take_feats(&self) -> Vec<String> {
        std::mem::take(&mut *self.1.lock().unwrap())
    }

    /// What somebody has done since last asked that a quest may ask for.
    pub(super) fn take_goals(&self) -> Vec<(i32, Goal)> {
        std::mem::take(&mut *self.2.lock().unwrap())
    }

    /// What was entered since last asked, in a room with nothing but bots in it.
    pub(super) fn take(&self) -> Vec<BotEntry> {
        let entries = std::mem::take(&mut *self.0.lock().unwrap());
        let bots = entries.into_iter().map(|entry| match entry {
            Entry::Bot(entry) => entry,
            other => panic!("there are only bots here: {other:?}"),
        });
        bots.collect()
    }

    /// Everything that was entered since last asked.
    pub(super) fn take_all(&self) -> Vec<Entry> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }

    /// What was entered about pets since last asked, and which furniture has changed to what state.
    pub(super) fn take_pets(&self) -> (Vec<PetEntry>, Vec<String>) {
        let (mut pets, mut furniture) = (Vec::new(), Vec::new());
        for entry in std::mem::take(&mut *self.0.lock().unwrap()) {
            match entry {
                Entry::Pet(entry) => pets.push(entry),
                Entry::Changed(record) => furniture.push(record.state),
                other => panic!("nothing else happens here: {other:?}"),
            }
        }
        (pets, furniture)
    }
}

impl Ledger for Pages {
    fn enter(&self, entry: Entry) {
        if matches!(entry, Entry::Fetched(..)) {
            return;
        }
        let feat = match &entry {
            Entry::Feat(feat) => {
                let (user, name) = (feat.user, &feat.name);
                let step = match feat.step {
                    Step::By(more) => format!("+{more}"),
                    Step::UpTo(all) => format!("={all}"),
                };
                let waits = if feat.waits { "" } else { " if here" };
                format!("{user} {name} {step}{waits}")
            }
            Entry::Skated(user, name, seconds) => format!("{user} {name} {seconds}s"),
            Entry::Strove(user, goal) => return self.2.lock().unwrap().push((*user, *goal)),
            _ => return self.0.lock().unwrap().push(entry),
        };
        self.1.lock().unwrap().push(feat);
    }
}

struct NoLedger;

impl Ledger for NoLedger {
    fn enter(&self, entry: Entry) {
        // That somebody comes in counts for quests, and nothing else happens.
        assert!(
            matches!(entry, Entry::Strove(_, Goal::VisitRoom)),
            "there is nothing here: {entry:?}"
        );
    }
}

/// What a packet says of what people put on, or on something.
fn of_adornments(header: u16, body: &mut PacketReader<'_>) -> String {
    match header {
        3920 => {
            let unit = body.read_i32().unwrap();
            format!("{unit} looks like {}", body.read_string().unwrap())
        }
        3753 => {
            let (id, is_first) = (body.read_i32().unwrap(), body.read_bool().unwrap());
            format!("lock {id}? first: {is_first}")
        }
        382 => format!("{} is agreed", body.read_i32().unwrap()),
        770 => format!("{} is done", body.read_i32().unwrap()),
        _ => "make a room".to_owned(),
    }
}

/// What a client is told of what rules the room, and whether it is that nothing does.
fn of_rules(packet: &Packet) -> Option<(String, bool)> {
    let (frame, _) = octane_protocol::frame::decode(packet.frame())
        .unwrap()
        .unwrap();
    let mut body = PacketReader::new(frame.body);
    Some(match packet.header().get() {
        1508 => {
            let on: Vec<u8> = (0..6)
                .map(|_| u8::from(body.read_bool().unwrap()))
                .collect();
            (format!("rules: {on:?}"), on == [0; 6])
        }
        5104 => {
            body.read_i32().unwrap();
            let is_on = body.read_bool().unwrap();
            let items: Vec<i32> = (0..body.read_i32().unwrap())
                .map(|_| body.read_i32().unwrap())
                .collect();
            (format!("unseen: {is_on} {items:?}"), !is_on)
        }
        5105 => {
            body.read_i32().unwrap();
            let are_tied = body.read_bool().unwrap();
            (format!("hands are tied: {are_tied}"), !are_tied)
        }
        2237 => {
            let labels = labels(&mut body);
            let is_usual = labels.is_empty();
            (format!("labels:{labels}"), is_usual)
        }
        354 => {
            let (unit, item) = (body.read_i32().unwrap(), body.read_i32().unwrap());
            (format!("handed {item} by {unit}"), false)
        }
        6001 => {
            let item = body.read_i32().unwrap();
            let is_on = body.read_bool().unwrap();
            let area: [i32; 4] = std::array::from_fn(|_| body.read_i32().unwrap());
            let how: [bool; 3] = std::array::from_fn(|_| body.read_bool().unwrap());
            (format!("{item} hides: {is_on} {area:?} {how:?}"), false)
        }
        _ => return None,
    })
}

/// Why nothing came of something, or that it is a cannonball that is told of.
fn refused(body: &mut PacketReader<'_>) -> String {
    match &*body.read_string().unwrap() {
        "cannon.png" => return "a cannonball".to_owned(),
        "wired.error" => {
            let mut texts = (0..2 * body.read_i32().unwrap()).map(|_| body.read_string().unwrap());
            let why = texts.find_map(|text| {
                let why = text.strip_prefix("${room.error.wired.")?;
                Some(why.trim_end_matches('}').to_owned())
            });
            let why = why
                .filter(|why| !["transaction_failure", "trigger_text_capture"].contains(&&**why));
            return why.map_or_else(
                || "notice of wired.error".to_owned(),
                |why| format!("wired fails: {why}"),
            );
        }
        _ => {}
    }
    body.read_i32().unwrap();
    body.read_string().unwrap();
    let why = body.read_string().unwrap();
    let why = why.strip_prefix("builder.recolor.error.");
    why.map_or_else(|| "refused".to_owned(), |why| format!("not painted: {why}"))
}

/// How many things are of which colour now.
fn painted(body: &mut PacketReader<'_>) -> String {
    assert_eq!(body.read_i32().unwrap(), 1);
    let count = body.read_i32().unwrap();
    for _ in 0..count {
        body.read_i32().unwrap();
    }
    let parts = [(); 3].map(|()| body.read_i16().unwrap().to_string());
    format!("{count} painted {}", parts.join(","))
}

/// What is told of a screen with videos.
fn of_screen(header: u16, body: &mut PacketReader<'_>) -> String {
    let screen = body.read_i32().unwrap();
    match header {
        1112 => {
            let lists = (0..body.read_i32().unwrap()).map(|_| {
                let texts = [(); 3].map(|()| body.read_string().unwrap().into_owned());
                format!(" {}", texts.join("/"))
            });
            let lists: String = lists.collect();
            let shown = body.read_string().unwrap();
            format!("screen {screen} may show{lists} and shows '{shown}'")
        }
        1411 => {
            let video = body.read_string().unwrap().into_owned();
            let [at, lasts, runs] = [(); 3].map(|()| body.read_i32().unwrap());
            format!("screen {screen} is at {at} of {lasts} of '{video}', {runs}")
        }
        _ => format!("screen {screen} goes to {}", body.read_i32().unwrap()),
    }
}

/// What clients have to know of the wired of a room.
fn environment(body: &mut PacketReader<'_>) -> String {
    let clicks = body.read_bool().unwrap();
    let [achievements, inputs] = [(); 2].map(|()| {
        let count = body.read_i32().unwrap();
        let names = (0..count).map(|_| body.read_string().unwrap().into_owned());
        names.collect::<Vec<_>>().join(", ")
    });
    let [windows, menus] = [(); 2].map(|()| body.read_bool().unwrap());
    let inputs = if inputs.is_empty() {
        inputs
    } else {
        format!("; {inputs} is waited for")
    };
    let windows = if windows { "; there are windows" } else { "" };
    let clicks = if clicks {
        "; clicks are asked after"
    } else {
        ""
    };
    let menus = if menus { "; furniture has a menu" } else { "" };
    format!("wired here: {achievements}{clicks}{menus}{inputs}{windows}")
}

/// What is done with the view of whoever a client belongs to: each by its number, with all that goes with it.
fn of_views(body: &mut PacketReader<'_>) -> String {
    assert_eq!(body.read_i32().unwrap(), 1, "the room");
    let count = body.read_i32().unwrap();
    let done = (0..count).map(|_| {
        let code = body.read_i32().unwrap();
        let numbers = (0..body.read_i32().unwrap()).map(|_| body.read_i32().unwrap());
        let numbers: Vec<i32> = numbers.collect();
        let text = if code == 80 {
            format!(" {}", body.read_string().unwrap())
        } else {
            String::new()
        };
        format!("{code}{numbers:?}{text}")
    });
    format!("view: {}", done.collect::<Vec<String>>().join(" "))
}

/// What is told of windows.
fn of_windows(header: u16, body: &mut PacketReader<'_>) -> String {
    let id = body.read_i32().unwrap();
    match header {
        1873 => format!("window {id} shuts"),
        2991 => format!("window {id} is to be set"),
        3596 => format!("window {id} is kept: {}", body.read_i32().unwrap()),
        3271 => {
            let request = body.read_i32().unwrap();
            let name = body.read_string().unwrap().into_owned();
            let result = body.read_i32().unwrap();
            let value = body.read_string().unwrap();
            format!("window {id}: {request} {name} {result} {value}")
        }
        _ => {
            let kind = body.read_i16().unwrap();
            let [group, title] = [(); 2].map(|()| body.read_string().unwrap().into_owned());
            let what = if header == 1271 { "opens" } else { "has" };
            format!("window {id} {what} {kind} '{group}' '{title}'")
        }
    }
}

/// What is told of windows, of labels and of what is done with somebody's view, if it is any of that.
fn of_scenes(packet: &Packet) -> Option<String> {
    let (frame, _) = octane_protocol::frame::decode(packet.frame())
        .unwrap()
        .unwrap();
    let mut body = PacketReader::new(frame.body);
    Some(match packet.header().get() {
        796 => {
            let labels = labels(&mut body);
            let gone = (0..body.read_i32().unwrap()).map(|_| body.read_i32().unwrap());
            format!("labels now:{labels} without {:?}", gone.collect::<Vec<_>>())
        }
        848 => of_views(&mut body),
        header @ (1271 | 1873 | 2991 | 3271 | 3596 | 9486) => of_windows(header, &mut body),
        _ => return None,
    })
}

fn labels(body: &mut PacketReader<'_>) -> String {
    let labels = (0..body.read_i32().unwrap()).map(|_| {
        assert_eq!(body.read_i32().unwrap(), 0);
        let (id, text) = (
            body.read_i32().unwrap(),
            body.read_string().unwrap().into_owned(),
        );
        let [colour, readers] = [(); 2].map(|()| body.read_i32().unwrap());
        let stays = body.read_bool().unwrap();
        format!(" {id}:{text}/{colour}/{readers}/{stays}")
    });
    labels.collect()
}

/// What is told of a jukebox.
fn of_music(header: u16, body: &mut PacketReader<'_>) -> String {
    if header == 105 {
        return "it is full".to_owned();
    }
    if header == 34 {
        let lasts = body.read_i32().unwrap();
        let discs = (0..body.read_i32().unwrap()).map(|_| {
            let disc = body.read_i32().unwrap();
            format!(" {disc}:{}", body.read_i32().unwrap())
        });
        return format!("discs of {lasts}{}", discs.collect::<String>());
    }
    match [(); 5].map(|()| body.read_i32().unwrap()) {
        [-1, -1, -1, -1, -1] => "silence".to_owned(),
        [song, place, next, then, at] => {
            format!("plays {song} at {place}, then {next} at {then}, {at} on")
        }
    }
}

/// Somebody says something.
fn said(header: u16, body: &mut PacketReader<'_>) -> String {
    let manner = match header {
        1036 => "shouts",
        1446 => "says",
        _ => "whispers",
    };
    let unit = body.read_i32().unwrap();
    let said = body.read_string().unwrap().into_owned();
    let [_, bubble] = std::array::from_fn(|_| body.read_i32().unwrap());
    // Teams speak in bubbles of their own.
    let of_team = if bubble < 130 {
        String::new()
    } else {
        format!(" in bubble {bubble}")
    };
    format!("{unit} {manner} {said}{of_team}")
}

/// Things, or people, go along a curve.
fn bent(body: &mut PacketReader<'_>) -> String {
    let count = body.read_i32().unwrap();
    let ids: Vec<String> = (0..count)
        .map(|_| body.read_i32().unwrap().to_string())
        .collect();
    let [shape, amount, _, _] = [(); 4].map(|()| body.read_i32().unwrap());
    format!("{} go along curve {shape} by {amount}", ids.join(","))
}

fn to_be_lost(body: &mut PacketReader<'_>) -> String {
    let [wall, id] = [(); 2].map(|()| body.read_i32().unwrap());
    format!("on a wall: {wall}, {id} would lose what it knows")
}

/// Reads a packet the way the client does, as far as the tests ask.
fn in_words(packet: &Packet) -> String {
    let (frame, _) = octane_protocol::frame::decode(packet.frame())
        .unwrap()
        .unwrap();
    let mut body = PacketReader::new(frame.body);
    match packet.header().get() {
        122 => "hotel view".to_owned(),
        3488 => to_be_lost(&mut body),
        69 => format!("menu of {}", body.read_i32().unwrap()),
        296 => format!("opens {}", body.read_i32().unwrap()),
        374 => {
            let (count, id) = (body.read_i32().unwrap(), body.read_i32().unwrap());
            let [name, motto] = std::array::from_fn(|_| body.read_string().unwrap());
            // Their backdrop; what they look like; and where they are, which the next packet says.
            body.read_bytes(16).unwrap();
            body.read_string().unwrap();
            body.read_bytes(12).unwrap();
            body.read_string().unwrap();
            body.read_i32().unwrap();
            match body.read_i32().unwrap() {
                1 => format!("users: {count}"),
                2 => format!("pets: {count}, first {id}: {name}"),
                _ => format!("bots: {count}, first {name}: {motto}"),
            }
        }
        639 => format!("bot refused: {}", body.read_i32().unwrap()),
        1618 => {
            body.read_bytes(8).unwrap();
            format!("set to {}", body.read_string().unwrap())
        }
        1992 => refused(&mut body),
        181 => painted(&mut body),
        1112 | 1411 | 1554 => of_screen(packet.header().get(), &mut body),
        34 | 105 | 469 => of_music(packet.header().get(), &mut body),
        558 => "heights have changed".to_owned(),
        5110 => bent(&mut body),
        596 => "a box waits no more".to_owned(),
        347 => environment(&mut body),
        3201 => "a box waits".to_owned(),
        1301 => "floor".to_owned(),
        1369 => "things on the walls".to_owned(),
        1778 => "things on the floor".to_owned(),
        2753 => "heights".to_owned(),
        2661 => format!("removed {}", body.read_string().unwrap()),
        1797 => {
            let unit = body.read_i32().unwrap();
            let asleep = body.read_bool().unwrap();
            format!("{unit} {}", if asleep { "sleeps" } else { "wakes" })
        }
        1640 => (0..body.read_i32().unwrap())
            .map(|_| {
                let unit = body.read_i32().unwrap();
                let (x, y) = (body.read_i32().unwrap(), body.read_i32().unwrap());
                body.read_string().unwrap();
                body.read_i32().unwrap();
                let facing = body.read_i32().unwrap();
                // Everybody has rights of some level, if only none; it is not worth repeating.
                let statuses = body.read_string().unwrap().replace("flatctrl 0/", "");
                format!("{unit} at {x},{y} facing {facing} {statuses}")
            })
            .collect::<Vec<_>>()
            .join("; "),
        207 => {
            let state = body.read_i32().unwrap();
            let user = body.read_i32().unwrap();
            format!("ignoring {user}: {state}")
        }
        1717 => {
            let unit = body.read_i32().unwrap();
            let is_typing = body.read_i32().unwrap() == 1;
            format!(
                "{unit} {}",
                if is_typing { "types" } else { "stops typing" }
            )
        }
        2182 => {
            body.read_bytes(8).unwrap();
            format!("named {}", body.read_string().unwrap())
        }
        header @ (1036 | 1446 | 2704) => said(header, &mut body),
        header @ (1167 | 1474 | 1631 | 2233 | 9410) => {
            let what = match header {
                1167 => "wears",
                1474 => "holds",
                1631 => "does",
                9410 => "shows",
                _ => "dances",
            };
            let unit = body.read_i32().unwrap();
            format!("{unit} {what} {}", body.read_i32().unwrap())
        }
        909 => format!("notice {}", body.read_i32().unwrap()),
        1255 => {
            let unit = body.read_i32().unwrap();
            let tags = (0..body.read_i32().unwrap()).map(|_| body.read_string().unwrap());
            let tags: Vec<String> = tags.map(std::borrow::Cow::into_owned).collect();
            format!("{unit} has the tags {}", tags.join(";"))
        }
        3801 => format!("told {}", body.read_string().unwrap()),
        826 | 2035 | 2288 | 3571 | 9460 => of_clicks(packet.header().get(), &mut body),
        3920 | 3753 | 382 | 770 | 2064 => of_adornments(packet.header().get(), &mut body),
        other => of_pets(other, &mut body),
    }
}

/// What comes of clicks on people and of menus, and what else boxes tell somebody alone.
fn of_clicks(header: u16, body: &mut PacketReader<'_>) -> String {
    let rows = |body: &mut PacketReader<'_>| {
        let rows = (0..body.read_i32().unwrap()).map(|_| {
            let id = body.read_i32().unwrap();
            let text = body.read_string().unwrap().into_owned();
            let works = body.read_bool().unwrap();
            format!(" {id}={text}{}", if works { "" } else { " (not now)" })
        });
        rows.collect::<String>()
    };
    match header {
        826 => format!("hushed for {}", body.read_i32().unwrap()),
        2035 => {
            body.read_i32().unwrap();
            format!("told as of old {}", body.read_string().unwrap())
        }
        2288 => {
            let (people, furniture) = (body.read_i32().unwrap(), body.read_i32().unwrap());
            format!("clicks on people: {people}, on furniture: {furniture}")
        }
        3571 => {
            let id = body.read_i32().unwrap();
            format!("menu of piece {id}:{}", rows(body))
        }
        _ => {
            let unit = body.read_i32().unwrap();
            let opens = body.read_bool().unwrap();
            format!("menu of unit {unit}, opens: {opens}:{}", rows(body))
        }
    }
}

/// Reads a packet about a pet, or about furniture that one has a use for.
fn of_pets(header: u16, body: &mut PacketReader<'_>) -> String {
    match header {
        1164 => {
            let mut numbers = std::iter::from_fn(|| body.read_i32().ok());
            let (pet, all) = (numbers.next().unwrap(), numbers.next().unwrap());
            let all = numbers.by_ref().take(usize::try_from(all).unwrap()).count();
            format!("{pet} can do {} of {all}", numbers.next().unwrap())
        }
        1907 => format!("{} is pleased", body.read_i32().unwrap()),
        2156 => {
            body.read_i32().unwrap();
            let unit = body.read_i32().unwrap();
            format!("{unit} learns {}", body.read_i32().unwrap())
        }
        2376 => {
            let item = body.read_i32().unwrap();
            format!("item {item} is {}", body.read_i32().unwrap())
        }
        3431 => {
            let gate = body.read_i32().unwrap();
            let is_open = body.read_i32().unwrap() == 1;
            format!("gate {gate} {}", if is_open { "opens" } else { "shuts" })
        }
        2816 => {
            let tile = body.read_i32().unwrap();
            format!("tile {tile} is at {}", body.read_i32().unwrap())
        }
        3207 => {
            let [from_x, from_y, x, y, pieces] = std::array::from_fn(|_| body.read_i32().unwrap());
            if pieces == 1 {
                let id = body.read_i32().unwrap();
                let [from, to] = std::array::from_fn(|_| body.read_string().unwrap().into_owned());
                let roller = body.read_i32().unwrap();
                let by = if roller == -1 {
                    String::new()
                } else {
                    format!(" on {roller}")
                };
                return format!(
                    "{id} rolls from {from_x},{from_y} at {from} to {x},{y} at {to}{by}"
                );
            }
            let [_, _, unit] = std::array::from_fn(|_| body.read_i32().unwrap());
            let [from, to] = std::array::from_fn(|_| body.read_string().unwrap());
            format!("{unit} leaps from {from_x},{from_y} at {from} to {x},{y} at {to}")
        }
        2788 => format!("scratched {} times", body.read_i32().unwrap()),
        2824 => {
            let unit = body.read_i32().unwrap();
            body.read_i32().unwrap();
            format!("{unit} comes to level {}", body.read_i32().unwrap())
        }
        2901 => format!("about {}", body.read_i32().unwrap()),
        2913 => format!("pet refused: {}", body.read_i32().unwrap()),
        10301 => {
            body.read_i32().unwrap();
            format!("renamed: {}", body.read_i32().unwrap())
        }
        other => of_wired(other, body),
    }
}

/// Reads what the monitor of a room has: how much work there has been and how much waits, for how long wired is stopped, and
/// then what has come up, the last first.
fn of_monitor(header: u16, body: &mut PacketReader<'_>) -> String {
    if header == 15 {
        let rows = (0..body.read_i32().unwrap()).filter_map(|_| {
            let id = body.read_i32().unwrap();
            let name = body.read_string().unwrap().into_owned();
            body.read_string().unwrap();
            let count = body.read_i32().unwrap();
            let ago = [(); 2].map(|()| body.read_i32().unwrap());
            // Of the others there are lines as well.
            let is_told = (9..=12).contains(&id) && count > 0;
            is_told.then(|| format!("; {name} {count}, {} ago", ago[1]))
        });
        let rows: String = rows.collect();
        return format!("how often everything has come up{rows}");
    }
    let (work, _) = (body.read_i32().unwrap(), body.read_i32().unwrap());
    let is_heavy = body.read_bool().unwrap();
    let numbers: [i32; 14] = std::array::from_fn(|_| body.read_i32().unwrap());
    let (waiting, stopped) = (numbers[0], numbers[6]);
    for _ in 0..body.read_i32().unwrap() {
        for _ in 0..3 {
            body.read_string().unwrap();
        }
        body.read_i32().unwrap();
    }
    let lines = (0..body.read_i32().unwrap()).map(|_| {
        let name = body.read_string().unwrap().into_owned();
        let level = body.read_string().unwrap().into_owned();
        body.read_i32().unwrap();
        let why = body.read_string().unwrap().into_owned();
        body.read_string().unwrap();
        format!("; {level} {name} {}: {why}", body.read_i32().unwrap())
    });
    let lines: String = lines.collect();
    let heavy = if is_heavy { ", heavy" } else { "" };
    format!("work {work}, {waiting} waiting, stopped for {stopped}{heavy}{lines}")
}

/// Reads a packet about wired, or about furniture that comes and goes.
fn of_wired(header: u16, body: &mut PacketReader<'_>) -> String {
    match header {
        156 => format!("not set: {}", body.read_string().unwrap()),
        15 | 5101 => of_monitor(header, body),
        1155 => "set".to_owned(),
        1830 => format!("may open {}", body.read_i32().unwrap()),
        383 | 1108 | 1434 | 2168 => {
            let most = body.read_i32().unwrap();
            let [picks, _] = std::array::from_fn(|_| {
                let count = body.read_i32().unwrap();
                (0..count)
                    .map(|_| body.read_i32().unwrap())
                    .collect::<Vec<_>>()
            });
            body.read_i32().unwrap();
            let id = body.read_i32().unwrap();
            let text = body.read_string().unwrap();
            let rest = body.peek_rest();
            let quotes = rest.windows(12).any(|part| part == b"trigger_text");
            let what = if quotes { ", and may quote" } else { "" };
            let few = match most {
                0 | 5 | 20 => String::new(),
                other => format!(" of {other}"),
            };
            format!("box {id} with {picks:?}{few}: {text}{what}")
        }
        1453 => (0..body.read_i32().unwrap())
            .map(|_| {
                let (id, form) = (body.read_i32().unwrap(), body.read_i32().unwrap());
                if form == 1 {
                    return of_a_chest(id, body).unwrap();
                }
                format!("{id}={}", body.read_string().unwrap())
            })
            .collect::<Vec<_>>()
            .join(" "),
        3208 => format!("{} hangs no more", body.read_string().unwrap()),
        2009 | 2187 => {
            let id = body.read_string().unwrap().into_owned();
            let (_sprite, _place) = (body.read_i32(), body.read_string().unwrap().into_owned());
            format!("{id} hangs there, {}", body.read_string().unwrap())
        }
        2202 => {
            let id = body.read_string().unwrap().into_owned();
            format!("{id} reads {}", body.read_string().unwrap())
        }
        2366 => format!("write on {}", body.read_i32().unwrap()),
        2710 => {
            let (_count, chosen) = (body.read_i32().unwrap(), body.read_i32().unwrap());
            format!("lights, {chosen} of them on")
        }
        3776 => changed(body),
        10303 => format!("linked: {}", body.read_i32().unwrap() == 0),
        2703 => format!("picked up {}", body.read_string().unwrap()),
        2402 => {
            let groups = (0..body.read_i32().unwrap()).map(|_| {
                let id = body.read_i32().unwrap();
                format!(" {id}={}", body.read_string().unwrap())
            });
            format!("groups:{}", groups.collect::<String>())
        }
        3403 => {
            let [unit, group, _] = std::array::from_fn(|_| body.read_i32().unwrap());
            format!("{unit} shows {group}: {}", body.read_string().unwrap())
        }
        3999 => (0..body.read_i32().unwrap())
            .map(|_| {
                let sort = body.read_i32().unwrap();
                if sort == 3 {
                    let [id, _, body] = std::array::from_fn(|_| body.read_i32().unwrap());
                    return format!("{id} turns to {body}");
                }
                let [_, _, x, y] = std::array::from_fn(|_| body.read_i32().unwrap());
                let [_, z] = std::array::from_fn(|_| body.read_string().unwrap().into_owned());
                if sort == 0 {
                    let [id, _, _, _, pace] = std::array::from_fn(|_| body.read_i32().unwrap());
                    return format!("{id} rides to {x},{y} at {z} in {pace}");
                }
                let [id, _, pace, _, _, _] = std::array::from_fn(|_| body.read_i32().unwrap());
                format!("{id} slides to {x},{y} at {z} in {pace}")
            })
            .collect::<Vec<_>>()
            .join(", "),
        9493 => format!("opens link {}", body.read_i32().unwrap()),
        448 => {
            let plays = body.read_bool().unwrap();
            format!("you {}", if plays { "play" } else { "play no more" })
        }
        2324 => {
            let unit = body.read_i32().unwrap();
            format!("{unit} has {} lives", body.read_i32().unwrap())
        }
        2547 => {
            let id = body.read_string().unwrap().into_owned();
            body.read_i32().unwrap();
            format!("item {id} says {}", body.read_string().unwrap())
        }
        1451 | 1534 | 2023 | 2303 => of_supplies(header, body),
        _ => of_boxes(header, body),
    }
}

/// Reads a packet about what boxes put down and take away, or have people hear and see.
fn of_supplies(header: u16, body: &mut PacketReader<'_>) -> String {
    match header {
        1451 => {
            let count = body.read_i32().unwrap();
            for _ in 0..count {
                body.read_i32().unwrap();
            }
            let by = match body.read_i32().unwrap() {
                0 => String::new(),
                other => format!(" by {other}"),
            };
            format!("{count} are picked up at once{by}")
        }
        2023 => format!("opens {}", body.read_string().unwrap()),
        1534 => put_down(body),
        _ => {
            let room = body.read_i32().unwrap();
            format!("sound {} in {room}", body.read_i32().unwrap())
        }
    }
}

/// Something new is on the floor. Of what is only a double more is said.
fn put_down(body: &mut PacketReader<'_>) -> String {
    let id = body.read_i32().unwrap();
    if !ItemId::new(id).is_double() {
        return format!("put down {id}");
    }
    let [_sprite, x, y, way] = std::array::from_fn(|_| body.read_i32().unwrap());
    let [z, _tall] = std::array::from_fn(|_| body.read_string().unwrap().into_owned());
    let [_, _form] = std::array::from_fn(|_| body.read_i32().unwrap());
    let state = body.read_string().unwrap().into_owned();
    // The time left, who may use it, and whose it is.
    let [_, _, owner] = std::array::from_fn(|_| body.read_i32().unwrap());
    let name = body.read_string().unwrap();
    assert_eq!((owner, &*name), (0, ""), "it is nobody's");
    let number = id - ItemId::FIRST_DOUBLE;
    format!("double {number} at {x},{y},{z} turned {way}: {state}")
}

/// What a chest is like is said name by name, as it is of some other furniture.
fn of_a_chest(id: i32, body: &mut PacketReader<'_>) -> Option<String> {
    let all = (0..body.read_i32().unwrap()).map(|_| {
        let [name, what] = std::array::from_fn(|_| body.read_string().unwrap().into_owned());
        (name, what)
    });
    let all: HashMap<String, String> = all.collect();
    let lock = if all.get("locked")? == "1" {
        ", locked"
    } else {
        ""
    };
    let (picture, count) = (&all["state"], &all["contents_count"]);
    Some(format!("chest {id}: {picture} with {count}{lock}"))
}

/// Something on the floor looks otherwise, or is somewhere else.
fn changed(body: &mut PacketReader<'_>) -> String {
    let id = body.read_i32().unwrap();
    // Its sprite, where it is and which way it is turned.
    body.read_bytes(16).unwrap();
    let [_height, _tall] = std::array::from_fn(|_| body.read_string().unwrap());
    let [_, form] = std::array::from_fn(|_| body.read_i32().unwrap());
    if form == 1
        && let Some(chest) = of_a_chest(id, &mut PacketReader::new(body.peek_rest()))
    {
        return chest;
    }
    // What belongs to a group says more than its state.
    let more = if form == 2 {
        body.read_i32().unwrap() - 1
    } else {
        0
    };
    let state = body.read_string().unwrap().into_owned();
    for _ in 0..more {
        body.read_string().unwrap();
    }
    // The time left, who may use it, and whose it is.
    body.read_bytes(36).unwrap();
    let leads_to = body.read_i32().unwrap();
    match (leads_to, state.as_str()) {
        (0, "" | "0") => format!("moved {id}"),
        (0, state) => format!("item {id}: {state}"),
        _ => format!("item {id}, to {leads_to}: {state}"),
    }
}

/// Packets about boxes with a pet in them, and about horses.
fn of_boxes(header: u16, body: &mut PacketReader<'_>) -> String {
    match header {
        _ if tools::HEADERS.contains(&header) => tools::in_words(header, body),
        546 => {
            let [id, verdict] = std::array::from_fn(|_| body.read_i32().unwrap());
            format!(
                "box {id} is named: {verdict} {}",
                body.read_string().unwrap()
            )
        }
        2380 => {
            let id = body.read_i32().unwrap();
            // Which it is follows where the box says so.
            let which = body.read_i32().map_or_else(
                |_| String::new(),
                |species| {
                    let breed = body.read_i32().unwrap();
                    let colour = body.read_string().unwrap().into_owned();
                    body.read_bytes(8).unwrap();
                    format!(": {species} {breed} {colour}")
                },
            );
            format!("box {id} asks for a name{which}")
        }
        9348 => format!("contract {} is to be set", body.read_i32().unwrap()),
        // The question, or its number and the votes, are compared with the emulator's in `octane-server`.
        2665 => format!("asked{}", body.read_string().unwrap()),
        2589 => format!("vote of {}", body.read_i32().unwrap()),
        1066 => "votes are counted".to_owned(),
        1924 => format!("horse {} looks otherwise", body.read_i32().unwrap()),
        9319 | 9322 | 9323 | 9327 | 9335 | 9337 | 9338 | 9346 => of_chest(header, body),
        1454 | 1684 | 1826 | 3664 | 5109 | 9468 => of_looks(header, body),
        other => of_gauges(other, body),
    }
}

/// Packets about how much one sees of furniture and people, and how those shine. It is nothing if all is as usual for
/// somebody who comes in.
fn of_looks(header: u16, body: &mut PacketReader<'_>) -> String {
    let veil = |body: &mut PacketReader<'_>| {
        let hidden = body.read_i32().unwrap();
        let through = if body.read_bool().unwrap() {
            ", clicks go through"
        } else {
            ""
        };
        format!("{hidden}% unseen{through}, {}", body.read_i32().unwrap())
    };
    let glow = |body: &mut PacketReader<'_>| {
        let numbers: [i32; 5] = std::array::from_fn(|_| body.read_i32().unwrap());
        format!("shines {numbers:?}")
    };
    let of = if matches!(header, 1454 | 1684 | 3664) {
        "people"
    } else {
        "furni"
    };
    match header {
        5109 => {
            assert_eq!(body.read_i32().unwrap(), 1);
            body.read_i32().unwrap();
            let seen = (0..body.read_i32().unwrap()).map(|_| {
                let id = body.read_i32().unwrap();
                let wall = if body.read_bool().unwrap() {
                    " (wall)"
                } else {
                    ""
                };
                let opacity = body.read_i32().unwrap();
                let through = if body.read_bool().unwrap() {
                    " through"
                } else {
                    ""
                };
                let [easing, time] = std::array::from_fn(|_| body.read_i32().unwrap());
                format!(" {id}{wall}={opacity}{through} by {easing} in {time}")
            });
            format!("seen:{}", seen.collect::<String>())
        }
        1454 | 1826 => {
            let mut parts = Vec::new();
            for is_glow in [false, true] {
                for _ in 0..body.read_i32().unwrap() {
                    let id = body.read_i32().unwrap();
                    let how = if is_glow { glow(body) } else { veil(body) };
                    parts.push(format!("{id} {how}"));
                }
            }
            if parts.is_empty() {
                return String::new();
            }
            format!("{of} as they look: {}", parts.join("; "))
        }
        _ => {
            let ids: Vec<i32> = (0..body.read_i32().unwrap())
                .map(|_| body.read_i32().unwrap())
                .collect();
            let how = if header == 3664 {
                veil(body)
            } else {
                glow(body)
            };
            format!("{of} {ids:?} {how}")
        }
    }
}

/// Packets about chests.
fn of_chest(header: u16, body: &mut PacketReader<'_>) -> String {
    let which = body.read_i32().unwrap();
    match header {
        9319 => format!("{} lines about {which}", body.read_i32().unwrap()),
        9322 => {
            body.read_bytes(8).unwrap();
            format!("{} pieces in {which}", body.read_i32().unwrap())
        }
        9323 => {
            let out = (0..body.read_i32().unwrap()).map(|_| body.read_i32().unwrap());
            let out: Vec<i32> = out.collect();
            format!("{out:?} out of {which}, {} in", body.read_i32().unwrap())
        }
        9327 => format!("{which} opens"),
        9335 => format!("{which} becomes larger: {}", body.read_i32().unwrap()),
        9337 => format!("{} coins in {which}", body.read_i32().unwrap()),
        9338 => format!("{which} is arranged, alerts: {}", body.read_bool().unwrap()),
        _ => format!("chest refused: {which}"),
    }
}

/// Reads a packet about what variables are, drawn beside whoever has them.
fn of_gauges(header: u16, body: &mut PacketReader<'_>) -> String {
    let long = |body: &mut PacketReader<'_>| {
        let high = i64::from(body.read_i32().unwrap()) << 32;
        high | i64::from(body.read_i32().unwrap().cast_unsigned())
    };
    let skip_notes = |body: &mut PacketReader<'_>| {
        for _ in 0..2 * body.read_i32().unwrap() {
            body.read_string().unwrap();
        }
    };
    let is_known = (9473..=9476).contains(&header);
    assert!(is_known, "a packet the tests do not know: {header}");
    let is_anew = header == 9475 && body.read_bool().unwrap();
    let all = (0..body.read_i32().unwrap()).map(|_| match header {
        9473 => {
            let id = body.read_i32().unwrap();
            // How it looks is held against the emulator elsewhere.
            body.read_bytes(1 + 2 * 4 + 1 + 6 * 4).unwrap();
            let bounds = (long(body), long(body));
            skip_notes(body);
            format!("{id} from {} to {}", bounds.0, bounds.1)
        }
        9474 => body.read_i32().unwrap().to_string(),
        9475 => {
            let name = body.read_string().unwrap().into_owned();
            let first = if body.read_bool().unwrap() {
                "new "
            } else {
                ""
            };
            let _is_somebody = body.read_bool().unwrap();
            let of = body.read_i32().unwrap();
            let number = long(body);
            let bounds = if body.read_bool().unwrap() {
                let (least, most) = (long(body), long(body));
                format!(" from {least} to {most}")
            } else {
                String::new()
            };
            skip_notes(body);
            format!("{first}{name} of {of} is {number}{bounds}")
        }
        _ => body.read_string().unwrap().into_owned(),
    });
    let all = all.collect::<Vec<_>>().join(", ");
    match header {
        9473 => format!("gauges: {all}"),
        9474 => format!("gauges gone: {all}"),
        9475 if is_anew => format!("shown anew: {all}"),
        9475 => format!("shown: {all}"),
        _ => format!("shown no more: {all}"),
    }
}

/// A floor five squares by three, its door in the middle of the left side, facing in.
pub(super) const MODEL: &str = "00000\r\n00000\r\n00000";
pub(super) const DOOR: Position = Position::new(0, 1);

pub(super) fn at(x: u16, y: u16) -> Position {
    Position::new(x, y)
}

/// A room without furniture or bots, and so with nothing to enter in its ledger.
pub(super) fn bare(layout: Layout, settings: Settings) -> Room<Ear> {
    Room::new(
        RoomId::new(1),
        layout,
        settings,
        Arrangement::default(),
        NoLedger,
    )
}

pub(super) fn room_with(settings: Settings) -> Room<Ear> {
    let layout = Layout::parse(MODEL, 0, 1, 2).unwrap();
    bare(layout, settings)
}

/// A room that enters what happens to its bots in a ledger.
pub(super) fn room_with_ledger(settings: Settings) -> (Room<Ear>, Pages) {
    furnished(settings, Arrangement::default())
}

/// A room with furniture in it, that enters what happens to that and its pets in a ledger.
pub(super) fn furnished(settings: Settings, arrangement: Arrangement) -> (Room<Ear>, Pages) {
    numbered(1, settings, arrangement)
}

/// The same with another number.
pub(super) fn numbered(
    id: i32,
    settings: Settings,
    arrangement: Arrangement,
) -> (Room<Ear>, Pages) {
    let pages = Pages::default();
    let room = Room::new(
        RoomId::new(id),
        Layout::parse(MODEL, 0, 1, 2).unwrap(),
        settings,
        arrangement,
        pages.clone(),
    );
    (room, pages)
}

pub(super) fn room() -> Room<Ear> {
    room_with(Settings::default())
}

fn profile(id: i32) -> Profile {
    Profile {
        id,
        name: format!("user {id}"),
        motto: String::new(),
        figure: "hd-180-1".to_owned(),
        gender: Gender::Female,
        backdrop: Backdrop::default(),
        pose: Pose::default(),
        name_style: NameStyle::default(),
        favourite_group: None,
        group_role: GroupRole::None,
        groups: Vec::new(),
        achievement_score: 0,
        badge_rank: None,
        tags: Vec::new(),
    }
}

pub(super) fn arrival<C: Clone>(user: i32, visit: u64, client: &C) -> Arrival<C> {
    Arrival {
        by: None,
        visit: VisitId::new(visit),
        profile: profile(user),
        rights: Rights::None,
        presence: Presence::default(),
        ears: Ears::default(),
        words: Words::default(),
        keys: Keys::default(),
        wired: WiredPass::default(),
        understands: Understanding::default(),
        pocket: Arc::default(),
        headway: octane_game::Headway::default(),
        muted_until: 0,
        silenced_until: 0,
        effect: 0,
        effect_for: 0,
        pace: Pace::Walk,
        welcome: Vec::new(),
        afterword: Vec::new(),
        sent: None,
        poll: None,
        client: client.clone(),
    }
}

/// Lets a user in, as a visit with the same number, and forgets the greeting.
pub(super) fn enter(room: &mut Room<Ear>, user: u8) -> (VisitId, Ear) {
    let ear = Ear::default();
    room.apply(Command::Enter(Box::new(arrival(
        i32::from(user),
        u64::from(user),
        &ear,
    ))));
    ear.take();
    (VisitId::new(u64::from(user)), ear)
}

pub(super) fn tick(room: &mut Room<Ear>) -> Next {
    room.tick(Tick {
        count: 0,
        skipped: 0,
    })
}

/// Walks somebody off the door and lets them arrive, so that the next can come in on free ground.
pub(super) fn settle(room: &mut Room<Ear>, visit: VisitId, to: Position) {
    room.apply(Command::Walk(visit, to));
    for _ in 0..8 {
        tick(room);
    }
}

/// A line as somebody says it who does not care how it looks.
pub(super) fn line(voice: Voice, text: &str) -> Line {
    Line {
        voice,
        text: text.to_owned(),
        emotion: Emotion::None,
        bubble: 0,
        colour: String::new(),
        stirs: None,
    }
}
