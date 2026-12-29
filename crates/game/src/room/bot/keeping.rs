//! Putting bots in a room, moving them about, teaching them and taking them out again.

use super::{Bot, BotEntry, BotId, Lesson, Lodger, Resident, Trade};
use crate::floor::{Direction, Position, TileState};
use crate::furniture::packet as furniture_packet;
use crate::furniture::placing::Refusal as FurnitureRefusal;
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::packet::{self, BotRefusal};
use crate::room::rights::{Licence, Rights};
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::Who;
use crate::walking::Unit;

/// How many dances there are.
const DANCES: i32 = 4;

/// Which way a bot faces that has just been put down.
const FACING: Direction = Direction::East;

/// How far a bot turns when it is told to, in eighths of a circle.
const TURN: i32 = 2;

/// Why a bot was not put down.
enum Refusal {
    /// There is nobody to tell, or no such square. The clients offer none that is not there.
    Unsaid,
    NoRights,
    Bot(BotRefusal),
}

impl<C: Client> Room<C> {
    /// The room with these bots in it, which were there when it closed.
    ///
    /// One whose square is no longer part of the floor stands by the door.
    #[must_use]
    pub fn with_bots(mut self, bots: impl IntoIterator<Item = Lodger>) -> Self {
        for lodger in bots {
            let layout = &self.ground.layout;
            let (position, facing) = if layout.holds(lodger.position) {
                (lodger.position, lodger.facing)
            } else {
                (layout.door(), layout.door_direction())
            };
            self.install(lodger.bot, position, lodger.height, facing);
        }
        self
    }

    pub(in crate::room) fn install(
        &mut self,
        bot: Bot,
        position: Position,
        height: f64,
        facing: Direction,
    ) -> i32 {
        let id = self.next_unit;
        self.next_unit = id.wrapping_add(1);
        self.ground.occupied.insert(position);
        self.residents
            .push(Resident::new(bot, Unit::new(id, position, height, facing)));
        id
    }

    /// Puts somebody's bot in the room, or gives it back.
    pub(in crate::room) fn place_bot(
        &mut self,
        visit: VisitId,
        bot: Bot,
        at: Position,
        licence: Licence,
    ) {
        let id = bot.id;
        if let Err(why) = self.check_bot(visit, at, licence) {
            // They may try again as soon as they are told, and have to have it back by then.
            self.ledger.enter(Entry::Bot(BotEntry::Refused(visit, id)));
            match why {
                Refusal::Unsaid => {}
                Refusal::NoRights => {
                    self.tell_one(visit, furniture_packet::refusal(FurnitureRefusal::NoRights));
                }
                Refusal::Bot(why) => self.tell_one(visit, packet::bot_refused(why)),
            }
            return;
        }

        let height = self.ground.layout.tile(at).map(|tile| tile.stack_height());
        let unit = self.install(bot, at, height.unwrap_or_default(), FACING);
        self.show_bot(id);
        let Some(resident) = self.residents.iter_mut().find(|r| r.bot.id == id) else {
            return;
        };
        resident.escort.settle(at, FACING);
        let lodger = Box::new(resident.lodger());
        let status = resident.unit.announce();
        self.tell(packet::user_status(&[status]));
        self.ledger
            .enter(Entry::Bot(BotEntry::MovedIn(visit, lodger.clone())));
        self.tell(packet::effect(unit, lodger.bot.effect));
        if let Some(greeting) = self.chance.pick(&self.settings.bots.greetings).cloned() {
            self.speak_up(id, greeting);
        }
        let top = self.ground.arrangement.top(at, None);
        if let Some(piece) = top.map(|piece| piece.item.id) {
            self.cross(Who::Bot(id), at, None, Some(piece));
        }
    }

