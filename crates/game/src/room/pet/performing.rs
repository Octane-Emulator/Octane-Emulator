//! Doing as one is told: every [`Trick`], and how it is done.

use super::companion::{Companion, Doing, Later, Scene, Side};
use super::obeying::Speaker;
use super::trick::Trick;
use super::{Looks, Vocal};
use crate::floor::{Direction, Position};
use crate::furniture::{Nature, PetFixture};
use crate::room::clock::{Countdown, seconds};
use crate::room::visitor::VisitId;
use crate::walking::Status;

/// How long a pet stays that was told to.
const STAY_FOR: u32 = seconds(120);
/// How long it sits or lies that was told to.
const REST_FOR: u32 = seconds(4);
/// How hungry or thirsty a pet has to be to eat or drink because it was told to.
const HUNGRY: i32 = 35;
/// How rested it has to be to play because it was told to.
const TOO_TIRED_TO_PLAY: i32 = 25;

/// How a trick is done, as far as that is the same for all of them.
#[derive(Debug, Clone, Copy, Default)]
struct Manner {
    /// Whether the pet stops first.
    stops: bool,
    /// What it is busy with afterwards, if that changes.
    doing: Option<Doing>,
    /// What it is not seen doing any more.
    ends: &'static [Status],
    /// What it is seen doing, and for how many cycles if it does not go on.
    shows: Option<(Status, Option<u32>)>,
    /// How much happier it makes the pet.
    cheers: i32,
    /// What it says about it: the first if it is happier than this, and otherwise the second.
    says: Option<(i32, (Vocal, Vocal))>,
}

/// Whether a trick has a pet sit or lie down, which nobody does with a saddle on their back.
const fn takes_lying_down(trick: Trick) -> bool {
    matches!(
        trick,
        Trick::Sit | Trick::Down | Trick::Nest | Trick::Roll | Trick::PlayDead
    )
}

/// What a pet says that is happy, or that is not.
const PLAYFUL: (Vocal, Vocal) = (Vocal::Playful, Vocal::Neutral);
const GLAD: (Vocal, Vocal) = (Vocal::Happy, Vocal::Neutral);

/// What a pet stops doing when it gets on its feet.
const UP: &[Status] = &[Status::Lay, Status::Dead];

/// How a trick is done, for those there is no more to than this.
const fn manner(trick: Trick) -> Option<Manner> {
    /// The pet stops, is seen doing something for so many cycles, and is happier for it.
    const fn show(doing: Doing, status: Status, cycles: u32, cheers: i32, mood: i32) -> Manner {
        Manner {
            stops: true,
            doing: Some(doing),
            ends: &[],
            shows: Some((status, Some(cycles))),
            cheers,
            says: Some((mood, PLAYFUL)),
        }
    }
    /// It stops, and says something.
    const fn say(mood: i32) -> Manner {
        Manner {
            stops: true,
            doing: Some(Doing::Free),
            ends: &[],
            shows: None,
            cheers: 0,
            says: Some((mood, PLAYFUL)),
        }
    }

    Some(match trick {
        Trick::Beg => Manner {
            doing: Some(Doing::Begging),
            shows: Some((Status::Beg, None)),
            cheers: 5,
            ..say(90)
        },
        Trick::Stand => Manner {
            ends: UP,
            doing: Some(Doing::Standing),
            ..say(30)
        },
        Trick::Jump => show(Doing::Jumping, Status::Jump, seconds(2), 8, 60),
        Trick::Bounce => show(Doing::Jumping, Status::Jump, seconds(3), 8, 60),
        Trick::HighJump => show(Doing::Jumping, Status::Jump, seconds(3), 0, 70),
        Trick::TripleJump => show(Doing::Jumping, Status::Jump, seconds(4), 0, 70),
        Trick::Flatten => show(Doing::Lying, Status::Flat, seconds(3), 0, 50),
        Trick::Dance => show(Doing::Free, Status::Dance, seconds(5), 10, 60),
        Trick::Mambo => show(Doing::Free, Status::Dance, seconds(5), 0, 60),
        Trick::ChickenDance => show(Doing::Free, Status::Dance, seconds(4), 0, 50),
        Trick::WagTail => Manner {
            says: Some((40, GLAD)),
            ..show(Doing::Free, Status::WagTail, seconds(2), 0, 40)
        },
        Trick::Spin | Trick::Switch | Trick::Count => say(50),
        Trick::Croak => Manner {
            stops: false,
            ..show(Doing::Speaking, Status::Croak, seconds(2), 0, 80)
        },
        _ => return None,
    })
}

