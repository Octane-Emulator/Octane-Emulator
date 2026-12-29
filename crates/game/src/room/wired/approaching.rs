//! Boxes that have something find its own way to something else.

use super::event::Who;
use super::moves::{Manner, Move};
use super::stack::Scene;
use crate::floor::{Position, TileState};
use crate::furniture::wired::{Approach, Destination, Errand, Picks, Route, Terrain, UserSource};
use crate::furniture::{FloorItem, ItemId};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::walking::Unit;

/// How much work the furniture of a room may be to find its ways in a cycle, as [`Route::work`] counts it. What goes
/// beyond that stays where it is, and is the first to go the next time.
const MOST_WORK: i32 = 600_000;

/// How much of it has been done, and in which cycle.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Search {
    cycle: u64,
    work: i32,
}

impl Search {
    /// Whether anything more may be looked for in a cycle.
    const fn may_go_on(&mut self, cycle: u64) -> bool {
        if self.cycle != cycle {
            *self = Self { cycle, work: 0 };
        }
        self.work < MOST_WORK
    }

    const fn has_done(&mut self, work: i32) {
        self.work = self.work.saturating_add(work);
    }
}

/// The room as a piece finds it that looks for its way.
struct Ground<'a, C> {
    room: &'a Room<C>,
    manner: &'a Manner,
    piece: &'a FloorItem,
    size: (i32, i32),
}

impl<C: Client> Ground<'_, C> {
    fn square((x, y): (i32, i32)) -> Option<Position> {
        Some(Position::new(
            u16::try_from(x).ok()?,
            u16::try_from(y).ok()?,
        ))
    }
}

impl<C: Client> Terrain for Ground<'_, C> {
    fn fits(&self, square: (i32, i32)) -> bool {
        let Some(square) = Self::square(square) else {
            return false;
        };
        let tile = self.room.ground.layout.tile(square);
        tile.is_some_and(|tile| tile.state() != TileState::Invalid)
            && self
                .room
                .is_clear(self.manner, self.piece, square, self.piece.rotation)
    }

    fn height(&self, (x, y): (i32, i32)) -> f64 {
        if self.manner.keeps_height() {
            return 0.0;
        }
        let squares = (x..x + self.size.0).flat_map(|x| (y..y + self.size.1).map(move |y| (x, y)));
        let ground = &self.room.ground;
        let heights = squares.filter_map(|square| {
            let tile = ground.layout.tile(Self::square(square)?)?;
            ground
                .arrangement
                .stack_height(tile, Some(self.piece.item.id))
        });
        heights.fold(0.0, f64::max)
    }
}

/// How many squares a piece covers as it is turned: columns, and rows.
fn size(piece: &FloorItem) -> (i32, i32) {
    let at = piece.position;
    piece.footprint().fold((1, 1), |(columns, rows), square| {
        let along = |to: u16, from: u16| i32::from(to) - i32::from(from) + 1;
        (
            columns.max(along(square.x, at.x)),
            rows.max(along(square.y, at.y)),
        )
    })
}

impl<C: Client> Room<C> {
    /// Has something find its way that a box is about.
    pub(super) fn have_find_way(&mut self, scene: &Scene, id: ItemId, approach: &Approach) {
        match approach {
            Approach::Furniture(errand) => self.move_towards(scene, id, errand),
            Approach::People { picks, users } => self.walk_people(scene, picks, *users),
        }
    }

