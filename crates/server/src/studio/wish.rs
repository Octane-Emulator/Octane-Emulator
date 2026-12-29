//! What somebody asks of the shop, and whether it can be meant.
//!
//! What is wrong is told in the order the emulator finds it in. That what every change comes with cannot be
//! read ends it without a word, but only once it comes to that.

use super::html;
use super::judge::is_layout;
use super::{Answer, Envelope, Job, OfferDraft, PageDraft, PageRecord, Side, Task};
use crate::cinema::cut;
use crate::soundboard::folder::is_blank;
use crate::soundboard::trim;

/// The most offers whose place is changed at once.
const MOST_PLACES: i32 = 1000;

const LONGEST_CAPTION: usize = 128;
const LONGEST_NAME: usize = 25;
const LONGEST_HEADLINE: usize = 1024;
const LONGEST_TEASER: usize = 64;
const LONGEST_SPECIAL: usize = 2048;
const LONGEST_TEXT: usize = 8192;
const LONGEST_INCLUDES: usize = 128;
const LONGEST_CONTENTS: usize = 512;
const LONGEST_DETAILS: usize = 1024;

const MOST_PIECES: usize = 100;
const MOST_MONEY: i32 = 1_000_000_000;
const MOST_OF_IT: i32 = 10_000;
const MOST_KINDS_OF_MONEY: i32 = 10_000;
const LARGEST_EDITION: i32 = 1_000_000;
const LAST_PLACE: i32 = 1_000_000;

/// A page as somebody has typed it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WrittenPage {
    /// Which shop it is in, or `None` for both.
    pub side: Option<Side>,
    /// In which it says it is.
    pub mode: String,
    /// What it is, with every text there.
    pub draft: PageDraft,
}

/// An offer as somebody has typed it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WrittenOffer {
    /// Which shop it is in, or `None` for both.
    pub side: Option<Side>,
    /// Whether it is for the club: 0 or 1.
    pub is_for_the_club: i32,
    /// What it is, with every text there.
    pub draft: OfferDraft,
}

/// Something somebody asks, as it came in. What it comes with is `None` when that cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    /// A new page.
    CreatePage(Box<WrittenPage>, Option<Envelope>),
    /// Another content for a page.
    SavePage(i32, Box<WrittenPage>, Option<Envelope>),
    /// Something new on a page.
    CreateOffer(Box<WrittenOffer>, Option<Envelope>),
    /// Another content for an offer.
    SaveOffer(i32, Box<WrittenOffer>, Option<Envelope>),
    /// An offer is to go.
    DeleteOffer(i32, Option<Side>, Option<Envelope>),
    /// An offer has another place.
    MoveOffer(i32, i32, Option<Side>, Option<Envelope>),
    /// Many offers have. How many there would be, and those there are.
    Reorder(i32, Vec<(i32, i32)>, Option<Side>, Option<Envelope>),
    /// Everything is made known at once, as it was long ago.
    Publish,
    /// Something nothing can be wrong with yet.
    Job(Box<Job>),
}

/// What is to be done, what is wrong with it, or nothing at all. Whether there is some furniture is asked.
pub fn considered(wish: Wish, is_article: impl Fn(i32) -> bool) -> Option<Result<Job, Answer>> {
    let (task, envelope) = match wish {
        Wish::Job(job) => return Some(Ok(*job)),
        Wish::Publish => {
            let why =
                "Legacy publish is disabled; validate and publish the shared Catalog Studio draft";
            return Some(Err(Answer::refused(why)));
        }
        Wish::SavePage(id, page, envelope) => {
            let envelope = envelope?;
            let page = match page.checked(false) {
                Ok(page) => page,
                Err(why) => return Some(Err(why)),
            };
            let side = page.side.filter(|_| id > 0)?;
            let draft = page.draft;
            (
                Task::SavePage(Box::new(PageRecord { side, id, draft })),
                envelope,
            )
        }
        Wish::CreatePage(page, envelope) => {
            let page = match page.checked(true) {
                Ok(page) => page,
                Err(why) => return Some(Err(why)),
            };
            let envelope = envelope?;
            if page.draft.parent == 0 || page.draft.parent < -1 {
                return Some(Err(Answer::refused("Invalid parent page id")));
            }
            (Task::CreatePage(page.side, Box::new(page.draft)), envelope)
        }
        Wish::CreateOffer(offer, envelope) => {
            let side = offer.side;
            match offer.checked(envelope, is_article)? {
                Ok((offer, envelope)) => (Task::CreateOffer(side, Box::new(offer)), envelope),
                Err(why) => return Some(Err(why)),
            }
        }
        Wish::SaveOffer(..) | Wish::DeleteOffer(..) | Wish::MoveOffer(..) | Wish::Reorder(..) => {
            return considered_offer(wish, is_article);
        }
    };
    Some(Ok(Job::Task(task, envelope)))
}

