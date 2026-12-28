//! Photos as they are kept without a database.

use polaris_server::camera::{Exposure, Purchase};
use polaris_server::purse::{Booked, Booking, Verdict};
use polaris_server::sample;
use polaris_server::shop::Receipt;

use crate::memory::Tables;

impl Tables {
    pub(crate) fn buy_photo(&mut self, purchase: &Purchase) -> Option<Receipt> {
        let Verdict::Done(lines) = self.book_money(&purchase.price) else {
            return None;
        };
        let id = self.furniture.keys().max().map_or(1, |last| last + 1);
        let mut stored = sample::stored(id, purchase.user);
        stored.article = purchase.article;
        stored.state = purchase.data.replace("%id%", &id.to_string());
        stored.place.room = 0;
        self.furniture.insert(id, stored.clone());
        let paid = purchase.price.iter().zip(lines);
        Some(Receipt {
            furniture: vec![stored],
            paid: paid
                .map(|(booking, line)| (booking.currency, booking.amount, line))
                .collect(),
            ..Receipt::default()
        })
    }

    pub(crate) fn publish_photo(
        &mut self,
        photo: &Exposure,
        price: &[Booking],
    ) -> Option<Vec<Booked>> {
        let Verdict::Done(lines) = self.book_money(price) else {
            return None;
        };
        self.published.push(photo.clone());
        Some(lines)
    }

    pub(crate) fn enter_photo(&mut self, photo: &Exposure, most: i32) -> bool {
        let theirs = self.entered.iter().filter(|one| one.user == photo.user);
        if theirs.count() >= usize::try_from(most).unwrap() {
            return false;
        }
        self.entered.push(photo.clone());
        true
    }
}
