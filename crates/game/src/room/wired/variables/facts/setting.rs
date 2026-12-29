//! Changing what is so of somebody, or of some furniture, by changing the number of it.

use super::furniture::{colour_with, ways};
use super::room::scored_by;
use crate::floor::{Direction, Position};
use crate::furniture::wired::{Holder, Moments, Variable};
use crate::furniture::{ItemId, Nature};
use crate::room::Room;
use crate::room::goal::Goal;
use crate::room::ledger::Entry;
use crate::room::rights::Rights;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::event::{Cause, Event, Who};
use crate::room::wired::moves::{Manner, Move, is_as_high};
use crate::room::wired::variables::Keeper;
use crate::room::wired::variables::Varied;
use crate::room::wired::variables::reading::Target;
use crate::walking::Unit;

/// What somebody has in their hand.
pub(in crate::room::wired) const HAND: &str = "@handitem_id";
/// The effect a box has them wear.
pub(super) const WIRED_EFFECT: &str = "@wired_effect";
/// The habbicon they hold up.
pub(super) const HABBICON: &str = "@habbicon";
/// The highest number a habbicon can have.
const LAST_HABBICON: i32 = 1_000_000;
/// How many pulses the clients show one for: six seconds.
const HABBICON_LASTS: u64 = 120;
/// Whether they have rights in the room.
const RIGHTS: &str = "@has_rights";
/// The column and the row somebody or something is in.
const COLUMN: &str = "@position_x";
const ROW: &str = "@position_y";

/// A square by two numbers, each of which only counts as far as sixteen bits go.
fn square(x: i32, y: i32) -> Option<Position> {
    let low = |number: i32| u16::try_from(number.rem_euclid(1 << 16)).ok();
    Some(Position::new(low(x)?, low(y)?))
}

/// The square two numbers in one stand for.
fn unpacked(number: i32) -> Option<Position> {
    square((number >> 8) & 0xFF, number & 0xFF)
}

/// Where somebody is to be, as far as anything has said so.
#[derive(Debug, Clone, Copy)]
struct Stride {
    who: Who,
    x: Option<i32>,
    y: Option<i32>,
    is_still: bool,
    pace: u16,
}

/// Where people are to be once all effects that go off together have.
///
/// If one says in which column and another in which row, they go to that square and not first to the one and
/// then to the other.
#[derive(Debug, Default)]
pub(in crate::room::wired) struct Strides {
    /// How many stacks are going off in the middle of one another.
    depth: u32,
    due: Vec<Stride>,
}

impl<C: Client> Room<C> {
    /// Whether somebody is in a saddle that has them wear another effect than this.
    fn has_another_saddle(&self, who: Who, effect: i32) -> bool {
        let Who::Visitor(visit) = who else {
            return false;
        };
        self.saddle_effect(visit).is_some_and(|only| only != effect)
    }

    /// Some effects are about to go off together.
    pub(in crate::room::wired) const fn begin_strides(&mut self) {
        self.wired.strides.depth += 1;
    }

    /// They have, and so people go where they are to be, unless that was in the middle of something else.
    pub(in crate::room::wired) fn end_strides(&mut self) {
        let strides = &mut self.wired.strides;
        strides.depth = strides.depth.saturating_sub(1);
        if strides.depth > 0 {
            return;
        }
        for stride in std::mem::take(&mut strides.due) {
            self.stride(stride);
        }
    }

