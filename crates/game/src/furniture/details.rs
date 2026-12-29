//! Furniture that shows more than a number: a colour, a badge, clothes, names, or a list of settings.
//!
//! All of it is kept in the state of the piece, in a way of its own for each sort. `write()` is how a client is
//! told of it.

use polaris_protocol::{PacketWriter, WriteError};

use super::definition::Definition;
use super::kind::Shown;
use super::packet::length;
use super::parcel::rarity;
use super::promise::Engraving;
use super::wired::SendOff;
use crate::wall_clock::now;

/// What says that a state is made up of names and what each stands for, a list of texts, one text with a
/// number, or a list of numbers.
const NAMED: i32 = 1;
const LISTED: i32 = 2;
const COUNTED: i32 = 3;
const NUMBERED: i32 = 5;

/// What furniture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Details {
    /// The colour behind the room, and whether it is on.
    Toner,
    /// A badge, and who had it since when.
    Badge,
    /// Clothes, for whom they are and what they are called.
    Mannequin,
    /// The clothes of a team, for men and for women.
    Kits,
    /// Clothes that are still packed.
    Clothing,
    /// How rare the plant is that grows from it.
    Rarity,
    /// Who have locked it together, how they looked and when it was.
    Lock,
    /// Its state, and the colour it has been given.
    Colour,
    /// How many votes there are, and whether more can be given.
    Votes,
    /// A picture of the video it plays, which is none yet.
    Video,
    /// How far it has grown, and how long it still has.
    Plant,
    /// Who rents it, if somebody does.
    Tenant,
    /// What somebody has promised to achieve, and what became of it.
    Promise,
    /// Settings with a name each.
    Values(Values),
}

/// Which settings a piece has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Values {
    /// A picture behind the room.
    Advert,
    /// A page the client opens.
    Terminal,
    /// The room it leads to.
    Link,
    /// The effect it gives.
    Effect,
    /// The video it plays.
    Vimeo,
    /// How far around it nobody is heard.
    MuteArea,
    /// How far around it some people may build.
    BuildArea,
    /// The part of the room it hides, and whether it does.
    HiddenArea,
}

/// The settings of what hides a part of the room, in the order they are told.
const HIDDEN_AREA: [&str; 8] = [
    "state",
    "rootX",
    "rootY",
    "width",
    "length",
    "invisibility",
    "wallItems",
    "invert",
];

/// The one setting of what leads to a room.
const LINK: &str = "internalLink";

impl Values {
    /// The settings there are, with what each is until it is set.
    const fn defaults(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Advert => &[
                ("imageUrl", ""),
                ("clickUrl", ""),
                ("offsetX", "0"),
                ("offsetY", "0"),
                ("offsetZ", "0"),
                ("scale", "100"),
            ],
            Self::Terminal => &[(LINK, "habbopages/chat/commands")],
            Self::Link => &[(LINK, "")],
            Self::Effect => &[("effectId", "0")],
            Self::Vimeo => &[("videoId", "0")],
            Self::MuteArea => &[
                ("tilesLeft", "0"),
                ("tilesRight", "0"),
                ("tilesFront", "0"),
                ("tilesBack", "0"),
                ("state", "0"),
            ],
            Self::BuildArea => &[
                ("tilesLeft", "0"),
                ("tilesRight", "0"),
                ("tilesFront", "0"),
                ("tilesBack", "0"),
                ("builders", ""),
            ],
            Self::HiddenArea => &[
                ("state", "0"),
                ("rootX", "0"),
                ("rootY", "0"),
                ("width", "0"),
                ("length", "0"),
                ("invisibility", "0"),
                ("wallItems", "0"),
                ("invert", "0"),
            ],
        }
    }

    /// Whether a setting is one that can be made.
    fn knows(self, name: &str) -> bool {
        self.defaults().iter().any(|(known, _)| *known == name)
            || (self == Self::Advert && name == "alpha")
    }

    /// What there is to say of a piece, from the state it is saved in.
    pub(crate) fn read(self, state: &str) -> Settings {
        let mut settings = Settings::of(self.defaults());
        for part in state.split(';') {
            if let Some((name, value)) = part.split_once('=').filter(|(name, _)| !name.is_empty()) {
                settings.set(name, decoded(value));
            }
        }
        if self == Self::Link {
            let known = settings.get(LINK).and_then(room_in);
            let room = known.or_else(|| room_in(state)).unwrap_or_default();
            settings.set(LINK, room);
        }
        if self == Self::HiddenArea {
            settings.tidy_hidden_area();
        }
        settings
    }

    /// The state a piece comes to have once somebody has set this about it, or `None` when it is not as it should be.
    /// What there is no such setting for is left out. Pictures may come from these hosts, with a comma between
    /// each and the next, or from anywhere if there are none.
    #[must_use]
    pub fn changed(self, state: &str, said: &[(String, String)], hosts: &str) -> Option<String> {
        let mut settings = self.read(state);
        settings.0.retain(|(name, _)| self.knows(name));
        for (name, value) in said.iter().filter(|(name, _)| self.knows(name)) {
            let value = match self {
                Self::Advert => Some(advert(name, value.trim_matches(is_blank), hosts)?),
                Self::Link if matches!(value.trim_matches(is_blank), "" | "0") => {
                    Some(String::new())
                }
                Self::Link => room_in(value),
                Self::Effect => within(value, 100_000),
                Self::MuteArea | Self::BuildArea if name.starts_with("tiles") => {
                    within(value, WIDEST)
                }
                Self::MuteArea => Some(if value == "1" { "1" } else { "0" }.to_owned()),
                Self::Vimeo if is_video(value) => Some(value.clone()),
                Self::Vimeo => {
                    let known = settings.get(name).filter(|known| is_video(known));
                    Some(known.unwrap_or("0").to_owned())
                }
                Self::Terminal | Self::BuildArea | Self::HiddenArea => Some(value.clone()),
            };
            if let Some(value) = value {
                settings.set(name, value);
            }
        }
        if self == Self::HiddenArea {
            settings.tidy_hidden_area();
        }
        Some(settings.saved())
    }
}