impl Companion {
    /// Whether it can do a trick at all, however willing it is: with a saddle on its back it does not
    /// lie down.
    pub(super) const fn can_do(&self, trick: Trick) -> bool {
        self.may_lie_down() || !takes_lying_down(trick)
    }

    /// Whether it may sit or lie down, which nobody does with a saddle on their back.
    pub(super) const fn may_lie_down(&self) -> bool {
        !matches!(&self.pet.looks, Looks::Horse(horse) if horse.saddle.is_some())
    }

    /// Does a trick, and says whether it could.
    pub(super) fn perform(
        &mut self,
        trick: Trick,
        speaker: Speaker,
        scene: &mut Scene<'_>,
    ) -> bool {
        if let Some(manner) = manner(trick) {
            self.carry_out(manner, scene);
            match trick {
                Trick::TripleJump => {
                    self.expect(2, Later::Again(Status::Jump));
                    self.expect(5, Later::Again(Status::Jump));
                }
                Trick::Spin => {
                    // It looks everywhere once, and ends where it does so last.
                    for (cycle, rotation) in (1..).zip([1, 3, 5, 7]) {
                        self.later
                            .push((Countdown::of(cycle), Later::Face(rotation)));
                    }
                }
                _ => {}
            }
            return true;
        }
        match trick {
            Trick::Free => {
                self.free(scene);
                if self.pet.needs.happiness > 50 {
                    self.say(Vocal::Happy, scene);
                }
                true
            }
            Trick::Sit | Trick::Down | Trick::PlayDead | Trick::Roll => {
                self.go_down(trick, scene);
                true
            }
            Trick::Here => self.come_here(speaker, scene),
            Trick::Stay => self.stay(scene),
            Trick::Follow => self.start_following(speaker.visit, Side::Behind, scene),
            Trick::FollowLeft => self.start_following(speaker.visit, Side::Left, scene),
            Trick::FollowRight => self.start_following(speaker.visit, Side::Right, scene),
            Trick::Speak => {
                self.speak_up(scene);
                true
            }
            Trick::Silent => self.fall_silent(scene),
            Trick::Teleport => self.turn_up(speaker, scene),
            Trick::MoveForward => self.step_forward(scene),
            Trick::TurnLeft | Trick::TurnRight => {
                self.unit.stop();
                self.turn_by(if trick == Trick::TurnLeft { -1 } else { 1 });
                self.say(Vocal::Neutral, scene);
                true
            }
            Trick::Relax => self.relax(scene),
            Trick::Nest => {
                self.find_nest(scene);
                let is_tired = self.pet.needs.energy < 30;
                let says = if is_tired {
                    Vocal::Tired
                } else {
                    Vocal::Neutral
                };
                self.say(says, scene);
                true
            }
            Trick::Eat | Trick::Drink => self.feed(trick, scene),
            Trick::Play => self.play(scene),
            Trick::Dip => self.dip(scene),
            Trick::Wave => self.wave(scene),
            Trick::SpreadWings => self.flare_up(Status::Wings, 1, scene),
            Trick::BreatheFire => self.flare_up(Status::Flame, seconds(1), scene),
            Trick::Torch => self.light_a_torch(scene),
            Trick::Hang => self.hang(Status::Hang, scene),
            Trick::Swing => self.hang(Status::Swing, scene),
            Trick::RingOfFire => self.make_a_ring_of_fire(scene),
            Trick::PlayFootball => self.play_football(speaker.visit, scene),
            Trick::Breed => self.go_breed(speaker, scene),
            // The others are done by the manner of it.
            _ => false,
        }
    }