    /// Changes the number of something that is there by itself, and has whatever comes of that come of it. Not
    /// all of them can be changed. It says whether this one could.
    pub(in crate::room::wired::variables) fn set_fact(
        &mut self,
        of: Target,
        name: &str,
        number: i32,
        manner: &Manner,
    ) -> bool {
        match of {
            Target::Lasting(Keeper::Piece(id)) => {
                let before = self.fact_of_piece(id, name);
                let is_done =
                    self.has_piece_fact(id, name) && self.set_piece_fact(id, name, number, manner);
                if is_done {
                    let after = self.fact_of_piece(id, name);
                    self.tell_of_fact(None, Some(id), name, before, after);
                }
                is_done
            }
            Target::Lasting(keeper @ Keeper::Somebody(_)) => {
                let Some(who) = self.who_is(keeper) else {
                    return false;
                };
                if self.puts_off(who, name, number, manner) {
                    return true;
                }
                let before = self.fact_of_somebody(who, name);
                let is_done = self.set_somebody_fact(who, name, number, manner);
                if is_done {
                    let after = self.fact_of_somebody(who, name);
                    self.tell_of_fact(Some(who), None, name, before, after);
                }
                is_done
            }
            Target::Lasting(Keeper::Room) => {
                let before = self.fact_of_room(name);
                if scored_by(name).is_some_and(|team| self.set_team_total(None, team, number)) {
                    let after = self.fact_of_room(name);
                    self.tell_of_fact(None, None, name, before, after);
                    return true;
                }
                false
            }
            Target::Occasion => false,
        }
    }

    /// Something about somebody or something is another number now, or was set to the one it was already.
    /// Triggers that wait for that have their turn when all effects are done.
    fn tell_of_fact(
        &mut self,
        who: Option<Who>,
        item: Option<ItemId>,
        name: &str,
        before: Option<i32>,
        after: Option<i32>,
    ) {
        let (Some(before), Some(after)) = (before, after) else {
            return;
        };
        let became = match after.cmp(&before) {
            std::cmp::Ordering::Less => Moments::LOWERED,
            std::cmp::Ordering::Equal => Moments::SAME,
            std::cmp::Ordering::Greater => Moments::RAISED,
        };
        let varied = Varied {
            table: None,
            origin: self.wired.values.origin(),
            variable: Variable::BuiltIn(name.to_owned()),
            holder: match (who, item) {
                (_, Some(_)) => Holder::Furni,
                (Some(_), None) => Holder::User,
                (None, None) => Holder::Room,
            },
            became,
            numbers: (before, after),
        };
        self.happen(Event {
            varied: Some(varied),
            item,
            ..Event::new(Cause::Varied, who).by_wired()
        });
    }

    /// Whether somebody only goes where this says once all effects have gone off that do so together.
    fn puts_off(&mut self, who: Who, name: &str, number: i32, manner: &Manner) -> bool {
        let is_column = name == COLUMN;
        if self.wired.strides.depth == 0 || !(is_column || name == ROW) {
            return false;
        }
        let due = &mut self.wired.strides.due;
        let index = due.iter().position(|stride| stride.who == who);
        let index = index.unwrap_or_else(|| {
            due.push(Stride {
                who,
                x: None,
                y: None,
                is_still: false,
                pace: 0,
            });
            due.len() - 1
        });
        let Some(stride) = due.get_mut(index) else {
            return false;
        };
        stride.is_still = manner.is_still;
        stride.pace = manner.pace;
        if is_column {
            stride.x = Some(number);
        } else {
            stride.y = Some(number);
        }
        if stride.x.is_some() && stride.y.is_some() && !stride.is_still {
            let whole = *stride;
            // It goes from there if anything is said of it again.
            due.remove(index);
            self.stride(whole);
        }
        true
    }

    /// Has somebody go where they are to be, and tells of the column and the row, each if it was said.
    fn stride(&mut self, stride: Stride) {
        let who = stride.who;
        let Some(from) = self.unit_of(who).map(Unit::position) else {
            return;
        };
        let (x, y) = (i32::from(from.x), i32::from(from.y));
        let to = square(stride.x.unwrap_or(x), stride.y.unwrap_or(y));
        let manner = Manner::plain(stride.is_still, stride.pace);
        if !to.is_some_and(|to| self.put_somebody_at(&manner, who, to)) {
            return;
        }
        for (name, before) in [(COLUMN, stride.x.map(|_| x)), (ROW, stride.y.map(|_| y))] {
            let after = self.fact_of_somebody(who, name);
            self.tell_of_fact(Some(who), None, name, before, after);
        }
    }

