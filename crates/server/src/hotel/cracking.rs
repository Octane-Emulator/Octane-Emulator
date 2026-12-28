//! What comes out of things that people strike until they break.

use polaris_game::furniture::{ItemId, Membership, Mount};
use polaris_game::{Broken, Command};

use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::club::{Bill, Club, Joined, Joining};
use crate::furniture::{Make, Remains, StoredItem, packet};
use crate::lending::Allotment;
use crate::purse::Currency;
use crate::store::StoreError;

const SECONDS_IN_A_DAY: i32 = 86_400;

/// Something that has become of what somebody has broken.
#[derive(Debug)]
pub enum News {
    /// What was in it is written down.
    Emptied {
        /// The room it is in.
        room: i32,
        /// What it was.
        broken: Broken,
        /// What was in it, if anything was. `None` when it was not there any more.
        emptied: Result<Option<Vec<StoredItem>>, StoreError>,
    },
    /// Whoever broke it is in a club.
    Joined(Joining, Result<Joined, StoreError>),
}

impl Hotel {
    /// Something is broken, and the room waits for what is in it.
    pub(super) fn broken(&self, room: i32, broken: Broken) {
        let prize = broken.prize;
        let prize = prize.filter(|&prize| self.catalogue.article(prize).is_some());
        let remains = Remains {
            item: broken.item.id.get(),
            is_gone: !broken.is_mended,
            finder: broken.finder,
            state: self.inscribed(prize, broken.text.as_deref()),
            prize,
        };
        self.desk.ask(
            MOVABLES,
            move |store| store.empty_broken(&remains),
            move |emptied| {
                Message::Broken(Box::new(News::Emptied {
                    room,
                    broken,
                    emptied,
                }))
            },
        );
    }

    /// What is on something when it comes out: what somebody has written, if it is a trophy.
    fn inscribed(&self, prize: Option<i32>, text: Option<&str>) -> String {
        let prize = prize.and_then(|prize| self.catalogue.article(prize));
        let is_trophy = prize.is_some_and(|prize| prize.make == Make::Engraved);
        text.filter(|_| is_trophy).unwrap_or_default().to_owned()
    }

    /// The database is done with it.
    pub(super) fn cracking_moved(&mut self, news: News, now: Moment) {
        match news {
            News::Emptied {
                room,
                broken,
                emptied,
            } => match emptied {
                Ok(Some(prize)) => self.emptied(room, &broken, prize, now),
                Ok(None) => {}
                Err(error) => {
                    let item = broken.item.id.get();
                    tracing::error!(item, %error, "what is broken is not emptied");
                }
            },
            News::Joined(joining, joined) => match joined {
                Ok(Joined::Done {
                    membership, is_new, ..
                }) => {
                    if let Some(&id) = self.connections.get(&joining.user) {
                        self.let_in(id, &joining, (membership, is_new), now);
                    }
                }
                Ok(Joined::TooPoor) => {}
                Err(error) => {
                    tracing::error!(user = joining.user, %error, "somebody is not in the club");
                }
            },
        }
    }

    fn emptied(&mut self, room: i32, broken: &Broken, prize: Vec<StoredItem>, now: Moment) {
        self.let_in_for(broken, now);
        let items = self.catalogue.items(prize, now.seconds());
        let prize = items.into_iter().next();
        if let Some(prize) = &prize {
            self.studio.show([&prize.definition]);
        }
        let is_open = self.open.contains_key(&room);
        let id: ItemId = broken.item.id;
        let (in_room, in_hand) = match prize {
            Some(prize)
                if is_open && broken.is_for_the_room && prize.definition.mount == Mount::Floor =>
            {
                (Some(Box::new(prize)), None)
            }
            prize => (None, prize),
        };
        if is_open {
            self.tell_room(room, Command::BreakUp(id, in_room));
        }
        if let Some(prize) = in_hand
            && let Some(session) = self.session_of(broken.finder)
        {
            session.send(packet::items_are_new([prize.id].into_iter()));
            session.send(packet::out_of_date());
            if let Some(guest) = session.guest() {
                guest.furniture.add(prize);
            }
        }
    }

    /// Has whoever broke something be in a club, if it lets them.
    fn let_in_for(&self, broken: &Broken, now: Moment) {
        let cracks = broken.item.definition.service.cracks.as_ref();
        let membership = cracks.and_then(|cracks| cracks.membership);
        let Some((club, days)) = membership.filter(|&(_, days)| days > 0) else {
            return;
        };
        let is_here = self.connections.contains_key(&broken.by);
        let joining = Joining {
            user: broken.by,
            payer: broken.by,
            club: match club {
                Membership::Club => Club::Habbo,
                Membership::Builders => Club::Builders,
            },
            bill: Bill {
                days,
                seconds: days.saturating_mul(SECONDS_IN_A_DAY),
                credits: 0,
                points: 0,
                currency: Currency::CREDITS,
            },
            is_spared: (true, true),
            limits: is_here.then(|| self.limits_in_club(true)),
            allotment: Allotment::default(),
            counts_from: self.house.payday.counts_from(now.seconds()),
            now: now.seconds(),
        };
        self.desk.ask(
            MOVABLES,
            move |store| store.join_club(&joining),
            move |joined| Message::Broken(Box::new(News::Joined(joining, joined))),
        );
    }
}