/// The same for what is done with offers there are.
fn considered_offer(wish: Wish, is_article: impl Fn(i32) -> bool) -> Option<Result<Job, Answer>> {
    let is_unknown = |id: i32| id <= 0;
    let unknown = || Some(Err(Answer::refused("Invalid offer id")));
    let (task, envelope) = match wish {
        Wish::SaveOffer(id, ..) | Wish::DeleteOffer(id, ..) | Wish::MoveOffer(id, ..)
            if is_unknown(id) =>
        {
            return unknown();
        }
        Wish::SaveOffer(id, offer, envelope) => {
            let (side, edition) = (offer.side, offer.draft.edition);
            match offer.checked(envelope, is_article)? {
                Ok((offer, envelope)) => {
                    let task = Task::SaveOffer(side, id, Box::new(offer), edition);
                    (task, envelope)
                }
                Err(why) => return Some(Err(why)),
            }
        }
        Wish::DeleteOffer(id, side, envelope) => (Task::DeleteOffer(side, id), envelope?),
        Wish::MoveOffer(id, position, side, envelope) => {
            let patch = super::Patch::Position(position.max(0));
            let envelope = envelope?;
            (Task::Patch(side?, id, patch), envelope)
        }
        Wish::Reorder(count, places, side, envelope) => {
            if !(1..=MOST_PLACES).contains(&count) {
                return Some(Err(Answer::refused("Invalid reorder batch size")));
            }
            (Task::Reorder(side, places), envelope?)
        }
        _ => return None,
    };
    Some(Ok(Job::Task(task, envelope)))
}

impl Wish {
    /// Who may ask nothing at all is told so.
    #[must_use]
    pub fn forbidden() -> Answer {
        Answer::refused("No permission")
    }
}

impl WrittenPage {
    /// The same within what a page may be.
    fn checked(mut self, is_new: bool) -> Result<Self, Answer> {
        let draft = &mut self.draft;
        let layout = draft.layout.as_deref().unwrap_or_default();
        if !is_layout(layout) {
            return Err(Answer::refused(format!("Invalid layout: {layout}")));
        }
        draft.icon = draft.icon.max(0);
        draft.icon_color = draft.icon_color.max(0);
        draft.min_rank = draft.min_rank.max(1);
        draft.room = draft.room.max(0);
        shorten(&mut draft.caption, LONGEST_CAPTION);
        if is_new {
            let caption = draft.caption.as_deref().map(trim).unwrap_or_default();
            if caption.is_empty() {
                return Err(Answer::refused("Page caption is required"));
            }
            draft.caption = Some(caption.to_owned());
        }
        shorten(&mut draft.name, LONGEST_NAME);
        shorten(&mut draft.special, LONGEST_SPECIAL);
        for (text, longest) in [
            (&mut draft.headline, LONGEST_HEADLINE),
            (&mut draft.teaser, LONGEST_TEASER),
            (&mut draft.first_text, LONGEST_TEXT),
            (&mut draft.second_text, LONGEST_TEXT),
            (&mut draft.details, LONGEST_TEXT),
            (&mut draft.teaser_text, LONGEST_TEXT),
        ] {
            let clean = html::clean(text.as_deref().unwrap_or_default());
            *text = Some(cut(&clean, longest));
        }
        let includes = included(draft.includes.as_deref().unwrap_or_default());
        let includes = includes.ok_or_else(|| Answer::refused("Invalid included page IDs"))?;
        draft.includes = Some(includes);
        draft.mode = Some(std::mem::take(&mut self.mode));
        Ok(self)
    }
}

fn shorten(text: &mut Option<String>, longest: usize) {
    *text = Some(cut(text.as_deref().unwrap_or_default(), longest));
}

