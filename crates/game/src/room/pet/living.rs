//! What a pet does of its own accord: grow hungry and tired, stroll, say what it feels like.
//!
//! Everything goes by cycles here, and most of it by the second. Where the reference implementation
//! looks at the clock, a pet has a [`Clock`] of its own.

use super::companion::{Companion, Doing, Later, Scene};
use super::{Moods, Vocal};
use crate::floor::Direction;
use crate::furniture::PetFixture;
use crate::room::clock::{Countdown, seconds};
use crate::walking::Status;

/// How long a pet makes a face.
const FACE_FOR: u32 = seconds(5);
/// How long until it makes the next.
const FACE_EVERY: u32 = seconds(15);
/// How long one stands about before it strolls on.
const STAND_FOR: u32 = seconds(20);
/// How often one that stands about grows hungrier, thirstier and more rested.
const NEEDS_EVERY: u32 = seconds(5);
/// How often one grows less happy, the next time it walks.
const SADDER_EVERY: u32 = seconds(30);
/// How often one with nothing to do is seen doing nothing.
const LOOSEN_EVERY: u32 = seconds(121);
/// After how long one wonders what became of everybody that nobody has told anything.
const WONDER_AFTER: u32 = seconds(120);
/// How long until one does something for no reason, at the least.
const WHIM_AFTER: u32 = seconds(30);

/// How many seconds one stays where wired has sent it: up to as many as this.
const LONGEST_PAUSE: usize = 3;

/// Below this a pet says that it is tired, and goes to sleep.
const TIRED: i32 = 30;
/// Below this it goes to sleep as soon as it thinks of it.
const EXHAUSTED: i32 = 10;

/// What a pet reckons time with.
#[derive(Debug, Clone, Copy)]
pub(super) struct Clock {
    /// How long ago it has made a face, or has come.
    face: u32,
    /// How long it still stands about.
    stand: Countdown,
    /// Whether wired has sent it somewhere, where it stays a moment once it is there.
    is_sent: bool,
    needs: Countdown,
    sadder: Countdown,
    loosen: Countdown,
    whim: Countdown,
    /// How long until it says something.
    chatter: Countdown,
    /// How long nobody has told it anything.
    untold: u32,
}

impl Clock {
    /// The time of a pet that has just come. It may stroll and speak at once, and the rest is still to come.
    pub(super) const fn start() -> Self {
        Self {
            face: 0,
            stand: Countdown::of(0),
            is_sent: false,
            needs: Countdown::of(NEEDS_EVERY),
            sadder: Countdown::of(SADDER_EVERY),
            loosen: Countdown::of(0),
            whim: Countdown::of(WHIM_AFTER),
            chatter: Countdown::of(0),
            untold: 0,
        }
    }
}

impl Clock {
    /// It does not stroll for the next few seconds.
    pub(super) const fn stand_about(&mut self) {
        self.stand = Countdown::of(seconds(3));
    }
}

impl Companion {
    /// Lets some cycles go by for a pet.
    pub(super) fn live(&mut self, cycles: u32, scene: &mut Scene<'_>) {
        self.let_go(scene);
        self.see_to_later(cycles, scene);
        if let Some(item) = self.arriving.take() {
            self.begin(item, scene);
        } else if self.doing == Some(Doing::Eating) {
            self.bite(scene);
        }

        self.memory.pass(cycles);
        self.clock.untold = self.clock.untold.saturating_add(cycles);
        self.clock.face = self.clock.face.saturating_add(cycles);
        if self.clock.face > FACE_FOR {
            self.unit.clear_status(Status::Gesture);
        }
        if self.clock.loosen.pass(cycles) && self.doing.is_none() {
            self.loosen();
            self.clock.loosen = Countdown::of(LOOSEN_EVERY);
        }

        // These two go by all the while, and count when it walks and when it does not.
        let is_time_to_sadden = self.clock.sadder.pass(cycles);
        let is_time_for_needs = self.clock.needs.pass(cycles);
        if self.is_on_its_way() {
            self.tire(is_time_to_sadden);
        } else {
            self.idle(cycles, is_time_for_needs, scene);
        }
        self.follow(scene);

        let is_whim_due = self.clock.whim.pass(cycles);
        if self.clock.face > FACE_EVERY {
            self.show_feelings(scene);
        } else if is_whim_due {
            self.act_out(|moods| &moods.any, scene);
            let tens = u32::try_from(scene.chance.below(60)).unwrap_or_default();
            self.clock.whim = Countdown::of(WHIM_AFTER + seconds(10 * tens));
        }
        if self.clock.chatter.pass(cycles) {
            self.chatter(scene);
            let pause = u32::try_from(scene.chance.below(30)).unwrap_or_default();
            self.clock.chatter = Countdown::of(seconds(if pause < 3 { 30 } else { pause }));
        }
    }

