//! The jukebox of a room, and the discs in it.
//!
//! A room has one jukebox that plays, however many stand in it. The discs in it are out of everybody's hands, and the
//! room keeps them. When the jukebox is taken away they stay in it.

mod packet;

use std::collections::BTreeSet;

use super::Room;
use super::feat::Step;
use super::ledger::Entry;
use super::visitor::{Client, VisitId};
use super::wired::clock::PULSE;
use crate::furniture::placing::Refusal;
use crate::furniture::wired::SoundPack;
use crate::furniture::{Item, ItemId, Nature};

/// The states of a jukebox.
const SILENT: &str = "0";
const PLAYS: &str = "1";

/// The jukebox that holds more discs than others.
const LARGE: &str = "jukebox_big";

/// What a client says that only wants a jukebox to play or to stop.
const TOGGLE: i32 = -2;

/// What a hotel has settled about jukeboxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicRules {
    /// How many discs there are in one, at most.
    pub holds: usize,
    /// How many there are in a large one.
    pub large_holds: usize,
    /// Whether only the owner of a jukebox puts discs in and takes them out, and not everybody with rights.
    pub is_for_owner: bool,
}

impl Default for MusicRules {
    fn default() -> Self {
        Self {
            holds: 10,
            large_holds: 20,
            is_for_owner: false,
        }
    }
}

/// A disc with a song on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Disc {
    /// The disc.
    pub item: Item,
    /// The number of the song.
    pub song: i32,
    /// How many seconds it lasts.
    pub lasts: i32,
    /// The packs its sounds are of.
    pub packs: BTreeSet<SoundPack>,
}

/// The jukebox of a room that opens.
#[derive(Debug, Clone, PartialEq)]
pub struct Jukebox {
    /// Which of the furniture in the room it is.
    pub item: ItemId,
    /// The discs in it.
    pub discs: Vec<Disc>,
    /// The disc that played when the room closed, and how far it was, in milliseconds. If that is not in it any more
    /// the first one plays.
    pub played: Option<(ItemId, u32)>,
}

/// What somebody wants of the jukebox of a room.
#[derive(Debug, Clone, PartialEq)]
pub enum MusicOrder {
    /// To know what plays.
    AskSong,
    /// To know which discs are in it.
    AskDiscs,
    /// To put a disc in it.
    Insert(Box<Disc>),
    /// To take out the disc at this place.
    Eject(i32),
}

/// The disc that plays.
#[derive(Debug, Clone, Copy)]
struct Playing {
    place: usize,
    /// The pulse it would have begun at.
    since: i64,
}

/// The music in a room.
#[derive(Debug, Default)]
pub(super) struct Music {
    jukebox: Option<ItemId>,
    discs: Vec<Disc>,
    playing: Option<Playing>,
    /// Who had it play, and when, in seconds.
    begun: Option<(i32, i32)>,
    /// It is not known yet which discs are in it.
    is_loading: bool,
    /// It has taken over from another, so that everybody is told what is in it.
    has_taken_over: bool,
}

fn number(place: usize) -> i32 {
    i32::try_from(place).unwrap_or(i32::MAX)
}

fn is_jukebox(item: &Item) -> bool {
    item.definition.kind.nature == Nature::Jukebox
}

impl Music {
    /// Whether any song in it has sounds of a pack.
    pub(super) fn has_sounds_of(&self, pack: SoundPack) -> bool {
        self.discs.iter().any(|disc| disc.packs.contains(&pack))
    }

    /// The packs that all songs in it have sounds of.
    pub(super) fn packs(&self) -> BTreeSet<SoundPack> {
        let packs = self.discs.iter().flat_map(|disc| &disc.packs);
        packs.copied().collect()
    }

    /// The place after this one, or this one if there are no discs.
    fn after(&self, place: usize) -> usize {
        let next = place.saturating_add(1);
        next.checked_rem(self.discs.len()).unwrap_or(place)
    }

    fn elapsed(playing: Playing, now: u64) -> i32 {
        let now = i64::try_from(now).unwrap_or(i64::MAX);
        let pulses = now.saturating_sub(playing.since).max(0);
        i32::try_from(pulses.saturating_mul(PULSE.into())).unwrap_or(i32::MAX)
    }

    fn told(&self, now: u64) -> Option<packet::Playing> {
        let playing = self.playing?;
        let next = self.after(playing.place);
        Some(packet::Playing {
            song: (self.discs.get(playing.place)?.song, number(playing.place)),
            next: (self.discs.get(next)?.song, number(next)),
            at: Self::elapsed(playing, now),
        })
    }
}