    /// Comes to somebody.
    fn come_here(&mut self, speaker: Speaker, scene: &mut Scene<'_>) -> bool {
        let in_front = scene.ground.square_in_front(speaker.at, speaker.facing);
        self.go(in_front.unwrap_or(speaker.at), scene);
        self.unit.clear_status(Status::Dead);
        self.turn_to(Some(Doing::Coming));
        self.say_by_mood(75, PLAYFUL, scene);
        true
    }

    /// Stays where it is.
    fn stay(&mut self, scene: &mut Scene<'_>) -> bool {
        self.unit.stop();
        self.pet.cheer(-5);
        self.turn_to(Some(Doing::Staying(Countdown::of(STAY_FOR))));
        self.say(Vocal::Neutral, scene);
        true
    }

    /// Says nothing of its own accord any more.
    fn fall_silent(&mut self, scene: &mut Scene<'_>) -> bool {
        self.is_silent = true;
        self.say(Vocal::Muted, scene);
        false
    }

    /// Is in front of somebody from one moment to the next.
    fn turn_up(&mut self, speaker: Speaker, scene: &mut Scene<'_>) -> bool {
        self.unit.stop();
        if let Some(to) = scene.ground.square_in_front(speaker.at, speaker.facing) {
            scene.ground.leap(&mut self.unit, to);
        }
        self.turn_to(Some(Doing::Free));
        self.say_by_mood(50, PLAYFUL, scene);
        true
    }

    /// Relaxes.
    fn relax(&mut self, scene: &mut Scene<'_>) -> bool {
        self.unit.stop();
        self.unit.set_status(Status::Relax, "0");
        self.say(self.mood(75, 30), scene);
        true
    }

    /// Waves, if it is happy enough.
    fn wave(&mut self, scene: &mut Scene<'_>) -> bool {
        if self.pet.needs.happiness <= 65 {
            self.say(Vocal::Neutral, scene);
            return false;
        }
        self.show(Status::Wave, "0", seconds(2));
        self.pet.cheer(5);
        self.turn_to(Some(Doing::Waving));
        self.say(Vocal::Playful, scene);
        true
    }

    /// Lights a torch, unless it is too sad.
    fn light_a_torch(&mut self, scene: &mut Scene<'_>) -> bool {
        if self.pet.needs.happiness < 30 {
            self.say(Vocal::Disobeying, scene);
            return false;
        }
        self.unit.stop();
        self.show(Status::Eat, "0", seconds(1));
        self.say(Vocal::Playful, scene);
        true
    }

    fn carry_out(&mut self, manner: Manner, scene: &mut Scene<'_>) {
        if manner.stops {
            self.unit.stop();
        }
        if self.doing.is_none() {
            self.loosen();
        }
        for &status in manner.ends {
            self.unit.clear_status(status);
        }
        match manner.shows {
            Some((status, Some(cycles))) => {
                let value = if status == Status::WagTail { "" } else { "0" };
                self.show(status, value, cycles);
            }
            Some((status, None)) => self.unit.set_status(status, "0"),
            None => {}
        }
        self.pet.cheer(manner.cheers);
        if manner.doing.is_some() {
            self.turn_to(manner.doing);
        }
        if let Some((mood, says)) = manner.says {
            self.say_by_mood(mood, says, scene);
        }
    }

    /// Drops everything it is doing.
    fn free(&mut self, scene: &mut Scene<'_>) {
        self.leave_off(scene);
        self.arriving = None;
        self.later.clear();
        self.unit.stop();
        self.unit.get_done();
        self.turn_to(Some(Doing::Free));
        self.say(Vocal::Neutral, scene);
    }