impl Definition {
    /// The setting that names a room, if this has one.
    const fn way_out(&self) -> Option<Values> {
        match self.kind.shown {
            Shown::Details(Details::Values(values @ (Values::Terminal | Values::Link))) => {
                Some(values)
            }
            _ => None,
        }
    }

    /// Whether this is something that can name a room to go to.
    pub(crate) const fn can_name_a_room(&self) -> bool {
        self.way_out().is_some()
    }

    /// The room that it names in some state.
    pub(crate) fn room_named(&self, state: &str) -> Option<i32> {
        let link = self.way_out()?.read(state);
        SendOff::room(link.get(LINK)?)
    }
}

/// How far an area may reach to each side.
const WIDEST: i32 = 128;

/// A number from nothing up to this, or `None` for what is no number.
fn within(text: &str, most: i32) -> Option<String> {
    number(text).map(|number| number.clamp(0, most).to_string())
}

/// Whether this can be the number of a video.
fn is_video(text: &str) -> bool {
    (1..=LONGEST_VIDEO).contains(&text.len()) && text.bytes().all(|sign| sign.is_ascii_digit())
}

/// How many figures the number of a video may have.
const LONGEST_VIDEO: usize = 12;

const fn is_blank(sign: char) -> bool {
    sign <= ' '
}

fn number(text: &str) -> Option<i32> {
    text.trim_matches(is_blank).parse().ok()
}

/// The number of the room a link leads to.
fn room_in(link: &str) -> Option<String> {
    let link = link.trim_matches(is_blank);
    let room = link.strip_prefix("navigator/goto/").unwrap_or(link);
    let is_room = !room.starts_with('0') && room.bytes().all(|sign| sign.is_ascii_digit());
    let room: i32 = room.parse().ok().filter(|_| is_room)?;
    Some(room.to_string())
}

/// What a setting of a picture behind the room comes to be, or `None` when it cannot be that.
fn advert(name: &str, value: &str, hosts: &str) -> Option<String> {
    let (least, most) = match name {
        "imageUrl" | "clickUrl" => {
            let is_fine = value.is_empty()
                || host_of(value).is_some_and(|host| name == "clickUrl" || is_allowed(host, hosts));
            return is_fine.then(|| value.to_owned());
        }
        "offsetX" | "offsetY" => (-10_000, 10_000),
        "offsetZ" => (-1_000_000, 1_000_000),
        "scale" => (0, 500),
        _ => (0, 100),
    };
    let number: i32 = if value.is_empty() {
        0
    } else {
        value.parse().ok()?
    };
    Some(number.clamp(least, most).to_string())
}

fn is_allowed(host: &str, hosts: &str) -> bool {
    let host = host.to_lowercase();
    if hosts.trim().is_empty() {
        return true;
    }
    let mut hosts = hosts
        .split(',')
        .map(|allowed| allowed.trim().to_lowercase());
    hosts.any(|allowed| {
        let before = host.strip_suffix(&allowed).filter(|_| !allowed.is_empty());
        before.is_some_and(|before| before.is_empty() || before.ends_with('.'))
    })
}