    /// Somebody holds up a habbicon of their own, and triggers that wait for that have their turn.
    pub(in crate::room) fn hold_up_habbicon(&mut self, visit: VisitId, icon: i32) {
        let who = Who::Visitor(visit);
        let before = self.fact_of_somebody(who, HABBICON);
        if self.set_habbicon(who, icon) {
            self.tell_of_fact(Some(who), None, HABBICON, before, Some(icon));
            self.strive(visit, Goal::UseHabbicon);
        }
    }

    /// Has somebody hold up a habbicon, whether they have it or not, or no longer. Pets cannot.
    fn set_habbicon(&mut self, who: Who, icon: i32) -> bool {
        let Some(unit) = self.unit_of(who).map(Unit::id) else {
            return false;
        };
        if icon > LAST_HABBICON || matches!(who, Who::Pet(_)) {
            return false;
        }
        let until = self.wired.now() + HABBICON_LASTS;
        let bearing = self.bearing_of_mut(who);
        let Some(packet) = bearing.map(|b| b.show_habbicon(unit, icon.max(0), until)) else {
            return false;
        };
        self.tell(packet);
        true
    }

    /// Changes something about somebody, and says whether it could.
    fn set_somebody_fact(&mut self, who: Who, name: &str, number: i32, manner: &Manner) -> bool {
        let Some(unit) = self.unit_of(who) else {
            return false;
        };
        let (id, at) = (unit.id(), unit.position());
        let manner = Manner::plain(manner.is_still, manner.pace);
        let mut go =
            |to: Option<Position>| to.is_some_and(|to| self.put_somebody_at(&manner, who, to));
        match name {
            COLUMN => go(square(number, at.y.into())),
            ROW => go(square(at.x.into(), number)),
            "@position" => go(unpacked(number)),
            "@team_score" => match who {
                Who::Visitor(visit) => {
                    let team = self.team_of(visit);
                    team.is_some_and(|team| self.set_team_total(Some(visit), team, number))
                }
                Who::Bot(_) | Who::Pet(_) => false,
            },
            "@player_score" => match who {
                Who::Visitor(visit) => self.set_score(visit, number),
                Who::Bot(_) | Who::Pet(_) => false,
            },
            "@direction" => {
                let way = Direction::from_rotation(if number < 0 { 0 } else { number });
                self.turn_at_once(who, way);
                true
            }
            "@altitude" => {
                if let Some(unit) = self.unit_of_mut(who) {
                    unit.stand_at(f64::from(number) / 100.0);
                }
                self.tell_where(who);
                if let Some(unit) = self.unit_of_mut(who) {
                    unit.tell_again();
                }
                true
            }
            WIRED_EFFECT => self.set_outfit(who, number),
            HABBICON => self.set_habbicon(who, number),
            // Whoever rides wears what the saddle has them wear, and nothing else.
            "@effect_id" if self.has_another_saddle(who, number) => true,
            "@effect_id" | HAND if number >= 0 => {
                let packet = self.bearing_of_mut(who).map(|bearing| {
                    if name == HAND {
                        bearing.hold(id, number)
                    } else {
                        bearing.wear(id, number)
                    }
                });
                if let Some(packet) = packet {
                    self.tell(packet);
                }
                if name == HAND && number > 0 && !matches!(who, Who::Pet(_)) {
                    self.befall(Cause::TookItem, who);
                }
                true
            }
            _ => false,
        }
    }

