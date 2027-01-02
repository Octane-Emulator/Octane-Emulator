//! Watching videos together in a room. See [`cinema`](crate::cinema).

use octane_game::Rights;
use octane_net::ConnectionId;
use octane_protocol::{Packet, WriteError};

use super::Hotel;
use super::entrance::key;
use super::rooms::OpenRoom;
use crate::cinema::{Showing, packet};
use crate::session::CinemaRequest;

/// What is on, for somebody who has just come into a room.
pub(super) fn on_entry(open: &OpenRoom) -> impl Iterator<Item = Packet> + use<> {
    let cinema = &open.cinema;
    let showing = cinema.showing();
    let packets = [
        Some(packet::may_show(open.record.shows_videos)),
        showing.is_on().then(|| packet::showing(showing)),
        (!cinema.watchers().is_empty()).then(|| packet::watchers(&cinema.watchers())),
    ];
    packets.into_iter().flatten().filter_map(Result::ok)
}

impl Hotel {
    /// A client asks something of the videos in the room they are in.
    pub(super) fn attend_cinema(&mut self, id: ConnectionId, asked: &CinemaRequest) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let (user, name) = (guest.account.id, guest.account.name.clone());
        let Some(stay) = guest.stay() else {
            return;
        };
        let (room, rights) = (stay.room, stay.rights);
        let Some(open) = self.open.get_mut(&room) else {
            return;
        };
        match asked {
            CinemaRequest::Show(video, next) => {
                if !open.record.shows_videos || rights == Rights::None {
                    return;
                }
                let showing = Showing::new(video, &name, next);
                open.cinema.show(&showing);
                self.tell_people_in(room, packet::showing(&showing));
            }
            CinemaRequest::Watch(looks) => {
                if open.cinema.watch(user, *looks) {
                    let watchers = packet::watchers(&open.cinema.watchers());
                    self.tell_people_in(room, watchers);
                }
            }
            CinemaRequest::Open(is_open) => {
                if rights == Rights::Owner {
                    self.open_cinema(room, *is_open);
                }
            }
        }
    }

    fn open_cinema(&mut self, room: i32, is_open: bool) {
        let Some(open) = self.open.get_mut(&room) else {
            return;
        };
        open.record.shows_videos = is_open;
        let stops = !is_open && open.cinema.showing().is_on();
        if stops {
            open.cinema.show(&Showing::default());
        }
        self.desk
            .note(key(room), "whether a room shows videos", move |store| {
                store.open_cinema(room, is_open)
            });
        self.tell_people_in(room, packet::may_show(is_open));
        if stops {
            self.tell_people_in(room, packet::showing(&Showing::default()));
        }
    }

    /// A box puts a video on, or ends what is on. It does so in the name of whoever owns the room.
    pub(super) fn show_video(&mut self, room: i32, video: Option<&str>) {
        let Some(open) = self.open.get_mut(&room) else {
            return;
        };
        if !open.record.shows_videos {
            return;
        }
        let owner = &open.record.owner_name;
        let showing = video.map(|video| Showing::new(video, owner, &[]));
        let showing = showing.unwrap_or_default();
        open.cinema.show(&showing);
        self.tell_people_in(room, packet::showing(&showing));
    }

    /// Somebody leaves a room, or has left it.
    pub(super) fn stop_watching(&mut self, id: ConnectionId, room: i32) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let (user, name) = (guest.account.id, guest.account.name.clone());
        let Some(open) = self.open.get_mut(&room) else {
            return;
        };
        let (was_theirs, was_watching) = open.cinema.leave(user, &name);
        let watchers = was_watching.then(|| packet::watchers(&open.cinema.watchers()));
        if was_theirs {
            self.tell_people_in(room, packet::showing(&Showing::default()));
        }
        if let Some(watchers) = watchers {
            self.tell_people_in(room, watchers);
        }
    }

    /// Tells everybody in a room, and those who watch it from outside.
    pub(super) fn tell_people_in(&self, room: i32, packet: Result<Packet, WriteError>) {
        self.show_viewers(room, &packet);
        match packet {
            Ok(packet) => {
                for id in self.people_in(room) {
                    self.tell(id, Ok(packet.clone()));
                }
            }
            Err(error) => tracing::error!(%error, "a room is not told what is on"),
        }
    }
}
