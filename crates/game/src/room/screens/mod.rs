//! Screens that show videos of `YouTube`, one after the other.
//!
//! The room keeps which video is on and for how long, for as long as it is open. Nothing of it is written down.

mod packet;

use std::collections::HashMap;
use std::sync::Arc;

use super::Room;
use super::rights::Rights;
use super::visitor::{Client, VisitId};
use super::wired::clock::PULSE;
use crate::furniture::details::Details;
use crate::furniture::{Item, ItemId, Shown};

/// A video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Video {
    /// What it is known by.
    pub id: String,
    /// How many seconds it lasts.
    pub lasts: i32,
}

/// Videos that are shown one after the other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playlist {
    /// What it is known by.
    pub id: String,
    /// What it is called.
    pub name: String,
    /// What it is about.
    pub description: String,
    /// The videos.
    pub videos: Vec<Video>,
}

/// The playlists a hotel has for its screens.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Playlists(HashMap<i32, Vec<Arc<Playlist>>>);

impl Playlists {
    /// Has a playlist for all screens of a sort, or for one screen, whichever has this number.
    /// Says whether it did not have it yet.
    pub fn add(&mut self, number: i32, playlist: Arc<Playlist>) -> bool {
        let playlists = self.0.entry(number).or_default();
        let is_new = playlists.iter().all(|known| known.id != playlist.id);
        if is_new {
            playlists.push(playlist);
        }
        is_new
    }

    /// The playlist known by this.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Arc<Playlist>> {
        self.0.values().flatten().find(|playlist| playlist.id == id)
    }

    /// Those for all screens of the sort of this one, or if there are none, those for this one.
    fn of(&self, screen: &Item) -> &[Arc<Playlist>] {
        let of_sort = self.0.get(&screen.definition.id);
        of_sort
            .or_else(|| self.0.get(&screen.id.get()))
            .map_or(&[], Vec::as_slice)
    }
}

/// What somebody wants of a screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenOrder {
    /// To know which of these playlists are for it, and what is on.
    Ask(Arc<Playlists>),
    /// To have the one of these on it that is known by this, or nothing if it is empty.
    Choose(Arc<Playlists>, String),
    /// The video before this one.
    Previous,
    /// The video after this one.
    Next,
    /// To have the video stand still.
    Pause,
    /// To have it go on.
    Resume,
}

/// What is on a screen.
#[derive(Debug)]
pub(super) struct Showing {
    playlist: Arc<Playlist>,
    place: usize,
    /// How many seconds of it had been shown when it last began to run.
    before: i32,
    /// When that was, in pulses, if it runs.
    since: Option<u64>,
}

impl Showing {
    fn video(&self) -> Option<&Video> {
        self.playlist.videos.get(self.place)
    }

    /// How many milliseconds it has run since it last began to.
    fn runs_for(&self, now: u64) -> i64 {
        let pulses = self.since.map_or(0, |since| now.saturating_sub(since));
        i64::try_from(pulses.saturating_mul(PULSE.into())).unwrap_or(i64::MAX)
    }

    /// How many seconds along it is.
    fn at(&self, now: u64) -> i32 {
        let runs_for = i32::try_from(self.runs_for(now).div_euclid(1000));
        self.before.saturating_add(runs_for.unwrap_or(i32::MAX))
    }

    fn is_over(&self, now: u64) -> bool {
        let lasts = self.video().map_or(0, |video| video.lasts);
        let left = i64::from(lasts.saturating_sub(self.before)).saturating_mul(1000);
        self.since.is_some() && self.runs_for(now) >= left
    }

    /// The place of the video before this one or after it. The last is before the first.
    fn beside(&self, is_after: bool) -> usize {
        let last = self.playlist.videos.len().saturating_sub(1);
        if is_after {
            Some(self.place.saturating_add(1))
                .filter(|&place| place <= last)
                .unwrap_or(0)
        } else {
            self.place.checked_sub(1).unwrap_or(last)
        }
    }
}

fn is_screen(item: &Item) -> bool {
    matches!(item.definition.kind.shown, Shown::Details(Details::Video))
}