    fn check_bot(&self, visit: VisitId, at: Position, licence: Licence) -> Result<(), Refusal> {
        let visitor = self.visitor(visit).ok_or(Refusal::Unsaid)?;
        let tile = self.ground.layout.tile(at).ok_or(Refusal::Unsaid)?;
        if visitor.rights != Rights::Owner && !licence.anywhere {
            return Err(Refusal::NoRights);
        }
        if self.residents.len() >= self.settings.bots.limit && !licence.without_limit {
            return Err(Refusal::Bot(BotRefusal::TooMany));
        }
        let is_place_to_be = matches!(
            tile.state(),
            TileState::Open | TileState::Sit | TileState::Lay
        );
        if !is_place_to_be || self.ground.occupied.contains(at) {
            return Err(Refusal::Bot(BotRefusal::SquareTaken));
        }
        Ok(())
    }

    /// Takes a bot out of the room, for its owner.
    pub(in crate::room) fn take_bot(&mut self, visit: VisitId, id: BotId, licence: Licence) {
        if self.resident(id).is_none() {
            return;
        }
        let is_theirs = self.owns_bot(visit, id);
        let runs_the_room = self
            .visitor(visit)
            .is_some_and(|visitor| visitor.rights == Rights::Owner || licence.anywhere);
        if !is_theirs && !runs_the_room {
            return;
        }
        if is_theirs && !licence.without_limit {
            self.ledger.enter(Entry::Bot(BotEntry::Kept(visit)));
            return;
        }

        let Some(resident) = self.dismiss(id) else {
            return;
        };
        let bot = Bot {
            dance: 0,
            ..resident.bot
        };
        self.ledger
            .enter(Entry::Bot(BotEntry::MovedOut(Box::new(bot))));
    }

    /// There is a bot less in the room, and everybody sees that.
    pub(in crate::room) fn dismiss(&mut self, id: BotId) -> Option<Resident> {
        let index = self.residents.iter().position(|r| r.bot.id == id)?;
        let resident = self.residents.remove(index);
        self.leave_variables(self.keeper_of(Who::Bot(id)));
        let last_at = resident.unit.position();
        self.ground.occupied.remove(last_at);
        if let Some(item) = self
            .ground
            .arrangement
            .top(last_at, None)
            .map(|i| i.item.id)
        {
            self.lighten(item);
        }
        self.tell(packet::user_removed(resident.unit.id()));
        Some(resident)
    }

    /// Sets a bot down somewhere else, or turns it.
    pub(in crate::room) fn move_bot(
        &mut self,
        visit: VisitId,
        id: BotId,
        to: Position,
        facing: Direction,
    ) {
        let has_rights = self
            .visitor(visit)
            .is_some_and(|visitor| visitor.rights != Rights::None);
        if !has_rights && !self.owns_bot(visit, id) {
            return;
        }
        let Some(tile) = self.ground.layout.tile(to).copied() else {
            return;
        };
        let Some(resident) = self.residents.iter_mut().find(|r| r.bot.id == id) else {
            return;
        };
        let from = resident.unit.position();
        if !tile.is_walkable() || (to != from && self.ground.occupied.contains(to)) {
            return;
        }

        self.ground.occupied.remove(from);
        self.ground.occupied.insert(to);
        resident.unit.place(to, tile.stack_height());
        resident.unit.turn_to(facing);
        resident.home = to;
        if let Some(status) = resident.unit.report(self.wired.seen()) {
            self.tell(packet::user_status(&[status]));
        }
        self.write_down(id);
    }

    /// Tells whoever runs the room how something about a bot is set, for a form to start from.
    pub(in crate::room) fn show_bot_setting(&self, visit: VisitId, id: BotId, skill: i32) {
        if self.runs_the_room(visit)
            && let Some(resident) = self.resident(id)
        {
            self.tell_one(visit, packet::bot_setting(&resident.bot, skill));
        }
    }

