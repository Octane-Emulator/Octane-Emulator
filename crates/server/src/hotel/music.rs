//! Songs, and what goes into the jukebox of a room.
//!
//! A room keeps the discs in its jukebox, and the hotel those that people have with them. The hotel knows which songs
//! are on them.

use std::collections::HashSet;
use std::sync::Arc;

use octane_game::furniture::Nature;
use octane_game::furniture::wired::SoundPack;
use octane_game::{Arrangement, Command, Disc, Item, ItemId, Jukebox, MusicOrder, VisitId};

use super::ledger::MOVABLES;
use super::{ConnectionId, Hotel, Message, Moment};
use crate::furniture::{Catalogue, Category, StoredItem, packet as furniture_packet};
use crate::music::{Songs, packet, song_on};
use crate::session::MusicRequest;
use crate::store::{Store, StoreError};

fn is_disc(item: &Item, catalogue: &Catalogue) -> bool {
    catalogue
        .article(item.definition.id)
        .is_some_and(|article| article.category == Category::Song)
}

/// Those of some copies that are discs with a song on them that there is.
pub(super) fn discs(
    stored: Vec<StoredItem>,
    catalogue: &Catalogue,
    songs: &Songs,
    now: Moment,
) -> Vec<Disc> {
    let items = catalogue.items(stored, now.seconds()).into_iter();
    items
        .filter(|item| is_disc(item, catalogue))
        .filter_map(|item| {
            let song = songs.get(song_on(&item.state))?;
            Some(Disc {
                item,
                song: song.id,
                lasts: song.lasts,
                packs: SoundPack::in_song(&song.notes),
            })
        })
        .collect()
}

/// The jukebox of a room that opens, with what is in it. The database may not know which one that is, for a room may
/// have been furnished before it was asked.
pub(super) fn jukebox_in(
    store: &dyn Store,
    room: i32,
    arrangement: &Arrangement,
    discs: impl FnOnce(Vec<StoredItem>) -> Vec<Disc>,
) -> Result<Option<Jukebox>, StoreError> {
    let floor = arrangement.floor_items().map(|item| &item.item);
    let boxes = floor.filter(|item| item.definition.kind.nature == Nature::Jukebox);
    let boxes: Vec<ItemId> = boxes.map(|item| item.id).collect();
    let Some(&first) = boxes.first() else {
        return Ok(None);
    };
    let known = store.music_in(room)?;
    let known = known.filter(|pause| boxes.contains(&pause.jukebox));
    let (item, played) = if let Some(pause) = known {
        (pause.jukebox, pause.played)
    } else {
        store.set_jukebox(room, Some(first))?;
        (first, None)
    };
    Ok(Some(Jukebox {
        item,
        discs: discs(store.discs_in(item)?),
        played,
    }))
}

impl Hotel {
    /// A client asks something about music.
    pub(super) fn with_music(&mut self, id: ConnectionId, request: MusicRequest) {
        match request {
            MusicRequest::FindSong(code) => {
                if let Some(song) = self.songs.of_code(&code) {
                    self.tell(id, packet::code(song));
                }
            }
            MusicRequest::DescribeSongs(Some(songs)) => {
                let mut told = HashSet::new();
                let songs = songs.into_iter().filter(|&song| told.insert(song));
                let songs: Vec<_> = songs.filter_map(|song| self.songs.get(song)).collect();
                for packet in packet::songs(&songs) {
                    self.tell(id, packet);
                }
            }
            MusicRequest::DescribeSongs(None) => {}
            MusicRequest::WhatPlays => self.order_music(id, MusicOrder::AskSong),
            MusicRequest::Discs => self.order_music(id, MusicOrder::AskDiscs),
            MusicRequest::Eject(place) => self.order_music(id, MusicOrder::Eject(place)),
            MusicRequest::OwnDiscs => {
                if self.whereabouts(id).is_some() {
                    self.tell_own_discs(id);
                }
            }
            MusicRequest::Insert(item) => self.insert_disc(id, item),
        }
    }

    fn order_music(&self, id: ConnectionId, order: MusicOrder) {
        self.act(id, |visit| Command::Music(visit, order));
    }

