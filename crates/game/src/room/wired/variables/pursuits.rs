//! Quests and tasks of the day as variables that people have.
//!
//! Nothing of them is the room's own. The hotel says [how far](Headway) everybody in the room is, and what a box is worth
//! for somebody is [worked out](crate::room::Syllabus) of that when it is asked. Whatever a box has become of it holds in the
//! room at once, and the hotel is told to do it. Until it has said how far they are then, the room goes by what it expects.

use jiff::{Timestamp, ZonedDateTime};

use super::known::Known;
use super::news::became;
use super::{Held, Keeper, Place};
use crate::furniture::wired::{Aim, Pursuit, Setup};
use crate::furniture::{ItemId, Rule};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::syllabus::{Headway, PursuitDeed, Setting, Syllabus, day};
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::Wired;
use crate::room::wired::event::Who;

/// What some boxes are for somebody, by the boxes.
type Outlook = Vec<(ItemId, Option<Held>)>;

impl Wired {
    /// What a box is about that has a quest, a row of them or a task be a variable.
    fn pursuit(&self, id: ItemId) -> Option<&Pursuit> {
        match &**self.setup(id)? {
            Setup::Pursuit(pursuit) if pursuit.is_linked() => Some(pursuit),
            _ => None,
        }
    }

    /// Whether a box has one be a variable.
    pub(super) fn is_pursuit(&self, id: ItemId) -> bool {
        self.pursuit(id).is_some()
    }
}

impl Known {
    /// What is known of such a variable.
    pub(super) const PURSUIT: Self = Self {
        has_number: true,
        is_fixed: false,
    };
}

impl<C: Client> Room<C> {
    fn visit_of(&self, keeper: Keeper) -> Option<VisitId> {
        match self.who_is(keeper)? {
            Who::Visitor(visit) => Some(visit),
            Who::Bot(_) | Who::Pet(_) => None,
        }
    }

    /// What such a variable is for somebody, if they have it. Only people do, and only while they are in the room.
    pub(super) fn pursued(&self, (keeper, id): Place) -> Option<Held> {
        let pursuit = self.wired.pursuit(id)?;
        let visitor = self.visitor(self.visit_of(keeper)?)?;
        let now = self.wired.seconds().into();
        let syllabus = &self.settings.wired.syllabus;
        syllabus.held(pursuit, &visitor.headway, now)
    }

    /// Gives somebody such a variable, and says whether that did anything.
    pub(super) fn assign_pursuit(
        &mut self,
        place: Place,
        number: Option<i32>,
        replaces: bool,
    ) -> bool {
        self.pursue(place, |syllabus, pursuit, how, at| {
            syllabus.give(pursuit, how, number, replaces, at)
        })
    }

    /// Sets one that somebody has, and says whether it is another now.
    pub(super) fn set_pursuit(&mut self, place: Place, number: i32) -> bool {
        self.pursue(place, |syllabus, pursuit, how, at| {
            syllabus.set(pursuit, how, number, at)
        })
    }

    /// Gets somebody further, or sets them back. Triggers hear of all boxes that is something for, and only then does the
    /// stack go on.
    fn pursue(
        &mut self,
        (keeper, id): Place,
        what: impl FnOnce(&Syllabus, &Pursuit, &mut Headway, Setting) -> (Option<PursuitDeed>, bool),
    ) -> bool {
        self.turn_day();
        let Some(visit) = self.visit_of(keeper) else {
            return false;
        };
        let before = self.outlook(visit);
        let at = Setting {
            room: self.id.get(),
            now: self.wired.seconds().into(),
        };
        let syllabus = &self.settings.wired.syllabus;
        let pursuit = self.wired.pursuit(id);
        let visitor = self.visitors.iter_mut().find(|v| v.visit == visit);
        let (Some(pursuit), Some(visitor)) = (pursuit, visitor) else {
            return false;
        };
        let (deed, is_done) = what(syllabus, pursuit, &mut visitor.headway, at);
        if let Some(deed) = deed {
            visitor.expects = visitor.expects.saturating_add(1);
            self.ledger.enter(Entry::Pursued(visit, deed));
            self.tell_of_headway(visit, before);
        }
        is_done
    }

    /// What all such boxes of the room are for somebody.
    fn outlook(&self, visit: VisitId) -> Outlook {
        let Some(keeper) = self.keeper_of(Who::Visitor(visit)) else {
            return Vec::new();
        };
        let boxes = self.wired.pursuits.iter();
        let boxes = boxes.filter(|&&id| self.wired.is_pursuit(id));
        boxes.map(|&id| (id, self.pursued((keeper, id)))).collect()
    }

