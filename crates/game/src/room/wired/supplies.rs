//! Boxes that put furniture in the room, take it out, or have people get it.

use super::clock::PULSES;
use super::event::Who;
use super::moves::{Manner, Move};
use super::provisions::{Bequest, Provision, Stock};
use super::stack::Scene;
use crate::floor::{Direction, Position};
use crate::furniture::wired::{
    Deed, DoubleHeight, Doubling, Endowing, FurniSource, Making, Model, Picks, Supply,
};
use crate::furniture::{Conduct, FloorItem, Item, ItemId, Mount, Nature, Owner, Tread, packet};
use crate::room::Room;
use crate::room::furnishing::put_down;
use crate::room::ledger::Entry;
use crate::room::packet as room_packet;
use crate::room::visitor::Client;

/// How high nothing is put by a box that puts doubles down.
const HIGHEST: f64 = 35.0;

/// Two heights that are no further apart are the same.
const HAIR: f64 = 0.001;

/// For how many pulses somebody is not told again that a double could not be put down.
const BETWEEN_WARNINGS: u64 = 10 * PULSES;

/// How much a box gives back at a time.
const MOST_RETURNED: usize = 100;

/// How many times furniture can be asked for that is not there yet. A box that goes off faster than it comes has no
/// more made.
const MOST_ORDERS: u8 = 8;

/// The key of what clients say when a double could not be put down.
const NO_PLACE: &str = "placement_failure";

/// Where a box puts doubles.
#[derive(Debug, Clone, Copy)]
struct Target {
    square: (i32, i32),
    z: f64,
}

/// Why there is no double of something where one was to be.
enum Miss {
    /// Nobody hears of it.
    Silent,
    /// People are told.
    Failed,
    /// People are told, and there is no use in going on.
    Full,
}

impl<C: Client> Room<C> {
    /// Does what a box does that provides the room or its people with something.
    pub(super) fn provide_with(&mut self, scene: &Scene, id: ItemId, deed: &Deed) {
        match deed {
            Deed::Supply(supply) => self.supply(scene, id, supply),
            Deed::Media(media) => self.broadcast_media(scene, media),
            Deed::Treat(treat) => self.treat(scene, treat),
            Deed::Approach(approach) => self.have_find_way(scene, id, approach),
            _ => {}
        }
    }

    /// Does what a box does that supplies something.
    fn supply(&mut self, scene: &Scene, id: ItemId, supply: &Supply) {
        match supply {
            Supply::Double(doubling) => self.put_doubles(scene, id, doubling),
            Supply::Dissolve(picks) => self.dissolve(scene, picks),
            Supply::Make(making) => self.have_made(id, making),
            Supply::Return { picks, .. } => self.give_back(scene, id, picks),
            Supply::Endow(endowing) => self.endow_people(scene, *endowing),
        }
    }

    fn put_doubles(&mut self, scene: &Scene, id: ItemId, doubling: &Doubling) {
        let Some(first) = doubling.models.first() else {
            return;
        };
        let target = self.target_of(scene, doubling);
        if doubling.needs_target() && target.is_none() {
            return;
        }
        let (mut columns, mut rows) = (doubling.columns.into(), doubling.rows.into());
        if let Some(target) = target.filter(|_| doubling.is_elsewhere) {
            columns += target.square.0 - first.square.0;
            rows += target.square.1 - first.square.1;
        }
        let variable = doubling.variable.filter(|_| doubling.has_variable);
        let number = variable.and_then(|variable| {
            let has_number = self.has_number_for_furni(variable)?;
            let number = || {
                if doubling.number.is_variable {
                    self.number_by(&doubling.number.what, scene).unwrap_or(0)
                } else {
                    doubling.number.number
                }
            };
            has_number.then(number)
        });
        let owner = self.ground.arrangement.item(id).map(|item| item.owner.id);
        let owner = owner.unwrap_or_default();
        let mut has_failed = false;
        for model in &doubling.models {
            let to = (
                model.square.0.saturating_add(columns),
                model.square.1.saturating_add(rows),
            );
            match self.put_double(doubling, model, to, target) {
                Ok(double) => {
                    self.doubles.note(double, owner);
                    if let Some(variable) = variable {
                        self.give_piece(double, variable, number);
                    }
                }
                Err(Miss::Silent) => {}
                Err(Miss::Failed) => has_failed = true,
                Err(Miss::Full) => {
                    has_failed = true;
                    break;
                }
            }
        }
        if has_failed {
            self.warn_of_doubles();
        }
    }

