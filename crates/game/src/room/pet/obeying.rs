//! Being told to do something, and thinking about it.
//!
//! What becomes of it if a pet will is in [`performing`](super::performing).

use super::companion::{Companion, Doing, News, Scene};
use super::packet::NoNest;
use super::trick::{Teaching, Trick};
use super::{PetId, Temper, Vocal};
use crate::floor::{Direction, Position};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::Who;

/// The most a pet can be relied on, of a hundred times.
const MOST_RELIABLE: i32 = 95;
/// How much more it can be with each level it has come beyond what a trick takes.
const PER_LEVEL: i32 = 5;

/// Whoever tells a pet something.
#[derive(Debug, Clone, Copy)]
pub(super) struct Speaker {
    pub(super) visit: VisitId,
    /// Which user that is.
    pub(super) user: i32,
    pub(super) at: Position,
    pub(super) facing: Direction,
}

/// What a pet was told last.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Memory {
    /// The number of the trick, and how many cycles ago.
    last: Option<(i32, u32)>,
    /// How many times in a row it was the same.
    times: u32,
}

/// What a pet makes of being told something, going by what it was told before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Patience {
    /// It listens.
    Listens,
    /// It has only just done something.
    Busy,
    /// It has done the same too many times.
    FedUp,
}

impl Memory {
    /// Lets some cycles go by.
    pub(super) const fn pass(&mut self, cycles: u32) {
        if let Some((_, ago)) = &mut self.last {
            *ago = ago.saturating_add(cycles);
        }
    }

    fn weigh(&mut self, number: i32, temper: Temper) -> Patience {
        let Some((last, ago)) = self.last else {
            self.times = 1;
            return Patience::Listens;
        };
        let is_fed_up = self.times > temper.repeats;
        if ago < temper.pause {
            return if is_fed_up {
                Patience::FedUp
            } else {
                Patience::Busy
            };
        }
        if ago > temper.forgets_after {
            self.times = 0;
        }
        self.times = if last == number { self.times + 1 } else { 1 };
        if self.times > temper.repeats {
            Patience::FedUp
        } else {
            Patience::Listens
        }
    }

    const fn note(&mut self, number: i32) {
        self.last = Some((number, 0));
    }
}

impl Companion {
    /// Has it think about doing a trick, and do it if it will.
    fn obey(
        &mut self,
        teaching: &Teaching,
        speaker: Speaker,
        temper: Temper,
        scene: &mut Scene<'_>,
    ) {
        self.hear();
        if matches!(
            self.doing,
            Some(Doing::Staying(_) | Doing::PlayingFootball(_))
        ) {
            self.turn_to(None);
        }
        match self.memory.weigh(teaching.number, temper) {
            Patience::Listens => {}
            Patience::Busy => return,
            Patience::FedUp => {
                if scene.chance.below(3) == 0 {
                    self.say(Vocal::Disobeying, scene);
                }
                return;
            }
        }
        let needs = self.pet.needs;
        if needs.energy < temper.energy || needs.energy < teaching.energy {
            self.say(Vocal::Tired, scene);
            if Trick::from_number(teaching.number) == Some(Trick::Breed)
                && self.pet.owner.id == speaker.user
            {
                scene
                    .news
                    .push(News::NoNest(speaker.visit, NoNest::TooTired));
            }
            self.memory.note(teaching.number);
            return;
        }
        if needs.happiness < temper.happiness {
            self.say(Vocal::Sad, scene);
            self.memory.note(teaching.number);
            return;
        }
        let beyond = (self.pet.level() - teaching.level).max(0);
        let reliable = MOST_RELIABLE.min(temper.obeys.saturating_add(beyond * PER_LEVEL));
        let drawn = i32::try_from(scene.chance.below(100)).unwrap_or_default();
        if drawn >= reliable {
            // It may be asked again at once.
            self.say(Vocal::Disobeying, scene);
            return;
        }

        let Some(trick) = Trick::from_number(teaching.number) else {
            return;
        };
        if self.can_do(trick) && self.perform(trick, speaker, scene) {
            self.pet.rest(teaching.energy.saturating_neg());
            self.pet.cheer(teaching.happiness.saturating_neg());
            self.learn(teaching.experience, scene);
            self.memory.note(teaching.number);
        }
    }
}

impl<C: Client> Room<C> {
    /// Has the pets listen to something somebody has said aloud: the name of one of them, and what
    /// it is to do.
    pub(in crate::room) fn command_pets(&mut self, visit: VisitId, said: &str) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let speaker = Speaker {
            visit,
            user: visitor.profile.id,
            at: visitor.unit.position(),
            facing: visitor.unit.body(),
        };
        let user = visitor.profile.id;
        let said = said.trim();
        let (name, wish) = said.split_once(char::is_whitespace).unwrap_or((said, ""));
        let name = name.to_lowercase();

        let owner_only = self.settings.pets.obey_owner_only;
        let temper = self.settings.pets.temper;
        let called: Vec<(PetId, Option<Teaching>)> = self
            .companions
            .iter()
            .filter(|companion| companion.pet.name.to_lowercase() == name)
            .filter(|companion| wish.is_empty() || !owner_only || companion.pet.owner.id == user)
            .map(|companion| {
                let pet = &companion.pet;
                let teaching = pet.species.trick(wish, &visitor.words, pet.level());
                (pet.id, teaching.cloned())
            })
            .collect();
        for (pet, teaching) in called {
            if let Some(rider) = self.companion(pet).and_then(|c| c.rider) {
                // It hears nothing but whoever is on it, who gets off.
                if rider == visit && teaching.is_some() {
                    self.dismount(visit, true);
                }
                continue;
            }
            let from = self.companion(pet).map(|c| c.unit.position());
            self.with_companion(pet, |companion, scene| match teaching {
                // In a hotel where they obey nobody but their owners, they still know their names.
                None if wish.is_empty() => {
                    if owner_only && !companion.is_on_its_way() {
                        companion.unit.look_at(speaker.at);
                    }
                }
                None => {}
                Some(teaching) if teaching.level > companion.pet.level() => {
                    companion.say(Vocal::Puzzled, scene);
                }
                Some(teaching) => companion.obey(&teaching, speaker, temper, scene),
            });
            // It may be somewhere else from one moment to the next.
            self.be_put(Who::Pet(pet), from);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Memory, Patience};
    use crate::room::pet::Temper;

    #[test]
    fn a_pet_does_not_do_the_same_for_ever() {
        let temper = Temper::default();
        let mut memory = Memory::default();
        for _ in 0..3 {
            assert_eq!(memory.weigh(1, temper), Patience::Listens);
            memory.note(1);
            assert_eq!(memory.weigh(1, temper), Patience::Busy);
            memory.pass(2);
        }
        assert_eq!(memory.weigh(1, temper), Patience::FedUp);
        memory.pass(20);
        assert_eq!(
            memory.weigh(1, temper),
            Patience::Listens,
            "it has forgotten"
        );
    }
}