/// The host in the address of a page, or `None` for what is no such address.
fn host_of(address: &str) -> Option<&str> {
    let (scheme, rest) = address.split_once("://")?;
    let is_web = scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https");
    let is_clean =
        |sign: char| !sign.is_control() && !sign.is_whitespace() && !"\"<>\\^`{|}".contains(sign);
    if !is_web || !rest.chars().all(is_clean) || !has_whole_escapes(rest) {
        return None;
    }
    let (rest, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let (rest, _) = rest.split_once('?').unwrap_or((rest, ""));
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    if fragment.contains('#') || path.contains(['[', ']']) {
        return None;
    }
    let (user, host) = authority.split_once('@').unwrap_or(("", authority));
    if user.contains(['[', ']']) {
        return None;
    }
    let end = if host.starts_with('[') {
        host.find(']')?.checked_add(1)?
    } else {
        host.find(':').unwrap_or(host.len())
    };
    let (host, port) = host.split_at_checked(end)?;
    let port = port.strip_prefix(':').unwrap_or(port);
    let is_port = port.bytes().all(|sign| sign.is_ascii_digit());
    (is_port && is_host(host)).then_some(host)
}

/// Whether this is the name of a host, or an address by numbers.
fn is_host(host: &str) -> bool {
    let within = host.strip_prefix('[').and_then(|h| h.strip_suffix(']'));
    if let Some(within) = within {
        return within.parse::<std::net::Ipv6Addr>().is_ok();
    }
    if host.parse::<std::net::Ipv4Addr>().is_ok() {
        return true;
    }
    let name = host.strip_suffix('.').unwrap_or(host);
    let is_label = |label: &str| {
        let is_sign = |sign: u8| sign.is_ascii_alphanumeric() || sign == b'-';
        !label.is_empty()
            && label.bytes().all(is_sign)
            && !label.starts_with('-')
            && !label.ends_with('-')
    };
    let last = name.rsplit('.').next().unwrap_or_default();
    last.starts_with(|sign: char| sign.is_ascii_alphabetic()) && name.split('.').all(is_label)
}

/// Whether each `%` stands before the two figures of a sign.
fn has_whole_escapes(text: &str) -> bool {
    text.split('%').skip(1).all(|after| {
        let mut signs = after.bytes();
        let mut is_figure = || signs.next().is_some_and(|sign| sign.is_ascii_hexdigit());
        is_figure() && is_figure()
    })
}

/// Settings by name, in the order they were first made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Settings(Vec<(String, String)>, usize);

impl Settings {
    fn of(defaults: &[(&str, &str)]) -> Self {
        let all = defaults.iter();
        let all = all.map(|&(name, value)| (name.to_owned(), value.to_owned()));
        // They come from another map, and in the order of that one.
        let mut settings = Self(all.collect(), 16);
        settings.0 = settings.in_order().into_iter().cloned().collect();
        let wanted = defaults.len().saturating_mul(4).div_ceil(3);
        settings.1 = wanted.checked_next_power_of_two().unwrap_or(16);
        settings
    }

    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        let found = self.0.iter().find(|(known, _)| known == name);
        found.map(|(_, value)| value.as_str())
    }

    fn set(&mut self, name: &str, value: String) {
        if let Some((_, known)) = self.0.iter_mut().find(|(known, _)| known == name) {
            *known = value;
            return;
        }
        self.0.push((name.to_owned(), value));
        // It doubles once more than three quarters of the places are taken.
        while self.0.len().saturating_mul(4) > self.1.saturating_mul(3) {
            self.1 = self.1.saturating_mul(2);
        }
    }

    /// A number among them, or zero if it is none or less than that.
    pub(crate) fn number(&self, name: &str) -> i32 {
        let number = self.get(name).and_then(|value| value.parse().ok());
        number.unwrap_or(0).max(0)
    }

    /// The state it comes to be in once it goes on or off.
    pub(crate) fn switched(mut self) -> String {
        let is_off = self.get("state") == Some("0");
        self.set("state", i32::from(is_off).to_string());
        self.saved()
    }

    /// The state it comes to be in once one of them is something else.
    pub(crate) fn with(mut self, name: &str, value: &str) -> String {
        self.set(name, value.to_owned());
        self.saved()
    }

    /// Makes numbers of what has to be a number in what hides a part of the room.
    fn tidy_hidden_area(&mut self) {
        for name in ["rootX", "rootY", "width", "length"] {
            self.set(name, self.number(name).to_string());
        }
        for name in ["state", "invisibility", "wallItems", "invert"] {
            let value = self.get(name).unwrap_or_default();
            let is_so = value == "1" || value.eq_ignore_ascii_case("true");
            self.set(name, i32::from(is_so).to_string());
        }
    }

    /// The settings in the order the emulator tells them, which is that of its hash map.
    fn in_order(&self) -> Vec<&(String, String)> {
        let mut all: Vec<&(String, String)> = self.0.iter().collect();
        all.sort_by_key(|(name, _)| {
            let hash = name.encode_utf16().fold(0_u32, |hash, unit| {
                hash.wrapping_mul(31).wrapping_add(u32::from(unit))
            });
            let place = usize::try_from(hash ^ (hash >> 16)).unwrap_or(usize::MAX);
            place & self.1.saturating_sub(1)
        });
        all
    }

    /// The state they are saved as.
    fn saved(&self) -> String {
        self.in_order()
            .into_iter()
            .fold(String::new(), |mut saved, (name, value)| {
                saved.push_str(name);
                saved.push('=');
                saved.push_str(&value.replace('%', "%25").replace(';', "%3B"));
                saved.push(';');
                saved
            })
    }
}