    /// Whom or what a box puts doubles by, if by anything.
    fn target_of(&self, scene: &Scene, doubling: &Doubling) -> Option<Target> {
        if !doubling.needs_target() {
            return None;
        }
        if doubling.is_at_person {
            let who = *self.people_for(doubling.users, scene).first()?;
            let unit = self.unit_of(who)?;
            let at = unit.position();
            return Some(Target {
                square: (at.x.into(), at.y.into()),
                z: unit.height(),
            });
        }
        // Nothing can be picked for it: the pieces that are picked are the models.
        if matches!(
            doubling.beside,
            FurniSource::Picked | FurniSource::SecondPicks
        ) {
            return None;
        }
        let beside = self.furniture_from(doubling.beside, std::iter::empty(), scene);
        let arrangement = &self.ground.arrangement;
        // What hangs on a wall is on no square.
        let at = arrangement.floor_item(*beside.first()?);
        Some(at.map_or(
            Target {
                square: (0, 0),
                z: 0.0,
            },
            |item| Target {
                square: (item.position.x.into(), item.position.y.into()),
                z: item.z,
            },
        ))
    }

    /// Puts a double of something on a square, and says which that is.
    fn put_double(
        &mut self,
        doubling: &Doubling,
        model: &Model,
        to: (i32, i32),
        target: Option<Target>,
    ) -> Result<ItemId, Miss> {
        let most = self.settings.furniture;
        if self.ground.arrangement.floor_items().len() >= most.floor.min(most.total) {
            return Err(Miss::Full);
        }
        let article = self.settings.wired.articles.get(model.article);
        let article = article.filter(|article| article.mount == Mount::Floor);
        let article = article.cloned().ok_or(Miss::Silent)?;
        let square = self.square(to).ok_or(Miss::Silent)?;
        if self.is_never_covered(square) {
            return Err(Miss::Failed);
        }
        let rise = f64::from(doubling.rise) / 100.0;
        let tile = self.ground.layout.tile(square).ok_or(Miss::Silent)?;
        let on_top = || self.ground.arrangement.stack_height(tile, None);
        let height = match doubling.height {
            DoubleHeight::OnTop => on_top().unwrap_or(-1.0),
            DoubleHeight::AsModels => model.z,
            DoubleHeight::AsTarget => target.map_or(0.0, |target| target.z),
        };
        if height + rise > HIGHEST {
            return Err(Miss::Silent);
        }
        if !Doubling::can_be_of(&article) {
            return Err(Miss::Failed);
        }
        let double = self.doubles.next().ok_or(Miss::Failed)?;
        let state = model.state.clone().unwrap_or_default();
        let nobody = Owner {
            id: 0,
            name: "".into(),
        };
        let item = Item::plain(double, article, nobody, state);
        let rotation = Direction::from_rotation(model.rotation);
        let site = self.site(&self.ground.occupied);
        let Ok(z) = site.place(&item, square, rotation) else {
            return Err(Miss::Failed);
        };
        let placed = self.put_new(item, (square, rotation, z), |placed| {
            Entry::Changed(placed.into())
        });
        self.count_building(&placed.item);
        let z = match doubling.height {
            DoubleHeight::OnTop => placed.z,
            _ => height,
        } + rise;
        if (z - placed.z).abs() >= HAIR {
            let step = Move {
                z: Some(z.max(0.0)),
                ..Move::turn(square, rotation)
            };
            // Where it cannot be as high as that it stays where it is.
            self.go(&Manner::usual(), double, step);
        }
        Ok(double)
    }

    fn square(&self, (x, y): (i32, i32)) -> Option<Position> {
        let square = Position::new(u16::try_from(x).ok()?, u16::try_from(y).ok()?);
        self.ground.layout.holds(square).then_some(square)
    }

    /// Whether what is on a square is something nobody is to have a double put on: a gate, or a roller.
    fn is_never_covered(&self, square: Position) -> bool {
        let is_one = |item: &FloorItem| {
            let kind = &item.item.definition.kind;
            matches!(kind.conduct, Conduct::Gate | Conduct::LetThrough)
                || matches!(
                    kind.nature,
                    Nature::Roller | Nature::Pyramid | Nature::BlackHole
                )
                || matches!(kind.tread, Tread::Gate(_))
        };
        self.ground
            .arrangement
            .top(square, None)
            .is_some_and(is_one)
    }