    /// Moves furniture towards somebody, or something, by at most so many squares.
    fn move_towards(&mut self, scene: &Scene, id: ItemId, errand: &Errand) {
        let furniture = self.furniture_for(&errand.picks, scene);
        let furniture = self.on_the_floor(furniture);
        if furniture.is_empty() {
            return;
        }
        let Some(to) = self.destination(scene, errand) else {
            return;
        };
        let manner = self.manner_of(id, scene);
        let layout = &self.ground.layout;
        let floor = (layout.width().into(), layout.length().into());
        let first = self
            .wired
            .memory(id)
            .map_or(0, |memory| memory.go_on_with(0))
            % furniture.len();
        for (index, &item) in furniture.iter().cycle().skip(first).enumerate() {
            if index == furniture.len() {
                return;
            }
            let cycle = self.wired.clock.cycle();
            if !self.wired.search.may_go_on(cycle) {
                let next = (first + index) % furniture.len();
                if let Some(memory) = self.wired.memory(id) {
                    memory.go_on_with(next);
                }
                return;
            }
            let Some(piece) = self.piece(item) else {
                continue;
            };
            let ground = Ground {
                room: self,
                manner: &manner,
                piece: &piece,
                size: size(&piece),
            };
            let from = (piece.position.x.into(), piece.position.y.into());
            let mut route = Route::new(&ground, floor, ground.size, to);
            let path = route.walk(from, errand.squares.into());
            let work = route.work();
            self.wired.search.has_done(work);
            let end = path.last().copied();
            if let Some(to) = end.and_then(Ground::<C>::square) {
                self.go(&manner, item, Move::slide(&piece, to));
            }
        }
    }

    /// Any of those a box has furniture go to. All of it goes to the same.
    fn destination(&mut self, scene: &Scene, errand: &Errand) -> Option<Destination> {
        if errand.to_people {
            let people = self.people_for(errand.users, scene);
            let who = *self.chance.pick(&people)?;
            let at = self.unit_of(who)?.position();
            return Some(Destination {
                square: (at.x.into(), at.y.into()),
                size: (1, 1),
                is_person: true,
            });
        }
        let onto = self.others_for(&errand.onto, scene);
        let onto = self.on_the_floor(onto);
        let to = *self.chance.pick(&onto)?;
        let piece = self.piece(to)?;
        Some(Destination {
            square: (piece.position.x.into(), piece.position.y.into()),
            size: size(&piece),
            is_person: false,
        })
    }

    /// Those of some furniture that stand on the floor, each once.
    fn on_the_floor(&self, furniture: Vec<ItemId>) -> Vec<ItemId> {
        let mut standing = Vec::with_capacity(furniture.len());
        for id in furniture {
            if self.ground.arrangement.floor_item(id).is_some() && !standing.contains(&id) {
                standing.push(id);
            }
        }
        standing
    }

    /// Has people walk to furniture whose view wired is showing around.
    fn walk_people(&mut self, scene: &Scene, picks: &Picks, users: UserSource) {
        let furniture = self.furniture_for(picks, scene);
        let furniture = self.on_the_floor(furniture);
        if furniture.is_empty() {
            return;
        }
        let people = self.people_for(users, scene);
        let mut guided = Vec::new();
        for who in people {
            let Who::Visitor(visit) = who else { continue };
            if self.visitor(visit).is_some_and(|visitor| visitor.is_guided) {
                guided.push(who);
            } else {
                self.fail(NOT_GUIDED);
            }
        }
        // No piece is dealt twice before each has been.
        let mut dealt = furniture;
        self.chance.shuffle(&mut dealt);
        for (who, item) in guided.into_iter().zip(dealt.into_iter().cycle()) {
            let from = self.unit_of(who).map(Unit::position);
            let to = self.piece(item).and_then(|piece| self.way_to(who, &piece));
            if let Some(to) = to.filter(|_| to != from) {
                self.have_walk(who, to);
            }
        }
    }
}

/// The key of what clients say when somebody is to walk whose view nothing shows around.
const NOT_GUIDED: &str = "camera_not_controlled";

#[cfg(test)]
mod tests {
    use super::{MOST_WORK, Search};

    #[test]
    fn there_is_only_so_much_to_look_for_in_a_cycle() {
        let mut search = Search::default();
        assert!(search.may_go_on(7));
        search.has_done(MOST_WORK - 1);
        assert!(search.may_go_on(7));
        search.has_done(5);
        assert!(!search.may_go_on(7));
        assert!(search.may_go_on(8));
    }
}
