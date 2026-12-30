//! Having people do things: sit down, dance, wear something, hold still, go.
//!
//! These are what somebody types a command for. Whether they may is settled before one gets here, and
//! so is whom it is for: an order is always for one person, and what is for the whole room is sent as
//! an order for each.

use octane_protocol::{Packet, WriteError};

use super::chat::Line;
use super::curios::cycles_of;
use super::ground::Ground;
use super::profile::NameStyle;
use super::visitor::{Client, Departure, VisitId, Visitor};
use super::wired::Who;
use super::{Room, packet};
use crate::floor::Direction;
use crate::furniture::wired::Action;
use crate::walking::Pace;

/// How many squares in front of somebody have to be free for them to lie down.
const LYING_ROOM: u32 = 3;

/// How many cycles somebody has to walk out of the door when they are shown it.
pub(super) const CYCLES_TO_GO: u32 = 5;

/// How far one can pull somebody from.
const ARMS_LENGTH: u16 = 2;

/// Something somebody in the room is made to do.
///
/// Dances, effects and things to hold go by the client's numbers. Zero is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    /// Sit down on the floor. Somebody who sits already goes on sitting, and in water nobody can.
    Sit,
    /// Stop where they are, and sit down there.
    SitDown,
    /// Get up. On a chair or a bed they are down again at once.
    Stand,
    /// Stop where they are, and get up there.
    GetUp,
    /// Lie down on the floor, if there is room in front of them.
    LieDown,
    /// Dance.
    Dance(i32),
    /// Do something once, such as laugh or wave. They stop dancing for it.
    Act(i32),
    /// Wear an effect.
    Wear(i32),
    /// Wear an effect for so many seconds.
    WearFor(i32, i32),
    /// Wear the effect of somebody whose line has dropped, for so many seconds. The one they had is remembered.
    LoseLine(i32, i32),
    /// Wear what they had before that again, unless they have come to wear something else than this since.
    FindLine(i32),
    /// Wear what pirates wear. What they had on is remembered.
    Sing,
    /// Wear that again.
    StopSinging,
    /// Wear an effect, or take it off if it is the one they wear.
    PutOnOrOff(i32),
    /// Hold something in their hand, for a while.
    Hold(i32),
    /// Walk at a pace.
    Go(Pace),
    /// Leap to where they click, whatever is there, or walk there again.
    Leap(bool),
    /// Stay where they are, or be free to go again.
    StayPut(bool),
    /// Fall asleep.
    Sleep,
    /// Fall asleep, or wake up if they are asleep, and be told which it is.
    GoAway(Box<Away>),
    /// Say something that somebody else has written for them, which the whole room hears.
    Recite(Box<Line>),
    /// The same, as if nobody in particular had said it: how their name is written does not show.
    Dub(Box<Line>),
    /// Leave the room, by the door if they can get there in time.
    GetOut,
}

/// What somebody is told who goes away for a while.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Away {
    /// That they are away now.
    pub gone: String,
    /// That they are back.
    pub back: String,
}

/// Which way somebody makes somebody else go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Force {
    /// Away from them, one square, if they stand right in front of them.
    Push,
    /// To the square in front of them, from close by.
    Pull,
    /// To the square in front of them, from anywhere.
    PullFromAfar,
}

/// Somebody makes somebody else go somewhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shove {
    /// Which way.
    pub force: Force,
    /// What they are heard to say, by the whole room.
    pub line: Line,
    /// What they are told when the other is too far away.
    pub out_of_reach: String,
    /// What they are told when it would put the other out of the door.
    pub at_the_door: String,
}

