//! Asking people the poll of a room. See [`poll`](crate::poll).

use polaris_game::Command;
use polaris_net::ConnectionId;
use polaris_protocol::Packet;

use super::entrance::key;
use super::{Hotel, OpenRoom};
use crate::poll::{Earned, Poll, Polls, Reply, packet};
use crate::room::{RoomRecord, Standing};
use crate::session::PollRequest;
use crate::shop::notice;

/// What somebody who comes in is asked: the poll of the room, unless they have answered it. `room` is how the database had it
/// when it said whether they had.
pub(super) fn offer(
    polls: &Polls,
    open: &OpenRoom,
    room: &RoomRecord,
    standing: Standing,
) -> Option<Packet> {
    let id = open.record.poll;
    if id <= 0 || standing.has_answered && room.poll == id {
        return None;
    }
    let offer = packet::offer(polls.get(id)?);
    offer
        .inspect_err(|error| tracing::error!(poll = id, %error, "a poll cannot be offered"))
        .ok()
}

impl Hotel {
    /// A client asks or answers something about a poll.
    pub(super) fn use_polls(&mut self, id: ConnectionId, request: PollRequest) {
        match request {
            PollRequest::Read(poll) => {
                let poll = self.poll_here(id, poll);
                self.tell(id, poll.map_or_else(packet::refused, packet::contents));
            }
            PollRequest::Decline(poll) => self.decline_poll(id, poll),
            PollRequest::Answer(Some(reply)) if reply.is_vote() => {
                if let Some(is_yes) = reply.vote() {
                    self.act(id, |visit| Command::Vote(visit, is_yes));
                }
            }
            PollRequest::Answer(Some(reply)) => self.answer_poll(id, reply),
            PollRequest::Answer(None) => {}
        }
    }

    /// The poll with this number, if it is that of the room somebody is in.
    fn poll_here(&self, id: ConnectionId, poll: i32) -> Option<&Poll> {
        let stay = self.guest(id)?.stay()?;
        let open = self.open.get(&stay.room)?;
        let poll = Some(poll).filter(|&poll| open.record.poll == poll)?;
        self.polls.get(poll)
    }

    fn decline_poll(&self, id: ConnectionId, poll: i32) {
        if let (Some(user), Some(_)) = (self.user_on(id), self.poll_here(id, poll)) {
            self.desk
                .note(key(user), "that somebody declines a poll", move |store| {
                    store.decline_poll(user, poll)
                });
        }
    }

    fn answer_poll(&self, id: ConnectionId, reply: Reply) {
        let (Some(user), Some(poll)) = (self.user_on(id), self.poll_here(id, reply.poll)) else {
            return;
        };
        if !poll.asks(reply.question) {
            return;
        }
        let finish = poll.prize_after(reply.question);
        self.ask_then(
            key(user),
            move |store| store.answer_poll(user, &reply, finish.as_ref()),
            move |hotel, earned, _| match earned {
                Ok(None) => {}
                Ok(Some(Earned::Before)) => hotel.tell(id, packet::earned(false)),
                Ok(Some(Earned::Badge(badge))) => {
                    hotel.tell(id, notice::badge(&badge));
                    hotel.tell(id, packet::earned(true));
                }
                Err(error) => tracing::error!(user, %error, "an answer to a poll is lost"),
            },
        );
    }
}
