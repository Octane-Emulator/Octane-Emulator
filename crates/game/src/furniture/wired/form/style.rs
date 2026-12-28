//! The forms of boxes that have people wear an effect, or that give them a tag.

use super::{Fault, Reading, Terms};
use crate::furniture::Item;
use crate::furniture::wired::source::{FurniSource, Picks};
use crate::furniture::wired::style::{Costume, Outfit, Style, StyleFault, StyleKind};

impl Reading<'_> {
    pub(super) fn style(&self, kind: StyleKind, terms: &Terms<'_>) -> Result<Style, Fault> {
        Ok(match kind {
            StyleKind::Tag | StyleKind::TagLost => {
                let is_taken = kind == StyleKind::TagLost;
                let tag = if is_taken {
                    Style::typed_tag(&self.form.text)
                } else {
                    self.form.tag.clone()
                };
                if tag.is_empty() {
                    return Err(self.incomplete());
                }
                Style::Tag {
                    tag,
                    users: self.users(),
                    is_taken,
                }
            }
            StyleKind::Effect => Style::Effect(self.costume(terms)?),
            StyleKind::Outfit => {
                self.demand_plain_delay(terms)?;
                Style::Outfit(self.chosen_outfit(terms)?)
            }
            StyleKind::AnyOutfit => {
                self.demand_plain_delay(terms)?;
                let effect = self.number(0).unwrap_or_default();
                if effect < 0 || terms.tailor.bars(effect) {
                    return Err(Fault::Style(StyleFault::Barred));
                }
                Style::AnyOutfit(Outfit {
                    effect,
                    users: self.users(),
                    text: self.form.text.clone(),
                    picks: Picks {
                        source: FurniSource::Picked,
                        items: self.present(&self.picks),
                    },
                    ..Outfit::default()
                })
            }
        })
    }

    /// These only wait for half seconds, and are told so if the hotel lets nobody wait for as long.
    fn demand_plain_delay(&self, terms: &Terms<'_>) -> Result<(), Fault> {
        if (0..=terms.limits.delay).contains(&self.form.delay) {
            Ok(())
        } else {
            Err(Fault::Style(StyleFault::Delay))
        }
    }

    fn costume(&self, terms: &Terms<'_>) -> Result<Costume, Fault> {
        let effect = self.number(0).ok_or(Fault::Style(StyleFault::NoEffect))?;
        let effect = Costume::effect(effect);
        if terms.tailor.reserves(effect.into()) {
            return Err(Fault::Style(StyleFault::Reserved));
        }
        let priority = self.number(1);
        Ok(Costume {
            effect: Some(effect),
            priority: priority.map_or(Costume::TOP_PRIORITY, Costume::priority),
            spares_own: self.is_ticked(2),
            users: self.users(),
        })
    }

    /// An effect that boxes can have people wear in the room, or some furniture that gives one.
    pub(super) fn chosen_outfit(&self, terms: &Terms<'_>) -> Result<Outfit, Fault> {
        let source = self.furni_source(0);
        let outfit = Outfit {
            effect: self.number(0).unwrap_or_default(),
            choice: self.number(1).unwrap_or_default(),
            picks: Picks {
                source,
                items: self.present(&self.picks),
            },
            users: self.users(),
            text: self.form.text.clone(),
        };
        if !outfit.is_from_furniture() {
            let is_there = terms.tailor.offers(outfit.effect, self.arrangement);
            return if is_there {
                Ok(outfit)
            } else {
                Err(Fault::Style(StyleFault::Effect))
            };
        }
        let has_effect = |item: &Item| !item.effects().is_empty();
        let mut picked = outfit.picks.items.iter();
        let are_right = !outfit.picks.items.is_empty()
            && picked.all(|&id| self.item(id).is_some_and(has_effect));
        // What comes from elsewhere is only known once the box goes off.
        if source == FurniSource::Picked && !are_right {
            return Err(Fault::Style(StyleFault::Furniture));
        }
        Ok(outfit)
    }
}