impl<C> Visitor<C> {
    /// Has them do something the whole room sees, and gives back what it is told.
    fn obey(&mut self, order: Order, ground: &mut Ground) -> Vec<Result<Packet, WriteError>> {
        let unit = self.unit.id();
        match order {
            Order::Sit => self.sit_down(ground).into_iter().collect(),
            Order::SitDown => {
                if self.unit.is_walking() {
                    self.unit.stop();
                }
                self.sit_down(ground).into_iter().collect()
            }
            Order::Stand => {
                self.unit.get_up();
                Vec::new()
            }
            Order::GetUp => {
                if self.unit.is_walking() {
                    self.unit.stop();
                }
                self.unit.get_up();
                Vec::new()
            }
            Order::LieDown => {
                self.lie_down(ground);
                Vec::new()
            }
            Order::Dance(dance) => vec![self.bearing.dance(unit, dance)],
            Order::Act(action) => self
                .bearing
                .stop_dancing(unit)
                .into_iter()
                .chain([packet::action(unit, action)])
                .collect(),
            Order::Wear(effect) => vec![self.bearing.wear(unit, effect)],
            Order::WearFor(effect, seconds) => {
                let lasts = cycles_of(seconds);
                vec![self.bearing.wear_for(unit, effect, lasts)]
            }
            Order::LoseLine(effect, seconds) => {
                let lasts = cycles_of(seconds);
                vec![self.bearing.lose_line(unit, effect, lasts)]
            }
            Order::FindLine(effect) => self.bearing.find_line(unit, effect).into_iter().collect(),
            Order::Sing => vec![self.bearing.begin_to_sing(unit)],
            Order::StopSinging => vec![self.bearing.stop_singing(unit)],
            Order::PutOnOrOff(effect) => {
                let is_worn = self.bearing.effect() == effect;
                vec![self.bearing.wear(unit, if is_worn { 0 } else { effect })]
            }
            Order::Hold(item) => vec![self.bearing.hold(unit, item)],
            Order::Go(pace) => {
                self.unit.set_pace(pace);
                Vec::new()
            }
            Order::Leap(leaps) => {
                self.leaps = leaps;
                Vec::new()
            }
            Order::StayPut(stays) => {
                self.unit.allow_walking(!stays);
                Vec::new()
            }
            // It takes the room for that.
            Order::Sleep | Order::GoAway(_) => Vec::new(),
            Order::Recite(line) => vec![packet::line(&line, unit, &self.profile.name_style)],
            Order::Dub(line) => vec![packet::line(&line, unit, &NameStyle::default())],
            Order::GetOut => {
                // Being told again does not give them any longer.
                self.cycles_to_go.get_or_insert(CYCLES_TO_GO);
                ground.drive(&mut self.unit, ground.layout.door());
                Vec::new()
            }
        }
    }

    fn sit_down(&mut self, ground: &Ground) -> Option<Result<Packet, WriteError>> {
        if self.is_seated() || !self.can_rest(ground) {
            return None;
        }
        self.unit.sit_down();
        self.bearing.stop_dancing(self.unit.id())
    }

    fn lie_down(&mut self, ground: &Ground) {
        self.leave_the_floor(ground);
        // The way they will face once they lie.
        let facing = Direction::from_rotation(i32::from(self.unit.body().rotation() & !1));
        let has_room = (0..LYING_ROOM).all(|offset| {
            ground
                .layout
                .step(self.unit.position(), facing, offset)
                .and_then(|square| ground.layout.tile(square))
                .is_some_and(|tile| tile.is_walkable())
        });
        if has_room && self.can_rest(ground) {
            self.unit.lie_down();
        }
    }

    /// Has them sit no more if they do so on something that is not to sit on. On the bare floor they stay.
    pub(super) fn leave_the_floor(&mut self, ground: &Ground) {
        let top = ground.arrangement.top(self.unit.position(), None);
        if top.is_some_and(|top| !top.item.definition.allows_sitting) {
            self.unit.leave_the_seat();
        }
    }

    /// Whether they could sit or lie down where they are, be there room or not.
    pub(super) fn can_rest(&self, ground: &Ground) -> bool {
        !self.bearing.is_swimming() && ground.is_dry(self.unit.position())
    }
}

