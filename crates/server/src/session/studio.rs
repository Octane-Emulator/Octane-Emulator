//! What a client asks to change the shop.
//!
//! What is missing at the end of what it sends is nothing: 0, no, or an empty text.

use polaris_protocol::{Header, PacketReader};

use crate::shop::Mode;
use crate::soundboard::folder::is_blank;
use crate::studio::{
    Envelope, Job, LONGEST_OPERATION, MOST_PIECES, OfferDraft, Overhaul, PageDraft, Patch, Query,
    Side, Task, Wish, WrittenOffer, WrittenPage, unpacked,
};

const SAVE_PAGE: Header = Header::new(10050);
const CREATE_PAGE: Header = Header::new(10051);
const DELETE_PAGE: Header = Header::new(10052);
const SAVE_OFFER: Header = Header::new(10053);
const CREATE_OFFER: Header = Header::new(10054);
const DELETE_OFFER: Header = Header::new(10055);
const MOVE_OFFER: Header = Header::new(10056);
const MOVE_PAGE: Header = Header::new(10057);
const PUBLISH: Header = Header::new(10058);
const SAVE_IMAGES: Header = Header::new(10060);
const SAVE_ICON: Header = Header::new(10061);
const LOAD_OFFER: Header = Header::new(10062);
const LOAD_PAGE: Header = Header::new(10063);
const SET_ENABLED: Header = Header::new(10064);
const SET_VISIBLE: Header = Header::new(10065);
const REORDER: Header = Header::new(10066);
const OPEN: Header = Header::new(10067);
const HISTORY: Header = Header::new(10071);
const UNDO: Header = Header::new(10072);
const JUDGE: Header = Header::new(10073);
const EXPORT: Header = Header::new(10078);
const TRY: Header = Header::new(10079);
const APPLY: Header = Header::new(10080);

/// What says that a document comes in pieces.
const PACKED: &str = "GZIP_BASE64_UTF8";

/// The most offers whose places are read.
const MOST_PLACES: i32 = 1000;

/// Something a client asks of the studio. `None` is something that makes no sense, of which nobody hears unless
/// they may not ask anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioRequest(pub Option<Wish>);

/// Reads on as the emulator does.
struct Lines<'a, 'b>(&'a mut PacketReader<'b>);

impl Lines<'_, '_> {
    fn number(&mut self) -> i32 {
        self.0.read_i32().unwrap_or_default()
    }

    fn is(&mut self) -> bool {
        self.0.read_bool().unwrap_or_default()
    }

    fn text(&mut self) -> String {
        self.0.read_string_clamped().into_owned()
    }

    /// Which shop, if it is one of them.
    fn side(&mut self) -> Option<Side> {
        match Mode::of(&self.text()) {
            Mode::Normal => Some(Side::Normal),
            Mode::Builders => Some(Side::Builders),
            Mode::Both => None,
        }
    }

    fn mode(&mut self) -> String {
        let name = match Mode::of(&self.text()) {
            Mode::Normal => "NORMAL",
            Mode::Builders => "BUILDER",
            Mode::Both => "BOTH",
        };
        name.to_owned()
    }

    fn number_or(&mut self, otherwise: i32) -> i32 {
        if self.0.is_empty() {
            return otherwise;
        }
        self.number()
    }

    /// What every change comes with.
    fn envelope(&mut self) -> Option<Envelope> {
        let draft = Some(self.number()).filter(|&draft| draft > 0)?;
        let revision = Some(self.number()).filter(|&revision| revision >= 0)?;
        let lock = self.text();
        if !is_blank(&lock) && !is_uuid(&lock) {
            return None;
        }
        let (summary, operation) = (self.text(), self.text());
        let is_one = !is_blank(&operation) && operation.encode_utf16().count() <= LONGEST_OPERATION;
        (operation.is_empty() || is_one).then_some(Envelope {
            draft,
            revision,
            summary,
            operation,
        })
    }