    /// Teaches a bot something, if it is whoever runs the room who does.
    pub(in crate::room) fn teach(&mut self, visit: VisitId, id: BotId, lesson: Lesson) {
        if !self.runs_the_room(visit) {
            return;
        }
        let Some(teacher) = self.visitors.iter().find(|v| v.visit == visit) else {
            return;
        };
        let Some(resident) = self.residents.iter_mut().find(|r| r.bot.id == id) else {
            return;
        };
        if resident.bot.trade == Trade::Escort && lesson != Lesson::Turn {
            return;
        }
        let unit = resident.unit.id();
        let bot = &mut resident.bot;

        let is_from_menu = matches!(lesson, Lesson::Look | Lesson::Roam | Lesson::Dance);
        let mut is_drawn_anew = false;
        let news = match lesson {
            Lesson::Look => {
                bot.figure.clone_from(&teacher.profile.figure);
                bot.gender = teacher.profile.gender;
                is_drawn_anew = true;
                bot.effect = teacher.bearing.effect();
                Some(resident.bearing.wear(unit, bot.effect))
            }
            Lesson::Patter(patter) => {
                bot.patter = patter;
                resident.rehearse();
                None
            }
            Lesson::Roam => {
                bot.roams = !bot.roams;
                None
            }
            Lesson::Dance => {
                let next = (resident.bearing.dancing() + 1) % (DANCES + 1);
                Some(resident.bearing.dance(unit, next))
            }
            Lesson::Name(name) => {
                bot.name = name;
                Some(packet::named(unit, unit, &bot.name))
            }
            Lesson::Motto(motto) => {
                bot.motto = motto;
                is_drawn_anew = true;
                None
            }
            Lesson::Turn => {
                let rotation = i32::from(resident.unit.body().rotation()) + TURN;
                resident.unit.turn_to(Direction::from_rotation(rotation));
                resident.escort.face(resident.unit.body());
                let status = resident.unit.report(self.wired.seen());
                status.map(|status| packet::user_status(&[status]))
            }
        };

        if is_drawn_anew {
            self.show_bot(id);
        }
        if let Some(news) = news {
            self.tell(news);
        }
        if is_from_menu && self.settings.bots.reopens_menu {
            self.tell_one(visit, packet::bot_skills(id));
            self.tell_one(visit, packet::bot_menu(id));
        }
        self.write_down(id);
    }

    /// Shows everybody what a bot looks like, whether they have seen it before or not.
    pub(in crate::room) fn show_bot(&self, id: BotId) {
        if let Some(resident) = self.resident(id) {
            self.tell(packet::bots([(&resident.bot, &resident.unit)]));
        }
    }

    /// Has a bot of the room's owner put on other clothes. Any other stays the way its own owner has dressed it.
    pub(in crate::room) fn dress_bot(&mut self, id: BotId, figure: &str) {
        let owner = self.settings.owner.id;
        let resident = self.residents.iter_mut().find(|r| r.bot.id == id);
        if let Some(resident) = resident.filter(|resident| resident.bot.owner.id == owner) {
            let is_other = resident.bot.figure != figure;
            figure.clone_into(&mut resident.bot.figure);
            self.show_bot(id);
            if is_other {
                self.write_down(id);
            }
        }
    }

    /// Has a bot dance, or stop.
    pub(in crate::room) fn have_dance(&mut self, id: BotId, dance: i32) {
        if let Some(resident) = self.residents.iter_mut().find(|r| r.bot.id == id) {
            let is_other = resident.bearing.dancing() != dance;
            let packet = resident.bearing.dance(resident.unit.id(), dance);
            self.tell(packet);
            if is_other {
                self.write_down(id);
            }
        }
    }

    /// Writes down where a bot is and how, for when the room opens again.
    pub(in crate::room) fn write_down(&self, id: BotId) {
        if let Some(resident) = self.resident(id) {
            let lodger = Box::new(resident.lodger());
            self.ledger.enter(Entry::Bot(BotEntry::Changed(lodger)));
        }
    }

    fn runs_the_room(&self, visit: VisitId) -> bool {
        self.visitor(visit)
            .is_some_and(|visitor| visitor.rights == Rights::Owner)
    }

    fn owns_bot(&self, visit: VisitId, id: BotId) -> bool {
        self.visitor(visit)
            .zip(self.resident(id))
            .is_some_and(|(visitor, resident)| visitor.profile.id == resident.bot.owner.id)
    }
}
