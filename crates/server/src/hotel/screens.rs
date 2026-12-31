//! Screens with videos, and the playlists there are for them.
//!
//! Which video is on is for the room to keep. The hotel knows the playlists, which it asks `YouTube` for on a thread of
//! their own, as that takes a while.

use std::sync::Arc;
use std::thread::Builder;

use octane_game::{Command, ItemId, Playlist, Playlists, ScreenOrder};

use super::command::Typist;
use super::ledger::MOVABLES;
use super::{ConnectionId, Hotel, Message};
use crate::command::Typed;
use crate::session::ScreenRequest;
use crate::store::{Store, StoreError};
use crate::video::{VideoError, YouTube};

/// What has become known of playlists.
#[derive(Debug)]
pub enum Screening {
    /// Which there are, and for what.
    Listed(Result<Vec<(i32, String)>, StoreError>),
    /// What is in all of them.
    Read(Playlists),
    /// What is in one that somebody wants to add.
    Added {
        /// Who wants it.
        by: ConnectionId,
        /// The sort of screen it is for.
        number: i32,
        /// What it is known by.
        id: String,
        /// What is in it.
        playlist: Result<Arc<Playlist>, VideoError>,
    },
}

impl Hotel {
    /// A client asks something of a screen.
    pub(super) fn with_screen(&self, id: ConnectionId, screen: ItemId, request: ScreenRequest) {
        let playlists = || Arc::clone(&self.playlists);
        let order = match request {
            ScreenRequest::Ask => ScreenOrder::Ask(playlists()),
            ScreenRequest::Choose(playlist) => ScreenOrder::Choose(playlists(), playlist),
            ScreenRequest::Previous => ScreenOrder::Previous,
            ScreenRequest::Next => ScreenOrder::Next,
            ScreenRequest::Pause => ScreenOrder::Pause,
            ScreenRequest::Resume => ScreenOrder::Resume,
        };
        self.act(id, |visit| Command::Screen(visit, screen, order));
    }

    /// Finds out which playlists there are, and what is in them. Until that is known those from before stay.
    pub(super) fn read_playlists(&self) {
        if self.house.youtube.has_key() {
            self.desk.ask(MOVABLES, Store::playlists, |listed| {
                Message::Screening(Screening::Listed(listed))
            });
        } else {
            tracing::info!("there is no youtube.apikey, so screens show no videos");
        }
    }

    /// Asks `YouTube` something without waiting for it.
    fn ask_youtube(&self, ask: impl FnOnce(&YouTube) -> Screening + Send + 'static) {
        let (youtube, inbox) = (self.house.youtube.clone(), self.inbox.clone());
        let asking = Builder::new().name("videos".to_owned()).spawn(move || {
            // The hotel may have closed since.
            drop(inbox.send(Message::Screening(ask(&youtube))));
        });
        if let Err(error) = asking {
            tracing::error!(%error, "nobody can ask YouTube");
        }
    }

    /// Something has become known of playlists.
    pub(super) fn screening(&mut self, news: Screening) {
        match news {
            Screening::Listed(Ok(listed)) => {
                let known = Arc::clone(&self.playlists);
                self.ask_youtube(move |youtube| Screening::Read(youtube.playlists(listed, &known)));
            }
            Screening::Listed(Err(error)) => {
                tracing::error!(%error, "it is not known which playlists there are");
            }
            Screening::Read(playlists) => self.playlists = Arc::new(playlists),
            Screening::Added {
                by,
                number,
                id,
                playlist,
            } => self.add_playlist(by, number, id, playlist),
        }
    }

    /// Somebody has all playlists read again.
    pub(super) fn update_playlists(&self, by: &Typist) {
        self.read_playlists();
        let done = "YouTube playlists have been refreshed!";
        let done = self
            .texts
            .say("commands.succes.cmd_update_youtube_playlists", done);
        self.notify(by.id, done);
    }

    /// Somebody wants one more playlist for a sort of screen.
    pub(super) fn want_playlist(&mut self, by: &Typist, typed: &Typed) {
        let (Some(number), Some(id)) = (typed.argument(0), typed.argument(1)) else {
            self.refuse_playlist(by.id, "usage", "Usage: base_item_id youtube_playlist_id");
            return;
        };
        let number = number.parse::<i32>().ok();
        let known = number.filter(|&number| self.catalogue.article(number).is_some());
        let Some(number) = known else {
            let why = "A base item with that ID could not be found.";
            self.refuse_playlist(by.id, "no_base_item", why);
            return;
        };
        let (by, id) = (by.id, id.to_owned());
        if let Some(playlist) = self.playlists.get(&id) {
            let playlist = Ok(Arc::clone(playlist));
            self.add_playlist(by, number, id, playlist);
            return;
        }
        self.ask_youtube(move |youtube| Screening::Added {
            by,
            number,
            playlist: youtube.playlist(&id).map(Arc::new),
            id,
        });
    }

    fn add_playlist(
        &mut self,
        by: ConnectionId,
        number: i32,
        id: String,
        playlist: Result<Arc<Playlist>, VideoError>,
    ) {
        let playlist = match playlist {
            Ok(playlist) => playlist,
            Err(error) => {
                tracing::error!(playlist = %id, %error, "a playlist is not known");
                let why = "Error: unable to fetch the given YouTube playlist.";
                self.refuse_playlist(by, "failed_playlist", why);
                return;
            }
        };
        if Arc::make_mut(&mut self.playlists).add(number, playlist) {
            self.desk.note(MOVABLES, "a playlist", move |store| {
                store.add_playlist(number, &id)
            });
        }
        let done = "The playlist has been added successfully!";
        let done = self
            .texts
            .say("commands.succes.cmd_add_youtube_playlist", done);
        self.notify(by, done);
    }

    fn refuse_playlist(&self, by: ConnectionId, why: &str, otherwise: &str) {
        let name = format!("commands.error.cmd_add_youtube_playlist.{why}");
        self.notify(by, self.texts.say(&name, otherwise));
    }
}
