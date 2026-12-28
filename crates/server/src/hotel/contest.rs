//! Competitions between rooms. See [`contest`](crate::contest).

use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Moment};
use crate::command::packet::forward;
use crate::contest::{Answer, Asker, Contest, Question, answer, packet};
use crate::navigator::packet::results;
use crate::navigator::{Block, ListMode, Listing, More, Results, Shelf, busiest};
use crate::room::Access;

/// What the list of rooms is called in the navigator.
const LIST: &str = "competition";

impl Hotel {
    /// A client asks something about the competition.
    pub(super) fn attend_contest(&self, id: ConnectionId, question: Question, now: Moment) {
        let Some(guest) = self.guest(id) else { return };
        let asker = Asker {
            user: guest.account.id,
            room: self.whereabouts(id).map(|(room, _)| room),
            now: now.seconds(),
        };
        let seeker = self.seeker(guest, now);
        // What is in a room is written down by then.
        self.ask_then(
            MOVABLES,
            move |store| {
                let answer = answer(store, asker, &question)?;
                let listed = if let Answer::Rooms { rooms, .. } = &answer {
                    store.shelf(&Shelf::These(rooms.clone()), &seeker)?
                } else {
                    Vec::new()
                };
                Ok((answer, listed))
            },
            move |hotel, answer, now| match answer {
                Ok((answer, listed)) => hotel.answer_contest(id, answer, listed, now),
                Err(error) => {
                    tracing::error!(%error, "nobody knows how the competition stands");
                }
            },
        );
    }

    fn answer_contest(&self, id: ConnectionId, answer: Answer, listed: Vec<Listing>, now: Moment) {
        let packet = match answer {
            Answer::Silence => return,
            Answer::Rooms {
                contest,
                page,
                pages,
                ..
            } => {
                let list = page_of(&contest, listed);
                self.tell(id, results(&list, now.seconds()));
                packet::page(&contest, page, pages)
            }
            Answer::Go(room) => forward(room),
            Answer::MakeRoom => packet::make_room(),
            Answer::IsIn(room) => packet::is_in(room),
            Answer::Standing(contest, standing) => packet::standing(&contest, &standing),
            Answer::Voting(contest, left, has_voted) => packet::voting(&contest, left, has_voted),
        };
        self.tell(id, packet);
    }
}

/// A page of the rooms, as the navigator shows any list: without the hidden ones, and the busiest first.
fn page_of(contest: &Contest, mut rooms: Vec<Listing>) -> Results {
    rooms.retain(|room| room.access != Access::Invisible);
    rooms.sort_by_key(busiest);
    let block = Block {
        code: LIST.to_owned(),
        caption: contest.code.clone(),
        more: More::None,
        is_closed: false,
        mode: ListMode::List,
        rooms,
    };
    Results {
        view: LIST.to_owned(),
        text: contest.code.clone(),
        blocks: vec![block],
    }
}