fn decoded(value: &str) -> String {
    value.replace("%3B", ";").replace("%25", "%")
}

/// The parts of a text between each of these signs and the next, without empty ones at its end.
fn parts(text: &str, between: char) -> Vec<&str> {
    let mut parts: Vec<&str> = text.split(between).collect();
    while parts.len() > 1 && parts.last().is_some_and(|last| last.is_empty()) {
        parts.pop();
    }
    parts
}

/// The colour behind a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Toner {
    is_on: i32,
    colour: [i32; 3],
}

impl Toner {
    /// What a state says of it, or how it is before anybody has set it.
    pub(crate) fn read(state: &str) -> Self {
        let numbers: Option<Vec<i32>> = parts(state, ':')
            .iter()
            .map(|part| part.parse().ok())
            .collect();
        match numbers.as_deref() {
            Some(&[is_on, hue, saturation, brightness]) => Self {
                is_on,
                colour: [hue, saturation, brightness],
            },
            _ => Self {
                is_on: 0,
                colour: [126; 3],
            },
        }
    }

    /// Its hue, how full it is and how bright.
    pub(crate) const fn colour(self) -> [i32; 3] {
        self.colour
    }

    /// What the emulator takes it for on photos while it is on: red, green and blue.
    ///
    /// It has a library work that out which wants parts from nought to one and gets them from nought to 255. So the hue
    /// is always that of red, and what is too much of one colour runs over into the next.
    pub(crate) fn on_photos(self) -> Option<[u8; 3]> {
        if self.is_on != 1 {
            return None;
        }
        let [_, fullness, brightness] = self.colour;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "it is cut off at the largest number there is"
        )]
        let part = |of: f32| (of * 255.0 + 0.5) as i32;
        #[expect(clippy::cast_precision_loss, reason = "the emulator loses it as well")]
        let (fullness, brightness) = (fullness as f32, brightness as f32);
        let (red, rest) = (part(brightness), part(brightness * (1.0 - fullness)));
        let [_, red, green, blue] =
            (red.wrapping_shl(16) | rest.wrapping_shl(8) | rest).to_be_bytes();
        Some([red, green, blue])
    }

    /// The same, but on if it was off and the other way round.
    pub(crate) fn switched(self) -> Self {
        Self {
            is_on: i32::from(self.is_on == 0),
            ..self
        }
    }

    /// The same in another colour.
    pub(crate) fn tinted(self, colour: [i32; 3]) -> Self {
        Self {
            colour: colour.map(|part| part.rem_euclid(256)),
            ..self
        }
    }

    pub(crate) fn state(self) -> String {
        let [hue, saturation, brightness] = self.colour;
        format!("{}:{hue}:{saturation}:{brightness}", self.is_on)
    }
}

/// What a mannequin wears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Mannequin<'a> {
    /// `m` or `f`, for whom it is.
    pub(crate) gender: &'a str,
    pub(crate) figure: &'a str,
    /// What it is called, unless it has no name yet.
    pub(crate) name: Option<&'a str>,
}

/// What nobody has dressed yet.
const UNDRESSED: Mannequin<'_> = Mannequin {
    gender: "m",
    figure: " ",
    name: Some("My look"),
};

impl<'a> Mannequin<'a> {
    pub(crate) fn read(state: &'a str) -> Self {
        match *parts(state, ':').as_slice() {
            [gender, figure] => Self {
                gender,
                figure,
                name: None,
            },
            [gender, figure, name, ..] => Self {
                gender,
                figure,
                name: Some(name),
            },
            _ => UNDRESSED,
        }
    }

    pub(crate) fn state(self) -> String {
        let name = self.name.unwrap_or_default();
        format!("{}:{}:{name}", self.gender, self.figure)
    }
}

/// How a vote stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Votes {
    is_over: bool,
    count: i32,
}