    /// Changes something about a piece, and says whether it could. What hangs on a wall only has a state, and can be
    /// seen less.
    fn set_piece_fact(&mut self, id: ItemId, name: &str, number: i32, manner: &Manner) -> bool {
        if name == "@state" {
            return self.set_state_fact(id, number);
        }
        if name == "@opacity" {
            return self.set_opacity(id, number);
        }
        let colour = self.ground.arrangement.item(id);
        let colour = colour.and_then(|item| self.colour_of(item));
        if let Some(colour) = colour.and_then(|before| colour_with(before, name, number)) {
            return self.paint(id, colour);
        }
        let Some(piece) = self.piece(id) else {
            return false;
        };
        let (at, facing, z) = (piece.position, piece.rotation, piece.z);
        let (x, y) = (i32::from(at.x), i32::from(at.y));
        let ways = ways(&piece);
        let way = |index: i32| {
            let index = usize::try_from(index).ok()?;
            ways.get(index).copied()
        };
        let (to, rotation, z) = match name {
            COLUMN => (square(number, y), facing, z),
            ROW => (square(x, number), facing, z),
            "@position" => (unpacked(number), facing, z),
            "@occupation" => (
                unpacked(number >> 8),
                way(number & 0xFF).unwrap_or(facing),
                z,
            ),
            "@rotation" => match way(number) {
                Some(way) => (Some(at), way, z),
                None => return false,
            },
            "@altitude" => (Some(at), facing, f64::from(number) / 100.0),
            "@gravity" => return self.set_gravity(id, number != 0),
            "~clock.pulse_count" => {
                self.set_halves(id, number);
                return true;
            }
            _ => return false,
        };
        let is_floor = |to: &Position| self.is_floor(*to);
        let Some(to) = to.filter(is_floor) else {
            return false;
        };
        let is_only_raised = to == at && rotation == facing && !is_as_high(z, piece.z);
        if manner.is_by_itself && !is_only_raised && !self.is_clear(manner, &piece, to, rotation) {
            return false;
        }
        let step = Move {
            to,
            rotation,
            z: Some(z),
            picked: None,
            slides: is_only_raised,
            escort: None,
        };
        self.go(manner, id, step)
    }

    /// Puts a piece in one of its states, or in the first if there is none of that number. Boxes and antennas
    /// see to their own.
    fn set_state_fact(&mut self, id: ItemId, number: i32) -> bool {
        let Some(item) = self.ground.arrangement.item(id) else {
            return false;
        };
        let definition = &item.definition;
        // The time on a clock is not among its states.
        let is_its_own = matches!(
            definition.kind.nature,
            Nature::Wired(_) | Nature::Antenna | Nature::Clock(_)
        );
        let states = match &item.chest {
            Some(chest) if chest.is_steered() => 2,
            None if !is_its_own => definition.states,
            _ => return false,
        };
        if states <= 0 {
            return false;
        }
        let is_any = (0..states).contains(&number);
        let state = if is_any { number } else { 0 }.to_string();
        if item.state.trim() == state {
            return false;
        }
        self.show_new_state(id, state, false);
        true
    }

    /// Gives somebody rights in the room, or takes those they were given. The hotel sees to the rest.
    pub(in crate::room::wired::variables) fn set_rights(&mut self, who: Who, has_rights: bool) {
        let Who::Visitor(visit) = who else {
            return;
        };
        let before = self.fact_of_somebody(who, RIGHTS);
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let user = visitor.profile.id;
        // Everybody is told again, even if it is as it was.
        visitor.entitle(match (visitor.rights, has_rights) {
            (Rights::None, true) => Rights::Given,
            (Rights::Given, false) => Rights::None,
            (rights, _) => rights,
        });
        self.ledger.enter(Entry::Rights(user, has_rights));
        let after = self.fact_of_somebody(who, RIGHTS);
        self.tell_of_fact(Some(who), None, RIGHTS, before, after);
    }
}

#[cfg(test)]
mod tests {
    use super::{square, unpacked};
    use crate::floor::Position;

    #[test]
    fn a_square_is_read_out_of_one_number() {
        assert_eq!(unpacked(775), Some(Position::new(3, 7)));
        assert_eq!(unpacked(775 + (9 << 16)), Some(Position::new(3, 7)));
    }

    #[test]
    fn a_number_that_is_too_great_begins_again() {
        assert_eq!(square(65_537, 2), Some(Position::new(1, 2)));
    }
}