    /// Has the triggers go off that wait for any of these boxes that is something else for somebody than it was before.
    fn tell_of_headway(&mut self, visit: VisitId, before: Outlook) {
        self.wired.values.have_changed();
        let Some(keeper) = self.keeper_of(Who::Visitor(visit)) else {
            return;
        };
        let now = before
            .into_iter()
            .map(|(id, was)| (id, was, self.pursued((keeper, id))));
        let number = |held: Option<Held>| held.map(|held| held.number.unwrap_or_default());
        let news = now.map(|(id, was, is)| (id, number(was), number(is)));
        let news: Vec<_> = news.filter(|(_, was, is)| was != is).collect();
        if news.is_empty() {
            return;
        }
        self.see_to_news(|room| {
            for (id, was, is) in news {
                let is_giving = room.is_giving(keeper);
                if let Some(became) = became(was.map(Some), is.map(Some), is_giving) {
                    room.tell_of((keeper, id), became, (was, is));
                }
            }
        });
    }

    /// Sees to something triggers are to hear of, be it in the middle of a stack or by itself.
    fn see_to_news(&mut self, what: impl FnOnce(&mut Self)) {
        if self.wired.is_at_work() {
            what(self);
        } else if !self.rules(Rule::WiredStop) {
            self.see_to(what);
        }
    }

    /// The hotel says how far somebody is, be it because the room has asked it to get them further or not. As long as it has
    /// not done all the room has asked for, that is not all there is to say.
    pub(in crate::room) fn note_headway(
        &mut self,
        visit: VisitId,
        headway: Headway,
        is_answer: bool,
    ) {
        self.turn_day();
        let before = self.outlook(visit);
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        if is_answer {
            visitor.expects = visitor.expects.saturating_sub(1);
        }
        if visitor.expects > 0 || visitor.headway == headway {
            return;
        }
        visitor.headway = headway;
        self.tell_of_headway(visit, before);
    }

    /// The tasks begin anew at midnight in Greenwich, which triggers hear of like of anything else.
    pub(in crate::room::wired) fn turn_day(&mut self) {
        let now = self.wired.seconds().into();
        let (today, before) = (day(now), self.wired.day);
        if today == before {
            return;
        }
        self.wired.day = today;
        let of_tasks = self.wired.pursuits.iter().filter(|&&id| {
            let pursuit = self.wired.pursuit(id);
            pursuit.is_some_and(|pursuit| pursuit.of == Aim::Task)
        });
        let of_tasks: Vec<ItemId> = of_tasks.copied().collect();
        if of_tasks.is_empty() {
            return;
        }
        let syllabus = &self.settings.wired.syllabus;
        let was = |headway: &Headway| {
            let boxes = of_tasks.iter().filter_map(|&id| {
                let pursuit = self.wired.pursuit(id)?;
                let then = before.saturating_mul(86_400);
                Some((id, syllabus.held(pursuit, headway, then)))
            });
            boxes.collect::<Outlook>()
        };
        let people = self.visitors.iter();
        let people: Vec<_> = people.map(|v| (v.visit, was(&v.headway))).collect();
        for (visit, before) in people {
            self.tell_of_headway(visit, before);
        }
    }

    /// Whether a counter that people have begins at nothing every day, which it does if a box about a task of the day lies
    /// with the one that makes it.
    fn is_daily(&self, (keeper, id): Place) -> bool {
        if self.wired.pursuits.is_empty() || !matches!(keeper, Keeper::Somebody(_)) {
            return false;
        }
        let is_task = |id: ItemId| {
            let setup = self.wired.setup(id).map(|setup| &**setup);
            matches!(setup, Some(Setup::Pursuit(pursuit)) if pursuit.of == Aim::Task)
        };
        let setup = self.wired.setup(id).map(|setup| &**setup);
        let is_counter = matches!(setup, Some(Setup::Maker(maker)) if maker.table.is_none());
        let arrangement = &self.ground.arrangement;
        let lies = arrangement.floor_item(id).filter(|_| is_counter);
        lies.is_some_and(|lies| {
            let mut beside = arrangement.at(lies.position);
            beside.any(|item| is_task(item.item.id))
        })
    }

    /// What something has of a variable that a box of the room makes, as it counts today: what has not changed since the
    /// day began where the room is, is nothing by now. When it changed is what is written down.
    pub(in crate::room::wired) fn kept_today(&self, place: Place) -> Option<Held> {
        let held = self.wired.values.get(place).copied()?;
        if held.number.is_none_or(|number| number == 0) || !self.is_daily(place) {
            return Some(held);
        }
        let is_over = i64::from(held.changed) < self.day_began();
        Some(Held {
            number: if is_over { Some(0) } else { held.number },
            ..held
        })
    }

    /// The same of one of those that have a variable.
    pub(super) fn as_of_today(&self, id: ItemId, (keeper, held): (Keeper, Held)) -> (Keeper, Held) {
        (keeper, self.kept_today((keeper, id)).unwrap_or(held))
    }

    /// When the day began by the clocks of the room, in seconds since 1970.
    fn day_began(&self) -> i64 {
        let now = i64::from(self.wired.seconds());
        let now = Timestamp::from_second(now).unwrap_or_default();
        let here = ZonedDateTime::new(now, self.settings.wired.zone.clone());
        let began = here.start_of_day();
        began.map_or(i64::MIN, |began| began.timestamp().as_second())
    }
}