impl Votes {
    pub(crate) fn read(state: &str) -> Self {
        match *parts(state, ',').as_slice() {
            [is_over, count, ..] => Self {
                is_over: is_over == "1",
                count: number(count).unwrap_or(0).max(0),
            },
            _ => Self {
                is_over: true,
                count: 0,
            },
        }
    }

    /// Whether anybody can still vote.
    pub(crate) const fn is_open(self) -> bool {
        !self.is_over
    }

    /// Whether a sign is a vote, which those with a number are.
    pub(crate) const fn is_vote(sign: u8) -> bool {
        sign <= 10
    }

    /// The same with one more.
    pub(crate) fn with(self, sign: u8) -> Self {
        Self {
            count: self.count.saturating_add(sign.into()),
            ..self
        }
    }

    /// The same once it is closed, or a new one.
    pub(crate) const fn switched(self) -> Self {
        Self {
            is_over: !self.is_over,
            count: if self.is_over { 0 } else { self.count },
        }
    }

    pub(crate) fn state(self) -> String {
        format!("{},{}", i32::from(self.is_over), self.count)
    }
}

/// Whether two people have locked something together already.
pub(crate) fn is_locked(state: &str) -> bool {
    state.contains('\t')
}

/// The colour in a text like `255,0,17`.
fn colour(text: &str) -> Option<[u8; 3]> {
    let is_part = |part: &str| {
        let part = part.trim_matches(|sign: char| sign.is_ascii_whitespace());
        let is_number = part.len() <= 3 && part.bytes().all(|sign| sign.is_ascii_digit());
        part.parse().ok().filter(|_| is_number)
    };
    let parts: Option<Vec<u8>> = text.split(',').map(is_part).collect();
    parts?.try_into().ok()
}

/// The state of something that comes in colours, and the one it is in, from what is written down of it.
#[must_use]
pub fn coloured(state: &str) -> (&str, Option<[u8; 3]>) {
    let (state, colour) = match state.split_once('|') {
        Some((state, text)) => (state, colour(text)),
        None => match colour(state) {
            Some(colour) => ("0", Some(colour)),
            None => (state, None),
        },
    };
    (if state.is_empty() { "0" } else { state }, colour)
}

/// Who rents a space in this state, as clients are told it.
fn tenant(state: &str) -> Option<(&'static str, &str)> {
    let (tenant, _) = state.split_once(':')?;
    (tenant != "0").then_some(("renterId", tenant))
}

/// Writes how many votes there are.
fn count(packet: &mut PacketWriter, votes: Votes, limited: i32) -> Result<(), WriteError> {
    packet.write_i32(COUNTED | limited);
    packet.write_string(if votes.is_over { "0" } else { "1" })?;
    packet.write_i32(votes.count);
    Ok(())
}

/// Where the poster of a video of `YouTube` is.
pub(super) fn poster(video: &str) -> String {
    format!("https://img.youtube.com/vi/{video}/hqdefault.jpg")
}