    /// Somebody puts a disc of theirs in the jukebox of the room they are in. A rented one is not taken.
    fn insert_disc(&mut self, id: ConnectionId, item: ItemId) {
        let (catalogue, songs) = (Arc::clone(&self.catalogue), Arc::clone(&self.songs));
        let Some((room, visit)) = self.whereabouts(id) else {
            return;
        };
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let held = guest.furniture.get(item);
        let held = held.filter(|item| item.rented_for == -1 && is_disc(item, &catalogue));
        let Some(song) = held.and_then(|item| songs.get(song_on(&item.state))) else {
            return;
        };
        let Some(item) = guest.furniture.send(item, visit) else {
            return;
        };
        let disc = Disc {
            item,
            song: song.id,
            lasts: song.lasts,
            packs: SoundPack::in_song(&song.notes),
        };
        self.tell_room(
            room,
            Command::Music(visit, MusicOrder::Insert(Box::new(disc))),
        );
    }

    /// A disc is in the jukebox of a room, and out of the hands of whoever put it there.
    pub(super) fn disc_in(&mut self, room: i32, visit: VisitId, disc: ItemId) {
        if let Some(id) = self.visits.get(&visit).map(|visit| visit.id)
            && let Some(guest) = self.guest_mut(id)
        {
            let shown = guest.furniture.get(disc).map(Item::shown_id);
            guest.furniture.remove(disc);
            let shown = shown.unwrap_or_else(|| disc.get());
            self.tell(id, furniture_packet::item_removed(shown));
        }
        self.tell_discs(room);
    }

    /// A disc is out of the jukebox of a room.
    pub(super) fn disc_out(&mut self, room: i32, disc: Item) {
        self.given_back(vec![disc]);
        self.tell_discs(room);
    }

    /// Some of this may have been jukeboxes, and all of it is gone for good. Whoever has discs in them gets those back.
    pub(super) fn empty_jukeboxes(&self, gone: &[Item]) {
        let boxes = gone
            .iter()
            .filter(|item| item.definition.kind.nature == Nature::Jukebox);
        let boxes: Vec<ItemId> = boxes.map(|item| item.id).collect();
        if boxes.is_empty() {
            return;
        }
        self.ask_then(
            MOVABLES,
            move |store| {
                let mut freed = Vec::new();
                for jukebox in boxes {
                    for mut disc in store.discs_in(jukebox)? {
                        store.take_disc(jukebox, ItemId::new(disc.id))?;
                        disc.place.room = 0;
                        freed.push(disc);
                    }
                }
                Ok(freed)
            },
            |hotel, freed, now| match freed {
                Ok(freed) => {
                    for disc in hotel.catalogue.items(freed, now.seconds()) {
                        hotel.given_back(vec![disc]);
                    }
                }
                Err(error) => {
                    tracing::error!(%error, "discs are only given back once the hotel opens again");
                }
            },
        );
    }

    /// A room has another jukebox, and is to know what is in it.
    pub(super) fn find_discs(&self, room: i32, jukebox: ItemId, now: Moment) {
        let (catalogue, songs) = (Arc::clone(&self.catalogue), Arc::clone(&self.songs));
        self.desk.ask(
            MOVABLES,
            move |store| {
                store.set_jukebox(room, Some(jukebox))?;
                let stored = store.discs_in(jukebox)?;
                Ok(discs(stored, &catalogue, &songs, now))
            },
            move |discs| Message::DiscsFound {
                room,
                jukebox,
                discs,
            },
        );
    }

    /// It is known what is in the jukebox of a room.
    pub(super) fn discs_found(
        &self,
        room: i32,
        jukebox: ItemId,
        discs: Result<Vec<Disc>, StoreError>,
    ) {
        match discs {
            Ok(discs) => self.tell_room(room, Command::LoadDiscs(jukebox, discs)),
            Err(error) => {
                tracing::error!(room, %error, "what is in the jukebox is not known");
            }
        }
    }

    /// If it is a disc that was put down in a room or picked up there, everybody in it hears which ones they have.
    pub(super) fn disc_moved(&self, room: i32, article: Option<i32>) {
        let article = article.and_then(|article| self.catalogue.article(article));
        if article.is_some_and(|article| article.category == Category::Song) {
            self.tell_discs(room);
        }
    }

    /// Tells everybody in a room which discs they have with them.
    fn tell_discs(&self, room: i32) {
        for id in self.people_in(room) {
            self.tell_own_discs(id);
        }
    }

    fn tell_own_discs(&self, id: ConnectionId) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let held = guest.furniture.look();
        let discs = held.filter(|item| is_disc(item, &self.catalogue));
        let discs: Vec<(i32, i32)> = discs
            .map(|disc| (disc.id.get(), song_on(&disc.state)))
            .collect();
        self.tell(id, packet::own_discs(&discs));
    }
}