impl<C: Client> Room<C> {
    /// The room with this jukebox playing, if it is one of its own.
    #[must_use]
    pub fn with_music(mut self, jukebox: Option<Jukebox>) -> Self {
        // One may have been playing when the hotel stopped.
        let floor = self.ground.arrangement.floor_items();
        let boxes = floor.filter(|item| is_jukebox(&item.item));
        let boxes: Vec<ItemId> = boxes.map(|item| item.item.id).collect();
        for id in boxes {
            self.ground.arrangement.set_state(id, SILENT.to_owned());
        }
        let Some(jukebox) = jukebox else {
            return self;
        };
        if !self
            .ground
            .arrangement
            .item(jukebox.item)
            .is_some_and(is_jukebox)
        {
            return self;
        }
        self.music.jukebox = Some(jukebox.item);
        self.music.discs = jukebox.discs;
        if let Some((disc, at)) = jukebox.played.filter(|_| !self.music.discs.is_empty()) {
            let place = self.music.discs.iter().position(|d| d.item.id == disc);
            self.play(place.unwrap_or(0), if place.is_some() { at } else { 0 });
        }
        self
    }

    /// Somebody wants something of the jukebox.
    pub(super) fn order_music(&mut self, visit: VisitId, order: MusicOrder) {
        match order {
            MusicOrder::AskSong => {
                self.tell_one(visit, packet::now_playing(self.now_playing()));
            }
            MusicOrder::AskDiscs => self.tell_one(visit, packet::discs(&self.music.discs)),
            MusicOrder::Insert(disc) => {
                let id = disc.item.id;
                if !self.insert(visit, *disc) {
                    self.ledger.enter(Entry::Refused(visit, id));
                }
            }
            MusicOrder::Eject(place) => self.eject(visit, place),
        }
    }

    /// Which discs are in a jukebox that has come into the room.
    pub(super) fn load_discs(&mut self, jukebox: ItemId, discs: Vec<Disc>) {
        if self.music.jukebox != Some(jukebox) || !self.music.is_loading {
            return;
        }
        self.music.is_loading = false;
        self.music.discs = discs;
        if std::mem::take(&mut self.music.has_taken_over) {
            self.tell(packet::discs(&self.music.discs));
        }
    }

    fn now_playing(&self) -> Option<packet::Playing> {
        self.music.told(self.wired.now())
    }

    /// Whether somebody may put discs in and take them out.
    fn may_change_discs(&self, visit: VisitId) -> bool {
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let jukebox = self.music.jukebox;
        let owner = jukebox.and_then(|id| Some(self.ground.arrangement.item(id)?.owner.id));
        self.check_rights(visit).is_ok()
            && (!self.settings.music.is_for_owner || owner.is_none() || owner == user)
    }

    /// Whether the disc is in the jukebox now.
    fn insert(&mut self, visit: VisitId, disc: Disc) -> bool {
        let jukebox = self.music.jukebox;
        let jukebox = jukebox.and_then(|id| self.ground.arrangement.item(id));
        let Some(jukebox) = jukebox else {
            return false;
        };
        if self.music.is_loading || !self.may_change_discs(visit) {
            return false;
        }
        let rules = self.settings.music;
        let holds = if jukebox.definition.name == LARGE {
            rules.large_holds
        } else {
            rules.holds
        };
        let (jukebox, id) = (jukebox.id, disc.item.id);
        if self.music.discs.len() >= holds {
            self.tell_one(visit, packet::full());
            return false;
        }
        self.music.discs.push(disc);
        self.tell(packet::discs(&self.music.discs));
        self.ledger.enter(Entry::DiscIn(visit, jukebox, id));
        true
    }

    fn eject(&mut self, visit: VisitId, place: i32) {
        let place = usize::try_from(place).ok();
        let place = place.filter(|&place| place < self.music.discs.len());
        let (Some(place), Some(jukebox)) = (place, self.music.jukebox) else {
            return;
        };
        if !self.may_change_discs(visit) {
            return;
        }
        let disc = self.music.discs.remove(place);
        let mut is_moved = false;
        if let Some(playing) = &mut self.music.playing {
            if playing.place == place {
                self.play(place, 0);
            } else if place < playing.place {
                playing.place = playing.place.saturating_sub(1);
                is_moved = true;
            }
        }
        self.tell(packet::discs(&self.music.discs));
        if is_moved {
            self.tell(packet::now_playing(self.now_playing()));
        }
        self.ledger
            .enter(Entry::DiscOut(jukebox, Box::new(disc.item)));
    }

    /// Somebody uses a jukebox: it stops, or plays from this place on.
    pub(super) fn use_jukebox(&mut self, visit: VisitId, id: ItemId, place: i32) {
        if place < 0 && place != TOGGLE {
            return;
        }
        let owner = self
            .ground
            .arrangement
            .item(id)
            .map(|item| (item.owner.id, item.definition.states));
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let (Some((owner, states)), Some(user)) = (owner, user) else {
            return;
        };
        if states > 1 {
            self.notice_change(visit, id);
        }
        if (self.check_rights(visit).is_err() && owner != user) || self.music.jukebox.is_none() {
            return;
        }
        let place = usize::try_from(place).unwrap_or(0);
        if self.music.playing.is_some() {
            self.stop_music();
        } else if place < self.music.discs.len() {
            self.play(place, 0);
            self.music.begun = Some((user, self.wired.seconds()));
        }
    }