    /// Wired sends it somewhere, for which it stops whatever it is seen doing of its own accord.
    pub(in crate::room) fn is_sent(&mut self) {
        if self.doing.is_none() {
            self.loosen();
        }
        self.clock.is_sent = true;
    }

    /// It has been told something.
    pub(super) const fn hear(&mut self) {
        self.clock.untold = 0;
    }

    /// Makes a face, for a moment.
    pub(super) fn make_a_face(&mut self, face: &str) {
        self.unit.set_status(Status::Gesture, face);
        self.clock.face = 0;
    }

    /// Has it stop what it was seen doing, but for going somewhere, sitting and lying.
    pub(super) fn loosen(&mut self) {
        self.unit.keep_statuses(|status| {
            matches!(
                status,
                Status::Move | Status::Sit | Status::Lay | Status::Gesture | Status::Rip
            )
        });
    }

    /// Sees to what was to come of what it did.
    fn see_to_later(&mut self, cycles: u32, scene: &mut Scene<'_>) {
        let mut due = Vec::new();
        self.later.retain_mut(|(countdown, what)| {
            let is_due = countdown.pass(cycles);
            if is_due {
                due.push(*what);
            }
            !is_due
        });
        for what in due {
            match what {
                Later::End(status) => self.unit.clear_status(status),
                Later::Again(status) => self.unit.set_status(status, ""),
                Later::GetUp => self.unit.get_done_with(&[Status::Sit, Status::Lay]),
                Later::Face(rotation) => {
                    self.unit.turn_to(Direction::from_rotation(rotation));
                }
                Later::HangAgain => {
                    self.unit.clear_status(Status::RingOfFire);
                    self.unit.set_status(Status::Hang, "");
                }
                Later::Drunk(item) => self.swallow(item, scene),
                Later::Played => self.stop_playing(scene),
                Later::Bounced(item) => self.stop_bouncing(item, scene),
            }
        }
    }

    /// Walking takes it out of a pet.
    fn tire(&mut self, is_time_to_sadden: bool) {
        self.clock.stand = Countdown::of(STAND_FOR);
        if self.pet.needs.energy >= 2 {
            self.pet.rest(-1);
        }
        self.pet.hunger(1);
        self.pet.thirst(1);
        if is_time_to_sadden && self.pet.needs.happiness > 0 {
            self.pet.cheer(-1);
            self.clock.sadder = Countdown::of(SADDER_EVERY);
        }
    }

    fn idle(&mut self, cycles: u32, is_time_for_needs: bool, scene: &mut Scene<'_>) {
        // It set off for a toy, and something is in the way.
        let is_lost = self.doing == Some(Doing::Playing)
            && self.using.is_none()
            && self.arriving.is_none()
            && self.unit.status(Status::Play).is_none();
        if is_lost {
            self.turn_to(Some(Doing::Free));
        }

        if std::mem::take(&mut self.clock.is_sent) {
            let pause = u32::try_from(scene.chance.below(LONGEST_PAUSE)).unwrap_or_default();
            self.clock.stand = Countdown::of(seconds(pause + 1));
        }
        if self.clock.stand.pass(cycles) && self.may_roam() {
            self.wander(scene);
        }
        let has_stayed = match &mut self.doing {
            Some(Doing::Staying(left)) => left.pass(cycles),
            _ => false,
        };
        if has_stayed {
            self.turn_to(None);
        }
        match self.doing {
            Some(Doing::Nesting) => self.sleep(5, cycles, scene),
            Some(Doing::Lying) => self.sleep(2, cycles, scene),
            _ if is_time_for_needs => {
                self.pet.hunger(1);
                self.pet.thirst(1);
                self.pet.rest(1);
                self.clock.needs = Countdown::of(NEEDS_EVERY);
            }
            _ => {}
        }
    }