    /// Everybody hears that a double could not be put down, unless they have only just heard that.
    fn warn_of_doubles(&mut self) {
        let now = self.wired.clock.now();
        let Some(packet) = self.sound(room_packet::wired_fails(NO_PLACE)) else {
            return;
        };
        for visitor in &mut self.visitors {
            let is_due = visitor
                .warned_at
                .is_none_or(|at| now.saturating_sub(at) >= BETWEEN_WARNINGS);
            if is_due {
                visitor.warned_at = Some(now);
                visitor.client.send(&packet);
            }
        }
    }

    /// Takes doubles away. Anything else stays.
    fn dissolve(&mut self, scene: &Scene, picks: &Picks) {
        let mut doubles = self.furniture_for(picks, scene);
        doubles.retain(|id| id.is_double());
        if !doubles.is_empty() {
            self.take_lots([doubles], packet::WIRED);
        }
    }

    /// Asks the hotel for furniture, if there is a place for it.
    fn have_made(&mut self, id: ItemId, making: &Making) {
        let article = self.settings.wired.articles.get(making.article);
        let article = article.filter(|article| article.mount == Mount::Floor);
        let square = if making.is_elsewhere {
            self.square(making.square)
        } else {
            let lies = self.ground.arrangement.floor_item(id);
            lies.map(|lies| lies.position)
        };
        let Some((article, square)) = article.cloned().zip(square) else {
            return;
        };
        let article_number = article.id;
        let item = Item::plain(id, article, self.settings.owner.clone(), String::new());
        let facing = put_down(&item, making.facing);
        if self.wired.orders >= MOST_ORDERS || !self.has_place_for(&item, square, facing) {
            return;
        }
        self.wired.orders += 1;
        let stock = Stock {
            article: article_number,
            amount: making.amount,
            square,
            facing,
        };
        self.ledger.enter(Entry::Provided(Provision::Make(stock)));
    }

    fn has_place_for(&self, item: &Item, square: Position, facing: Direction) -> bool {
        let most = self.settings.furniture;
        let site = self.site(&self.ground.occupied);
        self.ground.arrangement.floor_items().len() < most.floor.min(most.total)
            && site.place(item, square, facing).is_ok()
    }

    /// What the room has asked for is made. Whatever has no place by now is no more.
    pub(super) fn put_out_made(&mut self, items: Vec<Item>, square: Position, facing: Direction) {
        self.wired.orders = self.wired.orders.saturating_sub(1);
        for item in items {
            let site = self.site(&self.ground.occupied);
            let z = site.place(&item, square, facing);
            let z = z.ok().filter(|_| self.has_place_for(&item, square, facing));
            if let Some(z) = z {
                let placed = self.put_new(item, (square, facing, z), |placed| {
                    Entry::Changed(placed.into())
                });
                self.count_furniture(&placed.item);
            } else {
                self.ledger.enter(Entry::Discarded(item.id));
            }
        }
    }

    /// Gives furniture back to whoever it belongs to.
    fn give_back(&mut self, scene: &Scene, id: ItemId, picks: &Picks) {
        let mut furniture = self.furniture_for(picks, scene);
        // What always stays does not count.
        furniture.retain(|&piece| {
            let item = self.ground.arrangement.item(piece);
            let is_box = |item: &Item| {
                let nature = item.definition.kind.nature;
                matches!(nature, Nature::Wired(_) | Nature::Chest(_))
            };
            piece != id && item.is_some_and(|item| !is_box(item))
        });
        for piece in furniture.into_iter().take(MOST_RETURNED) {
            if self.is_going(piece) {
                continue;
            }
            if piece.is_double() {
                self.do_away_with(piece);
                continue;
            }
            let is_withered = self.is_withered(piece);
            if let Some(item) = self.take_out(piece) {
                self.ledger.enter(if is_withered {
                    Entry::Discarded(piece)
                } else {
                    Entry::Provided(Provision::Return(Box::new(item)))
                });
            }
        }
    }

    /// Has people get furniture, or lose it.
    fn endow_people(&self, scene: &Scene, endowing: Endowing) {
        let people = self.people_for(endowing.users, scene).into_iter();
        let users = people.filter_map(|who| match who {
            Who::Visitor(visit) => self.visitor(visit).map(|visitor| visitor.profile.id),
            Who::Bot(_) | Who::Pet(_) => None,
        });
        let users: Vec<i32> = users.collect();
        if !users.is_empty() && self.settings.wired.articles.get(endowing.article).is_some() {
            self.ledger.enter(Entry::Provided(Provision::Endow(Bequest {
                users,
                article: endowing.article,
                amount: endowing.amount,
                is_taken: endowing.is_taken,
            })));
        }
    }
}