    /// Wired has the jukebox play the disc at a place from its beginning, whatever it plays. Whoever had it play before still
    /// has.
    pub(super) fn play_by_wired(&mut self, place: u32) {
        if self.music.jukebox.is_some() && !self.music.discs.is_empty() {
            self.play(usize::try_from(place).unwrap_or(usize::MAX), 0);
        }
    }

    /// It has it stop.
    pub(super) fn stop_music_by_wired(&mut self) {
        if self.music.playing.is_some() {
            self.stop_music();
        }
    }

    /// Has the jukebox play the disc at a place, or the first ones again if there are not as many, from so many
    /// milliseconds on.
    fn play(&mut self, place: usize, at: u32) {
        let Some(place) = place.checked_rem(self.music.discs.len()) else {
            self.stop_music();
            return;
        };
        if self.music.playing.is_none() {
            self.light_jukebox(PLAYS);
        }
        let now = i64::try_from(self.wired.now()).unwrap_or(i64::MAX);
        let before = i64::from(at.div_euclid(PULSE));
        self.music.playing = Some(Playing {
            place,
            since: now.saturating_sub(before),
        });
        self.tell(packet::now_playing(self.now_playing()));
    }

    fn stop_music(&mut self) {
        self.music.playing = None;
        if let Some((user, since)) = self.music.begun.take() {
            let minutes = self.wired.seconds().saturating_sub(since).div_euclid(60);
            self.feat(user, "MusicPlayer", Step::By(minutes));
        }
        self.light_jukebox(SILENT);
        self.tell(packet::now_playing(None));
    }

    fn light_jukebox(&mut self, state: &str) {
        if let Some(id) = self.music.jukebox {
            self.ground.arrangement.set_state(id, state.to_owned());
            self.show_anew(id);
        }
    }

    /// Goes on to the next disc when one is over.
    pub(super) fn run_music(&mut self) {
        let Some(playing) = self.music.playing else {
            return;
        };
        let disc = self.music.discs.get(playing.place);
        let lasts = disc.map_or(0, |disc| disc.lasts.saturating_mul(1000));
        if Music::elapsed(playing, self.wired.now()) >= lasts {
            self.play(self.music.after(playing.place), 0);
        }
    }

    /// Whether there is no jukebox in the room yet, if this is one. A room that has several keeps them.
    pub(super) fn check_jukebox(&self, item: &Item) -> Result<(), Refusal> {
        let mut others = self.ground.arrangement.floor_items();
        let is_second = is_jukebox(item) && others.any(|other| is_jukebox(&other.item));
        if is_second {
            return Err(Refusal::SecondJukebox);
        }
        Ok(())
    }

    /// Takes note of something put in the room, which may be a jukebox. It is as bright as the one that plays.
    pub(super) fn plug_in(&mut self, id: ItemId) {
        if !self.ground.arrangement.item(id).is_some_and(is_jukebox) {
            return;
        }
        if self.music.jukebox.is_none() {
            self.take_over(id);
        }
        let state = if self.music.playing.is_some() {
            PLAYS
        } else {
            SILENT
        };
        self.ground.arrangement.set_state(id, state.to_owned());
    }

    fn take_over(&mut self, id: ItemId) {
        self.music.jukebox = Some(id);
        self.music.is_loading = true;
        self.ledger.enter(Entry::JukeboxIn(id));
    }

    /// Something is about to be taken out of the room. If it is the jukebox the music stops, and if there is another
    /// one that plays from then on.
    pub(super) fn unplug(&mut self, id: ItemId) {
        if self.music.jukebox != Some(id) {
            return;
        }
        self.stop_music();
        self.music = Music::default();
        self.ledger.enter(Entry::JukeboxOut);
        let floor = self.ground.arrangement.floor_items().map(|item| &item.item);
        let walls = self.ground.arrangement.wall_items();
        let all = floor.chain(walls.map(|item| &item.item));
        let mut others = all.filter(|item| item.id != id && is_jukebox(item));
        let other = others.next().map(|item| item.id);
        drop(others);
        if let Some(other) = other {
            self.take_over(other);
            self.music.has_taken_over = true;
        }
    }

    /// Writes down what plays, for the room is about to close.
    pub(super) fn write_down_music(&self) {
        if self.music.jukebox.is_none() {
            return;
        }
        let playing = self.music.playing.and_then(|playing| {
            let disc = self.music.discs.get(playing.place)?.item.id;
            let at = Music::elapsed(playing, self.wired.now());
            Some((disc, u32::try_from(at).unwrap_or(0)))
        });
        self.ledger.enter(Entry::Played(playing));
    }
}
