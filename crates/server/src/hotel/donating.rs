//! Furniture that staff give themselves, to try something with it.
//!
//! There is a window for that in the creator tools of clients. A hotel has to allow it, which none does unless it says so, and
//! nobody gets anything that there is only so much of.

use polaris_game::furniture::Mount;
use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Moment};
use crate::furniture::StoredItem;
use crate::furniture::packet::{items_are_new, out_of_date};
use crate::session::Donation;
use crate::wired::packet::{Donated, donated};

/// Whoever holds this may.
const MAY: &str = "acc_debug";

/// What all posters are called. Which one it is is said beside it.
const POSTER: &str = "poster";

/// How long the name of a poster can be.
const LONGEST_POSTER: usize = 20;

/// Which poster it is to be, if what is to be made is one. Anything else begins as it always does, or somebody could have
/// it in whichever state they like.
fn poster<'a>(name: &str, sent: &'a str) -> &'a str {
    let sent = sent.trim_matches(|sign| sign <= ' ');
    let is_sign = |sign: u8| sign.is_ascii_alphanumeric() || sign == b'_';
    let is_one = (1..=LONGEST_POSTER).contains(&sent.len()) && sent.bytes().all(is_sign);
    if name.eq_ignore_ascii_case(POSTER) && is_one {
        sent
    } else {
        ""
    }
}

impl Hotel {
    /// Somebody wants so much of some furniture for nothing.
    pub(super) fn donate(&self, id: ConnectionId, donation: &Donation) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let user = guest.account.id;
        let Some(most) = self
            .house
            .donations
            .filter(|_| guest.account.rank.holds(MAY))
        else {
            self.tell(id, donated(Donated::NotAllowed));
            return;
        };
        let amount = u16::try_from(donation.amount).ok();
        let amount = amount.filter(|amount| (1..=most).contains(amount));
        let mount = if donation.hangs {
            Mount::Wall
        } else {
            Mount::Floor
        };
        let article = self.catalogue.drawn_as(donation.sprite, mount);
        let article = article.filter(|article| !self.shop.has_an_end_to(article.definition.id));
        let (Some(amount), Some(article)) = (amount, article) else {
            self.tell(id, donated(Donated::Failed));
            return;
        };
        let state = poster(&article.definition.name, &donation.poster).to_owned();
        let article = article.definition.id;
        self.ask_then(
            MOVABLES,
            move |store| store.donate(user, article, &state, amount),
            move |hotel, made, now| {
                let made = made.unwrap_or_else(|error| {
                    tracing::error!(user, article, %error, "nobody can have it for nothing");
                    Vec::new()
                });
                hotel.has_donated(id, user, made, now);
            },
        );
    }

    /// It is made, or none of it is.
    fn has_donated(&mut self, id: ConnectionId, user: i32, made: Vec<StoredItem>, now: Moment) {
        let answer = if made.is_empty() {
            Donated::Failed
        } else {
            tracing::info!(
                user,
                article = made.first().map(|item| item.article),
                amount = made.len(),
                "has furniture for nothing"
            );
            Donated::Done
        };
        // They may have come back by another connection.
        if let Some(&here) = self.connections.get(&user).filter(|_| !made.is_empty()) {
            let items = self.catalogue.items(made, now.seconds());
            self.studio.show(items.iter().map(|item| &item.definition));
            self.tell(here, items_are_new(items.iter().map(|item| item.id)));
            self.tell(here, out_of_date());
            if let Some(guest) = self.guest_mut(here) {
                for item in items {
                    guest.furniture.add(item);
                }
            }
        }
        self.tell(id, donated(answer));
    }
}

#[cfg(test)]
mod tests {
    use super::poster;

    #[test]
    fn only_a_poster_is_one_of_many() {
        assert_eq!(poster("poster", " 12 "), "12");
        assert_eq!(poster("Poster", "a_1"), "a_1");
        assert_eq!(poster("poster", &"1".repeat(20)).len(), 20);
        for sent in ["", "1;2", "a b", "è", &"1".repeat(21)] {
            assert_eq!(poster("poster", sent), "", "{sent}");
        }
        assert_eq!(poster("dice", "3"), "");
    }
}
