//! People making songs of their own. See [`composer`](crate::composer).

use std::sync::Arc;

use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Moment};
use crate::composer::records::Composing;
use crate::composer::{Refusal, lasts, name_of, packet};
use crate::furniture::packet::{item_removed, out_of_date};
use crate::music::{Song, song_on};
use crate::session::ComposerRequest;
use crate::shop::Receipt;
use crate::store::{Store, StoreError};

/// What came of it, with the songs somebody has after that.
type Done<T> = Result<(T, Vec<i32>), Refusal>;

/// Lists somebody's songs after something was done, unless it was refused.
fn with_songs<T>(
    store: &dyn Store,
    user: i32,
    done: Result<Result<T, Refusal>, StoreError>,
    failure: Refusal,
) -> Done<T> {
    let done = done.unwrap_or_else(|error| {
        tracing::error!(user, %error, "nothing comes of a song");
        Err(failure)
    })?;
    let songs = store.own_songs(user).unwrap_or_else(|error| {
        tracing::error!(user, %error, "it is not known which songs they have made");
        Vec::new()
    });
    Ok((done, songs))
}

fn if_theirs(is_theirs: Result<bool, StoreError>) -> Result<Result<(), Refusal>, StoreError> {
    is_theirs.map(|is_theirs| is_theirs.then_some(()).ok_or(Refusal::NotTheirs))
}

impl Hotel {
    /// A client asks something about the songs somebody makes.
    pub(super) fn attend_composer(
        &mut self,
        id: ConnectionId,
        asked: ComposerRequest,
        now: Moment,
    ) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        if !self.house.composer.is_on && asked != ComposerRequest::List {
            self.tell(id, packet::refused(Refusal::Off));
            return;
        }
        match asked {
            ComposerRequest::List => self.finish_song(
                id,
                move |store| with_songs(store, user, Ok(Ok(())), Refusal::Invalid),
                |_, (), _| {},
            ),
            ComposerRequest::Begin(name) => self.begin_song(id, &name, now),
            ComposerRequest::Keep { song, name, notes } => {
                self.keep_song(id, song, (&name, notes), now);
            }
            ComposerRequest::GiveUp(song) => self.finish_song(
                id,
                move |store| {
                    let done = if_theirs(store.give_up_song(user, song));
                    with_songs(store, user, done, Refusal::NotTheirs)
                },
                move |hotel, (), _| {
                    Arc::make_mut(&mut hotel.songs).remove(song);
                    hotel.throw_discs_away(id, song);
                },
            ),
        }
    }

    /// Has the database do something with a song. After that the client hears which songs there are, or why not.
    fn finish_song<T: Send + 'static>(
        &self,
        id: ConnectionId,
        work: impl FnOnce(&dyn Store) -> Done<T> + Send + 'static,
        then: impl FnOnce(&mut Self, T, Moment) + Send + 'static,
    ) {
        self.ask_then(
            MOVABLES,
            move |store| Ok(work(store)),
            move |hotel, done, now| {
                let done = done.unwrap_or(Err(Refusal::Invalid));
                let songs = match done {
                    Ok((done, songs)) => {
                        then(hotel, done, now);
                        songs
                    }
                    Err(why) => {
                        // Somebody with a lock on their account cannot pay either.
                        if why == Refusal::TooPoor {
                            hotel.is_locked(id);
                        }
                        hotel.tell(id, packet::refused(why));
                        return;
                    }
                };
                let songs: Vec<&Song> = songs
                    .into_iter()
                    .filter_map(|song| hotel.songs.get(song))
                    .collect();
                hotel.tell(id, packet::songs(&hotel.house.composer, &songs));
            },
        );
    }

    fn named_song(&self, id: ConnectionId, asked: &str) -> Option<String> {
        let account = &self.guest(id)?.account;
        name_of(asked, |name| self.editor.censor_for(name, account))
    }

    fn begin_song(&self, id: ConnectionId, asked: &str, now: Moment) {
        let Some(name) = self.named_song(id, asked) else {
            self.tell(id, packet::refused(Refusal::Invalid));
            return;
        };
        let Some(guest) = self.guest(id) else { return };
        let (user, author) = (guest.account.id, guest.account.name.clone());
        let care = &self.house.composer;
        let price = care.price(user);
        let disc = self.catalogue.disc(care.disc);
        if disc.is_none() {
            tracing::error!("there is no piece of furniture for a song, so it comes without");
        }
        let is_locked = price.is_some() && guest.account.is_safety_locked;
        let wish = Composing {
            user,
            signed: self.signature(&author, now),
            author,
            name,
            disc,
            price,
            // They hear of the lock only if there is nothing else in the way.
            most: care.most,
            now: now.seconds(),
        };
        self.finish_song(
            id,
            move |store| {
                let composed = if is_locked {
                    let own = store.own_songs(user);
                    own.map(|own| {
                        let own = i32::try_from(own.len()).unwrap_or(i32::MAX);
                        let has_enough = own >= wish.most;
                        Err(if has_enough {
                            Refusal::Enough
                        } else {
                            Refusal::TooPoor
                        })
                    })
                } else {
                    store.compose(&wish)
                };
                with_songs(store, user, composed, Refusal::Invalid)
            },
            move |hotel, (song, receipt), now| {
                Arc::make_mut(&mut hotel.songs).put(song);
                hotel.hand_disc(id, receipt, now);
            },
        );
    }

    fn hand_disc(&mut self, id: ConnectionId, mut receipt: Receipt, now: Moment) {
        for (currency, amount, line) in std::mem::take(&mut receipt.paid) {
            if let Some(guest) = self.guest_mut(id) {
                guest.account.purse.settle(currency, &line);
            }
            self.tell_price(id, currency, amount);
        }
        self.hand_thanks(id, receipt, "", now);
    }

    fn keep_song(&self, id: ConnectionId, song: i32, (name, notes): (&str, String), now: Moment) {
        let name = self.named_song(id, name);
        let (Some(name), Some(lasts)) = (name, lasts(&notes)) else {
            self.tell(id, packet::refused(Refusal::Invalid));
            return;
        };
        let known = self.songs.get(song).cloned();
        let user = self.guest(id).map(|guest| guest.account.id);
        let (Some(known), Some(user)) = (known, user) else {
            self.tell(id, packet::refused(Refusal::NotTheirs));
            return;
        };
        let song = Song {
            name,
            notes,
            lasts,
            ..known
        };
        let kept = song.clone();
        self.finish_song(
            id,
            move |store| {
                let done = if_theirs(store.rework(user, &song, now.seconds()));
                with_songs(store, user, done, Refusal::Invalid)
            },
            move |hotel, (), _| Arc::make_mut(&mut hotel.songs).put(kept),
        );
    }

    /// The discs somebody has with them of a song there no longer is go with it. Those anywhere else stay.
    fn throw_discs_away(&mut self, id: ConnectionId, song: i32) {
        let catalogue = Arc::clone(&self.catalogue);
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let discs = guest.furniture.look();
        let discs = discs
            .filter(|item| catalogue.is_disc(item.definition.id) && song_on(&item.state) == song);
        let discs: Vec<_> = discs.map(|disc| (disc.id, disc.shown_id())).collect();
        if discs.is_empty() {
            return;
        }
        let (gone, shown): (Vec<_>, Vec<i32>) = discs.into_iter().unzip();
        for &item in &gone {
            guest.furniture.discard(item);
        }
        for item in shown {
            self.tell(id, item_removed(item));
        }
        self.tell(id, out_of_date());
        self.desk
            .note(MOVABLES, "that discs are gone", move |store| {
                store.delete_furniture(&gone)
            });
    }
}