/// A text without any blanks.
fn packed(text: &str) -> String {
    let is_space = |sign: char| matches!(sign, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r');
    trim(text).chars().filter(|&sign| !is_space(sign)).collect()
}

/// What stands between commas, without what is empty at the end.
fn parts(text: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = text.split([';', ',']).collect();
    while parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    parts
}

fn included(text: &str) -> Option<String> {
    let text = packed(text);
    if text.is_empty() {
        return Some(text);
    }
    if text.encode_utf16().count() > LONGEST_INCLUDES {
        return None;
    }
    let numbers = parts(&text).into_iter().map(|part| {
        let number: i32 = part.parse().ok()?;
        (number > 0).then(|| number.to_string())
    });
    let numbers: Option<Vec<String>> = numbers.collect();
    Some(numbers?.join(";"))
}

fn contents(text: &str) -> Option<String> {
    let text = packed(text);
    if text.is_empty() {
        return Some(text);
    }
    let parts = parts(&text);
    let is_too_much = text.encode_utf16().count() > LONGEST_CONTENTS || parts.len() > MOST_PIECES;
    if is_too_much || parts.is_empty() {
        return None;
    }
    let is_good = |part: &&str| {
        let mut numbers = part.strip_prefix('@').unwrap_or(part).split(':');
        let number = numbers.next().and_then(|number| number.parse().ok());
        let is_some = number.is_some_and(|number: i32| number > 0);
        let amount = numbers.next().map(str::parse);
        let is_amount =
            |amount: Result<i32, _>| amount.is_ok_and(|it| (1..=MOST_OF_IT).contains(&it));
        is_some && amount.is_none_or(is_amount) && numbers.next().is_none()
    };
    parts.iter().all(is_good).then(|| parts.join(";"))
}

impl WrittenOffer {
    /// What it is with what it comes with, if there is all it is made of.
    fn checked(
        self,
        envelope: Option<Envelope>,
        is_article: impl Fn(i32) -> bool,
    ) -> Option<Result<(OfferDraft, Envelope), Answer>> {
        let Some(draft) = self.within_reason() else {
            return Some(Err(Answer::refused("Invalid offer payload")));
        };
        let envelope = envelope?;
        let contents = draft.contents.as_deref().unwrap_or_default();
        let articles = contents.split(';').filter(|part| !part.starts_with('@'));
        let mut articles = articles.filter_map(|part| part.split(':').next()?.parse::<i32>().ok());
        if let Some(missing) = articles.find(|&article| !is_article(article)) {
            let why = format!("Base item not found: {missing}");
            return Some(Err(Answer::refused(why)));
        }
        Some(Ok((draft, envelope)))
    }

    fn within_reason(self) -> Option<OfferDraft> {
        let mut draft = self.draft;
        let contents = contents(draft.contents.as_deref().unwrap_or_default())?;
        let is_lent = self.side == Some(Side::Builders);
        shorten(&mut draft.name, LONGEST_CAPTION);
        shorten(&mut draft.details, LONGEST_DETAILS);
        if draft.page <= 0
            || (!is_lent && contents.is_empty())
            || draft.name.as_deref().is_none_or(is_blank)
            || !(-LAST_PLACE..=LAST_PLACE).contains(&draft.position)
        {
            return None;
        }
        draft.contents = Some(contents);
        if is_lent {
            return Some(OfferDraft {
                credits: 0,
                points: 0,
                currency: 0,
                amount: 1,
                edition: 0,
                finds: -1,
                song: 0,
                is_cheaper_by_the_dozen: true,
                is_for_the_club: false,
                ..draft
            });
        }
        let is_fine = (0..=MOST_MONEY).contains(&draft.credits)
            && (0..=MOST_MONEY).contains(&draft.points)
            && (0..=MOST_KINDS_OF_MONEY).contains(&draft.currency)
            && (1..=MOST_OF_IT).contains(&draft.amount)
            && (0..=1).contains(&self.is_for_the_club)
            && draft.finds >= -1
            && (0..=MOST_MONEY).contains(&draft.song)
            && (0..=LARGEST_EDITION).contains(&draft.edition);
        draft.is_for_the_club = self.is_for_the_club == 1;
        is_fine.then_some(draft)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_that_are_included_are_numbers() {
        assert_eq!(included(" 1, 2;+3;; ").as_deref(), Some("1;2;3"));
        assert_eq!(included(";").as_deref(), Some(""));
        assert_eq!(included(";1"), None);
        assert_eq!(included("0"), None);
        assert_eq!(included(&"1;".repeat(65)), None);
    }

    #[test]
    fn what_is_in_an_offer_has_a_number_and_perhaps_an_amount() {
        assert_eq!(contents(" 1:2 ,@3 , 4").as_deref(), Some("1:2;@3;4"));
        assert_eq!(contents("").as_deref(), Some(""));
        for wrong in [";", ";1", "1:0", "1:10001", "1:2:3", "x", "@", "1:", "-1"] {
            assert_eq!(contents(wrong), None, "{wrong}");
        }
    }
}