/// Writes what a piece in this state shows. `limited` is the flag of one of a limited edition, or nothing.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub(super) fn write(
    packet: &mut PacketWriter,
    details: Details,
    state: &str,
    limited: i32,
) -> Result<(), WriteError> {
    let named = |packet: &mut PacketWriter, all: &[(&str, &str)]| {
        packet.write_i32(NAMED | limited);
        packet.write_i32(length(all.len()));
        for (name, value) in all {
            packet.write_string(name)?;
            packet.write_string(value)?;
        }
        Ok(())
    };
    let listed = |packet: &mut PacketWriter, all: &[&str]| {
        packet.write_i32(LISTED | limited);
        packet.write_i32(length(all.len()));
        all.iter().try_for_each(|text| packet.write_string(text))
    };
    match details {
        Details::Toner => {
            let Toner { is_on, colour } = Toner::read(state);
            packet.write_i32(NUMBERED | limited);
            packet.write_i32(4);
            for number in std::iter::once(is_on).chain(colour) {
                packet.write_i32(number);
            }
            Ok(())
        }
        Details::Badge => match *parts(state, '\t').as_slice() {
            [owner, since, badge] => listed(packet, &["0", badge, owner, since]),
            _ => listed(packet, &["0", state, "Unknown User", "Unknown Date"]),
        },
        Details::Mannequin => {
            let mut worn = Mannequin::read(state);
            if worn == UNDRESSED && parts(state, ':').len() < 2 {
                (worn.figure, worn.name) = ("", Some("My Look"));
            }
            let gender = worn.gender.to_lowercase();
            let name = worn.name.unwrap_or_default();
            let all = [
                ("GENDER", gender.as_str()),
                ("FIGURE", worn.figure),
                ("OUTFIT_NAME", name),
            ];
            named(packet, &all)
        }
        Details::Clothing => listed(packet, &[""]),
        Details::Rarity => {
            let rarity = rarity(state).unwrap_or(0).to_string();
            named(packet, &[("rarity", &rarity)])
        }
        Details::Lock => match *parts(state, '\t').as_slice() {
            [_, one, other, look, other_look, since] => {
                listed(packet, &["1", one, other, look, other_look, since])
            }
            _ => listed(packet, &["0", "", "", "", "", ""]),
        },
        Details::Promise => {
            let promise = Engraving::read(state).at(now());
            let outcome = promise.outcome.to_string();
            let Engraving {
                badge, owner, date, ..
            } = &promise;
            listed(packet, &[&outcome, badge, owner, date])
        }
        Details::Colour => {
            let (state, colour) = coloured(state);
            let colour = colour.map(|colour| colour.map(|part| part.to_string()));
            match &colour {
                Some([red, green, blue]) => named(
                    packet,
                    &[("state", state), ("r", red), ("g", green), ("b", blue)],
                ),
                None => named(packet, &[("state", state)]),
            }
        }
        Details::Kits => {
            let kits = Kits::read(state);
            packet.write_i32(limited);
            packet.write_string(&format!("{},{}", kits.men, kits.women))
        }
        Details::Votes => count(packet, Votes::read(state), limited),
        // In a room it says how long it has, which is not in its state.
        Details::Plant => {
            packet.write_i32(limited);
            packet.write_string(state)
        }
        Details::Tenant => named(packet, tenant(state).as_slice()),
        Details::Video => named(packet, &[("THUMBNAIL_URL", state)]),
        Details::Values(Values::HiddenArea) => {
            let settings = Values::HiddenArea.read(state);
            packet.write_i32(NUMBERED | limited);
            packet.write_i32(length(HIDDEN_AREA.len()));
            for name in HIDDEN_AREA {
                packet.write_i32(settings.number(name));
            }
            Ok(())
        }
        Details::Values(values) => {
            let settings = values.read(state);
            let all = settings.in_order().into_iter();
            let all: Vec<(&str, &str)> = all.map(|(name, value)| (&**name, &**value)).collect();
            named(packet, &all)
        }
    }
}

/// The clothes of a team.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Kits<'a> {
    /// What men wear.
    pub(crate) men: &'a str,
    /// What women wear.
    pub(crate) women: &'a str,
}

impl<'a> Kits<'a> {
    pub(crate) fn read(state: &'a str) -> Self {
        let mut kits = state.split(';');
        Self {
            men: kits.next().unwrap_or_default(),
            women: kits.next().unwrap_or_default(),
        }
    }

    /// The state with one of the two.
    pub(crate) fn state(self) -> String {
        format!("{};{}", self.men, self.women)
    }
}

/// The parts of a figure that go with a kit, and those of somebody's own that stay.
const KIT: [&str; 7] = ["ca", "cc", "ch", "cp", "lg", "sh", "wa"];
const OWN: [&str; 6] = ["ea", "fa", "ha", "hd", "he", "hr"];

/// The parts of a figure that are one of these, in the order the emulator has them, which is that of a hash map.
fn parts_of(figure: &str, which: &[&str]) -> Vec<String> {
    /// How many parts there are room for in the beginning. It is twice as much once three quarters are taken.
    const ROOM: u32 = 16;
    let mut parts: Vec<(&str, &str)> = Vec::new();
    for part in figure.split('.') {
        let (sort, rest) = part.split_once('-').unwrap_or((part, ""));
        match parts.iter_mut().find(|(known, _)| *known == sort) {
            Some((_, known)) => *known = rest,
            None => parts.push((sort, rest)),
        }
    }
    let mut room = ROOM;
    while u32::try_from(parts.len()).unwrap_or(u32::MAX) > room - room.div_euclid(4) {
        room = room.saturating_mul(2);
    }
    parts.sort_by_key(|(sort, _)| {
        let hash = sort.encode_utf16().fold(0_u32, |hash, letter| {
            hash.wrapping_mul(31).wrapping_add(u32::from(letter))
        });
        (hash ^ (hash >> 16)).rem_euclid(room)
    });
    let parts = parts.into_iter().filter(|(sort, _)| which.contains(sort));
    parts.map(|(sort, rest)| format!("{sort}-{rest}")).collect()
}

/// What somebody looks like in a kit: they have their own head, and nothing on but what the kit has.
pub(crate) fn kitted(figure: &str, kit: &str) -> String {
    let mut parts = parts_of(figure, &OWN);
    parts.extend(parts_of(kit, &KIT));
    parts.join(".")
}