    /// A document, whole or in pieces.
    fn document(&mut self) -> Option<String> {
        let text = self.text();
        if text != PACKED {
            return Some(text);
        }
        let count = usize::try_from(self.number()).ok()?;
        if count > MOST_PIECES {
            return None;
        }
        let pieces: Vec<String> = (0..count).map(|_| self.text()).collect();
        unpacked(&pieces)
    }

    /// The beginning of a page, which is the same for one there is and for a new one.
    fn page(&mut self) -> PageDraft {
        PageDraft {
            caption: Some(self.text()),
            name: Some(self.text()),
            layout: Some(self.text()),
            icon: self.number(),
            min_rank: self.number(),
            is_visible: self.is(),
            is_enabled: self.is(),
            position: self.number(),
            parent: self.number(),
            ..PageDraft::default()
        }
    }

    fn page_there_is(&mut self) -> WrittenPage {
        let draft = self.page();
        let (headline, teaser, details) = (self.text(), self.text(), self.text());
        let (side, mode) = (self.side(), self.mode());
        WrittenPage {
            side,
            mode,
            draft: PageDraft {
                headline: Some(headline),
                teaser: Some(teaser),
                details: Some(details),
                first_text: Some(self.text()),
                icon_color: self.number_or(1),
                is_for_the_club: self.is(),
                is_for_vips: self.is(),
                special: Some(self.text()),
                second_text: Some(self.text()),
                teaser_text: Some(self.text()),
                room: self.number(),
                includes: Some(self.text()),
                ..draft
            },
        }
    }

    fn new_page(&mut self) -> WrittenPage {
        let draft = self.page();
        let (side, mode) = (self.side(), self.mode());
        WrittenPage {
            side,
            mode,
            draft: PageDraft {
                icon_color: self.number_or(1),
                is_for_the_club: self.is(),
                is_for_vips: self.is(),
                headline: Some(self.text()),
                teaser: Some(self.text()),
                special: Some(self.text()),
                first_text: Some(self.text()),
                second_text: Some(self.text()),
                details: Some(self.text()),
                teaser_text: Some(self.text()),
                room: self.number(),
                includes: Some(self.text()),
                ..draft
            },
        }
    }

    fn offer(&mut self) -> WrittenOffer {
        let mut offer = WrittenOffer {
            draft: OfferDraft {
                page: self.number(),
                contents: Some(self.text()),
                name: Some(self.text()),
                credits: self.number(),
                points: self.number(),
                currency: self.number(),
                amount: self.number(),
                ..OfferDraft::default()
            },
            is_for_the_club: self.number(),
            side: None,
        };
        let draft = &mut offer.draft;
        draft.details = Some(self.text());
        draft.is_cheaper_by_the_dozen = self.is();
        draft.finds = self.number();
        draft.edition = self.number();
        draft.position = self.number();
        draft.song = self.number();
        offer.side = self.side();
        offer
    }

    fn wish(&mut self, header: Header) -> Option<Wish> {
        Some(match header {
            SAVE_PAGE => {
                let (id, page) = (self.number(), self.page_there_is());
                Wish::SavePage(id, Box::new(page), self.envelope())
            }
            CREATE_PAGE => Wish::CreatePage(Box::new(self.new_page()), self.envelope()),
            SAVE_OFFER => {
                let (id, offer) = (self.number(), self.offer());
                Wish::SaveOffer(id, Box::new(offer), self.envelope())
            }
            CREATE_OFFER => Wish::CreateOffer(Box::new(self.offer()), self.envelope()),
            DELETE_OFFER => Wish::DeleteOffer(self.number(), self.side(), self.envelope()),
            MOVE_OFFER => {
                let (id, position) = (self.number(), self.number());
                Wish::MoveOffer(id, position, self.side(), self.envelope())
            }
            REORDER => {
                let count = self.number();
                let some = 0..count.clamp(0, MOST_PLACES);
                let places = some.map(|_| (self.number(), self.number())).collect();
                Wish::Reorder(count, places, self.side(), self.envelope())
            }
            PUBLISH => Wish::Publish,
            _ => Wish::Job(Box::new(self.job(header)?)),
        })
    }