impl<C: Client> Room<C> {
    /// Has somebody fall asleep, or wakes them.
    fn doze_or_wake(&mut self, visit: VisitId, away: Away) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        if visitor.idleness.is_asleep() {
            self.wake(Who::Visitor(visit));
            self.notify(visit, away.back);
        } else {
            self.fall_asleep(visit);
            self.notify(visit, away.gone);
        }
    }

    /// Has somebody do something.
    pub(super) fn order(&mut self, visit: VisitId, order: Order) {
        let is_to_go = order == Order::GetOut;
        let is_not_for_riders = matches!(
            order,
            Order::Sit
                | Order::SitDown
                | Order::Stand
                | Order::GetUp
                | Order::LieDown
                | Order::Wear(_)
                | Order::WearFor(..)
                | Order::PutOnOrOff(_)
                | Order::Go(_)
                | Order::Leap(_)
        );
        if is_not_for_riders && self.rides(visit) {
            if matches!(order, Order::SitDown | Order::GetUp)
                && let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit)
            {
                visitor.unit.stop();
            }
            return;
        }
        let order = match order {
            Order::Sleep => return self.fall_asleep(visit),
            Order::GoAway(away) => return self.doze_or_wake(visit, *away),
            order => order,
        };
        // Those who are ordered to are not noticed to do this by wired, as they are if they do so by themselves.
        let is_noticed = !matches!(order, Order::Dance(_) | Order::Act(_) | Order::Hold(_));
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let was = (visitor.is_seated(), visitor.is_lying());
        let was_dancing = visitor.bearing.is_dancing();
        let told = visitor.obey(order, &mut self.ground);
        // Wired takes no notice of somebody lying down on the floor.
        let acted = match (was, (visitor.is_seated(), visitor.is_lying())) {
            ((false, _), (true, _)) => Some(Action::Sit),
            ((true, _) | (_, true), (false, false)) => Some(Action::Stand),
            _ => None,
        };
        let has_no_way = visitor.unit.path().count() <= 1;
        let is_dancing = visitor.bearing.is_dancing();
        for packet in told {
            self.tell(packet);
        }
        if is_noticed {
            self.notice_dancing(visit, was_dancing, is_dancing);
        }
        if let Some(action) = acted {
            self.has_acted(visit, action);
        }
        if is_to_go && (has_no_way || self.settings.is_public) {
            self.show_out(Departure::Kicked, |visitor| visitor.visit == visit);
        }
    }

    /// Somebody makes somebody else go somewhere, and says so.
    pub(super) fn shove(&mut self, visit: VisitId, whom: VisitId, shove: Shove) {
        let (Some(by), Some(other)) = (self.visitor(visit), self.visitor(whom)) else {
            return;
        };
        let (from, facing) = (by.unit.position(), by.unit.body());
        let target = other.unit.position();
        let is_in_reach = shove.force != Force::Pull
            || from.x.abs_diff(target.x) <= ARMS_LENGTH && from.y.abs_diff(target.y) <= ARMS_LENGTH;
        if !is_in_reach {
            self.notify(visit, shove.out_of_reach);
            return;
        }
        let Some(in_front) = self.ground.square_in_front(from, facing) else {
            return;
        };
        let to = match shove.force {
            Force::Push if in_front != target => {
                self.notify(visit, shove.out_of_reach);
                return;
            }
            Force::Push => self.ground.square_in_front(target, facing),
            Force::Pull | Force::PullFromAfar => Some(in_front),
        };
        let Some(to) = to else {
            return;
        };
        if to == self.ground.layout.door() {
            self.notify(visit, shove.at_the_door);
            return;
        }

        if let Some(other) = self.visitors.iter_mut().find(|v| v.visit == whom) {
            self.ground.drive(&mut other.unit, to);
        }
        self.order(visit, Order::Recite(Box::new(shove.line)));
    }
}
