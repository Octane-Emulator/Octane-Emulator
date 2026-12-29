//! Pressing pads of the soundboard, and looking after them. See [`soundboard`](crate::soundboard).

use polaris_game::{Command, Rights};
use polaris_net::ConnectionId;

use super::command::Typist;
use super::entrance::key;
use super::{Hotel, Moment};
use crate::session::{Session, SoundRequest};
use crate::soundboard::packet::{self, Deed};
use crate::soundboard::{
    Added, FolderCare, PadDraft, PadRefusal, PadVerdict, Pressers, Report, Silence, Sound,
    SyncError, sync,
};
use crate::store::{Store, StoreError};

/// The key at the desk for all that is done to pads, which is one after the other.
const PADS: u64 = u64::MAX - 1;
/// Whoever holds this looks after the pads.
const MANAGES: &str = "acc_soundboard_manage";

/// Changes something about pads, and reads them again. `None` when they are not known then, and so stay as they were.
fn change(
    store: &dyn Store,
    work: impl FnOnce(&dyn Store) -> Result<PadVerdict, StoreError>,
) -> (PadVerdict, Option<Vec<Sound>>) {
    let verdict = work(store).unwrap_or_else(|error| {
        tracing::error!(%error, "a pad is not changed");
        Err(PadRefusal::Failed)
    });
    let sounds = verdict.ok().and_then(|_| known(store));
    (verdict, sounds)
}

fn known(store: &dyn Store) -> Option<Vec<Sound>> {
    store
        .sounds()
        .inspect_err(|error| tracing::error!(%error, "it is not known which sounds there are"))
        .ok()
}

/// Goes through the folder with sounds, and makes pads for those that have none.
fn gather(
    store: &dyn Store,
    care: &FolderCare,
    staff: i32,
    has_rank: bool,
) -> Result<Report, SyncError> {
    let pads = known(store).unwrap_or_default();
    let names: Vec<String> = pads
        .iter()
        .map(|pad| pad.classname.to_lowercase())
        .collect();
    let has_pad = |name: &str| names.iter().any(|known| known == name);
    sync(care, has_pad, |classname, name| {
        let draft = PadDraft {
            id: 0,
            name: name.to_owned(),
            classname: classname.to_owned(),
            url: String::new(),
            rank: care.rank,
            is_on: true,
            pause: care.pause,
        };
        let verdict = draft.checked(|_| has_rank).and_then(|draft| {
            store.put_sound(staff, &draft).unwrap_or_else(|error| {
                tracing::error!(%error, "a pad is not made");
                Err(PadRefusal::Failed)
            })
        });
        match verdict {
            Ok(_) => Added::Done,
            Err(PadRefusal::Full | PadRefusal::Failed | PadRefusal::Forbidden) => Added::Stopped,
            Err(why) => {
                tracing::warn!(sound = classname, ?why, "there is no pad for a sound");
                Added::Skipped
            }
        }
    })
}

impl Hotel {
    /// A client asks something about the soundboard.
    pub(super) fn use_soundboard(&mut self, id: ConnectionId, request: SoundRequest, now: Moment) {
        match request {
            SoundRequest::Press(pad) => {
                if let Err(why) = self.press_pad(id, pad, now) {
                    self.tell(id, packet::silent(why));
                }
            }
            SoundRequest::Open(openness) => self.open_pads(id, openness),
            SoundRequest::Settings => self.tell_pads(id),
            SoundRequest::Volume(volume) => self.set_pad_volume(id, volume),
            SoundRequest::Catalogue => {
                if self.manages_pads(id) {
                    self.tell(id, packet::catalogue(self.soundboard.all()));
                }
            }
            SoundRequest::Put(draft) => self.put_pad(id, *draft),
            SoundRequest::Order(ids) => self.order_pads(id, ids),
        }
    }

    /// Has everybody in the room hear a pad, if whoever presses it may.
    fn press_pad(&mut self, id: ConnectionId, pad: i32, now: Moment) -> Result<(), Silence> {
        let guest = self.guest(id).ok_or(Silence::Unavailable)?;
        let stay = guest.stay().ok_or(Silence::Unavailable)?;
        let has_rights = stay.rights != Rights::None;
        if let Some(why) = self.openness_of(stay.room).objection(has_rights) {
            return Err(why);
        }
        // Whoever may say nothing is not heard this way either.
        if self.is_muted(id, now) || self.is_hushed(id) || self.hushed_for(id, now).is_some() {
            return Err(Silence::Unavailable);
        }
        let account = &guest.account;
        let (user, rank) = (account.id, account.rank.clone());
        let sound = self.soundboard.press(user, &rank, pad, now.millis)?;
        let sound = Box::new(sound.into());
        self.act(id, |visit| Command::Press(visit, sound));
        Ok(())
    }

    fn openness_of(&self, room: i32) -> Pressers {
        let open = self.open.get(&room);
        open.map_or(Pressers::Off, |open| open.record.soundboard)
    }

    /// Tells somebody which pads there are for them in the room they are in.
    fn tell_pads(&self, id: ConnectionId) {
        let Some(guest) = self.guest(id) else { return };
        if let Some(stay) = guest.stay() {
            let openness = self.openness_of(stay.room);
            self.tell(
                id,
                self.soundboard.settings_for(&guest.account.rank, openness),
            );
        }
    }