impl<C: Client> Room<C> {
    /// Somebody wants something of a screen. Everybody may know what is on. What that is, is for its owner and that of
    /// the room to say.
    pub(super) fn order_screen(&mut self, visit: VisitId, id: ItemId, order: ScreenOrder) {
        let Some(screen) = self
            .ground
            .arrangement
            .item(id)
            .filter(|item| is_screen(item))
        else {
            return;
        };
        if let ScreenOrder::Ask(playlists) = &order {
            let shown = self.screens.get(&id).map(|showing| &*showing.playlist);
            self.tell_one(visit, packet::playlists(id, playlists.of(screen), shown));
            // The list has a client clear its screen.
            self.tell_video(visit, id);
            return;
        }
        let owner = screen.owner.id;
        let is_theirs = self
            .visitor(visit)
            .is_some_and(|v| v.rights == Rights::Owner || v.profile.id == owner);
        if !is_theirs {
            return;
        }
        match order {
            ScreenOrder::Choose(_, playlist) if playlist.is_empty() => self.blacken(id),
            ScreenOrder::Choose(playlists, playlist) => {
                let playlists = playlists.of(screen);
                let playlist = playlists.iter().find(|one| one.id == playlist);
                if let Some(playlist) = playlist.filter(|one| !one.videos.is_empty()) {
                    self.show_video(id, &Arc::clone(playlist), 0);
                }
            }
            ScreenOrder::Previous => self.show_beside(id, false),
            ScreenOrder::Next => self.show_beside(id, true),
            ScreenOrder::Pause => self.run_video(id, false),
            ScreenOrder::Resume => self.run_video(id, true),
            ScreenOrder::Ask(_) => {}
        }
    }

    /// Tells somebody what is on a screen, if anything is.
    fn tell_video(&mut self, visit: VisitId, id: ItemId) {
        if let Some(showing) = self.screens.get(&id) {
            let (at, runs) = (showing.at(self.wired.now()), showing.since.is_some());
            self.tell_one(visit, packet::video(id, showing.video(), at, runs));
        }
    }

    /// Somebody uses a screen, which shows them what is on.
    pub(super) fn look_at_screen(&mut self, visit: VisitId, id: ItemId) {
        self.tell_video(visit, id);
    }

    /// Has a screen show nothing.
    fn blacken(&mut self, id: ItemId) {
        if self.screens.remove(&id).is_some() {
            self.ground.arrangement.set_video(id, None);
            self.show_anew(id);
            self.tell(packet::video(id, None, 0, false));
        }
    }

    /// Nothing is on a screen any more that is taken out of the room.
    pub(super) fn switch_off(&mut self, id: ItemId) {
        if self.screens.remove(&id).is_some() {
            self.ground.arrangement.set_video(id, None);
        }
    }

    /// Has a screen show one of some videos from its beginning.
    fn show_video(&mut self, id: ItemId, playlist: &Arc<Playlist>, place: usize) {
        let showing = Showing {
            playlist: Arc::clone(playlist),
            place,
            before: 0,
            since: Some(self.wired.now()),
        };
        let shown = showing.video().map(|video| video.id.clone());
        let told = packet::video(id, showing.video(), 0, true);
        self.screens.insert(id, showing);
        self.ground.arrangement.set_video(id, shown);
        self.show_anew(id);
        self.tell(told);
    }

    fn show_beside(&mut self, id: ItemId, is_after: bool) {
        if let Some(showing) = self.screens.get(&id) {
            let playlist = Arc::clone(&showing.playlist);
            self.show_video(id, &playlist, showing.beside(is_after));
        }
    }

    /// Has the video on a screen run, or stand still.
    fn run_video(&mut self, id: ItemId, runs: bool) {
        let now = self.wired.now();
        let Some(showing) = self.screens.get_mut(&id) else {
            return;
        };
        if showing.since.is_some() == runs {
            return;
        }
        showing.before = showing.at(now);
        showing.since = runs.then_some(now);
        self.tell(packet::runs(id, runs));
    }

    /// Goes on to the next video wherever one is over.
    pub(super) fn run_screens(&mut self) {
        let now = self.wired.now();
        let screens = self.screens.iter();
        let mut over: Vec<ItemId> = screens
            .filter(|(_, showing)| showing.is_over(now))
            .map(|(&id, _)| id)
            .collect();
        over.sort_unstable();
        for id in over {
            self.show_beside(id, true);
        }
    }
}
