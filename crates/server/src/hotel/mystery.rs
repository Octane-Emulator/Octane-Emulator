//! What is in boxes that two people open together, and what people write on trophies.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher as _;

use octane_game::furniture::Mount;
use octane_game::{Command, ItemId, Pair};
use octane_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::furniture::{Haul, StoredItem, packet};
use crate::shop::Wing;
use crate::store::StoreError;

/// Something that has become of a box that two people have opened.
#[derive(Debug)]
pub enum News {
    /// It is known what may be in it.
    Chances(i32, Pair, Result<Vec<(i32, i32)>, StoreError>),
    /// It is written down what both have got.
    SharedOut(i32, Pair, Result<Option<[Vec<StoredItem>; 2]>, StoreError>),
}

/// Draws one of these, each as likely as it weighs. What weighs nothing weighs one.
fn draw(chances: &[(i32, i32)], luck: u64) -> Option<i32> {
    let weight = |&(_, weight): &(i32, i32)| u64::try_from(weight.max(1)).unwrap_or(1);
    let all = chances.iter().map(weight).sum::<u64>();
    let mut left = luck.checked_rem(all)?;
    let drawn = chances.iter().find(|chance| {
        let is_it = left < weight(chance);
        left = left.saturating_sub(weight(chance));
        is_it
    });
    drawn.map(|&(offer, _)| offer)
}

impl Hotel {
    /// Somebody writes on a trophy.
    pub(super) fn engrave(&self, id: ConnectionId, item: ItemId, text: &str, now: Moment) {
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        self.mute_for_text(id, text);
        let text = self.engraving(&account.name, &self.censored(text), now);
        self.act(id, |visit| Command::Engrave(visit, item, text));
    }

    /// Two people have opened a box together.
    pub(super) fn unlocked(&self, room: i32, pair: Pair) {
        self.desk.ask(
            MOVABLES,
            move |store| store.mysteries(pair.colour),
            move |chances| Message::Mystery(News::Chances(room, pair, chances)),
        );
    }

    /// The database is done with something about it.
    pub(super) fn mystery_moved(&mut self, news: News, now: Moment) {
        match news {
            News::Chances(room, pair, Ok(chances)) => self.share_out(room, pair, &chances),
            News::SharedOut(room, pair, Ok(Some(shares))) => {
                self.tell_room(room, Command::Unlocked(pair, true));
                for (user, share) in [pair.owner, pair.keeper].into_iter().zip(shares) {
                    self.hand_share(user, share, now);
                }
            }
            News::SharedOut(room, pair, Ok(None)) => {
                self.tell_room(room, Command::Unlocked(pair, false));
            }
            News::Chances(room, pair, Err(error)) | News::SharedOut(room, pair, Err(error)) => {
                let casket = pair.casket.get();
                tracing::error!(casket, %error, "a mystery box stays shut");
                self.tell_room(room, Command::Unlocked(pair, false));
            }
        }
    }

    /// Draws for both. Without something for each of them nothing is used up.
    fn share_out(&self, room: i32, pair: Pair, chances: &[(i32, i32)]) {
        let luck = RandomState::new();
        let prizes = [pair.owner, pair.keeper].map(|user| {
            let offer = draw(chances, luck.hash_one(user))?;
            let offer = self.shop.offer(Wing::Normal, offer)?;
            Some(offer.articles.clone()).filter(|articles| !articles.is_empty())
        });
        let [Some(one), Some(other)] = prizes else {
            self.tell_room(room, Command::Unlocked(pair, false));
            let text = self.texts.say(
                "furniture.mysterybox.no_prizes",
                "This box has no prizes yet. Nothing was used up.",
            );
            for user in [pair.owner, pair.keeper] {
                if let Some(&id) = self.connections.get(&user) {
                    self.notify(id, text.clone());
                }
            }
            return;
        };
        let haul = Haul {
            spent: [
                (pair.casket.get(), pair.owner),
                (pair.key.get(), pair.keeper),
            ],
            prizes: [one, other],
        };
        self.desk.ask(
            MOVABLES,
            move |store| store.share_out(&haul),
            move |shares| Message::Mystery(News::SharedOut(room, pair, shares)),
        );
    }

    fn hand_share(&mut self, user: i32, share: Vec<StoredItem>, now: Moment) {
        let items = self.catalogue.items(share, now.seconds());
        self.studio.show(items.iter().map(|item| &item.definition));
        let first = items.first().map(|item| &item.definition);
        let (hangs, sprite) = first.map_or((false, 0), |first| {
            (first.mount == Mount::Wall, first.sprite)
        });
        let Some(session) = self.session_of(user) else {
            return;
        };
        for item in &items {
            session.send(packet::items_are_new([item.id].into_iter()));
        }
        if !items.is_empty() {
            session.send(packet::out_of_date());
        }
        session.send(packet::mystery_prize(hangs, sprite));
        if let Some(guest) = session.guest() {
            for item in items {
                guest.furniture.add(item);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::draw;

    #[test]
    fn each_is_drawn_as_often_as_it_weighs() {
        let chances = [(7, 2), (8, 0), (9, 1)];
        let drawn = [0, 1, 2, 3, 4].map(|luck| draw(&chances, luck));
        assert_eq!(drawn, [7, 7, 8, 9, 7].map(Some));
        assert_eq!(draw(&[], 5), None);
    }
}
