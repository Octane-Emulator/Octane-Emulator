//! The forms of boxes that do something for people.

use super::{Fault, Reading, Terms};
use crate::furniture::Item;
use crate::furniture::wired::gift::Bounty;
use crate::furniture::wired::source::{FurniSource, Picks};
use crate::furniture::wired::treat::{SendOff, Treat, TreatFault, TreatKind};

/// Whether something leads to another room: a teleporter, or what can name one.
fn leads_away(item: &Item) -> bool {
    item.definition.kind.nature.leads_to_its_own() || item.definition.can_name_a_room()
}

impl Reading<'_> {
    pub(super) fn treat(&self, kind: TreatKind, terms: &Terms<'_>) -> Result<Treat, Fault> {
        Ok(match kind {
            TreatKind::Hold => Treat::Hold(self.message()),
            TreatKind::Dress => {
                let figure = Treat::figure(&self.form.text);
                if figure.is_empty() {
                    return Err(self.incomplete());
                }
                Treat::Dress {
                    figure,
                    users: self.users(),
                }
            }
            TreatKind::Open => {
                let link = Treat::link(&self.form.text);
                let may_open = terms.bounty == Bounty::Everything
                    || terms.limits.opens_anything
                    || Treat::is_harmless(link);
                if link.is_empty() || !may_open {
                    return Err(self.incomplete());
                }
                Treat::Open {
                    link: link.to_owned(),
                    users: self.users(),
                }
            }
            TreatKind::SendOff => Treat::SendOff(self.send_off()?),
        })
    }

    fn send_off(&self) -> Result<SendOff, Fault> {
        let room = SendOff::typed(&self.form.text).ok_or_else(|| self.incomplete())?;
        let source = self.only_source();
        let mut items = Vec::new();
        if source == FurniSource::Picked {
            for &id in &self.picks {
                let item = self.item(id).ok_or_else(|| self.incomplete())?;
                if !leads_away(item) {
                    return Err(Fault::Treat(TreatFault::NoWay));
                }
                items.push(id);
            }
            if room.is_empty() && items.is_empty() {
                return Err(self.incomplete());
            }
        }
        Ok(SendOff {
            room: room.to_owned(),
            picks: Picks { source, items },
            users: self.users(),
        })
    }
}
