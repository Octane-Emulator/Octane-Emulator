//! The forms of boxes that have a room heard and seen.

use super::variable::typed_number;
use super::{Fault, Reading, Terms};
use crate::furniture::wired::gift::Bounty;
use crate::furniture::wired::media::{Broadcast, Jingle, Media, MediaFault, MediaKind, SoundPack};
use crate::furniture::wired::source::FurniSource;
use crate::furniture::wired::variable::{Holder, Operand, Subject, Variable};

impl Reading<'_> {
    pub(super) fn media(&self, kind: MediaKind, terms: &Terms<'_>) -> Result<Media, Fault> {
        match kind {
            MediaKind::Jingle => self.jingle(terms).map(Media::Jingle),
            MediaKind::Broadcast => Ok(Media::Broadcast(Broadcast {
                video: Broadcast::typed(&self.form.text),
                is_on: self.number(0) != Some(0),
            })),
            MediaKind::Advert if terms.bounty == Bounty::Nothing => Err(self.incomplete()),
            MediaKind::Advert => Ok(Media::Advert(self.form.advert.clone())),
        }
    }

    /// Whether something is so, by a number that has to say either.
    fn is_either(&self, index: usize) -> Result<bool, Fault> {
        match self.number(index).unwrap_or_default() {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Fault::Media(MediaFault::Sound)),
        }
    }

    fn jingle(&self, terms: &Terms<'_>) -> Result<Jingle, Fault> {
        if self.form.delay < 0 {
            return Err(Fault::Media(MediaFault::Delay));
        }
        let number = |index: usize| self.number(index).unwrap_or_default();
        let is_variable = self.is_either(1)?;
        let is_by_furniture = self.is_either(4)?;
        let is_for_some = self.is_either(5)?;
        let named = self.form.variables.first();
        let named = named.filter(|_| Variable::are_sent(&self.form.variables));
        let variable = named.and_then(|name| Variable::sent(name).or_else(|| typed_number(name)));
        let is_sound = if is_variable {
            named.is_some_and(|name| !name.trim().is_empty() && name != "n")
        } else {
            (1..=9).contains(&number(2))
        };
        if !is_sound {
            return Err(Fault::Media(MediaFault::Sound));
        }
        // What is left out is as it is on a form that nobody has filled in, unless it matters.
        let usual = Jingle::default();
        let kept = |index: usize, usual: i32| self.number(index).unwrap_or(usual);
        let pack = number(0);
        let packs = self.there(0, &self.picks);
        if is_by_furniture {
            let is_pack = |&id: &_| {
                let item = self.item(id);
                item.is_some_and(|item| SoundPack::of_furniture(&item.definition).is_some())
            };
            if packs.source == FurniSource::Picked && !packs.items.iter().any(is_pack) {
                return Err(Fault::Media(MediaFault::Sound));
            }
        } else {
            let pack = SoundPack::of(pack).ok_or(Fault::Media(MediaFault::Sound))?;
            if !terms.packs.contains(&pack) && !pack.is_in(self.arrangement) {
                return Err(Fault::Media(MediaFault::NoPack));
            }
        }
        Ok(Jingle {
            pack: kept(0, usual.pack),
            is_by_furniture,
            packs,
            number: Operand {
                is_variable,
                number: kept(2, usual.number.number),
                what: Subject {
                    variable,
                    holder: self.number(3).map_or(Holder::Furni, Holder::counted),
                    furni: self.there(1, &self.second_picks),
                    users: self.people_in(1),
                    cell: None,
                },
                ..Operand::default()
            },
            is_for_some,
            listeners: self.users(),
        })
    }
}
