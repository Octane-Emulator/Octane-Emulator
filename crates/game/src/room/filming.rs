//! A room that is being filmed: people outside the hotel watch it on a website.
//!
//! They see what a guest who comes in would, and are nobody themselves. What people say reaches them in words that
//! nobody can read, and what is whispered does not.

use std::borrow::Cow;
use std::fmt;

use polaris_protocol::{Packet, PacketReader, PacketWriter, WriteError};

use super::packet::{self, SHOUT, TALK, WHISPER};
use super::pet::packet as pet_packet;
use super::visitor::Client;
use super::{Room, guise};
use crate::furniture::Rule;
use crate::furniture::packet as furniture_packet;

/// The longest line of made-up words.
const LONGEST: usize = 100;
/// The longest word in it, about.
const LONGEST_WORD: usize = 12;

/// What the words are made of.
const SYLLABLES: [&str; 30] = [
    "sul", "dag", "nib", "wab", "zib", "fre", "boo", "lub", "vad", "ish", "glo", "mur", "pla",
    "noo", "zor", "kee", "ba", "ro", "shu", "wee", "dib", "gor", "tik", "oom", "fla", "ze", "nu",
    "bop", "yay", "mib",
];

/// Whoever watches a room without being in it.
pub struct Lens {
    /// What they are known by.
    pub id: u64,
    /// How they are told something.
    pub show: Box<dyn Fn(&Packet) + Send>,
}

impl fmt::Debug for Lens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Lens").field(&self.id).finish()
    }
}

/// What is asked of a room about being filmed.
#[derive(Debug)]
pub enum Filming {
    /// It is filmed from now on, and stays open even if nobody is in it. Or it is not any more, and nobody watches.
    Goes(bool),
    /// Somebody begins to watch, and is shown what is in it, with these in between.
    Begin(Lens, Vec<Packet>),
    /// Those who watch are shown this as well.
    Show(Packet),
    /// Somebody watches no more.
    End(u64),
}

/// Whether the room is filmed, and who watches.
#[derive(Debug, Default)]
pub(super) struct Film {
    is_on: bool,
    lenses: Vec<Lens>,
}

impl Film {
    pub(super) const fn is_on(&self) -> bool {
        self.is_on
    }
}

/// A line of made-up words that is about as long as this one, and always the same for the same.
#[must_use]
pub fn gibberish(text: &str) -> String {
    let line = text.trim_matches(is_blank);
    let mut out = String::new();
    // As Java takes the number of a text.
    let hash = line.encode_utf16().fold(0_i32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(i32::from(unit))
    });
    let mut seed = i64::from(hash).wrapping_mul(0x9E37_79B9_7F4A_7C15_u64.cast_signed());
    for word in line.split(is_gap) {
        let letters = word.chars().filter(|sign| is_letter(*sign)).count();
        if letters == 0 {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        let start = out.len();
        while out.len().saturating_sub(start) < letters.min(LONGEST_WORD) {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let number = (seed.cast_unsigned() >> 33) % 30;
            let syllable = usize::try_from(number).ok();
            out.push_str(syllable.and_then(|at| SYLLABLES.get(at)).unwrap_or(&""));
        }
        if out.len() >= LONGEST {
            break;
        }
    }
    if out.is_empty() {
        out.push_str("...");
    }
    // There are only plain letters in it.
    out.truncate(LONGEST.saturating_sub(1));
    out.extend(
        line.chars()
            .next_back()
            .filter(|sign| "?!.".contains(*sign)),
    );
    out
}

/// What Java's `strip` takes for blank.
fn is_blank(sign: char) -> bool {
    match sign {
        '\u{a0}' | '\u{2007}' | '\u{202f}' | '\u{85}' => false,
        '\u{1c}'..='\u{1f}' => true,
        sign => sign.is_whitespace(),
    }
}

/// What parts words in Java's `\s`.
const fn is_gap(sign: char) -> bool {
    matches!(sign, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}

fn is_letter(sign: char) -> bool {
    sign.is_alphanumeric()
}

/// What those who watch get of a packet: the same, unless somebody says something in it. Nothing if that is whispered.
#[must_use]
pub fn seen_from_outside(packet: &Packet) -> Option<Cow<'_, Packet>> {
    let header = packet.header();
    if header == WHISPER {
        return None;
    }
    if header != TALK && header != SHOUT {
        return Some(Cow::Borrowed(packet));
    }
    scrambled(packet).map(Cow::Owned)
}

