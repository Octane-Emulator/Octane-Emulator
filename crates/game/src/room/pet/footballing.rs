//! Pets that play football: they run after a ball, and kick it once they are beside it.

use super::companion::{Companion, Doing, News, Scene};
use super::{PetId, Vocal};
use crate::floor::Position;
use crate::furniture::{Arrangement, Banzai, Football, ItemId, Nature};
use crate::room::visitor::{Client, VisitId};
use crate::room::{Room, Who};

/// How many pets may play in a room at once.
const MOST: usize = 5;

/// The nearest of some things on the floor, as the crow flies.
fn nearest(
    arrangement: &Arrangement,
    from: Position,
    is_one: impl Fn(Nature) -> bool,
) -> Option<(ItemId, Position)> {
    let far = |at: Position| {
        let (across, along) = (from.x.abs_diff(at.x), from.y.abs_diff(at.y));
        u64::from(across).pow(2) + u64::from(along).pow(2)
    };
    let things = arrangement.floor_items();
    let things = things.filter(|thing| is_one(thing.item.definition.kind.nature));
    let nearest = things.min_by_key(|thing| far(thing.position))?;
    Some((nearest.item.id, nearest.position))
}

const fn is_ball(nature: Nature) -> bool {
    matches!(nature, Nature::Football(Football::Ball))
}

impl Companion {
    const fn plays_football(&self) -> bool {
        matches!(self.doing, Some(Doing::PlayingFootball(_)))
    }

    /// Begins to play football, if there is a ball. A puck will do to begin with.
    pub(super) fn play_football(&mut self, asked_by: VisitId, scene: &mut Scene<'_>) -> bool {
        if !self.plays_football() && scene.footballers >= MOST {
            scene.news.push(News::IsOneTooMany(asked_by));
            return false;
        }
        let rolls = |nature| is_ball(nature) || nature == Nature::Banzai(Banzai::Puck);
        let ball = nearest(&scene.ground.arrangement, self.unit.position(), rolls);
        let Some((_, at)) = ball else {
            self.say(Vocal::Disobeying, scene);
            return false;
        };
        self.turn_to(Some(Doing::PlayingFootball(None)));
        self.go(at, scene);
        self.say_by_mood(75, (Vocal::Playful, Vocal::Neutral), scene);
        true
    }
}

impl<C: Client> Room<C> {
    /// How many pets play football.
    pub(super) fn footballers(&self) -> usize {
        let players = self.companions.iter();
        players
            .filter(|companion| companion.plays_football())
            .count()
    }

    fn send_footballer(&mut self, pet: PetId, to: Position) {
        self.with_companion(pet, |companion, scene| {
            companion.go(to, scene);
        });
    }

    /// Every pet that plays football goes to where a ball is.
    pub(in crate::room) fn call_pets_to(&mut self, ball: ItemId) {
        let ball = self.ground.arrangement.floor_item(ball);
        let Some(at) = ball.map(|ball| ball.position) else {
            return;
        };
        let players = self.companions.iter().filter(|pet| pet.plays_football());
        for pet in players.map(|pet| pet.pet.id).collect::<Vec<_>>() {
            self.send_footballer(pet, at);
        }
    }

    /// Has pets that play football run after the ball, unless it rolls, and kick it once they are beside it.
    pub(super) fn have_pets_play(&mut self) {
        let is_waiting = |companion: &&Companion| {
            companion.plays_football() && companion.rider.is_none() && !companion.unit.is_walking()
        };
        let players = self.companions.iter().filter(is_waiting);
        let players = players.map(|player| (player.pet.id, player.unit.position(), player.doing));
        for (pet, at, doing) in players.collect::<Vec<_>>() {
            let arrangement = &self.ground.arrangement;
            let ball = match doing {
                Some(Doing::PlayingFootball(Some(known))) => {
                    let known = arrangement.floor_item(known);
                    known.map(|ball| (ball.item.id, ball.position))
                }
                _ => nearest(arrangement, at, is_ball),
            };
            let next = ball.map_or(Doing::Free, |(ball, _)| Doing::PlayingFootball(Some(ball)));
            self.with_companion(pet, |companion, _| companion.turn_to(Some(next)));
            let Some((ball, lies_at)) = ball.filter(|&(ball, _)| !self.is_rolling(ball)) else {
                continue;
            };
            if at.x.abs_diff(lies_at.x) <= 1 && at.y.abs_diff(lies_at.y) <= 1 {
                self.kick_ball(Who::Pet(pet), ball);
            } else {
                self.send_footballer(pet, lies_at);
            }
        }
    }
}