/// What somebody looks like in a kit who keeps on what it has nothing in place of. `None` when there is nothing in it.
pub(crate) fn kitted_over(figure: &str, kit: &str) -> Option<String> {
    fn sort(part: &str) -> &str {
        part.split('-').next().unwrap_or_default()
    }
    let mut worn: Vec<&str> = Vec::new();
    for part in kit.split('.').filter(|part| KIT.contains(&sort(part))) {
        if worn.iter().all(|known| sort(known) != sort(part)) {
            worn.push(part);
        }
    }
    if worn.is_empty() {
        return None;
    }
    let is_kept =
        |part: &&str| !part.is_empty() && worn.iter().all(|taken| sort(taken) != sort(part));
    let mut look: Vec<&str> = figure.split('.').filter(is_kept).collect();
    look.extend(&worn);
    Some(look.join("."))
}

/// What belongs to somebody's head, which a mannequin neither has nor gives.
const HEAD: [&str; 6] = ["hd", "hr", "he", "ea", "ha", "fa"];

/// What somebody looks like in the clothes of a mannequin: what they wear of what it does not have, with all that it
/// has. `None` when it wears nothing.
#[must_use]
pub fn dressed(figure: &str, clothes: &str) -> Option<String> {
    /// What nobody keeps on.
    const CLOTHES: [&str; 6] = ["ca", "cc", "ch", "lg", "sh", "wa"];
    let sort = |part: &str| part.split('-').next().unwrap_or_default().to_owned();
    let mut worn: Vec<(String, &str)> = Vec::new();
    for part in clothes.split('.').filter(|part| !part.trim().is_empty()) {
        let sort = sort(part);
        if HEAD.contains(&sort.as_str()) {
            continue;
        }
        match worn.iter_mut().find(|(known, _)| *known == sort) {
            Some((_, known)) => *known = part,
            None => worn.push((sort, part)),
        }
    }
    if worn.is_empty() {
        return None;
    }
    let is_kept = |part: &&str| {
        let sort = sort(part);
        !part.is_empty()
            && !CLOTHES.contains(&sort.as_str())
            && worn.iter().all(|(taken, _)| *taken != sort)
    };
    let kept = figure.split('.').filter(is_kept);
    let all: Vec<&str> = kept.chain(worn.iter().map(|(_, part)| *part)).collect();
    Some(all.join("."))
}

/// The clothes of somebody, without what belongs to their head.
pub(crate) fn clothes_of(figure: &str) -> String {
    let sort = |part: &&str| part.split('-').next().unwrap_or_default().to_owned();
    let is_clothing = |part: &&str| !part.trim().is_empty() && !HEAD.contains(&sort(part).as_str());
    figure
        .split('.')
        .filter(is_clothing)
        .collect::<Vec<_>>()
        .join(".")
}

#[cfg(test)]
mod tests {
    use super::{
        Kits, Mannequin, Toner, Values, Votes, clothes_of, dressed, host_of, kitted, kitted_over,
    };

    /// The colours are those of the emulator's own library.
    #[test]
    fn the_colour_behind_a_photo_runs_over() {
        for (fullness, brightness, colour) in [
            (126, 126, [0xf7, 0xb7, 0x87]),
            (1, 0, [0; 3]),
            (0, 1, [0xff; 3]),
            (200, 1, [0xff, 0xf9, 0xc8]),
            (255, 255, [0xfb, 0xfb, 0x02]),
            (7, 200, [0xff, 0xf5, 0xb1]),
        ] {
            let toner = Toner::read(&format!("1:9:{fullness}:{brightness}"));
            assert_eq!(toner.on_photos(), Some(colour), "{fullness} {brightness}");
        }
        assert_eq!(Toner::read("0:1:1:1").on_photos(), None);
        assert_eq!(Toner::read("").on_photos(), None);
    }