fn scrambled(packet: &Packet) -> Option<Packet> {
    // Its length and its header go before what is in it.
    let mut body = PacketReader::new(packet.frame().get(6..)?);
    let unit = body.read_i32().ok()?;
    let said = gibberish(&body.read_string().ok()?);
    let how = [
        body.read_i32().ok()?,
        body.read_i32().ok()?,
        body.read_i32().ok()?,
    ];
    let colour = body.read_string().ok()?;
    body.read_i32().ok()?;
    let mut copy = PacketWriter::with_capacity(packet.header(), packet.frame().len());
    copy.write_i32(unit);
    copy.write_string(&said).ok()?;
    for number in how {
        copy.write_i32(number);
    }
    copy.write_string(&colour).ok()?;
    copy.write_i32(i32::try_from(said.len()).ok()?);
    copy.write_raw(body.peek_rest());
    Packet::seal(copy).ok()
}

impl<C: Client> Room<C> {
    /// Something is asked about being filmed.
    pub(super) fn be_filmed(&mut self, what: Filming) {
        match what {
            Filming::Goes(is_on) => {
                self.film = Film {
                    is_on,
                    lenses: std::mem::take(&mut self.film.lenses),
                };
                self.empty_cycles = 0;
                if !is_on {
                    self.film.lenses.clear();
                }
            }
            Filming::Begin(lens, panes) => {
                for packet in self.scene(panes) {
                    if let Some(packet) = self.sound(packet) {
                        (lens.show)(&packet);
                    }
                }
                self.film.lenses.push(lens);
            }
            Filming::Show(packet) => self.show_outside(&packet),
            Filming::End(id) => self.film.lenses.retain(|lens| lens.id != id),
        }
    }

    /// Shows a packet to those who watch.
    pub(super) fn show_outside(&self, packet: &Packet) {
        if self.film.lenses.is_empty() {
            return;
        }
        if let Some(packet) = seen_from_outside(packet) {
            for lens in &self.film.lenses {
                (lens.show)(&packet);
            }
        }
    }

    /// The room with everybody and everything in it, in the order the emulator tells it.
    fn scene(&mut self, panes: Vec<Packet>) -> Vec<Result<Packet, WriteError>> {
        let now = self.wired.seen();
        let layout = &self.ground.layout;
        let mut packets = vec![
            packet::height_map(layout, self.settings.tells),
            packet::floor_model(layout, self.settings.wall_height),
        ];

        let seen = |guise: &guise::Guise| !guise.is_unseen;
        let people = self.visitors.iter().filter(|v| seen(&v.guise));
        packets.push(packet::users(
            people
                .map(|v| (&v.profile, &v.unit, v.by))
                .collect::<Vec<_>>(),
        ));
        let people = self.visitors.iter_mut().filter(|v| seen(&v.guise));
        let records: Vec<_> = people.filter_map(|v| v.unit.report(now)).collect();
        packets.push(packet::user_status(&records));

        packets.push(packet::bots(
            self.residents.iter().map(|r| (&r.bot, &r.unit)),
        ));
        for resident in &mut self.residents {
            packets.extend(resident.bearing.dances(resident.unit.id()));
            packets.extend(
                resident
                    .unit
                    .report(now)
                    .map(|one| packet::user_status(&[one])),
            );
        }

        packets.extend(panes.into_iter().map(Ok));
        let arrangement = &self.ground.arrangement;
        packets.push(furniture_packet::wall_items(arrangement.wall_items()));
        let hides_wired = self.settings.wired.hides_boxes || arrangement.rules(Rule::HiddenWired);
        let floor = arrangement.floor_items();
        let floor: Vec<_> = floor
            .filter(|item| !hides_wired || !guise::is_wired(item))
            .collect();
        match furniture_packet::floor_items(floor.into_iter()) {
            Ok(floor) => packets.extend(floor.into_iter().map(Ok)),
            Err(error) => packets.push(Err(error)),
        }
        packets.push(self.unseen());
        packets.push(packet::hands_are_tied(
            self.id.get(),
            self.rules(Rule::HandItems),
        ));

        if !self.companions.is_empty() {
            let pets = self.companions.iter();
            packets.push(pet_packet::pets(pets.map(|c| (&c.pet, &c.unit))));
            let pets = self.companions.iter_mut();
            let records = pets.filter_map(|c| c.unit.report(now));
            packets.extend(records.map(|one| packet::user_status(&[one])));
        }
        for visitor in self.visitors.iter().filter(|v| seen(&v.guise)) {
            let unit = visitor.unit.id();
            packets.extend(visitor.bearing.describe(unit));
            packets.extend(
                visitor
                    .idleness
                    .is_asleep()
                    .then(|| packet::user_idle(unit, true)),
            );
        }
        packets
    }
}
