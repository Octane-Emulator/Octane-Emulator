//! The video that is on in a room. See [`broadcast`](crate::broadcast).

use polaris_game::Rights;
use polaris_net::ConnectionId;
use polaris_protocol::{Packet, WriteError};

use super::Hotel;
use super::entrance::key;
use super::rooms::OpenRoom;
use crate::broadcast::{Showing, packet};
use crate::session::VideoRequest;

impl Hotel {
    /// A client asks something about the video in the room somebody is in.
    pub(super) fn use_video(&mut self, id: ConnectionId, request: VideoRequest) {
        let Some(guest) = self.guest(id) else { return };
        let Some(stay) = guest.stay() else { return };
        let (room, rights) = (stay.room, stay.rights);
        let (user, name) = (guest.account.id, guest.account.name.clone());
        let Some(open) = self.open.get_mut(&room) else {
            return;
        };
        match request {
            VideoRequest::Play(video, list) => {
                if !open.record.shows_videos || rights == Rights::None {
                    return;
                }
                let list = Showing::listed(list);
                let showing = Showing::started(&video, (user, &name), list.clone());
                let news = match &showing {
                    Some(showing) => packet::shown(showing),
                    None => packet::over(&name, &list),
                };
                open.watching.showing = showing;
                self.tell_people_in(room, news);
            }
            VideoRequest::Watch(watches) => {
                if open.watching.watch(user, watches) {
                    let news = packet::watchers(&open.watching.watchers);
                    self.tell_people_in(room, news);
                }
            }
            VideoRequest::Allow(are_allowed) if rights == Rights::Owner => {
                open.record.shows_videos = are_allowed;
                let was_on = !are_allowed && open.watching.showing.take().is_some();
                self.desk
                    .note(key(room), "whether a room has videos", move |store| {
                        store.allow_videos(room, are_allowed)
                    });
                self.tell_people_in(room, packet::allowed(are_allowed));
                if was_on {
                    self.tell_people_in(room, packet::over("", &[]));
                }
            }
            VideoRequest::Allow(_) => {}
        }
    }

    /// A box starts a video, or ends what is on. It does so in the name of whoever owns the room.
    pub(super) fn show_video(&mut self, room: i32, video: Option<&str>) {
        let Some(open) = self.open.get_mut(&room) else {
            return;
        };
        if !open.record.shows_videos {
            return;
        }
        let owner = (open.record.owner_id, open.record.owner_name.as_str());
        let showing = Showing::started(video.unwrap_or_default(), owner, Vec::new());
        let news = match &showing {
            Some(showing) => packet::shown(showing),
            None => packet::over("", &[]),
        };
        open.watching.showing = showing;
        self.tell_people_in(room, news);
    }

    /// Somebody is out of a room. What they have started is over.
    pub(super) fn stop_watching(&mut self, room: i32, user: i32) {
        let Some(open) = self.open.get_mut(&room) else {
            return;
        };
        let is_over = open.watching.ends_with(user);
        let watched = open.watching.watch(user, false);
        let left = watched.then(|| packet::watchers(&open.watching.watchers));
        if is_over {
            self.tell_people_in(room, packet::over("", &[]));
        }
        if let Some(left) = left {
            self.tell_people_in(room, left);
        }
    }

    fn tell_people_in(&self, room: i32, news: Result<Packet, WriteError>) {
        let news = match news {
            Ok(news) => news,
            Err(error) => {
                tracing::error!(room, %error, "nobody can be told what is on");
                return;
            }
        };
        for id in self.people_in(room) {
            self.tell(id, Ok(news.clone()));
        }
    }
}

/// What somebody who comes in is told of what is on.
pub(super) fn whats_on(open: &OpenRoom) -> impl Iterator<Item = Result<Packet, WriteError>> {
    let watching = &open.watching;
    let shown = watching.showing.as_ref().map(packet::shown);
    let watchers = &watching.watchers;
    let watchers = (!watchers.is_empty()).then(|| packet::watchers(watchers));
    std::iter::once(packet::allowed(open.record.shows_videos))
        .chain(shown)
        .chain(watchers)
}