    /// Sleeping does it good. It wakes up when it is fully rested.
    fn sleep(&mut self, energy: i32, cycles: u32, scene: &mut Scene<'_>) {
        let was_rested = self.pet.needs.energy >= self.pet.vigour();
        let cycles = i32::try_from(cycles).unwrap_or(i32::MAX);
        self.pet.hunger(cycles.saturating_neg());
        self.pet.thirst(cycles.saturating_neg());
        self.pet.rest(energy.saturating_mul(cycles));
        self.pet.cheer(cycles);
        if was_rested || self.pet.needs.energy < self.pet.vigour() {
            return;
        }
        self.using = None;
        self.turn_to(None);
        self.unit.get_done();
        self.wander(scene);
        self.make_a_face("nrg");
        self.say(Vocal::Happy, scene);
    }

    /// Shows how it feels, and sees to it.
    pub(super) fn show_feelings(&mut self, scene: &mut Scene<'_>) {
        self.clock.face = 0;
        let needs = self.pet.needs;
        if needs.energy < TIRED {
            self.make_a_face("trd");
            self.find_nest(scene);
        } else if needs.happiness == 100 {
            self.make_a_face("lov");
        } else if needs.happiness >= 90 {
            self.act_out(|moods| &moods.happy, scene);
            self.make_a_face("sml");
        } else if needs.happiness <= 5 {
            self.act_out(|moods| &moods.sad, scene);
            self.make_a_face("sad");
        } else if needs.hunger > 80 {
            self.make_a_face("hng");
            self.find_bowl(PetFixture::Food, scene);
        } else if needs.thirst > 80 {
            self.make_a_face("thr");
            self.find_bowl(PetFixture::Drink, scene);
        } else if self.clock.untold > WONDER_AFTER {
            self.clock.untold = 0;
            self.make_a_face("que");
        }
    }

    /// Is seen doing one of the things its kind does in some mood.
    pub(super) fn act_out(&mut self, mood: fn(&Moods) -> &[Status], scene: &mut Scene<'_>) {
        if let Some(&status) = scene.chance.pick(mood(&self.pet.species.moods)) {
            self.unit.set_status(status, "");
        }
    }

    /// Says what it feels like, and sees to it. One that was told to be silent only does the second.
    fn chatter(&mut self, scene: &mut Scene<'_>) {
        let needs = self.pet.needs;
        let is_bored = self.doing.is_none();
        let says = match needs {
            _ if needs.energy <= TIRED => Some(Vocal::Tired),
            _ if needs.happiness > 85 => Some(Vocal::Happy),
            _ if needs.happiness < 15 => Some(Vocal::Sad),
            _ if needs.happiness < 40
                && needs.energy > 50
                && is_bored
                && scene.chance.below(100) < 30 =>
            {
                None
            }
            _ if needs.hunger > 50 => Some(Vocal::Hungry),
            _ if needs.thirst > 50 => Some(Vocal::Thirsty),
            _ => return,
        };
        if let Some(says) = says
            && !self.is_silent
        {
            self.say(says, scene);
        }
        match says {
            Some(Vocal::Tired) if needs.energy <= EXHAUSTED => self.find_nest(scene),
            Some(Vocal::Sad) if needs.energy > 40 && is_bored => self.find_toy(scene),
            Some(Vocal::Hungry) => {
                self.find_bowl(PetFixture::Food, scene);
            }
            Some(Vocal::Thirsty) => {
                self.find_bowl(PetFixture::Drink, scene);
            }
            None => self.find_toy(scene),
            _ => {}
        }
    }
}
