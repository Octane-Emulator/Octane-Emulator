//! Whether what has happened is what a trigger has been waiting for.

use super::event::{Cause, Event, Who};
use crate::furniture::ItemId;
use crate::furniture::wired::{FurniSource, Keyword, Matching, Picks, Trigger, Watch};
use crate::room::Room;
use crate::room::visitor::Client;

impl Trigger {
    /// What has to happen for it to go off.
    pub(super) const fn cause(&self) -> Cause {
        match self {
            Self::Says(_) => Cause::Said,
            Self::WalksOn(_) => Cause::WalkedOn,
            Self::WalksOff(_) => Cause::WalkedOff,
            Self::Clicks(_) => Cause::Clicked,
            Self::Toggled(_) => Cause::Toggled,
            Self::Changed(_) => Cause::Changed,
            Self::Every(..) | Self::At(..) => Cause::Time,
            Self::Enters(_) => Cause::Entered,
            Self::Leaves(_) => Cause::Left,
            Self::Collides => Cause::Collided,
            Self::Signalled(_) => Cause::Signalled,
            Self::Varied(_) => Cause::Varied,
        }
    }

    /// Whether somebody has to have set it off.
    pub(super) const fn needs_somebody(&self) -> bool {
        !matches!(
            self,
            Self::Every(..) | Self::At(..) | Self::Signalled(_) | Self::Varied(_)
        )
    }

    /// Whether nobody hears a line that sets it off.
    pub(super) const fn hides_line(&self) -> bool {
        matches!(self, Self::Says(keyword) if keyword.is_hidden)
    }
}

impl<C: Client> Room<C> {
    /// Whether something is what a trigger waits for. It is something of the right sort already.
    pub(super) fn is_awaited(&mut self, id: ItemId, trigger: &Trigger, event: &Event) -> bool {
        match trigger {
            Trigger::Says(keyword) => self.is_said(keyword, event),
            Trigger::WalksOn(picks) | Trigger::WalksOff(picks) => self.is_at(id, picks, event),
            Trigger::Clicks(picks) => match picks.source {
                FurniSource::Trigger | FurniSource::SecondPicks => event.item == Some(id),
                FurniSource::Picked => event.item.is_some_and(|item| picks.items.contains(&item)),
                FurniSource::Selector => {
                    let found = self.found_beside(id, event);
                    event.item.is_some_and(|item| found.contains(&item))
                }
                FurniSource::Signal => false,
            },
            Trigger::Toggled(watch) | Trigger::Changed(watch) => self.is_seen(id, watch, event),
            Trigger::Signalled(listening) => self.is_received(id, listening, event),
            Trigger::Varied(watch) => event
                .varied
                .as_ref()
                .is_some_and(|varied| watch.awaits(&varied.variable, varied.holder, varied.became)),
            Trigger::Every(..) | Trigger::At(..) | Trigger::Collides => true,
            Trigger::Enters(name) | Trigger::Leaves(name) => {
                let Some(Who::Visitor(visit)) = event.who else {
                    return false;
                };
                self.visitor(visit).is_some_and(|visitor| {
                    name.is_empty() || name.to_lowercase() == visitor.profile.name.to_lowercase()
                })
            }
        }
    }

    fn is_said(&self, keyword: &Keyword, event: &Event) -> bool {
        let (Some(said), Some(Who::Visitor(visit))) = (&event.said, event.who) else {
            return false;
        };
        let is_owner = self
            .visitor(visit)
            .is_some_and(|speaker| speaker.profile.id == self.settings.owner.id);
        if keyword.by_owner && !is_owner {
            return false;
        }
        let said = said.to_lowercase();
        let key = keyword.key.trim().to_lowercase();
        match keyword.matching {
            Matching::Anything => !said.is_empty(),
            Matching::Contains => !key.is_empty() && said.trim().contains(&key),
            Matching::Whole => !key.is_empty() && said == key,
        }
    }

    /// Whether it happened to some of these, or to what shares a square with some of them: whoever walks
    /// over a box that lies on a carpet has walked over the carpet.
    fn is_at(&mut self, id: ItemId, picks: &Picks, event: &Event) -> bool {
        let Some(item) = event.item else {
            return false;
        };
        let found;
        let these = match picks.source {
            FurniSource::Trigger | FurniSource::SecondPicks => return true,
            FurniSource::Signal => return false,
            FurniSource::Picked => &picks.items,
            FurniSource::Selector => {
                found = self.found_beside(id, event);
                &found
            }
        };
        let arrangement = &self.ground.arrangement;
        these.contains(&item)
            || arrangement.floor_item(item).is_some_and(|item| {
                let mut beside = arrangement.at(item.position);
                beside.any(|other| these.contains(&other.item.id))
            })
    }

    /// Whether it happened to something that is watched, and brought it into the state that matters.
    fn is_seen(&mut self, id: ItemId, watch: &Watch, event: &Event) -> bool {
        let Some(item) = event.item else {
            return false;
        };
        let saved = watch.states.iter().find(|(id, _)| *id == item);
        let is_watched = match watch.source {
            FurniSource::Trigger | FurniSource::SecondPicks => true,
            FurniSource::Picked => saved.is_some(),
            FurniSource::Selector => self.found_beside(id, event).contains(&item),
            FurniSource::Signal => false,
        };
        let is_as_saved = || {
            let now = self.ground.arrangement.item(item);
            saved.is_some_and(|(_, state)| now.is_some_and(|now| now.state == *state))
        };
        is_watched && (!watch.only_saved || is_as_saved())
    }
}
