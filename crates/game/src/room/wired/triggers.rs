//! Whether what has happened is what a trigger has been waiting for.

use super::event::{Cause, Event, Who};
use super::wording::Caught;
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Cast, CastSource, FurniSource, Keyword, Matching, Picks, Trigger, Watch,
};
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
            Self::BotArrives { .. } => Cause::Arrived,
            Self::BotMeets(_) => Cause::Met,
            Self::Signalled(_) => Cause::Signalled,
            Self::Varied(_) => Cause::Varied,
            Self::Message(_) => Cause::Message,
            Self::Frame(_) => Cause::Frame,
            Self::Dealt {
                has_failed: false, ..
            } => Cause::Dealt,
            Self::Dealt { .. } => Cause::Undealt,
        }
    }

    /// Whether somebody has to have set it off.
    pub(super) const fn needs_somebody(&self) -> bool {
        !matches!(
            self,
            Self::Every(..)
                | Self::At(..)
                | Self::Signalled(_)
                | Self::Varied(_)
                | Self::Message(_)
                | Self::Frame(_)
                | Self::Dealt { .. }
        )
    }

    /// Whether nobody hears a line that sets it off.
    pub(super) const fn hides_line(&self) -> bool {
        matches!(self, Self::Says(keyword) if keyword.is_hidden)
    }
}

impl Keyword {
    /// Whether something that was said is what it waits for.
    fn is_said(&self, said: &str) -> bool {
        let said = said.to_lowercase();
        let key = self.key.trim().to_lowercase();
        match self.matching {
            Matching::Anything => !said.is_empty(),
            Matching::Contains => !key.is_empty() && said.trim().contains(&key),
            Matching::Whole => !key.is_empty() && said == key,
        }
    }
}

impl<C: Client> Room<C> {
    /// Whether something is what a trigger waits for, and what is caught of it then. It is something of the
    /// right sort already.
    pub(super) fn awaits(
        &mut self,
        id: ItemId,
        trigger: &Trigger,
        event: &Event,
    ) -> Option<Caught> {
        if let (Trigger::Says(keyword), Some(said)) = (trigger, &event.said) {
            let catchers = self.catchers_beside(id);
            if !catchers.is_empty() {
                let is_theirs = self.may_say(keyword, event);
                return is_theirs.then(|| self.caught(keyword, said, &catchers))?;
            }
        }
        self.is_awaited(id, trigger, event).then(Caught::default)
    }

    fn is_awaited(&mut self, id: ItemId, trigger: &Trigger, event: &Event) -> bool {
        match trigger {
            Trigger::WalksOn(picks) | Trigger::WalksOff(picks) => self.is_at(id, picks, event),
            Trigger::BotArrives { bots, picks } => {
                self.is_awaited_bot(id, bots, event) && self.is_at(id, picks, event)
            }
            Trigger::BotMeets(bots) => self.is_awaited_bot(id, bots, event),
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
            Trigger::Varied(watch) => event.varied.as_ref().is_some_and(|varied| {
                let (variable, holder) = (&varied.variable, varied.holder);
                if let Some(news) = &varied.table {
                    return watch.awaits_table(variable, holder, news, varied.origin);
                }
                let echoed = self.wired.echoed_by(watch);
                watch.awaits(variable, holder, varied.became, varied.origin, echoed)
            }),
            Trigger::Every(..) | Trigger::At(..) | Trigger::Collides => true,
            // What comes out of a Link goes to those that listen to it and to no others.
            Trigger::Message(_) | Trigger::Frame(_) => false,
            Trigger::Dealt { by, .. } => {
                by.is_empty() || event.item.is_some_and(|item| by.contains(&item))
            }
            Trigger::Says(keyword) => {
                let said = event.said.as_deref();
                said.is_some_and(|said| keyword.is_said(said)) && self.may_say(keyword, event)
            }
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

    /// Whether it is somebody whose words count who has said something. Those of a bot do unless they have to be the
    /// owner's.
    fn may_say(&self, keyword: &Keyword, event: &Event) -> bool {
        let speaker = match event.who {
            Some(Who::Visitor(visit)) => self.visitor(visit),
            Some(Who::Bot(_) | Who::Pet(_)) => None,
            None => return false,
        };
        let is_owner = speaker.is_some_and(|who| who.profile.id == self.settings.owner.id);
        is_owner || !keyword.by_owner
    }

    /// Whether it is one of the bots a trigger waits for that has got somewhere.
    fn is_awaited_bot(&mut self, id: ItemId, bots: &Cast, event: &Event) -> bool {
        let Some(who @ Who::Bot(bot)) = event.who else {
            return false;
        };
        match bots.source {
            CastSource::Named => self.bots_called(&bots.name).contains(&bot),
            CastSource::Among(_) => self.people_beside(id, event).contains(&who),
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