    fn job(&mut self, header: Header) -> Option<Job> {
        match header {
            DELETE_PAGE => {
                let id = self.number();
                let task = Task::DeletePage(self.side()?, id);
                let envelope = self.envelope()?;
                (id > 0).then_some(Job::Task(task, envelope))
            }
            MOVE_PAGE => {
                let (page, parent, at) = (self.number(), self.number(), self.number());
                let task = Task::MovePage {
                    side: self.side()?,
                    page,
                    parent,
                    at,
                };
                Some(Job::Task(task, self.envelope()?))
            }
            SAVE_IMAGES | SAVE_ICON | SET_ENABLED | SET_VISIBLE => {
                let id = self.number();
                let patch = match header {
                    SAVE_ICON => Patch::Icon(self.number().max(0)),
                    SET_ENABLED => Patch::Enabled(self.is()),
                    SET_VISIBLE => Patch::Visible(self.is()),
                    _ => Patch::Images(self.text(), self.text()),
                };
                let task = Task::Patch(self.side()?, id, patch);
                Some(Job::Task(task, self.envelope()?))
            }
            APPLY | UNDO => self.overhaul(header).map(Job::Overhaul),
            _ => self.query(header).map(Job::Query),
        }
    }

    fn overhaul(&mut self, header: Header) -> Option<Overhaul> {
        let operation = self.text();
        if header == UNDO {
            let (draft, revision, group) = (self.number(), self.number(), self.number());
            return (draft > 0 && revision >= 0 && group > 0).then_some(Overhaul::Undo {
                operation,
                revision,
                group,
            });
        }
        // The number of the shop, how many changes there were, and who holds it, none of which counts.
        let _ = (self.number(), self.number(), self.text());
        Some(Overhaul::Apply {
            operation,
            format: self.text(),
            document: self.document()?,
            fingerprint: self.text(),
            summary: self.text(),
        })
    }

    fn query(&mut self, header: Header) -> Option<Query> {
        match header {
            LOAD_PAGE => {
                let id = self.number();
                Some(Query::Page(self.side()?, id))
            }
            LOAD_OFFER => {
                let id = self.number();
                Some(Query::Offer(self.side()?, id))
            }
            OPEN => Some(Query::Session),
            HISTORY => {
                let (draft, from, most) = (self.number(), self.number(), self.number());
                let (from, most) = (from.max(0), most.clamp(1, 100));
                (draft == 1).then_some(Query::History(from.into(), most.into()))
            }
            JUDGE => {
                let operation = self.text();
                let (draft, revision) = (self.number(), self.number());
                (draft > 0 && revision >= 0).then_some(Query::Judge { operation })
            }
            EXPORT => {
                let (operation, draft) = (self.text(), self.number());
                let (revision, format) = (self.number(), self.text());
                (draft == 1).then_some(Query::Export {
                    operation,
                    revision,
                    format,
                })
            }
            TRY => {
                let operation = self.text();
                let _ = (self.number(), self.number());
                Some(Query::Try {
                    operation,
                    format: self.text(),
                    document: self.document()?,
                })
            }
            _ => None,
        }
    }
}

/// Whether Java takes this for a number that nobody else has.
fn is_uuid(text: &str) -> bool {
    let is_number = |part: &str| i64::from_str_radix(part, 16).is_ok();
    text.len() <= 36 && text.split('-').count() == 5 && text.split('-').all(is_number)
}

impl StudioRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(header: Header, body: &mut PacketReader<'_>) -> Option<Self> {
        let is_one = matches!(header.get(), 10_050..=10_058 | 10_060..=10_067 | 10_071..=10_073 | 10_078..=10_080);
        let wish = is_one.then(|| Lines(body).wish(header));
        // What is left over is passed over.
        if is_one {
            let _ = body.read_bytes(body.remaining());
        }
        wish.map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::is_uuid;

    #[test]
    fn a_short_number_nobody_else_has_will_do() {
        assert!(is_uuid("0-0-0-0-0"));
        assert!(is_uuid("123e4567-e89b-12d3-a456-426614174000"));
        assert!(!is_uuid("0-0-0-0"));
        assert!(!is_uuid("0-0-0-0-"));
        assert!(!is_uuid("x-0-0-0-0"));
    }
}