    /// Sits down, lies down, plays dead or rolls over.
    fn go_down(&mut self, trick: Trick, scene: &mut Scene<'_>) {
        self.unit.stop();
        let level = self.level_here(scene.ground);
        let (status, doing, costs, mood) = match trick {
            Trick::Sit => (Status::Sit, Doing::Sitting, 2, 75),
            Trick::Down => (Status::Lay, Doing::Lying, 2, 50),
            Trick::PlayDead => (Status::Dead, Doing::PlayingDead, 3, 50),
            _ => (Status::Lay, Doing::Free, 0, 50),
        };
        let is_down = self.doing == Some(doing) || self.unit.status(status).is_some();
        if matches!(trick, Trick::Sit | Trick::Down) && is_down {
            return;
        }
        for other in [Status::Beg, Status::Sit, Status::Lay, Status::Dead] {
            self.unit.clear_status(other);
        }
        self.unit.pose(status, level);
        self.pet.cheer(-costs);
        match trick {
            Trick::Sit | Trick::Down => self.expect(REST_FOR, Later::GetUp),
            Trick::Roll => self.expect(seconds(3), Later::GetUp),
            _ => {}
        }
        self.turn_to(Some(doing));
        self.say_by_mood(mood, PLAYFUL, scene);
    }

    fn start_following(&mut self, whom: VisitId, side: Side, scene: &mut Scene<'_>) -> bool {
        self.unit.stop();
        for &status in UP {
            self.unit.clear_status(status);
        }
        self.pet.cheer(5);
        self.turn_to(Some(Doing::Following(whom, side)));
        self.say_by_mood(75, PLAYFUL, scene);
        true
    }

    /// Keeps up with whoever it follows. Once they have left it is free again.
    pub(super) fn follow(&mut self, scene: &mut Scene<'_>) {
        let Some(Doing::Following(whom, side)) = self.doing else {
            return;
        };
        let Some(&(_, at, facing)) = scene.people.iter().find(|(visit, ..)| *visit == whom) else {
            self.turn_to(Some(Doing::Free));
            self.say(Vocal::Sad, scene);
            return;
        };
        // Where there is no floor, behind them will do, and then beside them.
        let ahead = i32::from(facing.rotation());
        let to = [side, Side::Behind, Side::Right, Side::Left]
            .into_iter()
            .map(|side| Direction::from_rotation(ahead + side.eighths()))
            .find_map(|direction| scene.ground.square_in_front(at, direction));
        if let Some(to) = to
            && to != self.unit.goal()
        {
            self.go(to, scene);
        }
    }

    fn speak_up(&mut self, scene: &mut Scene<'_>) {
        self.is_silent = false;
        self.pet.cheer(3);
        let needs = self.pet.needs;
        let says = match self.doing {
            _ if needs.happiness > 70 => Some(Vocal::Happy),
            _ if needs.happiness < 30 => Some(Vocal::Sad),
            _ if needs.hunger > 65 => Some(Vocal::Hungry),
            _ if needs.thirst > 65 => Some(Vocal::Thirsty),
            _ if needs.energy < 25 => Some(Vocal::Tired),
            Some(Doing::Nesting | Doing::Lying) => Some(Vocal::Sleeping),
            // It has nothing to say.
            _ => None,
        };
        if let Some(says) = says {
            self.say(says, scene);
        }
        self.show(Status::Speak, "0", seconds(2));
        self.turn_to(Some(Doing::Speaking));
    }

    fn step_forward(&mut self, scene: &mut Scene<'_>) -> bool {
        self.unit.stop();
        let ahead = scene
            .ground
            .square_in_front(self.unit.position(), self.unit.body());
        let Some(ahead) = ahead else {
            self.say(Vocal::Disobeying, scene);
            return false;
        };
        self.go(ahead, scene);
        self.say(Vocal::Neutral, scene);
        true
    }