    /// Somebody says who may press pads in the room they are in, which is for its owner to say.
    fn open_pads(&mut self, id: ConnectionId, openness: Pressers) {
        let Some(stay) = self.guest(id).and_then(|guest| guest.stay()) else {
            return;
        };
        let (room, is_theirs) = (stay.room, stay.rights == Rights::Owner);
        let Some(open) = self.open.get_mut(&room).filter(|_| is_theirs) else {
            // Their client shows what they wanted by now.
            self.tell_pads(id);
            return;
        };
        open.record.soundboard = openness;
        self.desk
            .note(key(room), "who may press pads in a room", move |store| {
                store.open_soundboard(room, openness)
            });
        for id in self.people_in(room) {
            self.tell_pads(id);
        }
    }

    fn set_pad_volume(&mut self, id: ConnectionId, volume: i32) {
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        guest.account.preferences.volumes.soundboard = volume;
        let user = guest.account.id;
        self.desk
            .note(key(user), "how loud pads are", move |store| {
                store.set_sound_volume(user, volume)
            });
    }

    fn manages_pads(&self, id: ConnectionId) -> bool {
        self.guest(id)
            .is_some_and(|guest| guest.account.rank.holds(MANAGES))
    }

    /// Somebody changes a pad or makes one.
    fn put_pad(&self, id: ConnectionId, draft: PadDraft) {
        let draft = if self.manages_pads(id) {
            draft.checked(|rank| self.ranks.find(rank).is_some())
        } else {
            Err(PadRefusal::Forbidden)
        };
        self.change_pads(id, Deed::Put, draft, |store, staff, draft| {
            store.put_sound(staff, &draft)
        });
    }

    /// Somebody wants the pads in this order.
    fn order_pads(&self, id: ConnectionId, ids: Option<Vec<i32>>) {
        let ids = if self.manages_pads(id) {
            ids.filter(|ids| self.soundboard.are_all(ids))
                .ok_or(PadRefusal::Order)
        } else {
            Err(PadRefusal::Forbidden)
        };
        self.change_pads(id, Deed::Order, ids, |store, staff, ids| {
            store.order_sounds(staff, &ids).map(|()| Ok(0))
        });
    }

    /// Has the database do something to pads, and tells whoever wanted it what has come of it.
    fn change_pads<T: Send + 'static>(
        &self,
        id: ConnectionId,
        deed: Deed,
        what: Result<T, PadRefusal>,
        work: impl FnOnce(&dyn Store, i32, T) -> Result<PadVerdict, StoreError> + Send + 'static,
    ) {
        let Some(staff) = self.user_on(id) else {
            return;
        };
        let what = match what {
            Ok(what) => what,
            Err(why) => return self.tell(id, packet::changed(deed, Err(why))),
        };
        self.ask_then(
            PADS,
            move |store| Ok(change(store, |store| work(store, staff, what))),
            move |hotel, answer, _| {
                let (verdict, sounds) = answer.unwrap_or((Err(PadRefusal::Failed), None));
                hotel.tell(id, packet::changed(deed, verdict));
                if verdict.is_ok() {
                    hotel.know_pads(sounds);
                }
            },
        );
    }

    /// There are these pads now, if that is known. Everybody in a room with pads is told.
    pub(super) fn know_pads(&mut self, sounds: Option<Vec<Sound>>) {
        if let Some(sounds) = sounds {
            self.soundboard.replace(sounds);
        }
        for id in self.everybody() {
            let room = self.whereabouts(id);
            if room.is_some_and(|(room, _)| self.openness_of(room) != Pressers::Off) {
                self.tell_pads(id);
            }
        }
    }

    /// Somebody has the folder with sounds gone through.
    pub(super) fn gather_sounds(&self, by: &Typist) {
        let care = self.house.sounds.clone();
        let Some(staff) = self.user_on(by.id) else {
            return;
        };
        if care.sounds.is_empty() || care.manifest.is_empty() {
            self.answer(
                by,
                "commands.error.cmd_update_soundboard.not_configured",
                "Set soundboard.sync.sounds.path and soundboard.sync.manifest.path in emulator_settings first.",
            );
            return;
        }
        let has_rank = self.ranks.find(care.rank).is_some();
        let by = by.clone();
        self.ask_then(
            PADS,
            move |store| {
                let report = gather(store, &care, staff, has_rank);
                Ok((report, known(store)))
            },
            move |hotel, answer, _| {
                let answer = answer.map_err(|error| error.to_string());
                match answer.and_then(|(report, sounds)| {
                    Ok((report.map_err(|error| error.to_string())?, sounds))
                }) {
                    Ok((report, sounds)) => {
                        hotel.know_pads(sounds);
                        hotel.tell_gathered(&by, &report);
                    }
                    Err(error) => {
                        tracing::error!(%error, "the folder with sounds is not gone through");
                        let text = hotel.texts.say(
                            "commands.error.cmd_update_soundboard.failed",
                            "The soundboard folder could not be read: %error%",
                        );
                        hotel.notify(by.id, text.replace("%error%", &error));
                    }
                }
            },
        );
    }

    fn tell_gathered(&self, by: &Typist, report: &Report) {
        let text = self.texts.say(
            "commands.success.cmd_update_soundboard",
            "Soundboard updated: %added% new pads, %renamed% files renamed, %manifest% manifest entries added, %unchanged% unchanged.",
        );
        let numbers = [
            ("%added%", report.added.len()),
            ("%renamed%", report.renamed.len()),
            ("%manifest%", report.listed.len()),
            ("%unchanged%", report.unchanged),
        ];
        let text = numbers.iter().fold(text, |text, (sign, number)| {
            text.replace(sign, &number.to_string())
        });
        self.notify(by.id, text);
        if report.has_stopped {
            self.answer(
                by,
                "commands.error.cmd_update_soundboard.catalog_stopped",
                "Some pads were not added: the catalog is full or the database refused them.",
            );
        }
    }
}