    #[test]
    fn a_kit_takes_the_place_of_all_that_somebody_wears_or_of_what_it_has() {
        let look = "hr-1-2.hd-3-4.ch-5-6.lg-7-8.ha-1";
        let kit = Kits::read("ch-9-9.hd-9-9.sh-8;lg-1").men;
        // The order is that of the hash map the emulator puts the parts in.
        assert_eq!(kitted(look, kit), "ha-1.hr-1-2.hd-3-4.ch-9-9.sh-8");
        let all = "hd-180-1.hr-100-61.he-1.ea-2.fa-3.ha-4.ch-1.ca-1.cc-1.cp-1.lg-1.wa-1.sh-1";
        assert_eq!(
            kitted(all, "sh-1.wa-2.lg-3.cp-4.cc-5.ca-6.ch-7"),
            "hr-100-61.ha-4.fa-3.hd-180-1.ea-2.he-1.cc-5.sh-1.ch-7.wa-2.lg-3.cp-4.ca-6"
        );
        assert_eq!(
            kitted(
                "fa-3.ha-4.hr-1.he-1.ea-2.hd",
                "ca-6.cp-4.ch-7.cc-5.sh-1.lg-3.wa-2.zz-1.ab-1.hd-1.hr-1.he-1.ea-1.fa-1.ha-1"
            ),
            "ha-4.hr-1.fa-3.ea-2.hd-.he-1.cc-5.ch-7.wa-2.cp-4.sh-1.lg-3.ca-6"
        );
        assert_eq!(kitted("hd-180-1.hd-9", ""), "hd-9");
        let over = kitted_over(look, kit);
        assert_eq!(
            over.as_deref(),
            Some("hr-1-2.hd-3-4.lg-7-8.ha-1.ch-9-9.sh-8")
        );
        assert_eq!(kitted_over(look, "hd-1"), None);
        assert_eq!(Kits::read("a").state(), "a;");
    }

    #[test]
    fn a_mannequin_dresses_somebody_and_leaves_their_head() {
        let look = "hr-1-2.hd-3-4.ch-5-6.lg-7-8";
        assert_eq!(clothes_of(look), "ch-5-6.lg-7-8");
        assert_eq!(clothes_of("hr-1..ch-210-ha.fa-3"), "ch-210-ha");
        let worn = dressed(look, "ch-9-9.ha-1-1.hd-9-9.ch-8-8.hr-7-7");
        assert_eq!(worn.as_deref(), Some("hr-1-2.hd-3-4.ch-8-8"));
        assert_eq!(dressed(look, " "), None);
        assert_eq!(dressed(look, "hr-7-7.ea-1"), None, "it wears nothing");
        let kept = Mannequin::read("f:ch-1-1:a");
        assert_eq!((kept.gender, kept.name), ("f", Some("a")));
        assert_eq!(Mannequin::read("0").name, Some("My look"));
    }

    #[test]
    fn a_toner_is_switched_and_tinted() {
        let toner = Toner::read("0").switched();
        assert_eq!(toner.state(), "1:126:126:126");
        assert_eq!(toner.tinted([-1, 256, 300]).state(), "1:255:0:44");
        assert_eq!(Toner::read("0:1:2:x").state(), "0:126:126:126");
    }

    #[test]
    fn a_new_vote_begins_with_none() {
        let votes = Votes::read("0,7");
        assert_eq!(votes.switched().state(), "1,7");
        assert_eq!(votes.switched().switched().state(), "0,0");
        assert_eq!(Votes::read("0").state(), "1,0");
    }

    #[test]
    fn a_picture_has_to_be_somewhere_and_where_it_may() {
        for (address, host) in [
            ("https://a.b.com/x?y=1#z", Some("a.b.com")),
            ("HTTP://a:80", Some("a")),
            ("http://127.0.0.1/", Some("127.0.0.1")),
            ("http://me@a.nl/%20", Some("a.nl")),
            ("ftp://a.nl", None),
            ("http:///x", None),
            ("http://a_b.nl", None),
            ("http://a.nl/ x", None),
            ("http://a.nl/%2", None),
            ("http://a.123", None),
            ("http://[::1]:8/", Some("[::1]")),
            ("http://x@y@z.nl", None),
            ("javascript:alert(1)", None),
        ] {
            assert_eq!(host_of(address), host, "{address}");
        }
        let set = |name: &str, value: &str| {
            let said = [(name.to_owned(), value.to_owned())];
            Values::Advert.changed("0", &said, "b.com, c.nl")
        };
        assert!(set("imageUrl", "http://a.b.com/x;1").is_some_and(|s| s.contains("x%3B1;")));
        assert_eq!(set("imageUrl", "http://ab.com/"), None);
        assert!(set("clickUrl", "http://ab.com/").is_some());
        assert!(set("offsetX", "-99999").is_some_and(|state| state.contains("offsetX=-10000;")));
        assert_eq!(set("scale", "much"), None);
        assert!(set("hidden", "1").is_some_and(|state| !state.contains("hidden")));
    }

    #[test]
    fn a_link_leads_to_a_room() {
        let set = |value: &str| {
            let said = [("internalLink".to_owned(), value.to_owned())];
            Values::Link.changed("5", &said, "")
        };
        assert_eq!(set("navigator/goto/7").as_deref(), Some("internalLink=7;"));
        assert_eq!(set("0").as_deref(), Some("internalLink=;"));
        assert_eq!(set("elsewhere").as_deref(), Some("internalLink=5;"));
    }
}