    pub(super) fn turn_by(&mut self, eighths: i32) {
        let rotation = i32::from(self.unit.body().rotation()) + eighths;
        self.unit.turn_to(Direction::from_rotation(rotation));
    }

    /// What it says of itself: that it is happy above the one mark, and sad below the other.
    const fn mood(&self, happy: i32, sad: i32) -> Vocal {
        let happiness = self.pet.needs.happiness;
        if happiness > happy {
            Vocal::Happy
        } else if happiness < sad {
            Vocal::Sad
        } else {
            Vocal::Neutral
        }
    }

    /// Eats or drinks, if it feels like it and there is something.
    fn feed(&mut self, trick: Trick, scene: &mut Scene<'_>) -> bool {
        let needs = self.pet.needs;
        let (need, bowl, says) = if trick == Trick::Eat {
            (needs.hunger, PetFixture::Food, Vocal::Hungry)
        } else {
            (needs.thirst, PetFixture::Drink, Vocal::Thirsty)
        };
        if need < HUNGRY {
            self.say(Vocal::Disobeying, scene);
            return false;
        }
        let is_there = self.find_bowl(bowl, scene);
        if !is_there || trick == Trick::Eat || need > 65 {
            self.say(says, scene);
        }
        is_there
    }

    /// Plays with a toy, or by itself where there is none.
    fn play(&mut self, scene: &mut Scene<'_>) -> bool {
        if self.pet.needs.energy < TOO_TIRED_TO_PLAY {
            self.say(Vocal::Tired, scene);
            return false;
        }
        if let Some(toy) = self.some_toy(scene) {
            self.play_with(toy, scene);
            return true;
        }
        self.show(Status::Play, "0", seconds(4));
        self.expect(seconds(4), Later::Played);
        self.pet.cheer(10);
        self.pet.rest(-5);
        self.learn(3, scene);
        self.turn_to(Some(Doing::Playing));
        self.say(Vocal::Playful, scene);
        true
    }

    /// Goes into the water, if there is any.
    fn dip(&mut self, scene: &mut Scene<'_>) -> bool {
        let water: Vec<Position> = scene
            .ground
            .arrangement
            .floor_items()
            .filter(|item| item.item.definition.kind.nature == Nature::Water)
            .map(|item| item.position)
            .collect();
        let Some(&to) = scene.chance.pick(&water) else {
            return false;
        };
        self.go(to, scene);
        self.say(Vocal::Playful, scene);
        true
    }

    /// Spreads its wings, or breathes fire.
    fn flare_up(&mut self, status: Status, cycles: u32, scene: &mut Scene<'_>) -> bool {
        self.unit.stop();
        self.show(status, "0", cycles);
        if self.pet.needs.happiness > 50 {
            self.say(Vocal::Playful, scene);
        }
        true
    }

    /// Hangs from the tree it is in, or swings there. If it is in none it goes to one.
    fn hang(&mut self, how: Status, scene: &mut Scene<'_>) -> bool {
        self.unit.stop();
        if !self.is_in_a_tree(scene) {
            self.find_tree(scene);
            self.say(Vocal::Disobeying, scene);
            return false;
        }
        self.unit.pose(how, "");
        self.expect(seconds(4), Later::End(how));
        self.turn_to(Some(Doing::Free));
        self.say_by_mood(50, PLAYFUL, scene);
        true
    }

    fn make_a_ring_of_fire(&mut self, scene: &mut Scene<'_>) -> bool {
        self.unit.stop();
        if self.unit.status(Status::Hang).is_none() {
            self.say(Vocal::Disobeying, scene);
            return false;
        }
        self.unit.clear_status(Status::Hang);
        let level = self.level_here(scene.ground);
        self.unit.pose(Status::RingOfFire, level);
        self.later
            .retain(|&(_, what)| what != Later::End(Status::Hang));
        self.expect(seconds(4), Later::HangAgain);
        self.say(Vocal::Playful, scene);
        true
    }
}
