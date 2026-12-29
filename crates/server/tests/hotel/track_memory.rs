//! Reward tracks, without a database.

use std::collections::{BTreeMap, BTreeSet};

use polaris_server::prize::Present;
use polaris_server::purse::{Booking, Verdict};
use polaris_server::shop::Receipt;
use polaris_server::track::edit::Edit;
use polaris_server::track::{Paid, Times, Track};

use crate::memory::Tables;

/// The tracks there are, and how far people are on them.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    pub(crate) all: Vec<Track>,
    /// How many points people have, and whether they have paid, by their numbers and the track.
    pub(crate) points: BTreeMap<(i32, String), (i32, bool)>,
    /// How often people have done what, by their numbers and the task.
    pub(crate) times: BTreeMap<(i32, String), Times>,
    /// Who has taken which prize of which track.
    pub(crate) taken: BTreeSet<(i32, String, String)>,
}

impl Kept {
    pub(crate) fn count_taken(&self) -> BTreeMap<(String, String), i32> {
        let mut counts = BTreeMap::new();
        for (_, track, prize) in &self.taken {
            *counts.entry((track.clone(), prize.clone())).or_default() += 1;
        }
        counts
    }

    fn track(&mut self, id: &str) -> &mut Track {
        self.all.iter_mut().find(|track| track.id == id).unwrap()
    }

    pub(crate) fn edit(&mut self, edit: &Edit) -> bool {
        match edit {
            Edit::Track(form) => {
                self.all.push(Track {
                    id: form.id.clone(),
                    theme: form.theme.clone(),
                    is_on: form.is_on,
                    ..Track::default()
                });
            }
            Edit::Task(track, task) => {
                self.track(track).tasks.push(task.clone());
                return true;
            }
            Edit::Prize(track, prize) => self.track(track).prizes.push(prize.clone()),
            Edit::Texts(track, texts) => self.track(track).texts = texts.clone(),
            Edit::Delete { track, .. } => self.all.retain(|known| known.id != *track),
        }
        false
    }
}

impl Tables {
    pub(crate) fn claim_prize(
        &mut self,
        present: &Present,
        (track, prize): (&str, &str),
    ) -> Option<Receipt> {
        let taken = (present.user, track.to_owned(), prize.to_owned());
        if self.tracks.taken.contains(&taken) {
            return None;
        }
        let receipt = self.hand_out(present)?;
        self.tracks.taken.insert(taken);
        Some(receipt)
    }

    pub(crate) fn upgrade_track(&mut self, user: i32, track: &str, price: &[Booking]) -> Paid {
        let which = (user, track.to_owned());
        let kept = self.tracks.points.get(&which).copied().unwrap_or_default();
        if kept.1 {
            return Paid::Had;
        }
        let Verdict::Done(lines) = self.book_money(price) else {
            return Paid::TooPoor;
        };
        self.tracks.points.insert(which, (kept.0, true));
        let paid = price.iter().zip(lines);
        let paid = paid.map(|(booking, line)| (booking.currency, booking.amount, line));
        Paid::Done(paid.collect())
    }
}
