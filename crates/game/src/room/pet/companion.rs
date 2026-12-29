//! A pet in a room, and what it is busy with.

use super::living::Clock;
use super::obeying::Memory;
use super::packet::NoNest;
use super::species::{GNOME, LEPRECHAUN};
use super::{Condition, Lodging, Pet, PetEntry, PetId, Vocal, packet};
use crate::floor::{Direction, Position, height};
use crate::furniture::ItemId;
use crate::room::Entry;
use crate::room::adorning::Objection;
use crate::room::bearing::Bearing;
use crate::room::chance::Chance;
use crate::room::clock::Countdown;
use crate::room::goal::Goal;
use crate::room::ground::Ground;
use crate::room::visitor::{Client, VisitId};
use crate::room::{Room, Who};
use crate::walking::{Bond, Status, Unit};
use crate::wall_clock::now;

/// What a pet is busy with. Until it is done it goes nowhere of its own accord, but for the few things
/// that [leave it free](Doing::leaves_free).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Doing {
    /// Nothing, having been told so.
    Free,
    Sitting,
    Lying,
    /// Coming to somebody.
    Coming,
    Begging,
    PlayingDead,
    /// Staying where it is, for this long.
    Staying(Countdown),
    Following(VisitId, Side),
    Standing,
    Jumping,
    Speaking,
    Playing,
    /// Running after a ball, which is this one once it has picked it.
    PlayingFootball(Option<ItemId>),
    /// Sleeping in a nest.
    Nesting,
    Eating,
    Waving,
    /// It has somebody on it.
    Carrying,
    /// On its way to a nest to breed.
    Breeding,
    /// In one.
    InNest,
}

/// On which side of somebody a pet walks behind them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Behind,
    Left,
    Right,
}

impl Side {
    /// How many eighths of a circle it is from where they are looking.
    pub(super) const fn eighths(self) -> i32 {
        match self {
            Self::Behind => 4,
            Self::Left => 6,
            Self::Right => 2,
        }
    }
}

impl Doing {
    /// Whether a pet may go where it likes all the same.
    pub(super) const fn leaves_free(self) -> bool {
        matches!(
            self,
            Self::Free | Self::Speaking | Self::Waving | Self::Breeding
        )
    }

    /// The word the reference implementation has for it.
    const fn word(self) -> &'static str {
        match self {
            Self::Free => "FREE",
            Self::Sitting => "SIT",
            Self::Lying => "DOWN",
            Self::Coming => "HERE",
            Self::Begging => "BEG",
            Self::PlayingDead => "PLAY_DEAD",
            Self::Staying(_) => "STAY",
            Self::Following(_, Side::Behind) => "FOLLOW",
            Self::Following(_, Side::Left) => "FOLLOW_LEFT",
            Self::Following(_, Side::Right) => "FOLLOW_RIGHT",
            Self::Standing => "STAND",
            Self::Jumping => "JUMP",
            Self::Speaking => "SPEAK",
            Self::Playing => "PLAY",
            Self::PlayingFootball(_) => "PLAY_FOOTBALL",
            Self::Nesting => "NEST",
            Self::Eating => "EAT",
            Self::Waving => "WAVE",
            Self::Carrying => "RIDE",
            Self::Breeding | Self::InNest => "BREED",
        }
    }
}

/// Something that is to come of what a pet does, in a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Later {
    /// It is not seen doing this any more.
    End(Status),
    /// It does this once more.
    Again(Status),
    /// It gets up from where it has sat or lain down.
    GetUp,
    /// It turns on, by so many eighths of a circle.
    Turn(i32),
    /// It hangs from its tree again, with no fire around it.
    HangAgain,
    /// It has drunk from this.
    Drunk(ItemId),
    /// It has played enough, by itself or with a toy.
    Played,
    /// It has jumped enough on this.
    Bounced(ItemId),
}

/// Something a pet does that the room has to hear of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum News {
    /// It says something.
    Says(String),
    /// It has learnt something.
    Learnt(i32),
    /// It has come to its next level.
    Grew,
    /// It has eaten so much.
    Fed(i32),
    /// It has drunk so much.
    Drank(i32),
    /// It would be one too many that plays football, as whoever asked it hears.
    IsOneTooMany(VisitId),
    /// It has changed the state of a piece of furniture.
    Used(ItemId),
    /// It has left a nest.
    Left(ItemId),
    /// It is one of two in a nest now.
    Paired(ItemId),
    /// Whoever wants it to breed hears why it does not.
    NoNest(VisitId, NoNest),
    /// It has grown, as plants do.
    Sprouted,
    /// It is seen to be dead.
    Died,
}

/// Somebody a pet might follow: who, where they are, and which way they face.
pub(super) type Person = (VisitId, Position, Direction);

/// The room as a pet finds it.
#[derive(Debug)]
pub(super) struct Scene<'a> {
    pub(super) ground: &'a mut Ground,
    pub(super) chance: &'a mut Chance,
    pub(super) people: &'a [Person],
    /// Whether pets may stroll about.
    pub(super) may_stroll: bool,
    /// How many pets play football.
    pub(super) footballers: usize,
    pub(super) news: Vec<News>,
    /// What time it is, in seconds since 1970.
    pub(super) now: i64,
}

/// A pet in the room.
#[derive(Debug)]
pub(in crate::room) struct Companion {
    pub(in crate::room) pet: Pet,
    pub(in crate::room) unit: Unit,
    pub(super) doing: Option<Doing>,
    /// Who is on it.
    pub(in crate::room) rider: Option<VisitId>,
    /// The furniture it has just come to, and is about to use.
    pub(super) arriving: Option<ItemId>,
    /// The furniture it is using.
    pub(super) using: Option<ItemId>,
    /// What is to come of what it does, and when.
    pub(super) later: Vec<(Countdown, Later)>,
    /// It has been told to say nothing of its own accord.
    pub(in crate::room) is_silent: bool,
    /// What wired has it wear and hold.
    pub(in crate::room) bearing: Bearing,
    pub(super) clock: Clock,
    pub(super) memory: Memory,
}

impl Companion {
    pub(super) fn new(pet: Pet, unit: Unit) -> Self {
        // A plant has nothing to look for, and is seen growing for as long as it takes.
        let doing = pet.plant().map(|_| Doing::Free);
        Self {
            pet,
            unit,
            doing,
            rider: None,
            arriving: None,
            using: None,
            later: Vec::new(),
            is_silent: false,
            bearing: Bearing::default(),
            clock: Clock::start(),
            memory: Memory::default(),
        }
    }

    /// The pet as it is to be written down.
    pub(super) fn lodging(&self) -> Lodging {
        Lodging {
            pet: self.pet.clone(),
            position: self.unit.position(),
            height: self.unit.height(),
            facing: self.unit.body(),
        }
    }

    pub(in crate::room) fn condition(&self) -> Condition {
        Condition {
            pet: self.pet.clone(),
            doing: self.doing.map(Doing::word),
            may_roam: self.may_roam(),
        }
    }

    /// Whether it is free to go where it likes.
    pub(super) fn may_roam(&self) -> bool {
        self.pet.plant().is_none() && self.doing.is_none_or(Doing::leaves_free)
    }

    /// Has it stay where it is for a moment.
    pub(super) fn wait(&mut self) {
        self.unit.stop();
        self.clock.stand_about();
    }

    /// It has nobody on it any more, and may do what it likes.
    pub(super) fn set_free(&mut self) {
        self.rider = None;
        self.unit.set_bond(Bond::None);
        self.unit.stop();
        self.turn_to(Some(Doing::Free));
    }

    /// Whether there are squares ahead of it. One that has been stopped on its way is not going
    /// anywhere, though it never got to where it was sent.
    pub(super) fn is_on_its_way(&self) -> bool {
        self.unit.path().next().is_some()
    }

    /// Has it do something else from now on.
    pub(super) fn turn_to(&mut self, doing: Option<Doing>) {
        if self.doing == Some(Doing::Eating) && doing != Some(Doing::Eating) {
            self.unit.clear_status(Status::Eat);
        }
        self.doing = doing;
    }

    /// Has something come of what it does in a while. If the same was to come of something before, it
    /// comes later now.
    pub(super) fn expect(&mut self, after: u32, what: Later) {
        self.later.retain(|&(_, other)| other != what);
        self.later.push((Countdown::of(after), what));
    }

    /// Has it be seen doing something for a while.
    pub(super) fn show(&mut self, status: Status, value: &str, cycles: u32) {
        self.unit.set_status(status, value);
        self.expect(cycles, Later::End(status));
    }

    pub(super) fn say(&self, what: Vocal, scene: &mut Scene<'_>) {
        let text = self.pet.species.vocal(what, scene.chance);
        scene.news.push(News::Says(text));
    }

    /// Has it say one thing if it is happier than this, and another if it is not.
    pub(super) fn say_by_mood(
        &self,
        happier_than: i32,
        (glad, else_): (Vocal, Vocal),
        scene: &mut Scene<'_>,
    ) {
        let is_glad = self.pet.needs.happiness > happier_than;
        self.say(if is_glad { glad } else { else_ }, scene);
    }

    /// How high the square is that it is on, which the clients are told with some of what it does.
    pub(super) fn level_here(&self, ground: &Ground) -> String {
        let tile = ground.layout.tile(self.unit.position());
        height::text(tile.map_or(self.unit.height(), |tile| tile.stack_height()))
    }

    /// Has it set off for some square, and says whether there is a way there.
    pub(super) fn go(&mut self, to: Position, scene: &mut Scene<'_>) -> bool {
        scene.ground.drive(&mut self.unit, to);
        self.is_on_its_way()
    }

    /// Has it set off for anywhere.
    pub(super) fn wander(&mut self, scene: &mut Scene<'_>) {
        if scene.may_stroll
            && let Some(to) = scene.ground.square_anywhere(scene.chance)
        {
            self.go(to, scene);
        }
    }

    /// Has it learn something, which may take it to its next level.
    pub(super) fn learn(&mut self, experience: i32, scene: &mut Scene<'_>) {
        if self.pet.plant().is_some() {
            // Plants have no levels to get to.
            self.pet.experience = self.pet.experience.saturating_add(experience);
            scene.news.push(News::Learnt(experience));
            return;
        }
        let has_grown = self.pet.learn(experience);
        scene.news.push(News::Learnt(experience));
        if has_grown {
            self.say(Vocal::Growing, scene);
            self.pet.cheer(100);
            self.make_a_face("exp");
            scene.news.push(News::Grew);
        }
    }
}

impl<C: Client> Room<C> {
    /// Every pet's turn: it lives on, and takes a step. Adds those of whom the clients have to
    /// hear.
    pub(in crate::room) fn run_pets(&mut self, cycles: u32, moved: &mut Vec<Who>) {
        if self.companions.is_empty() {
            return;
        }
        let people = self.people();
        let may_stroll = !self.ground.arrangement.keeps_pets();
        self.wait_for_riders();
        self.have_pets_play();
        let footballers = self.footballers();
        let now = now();
        let mut heard = Vec::new();
        for companion in &mut self.companions {
            let mut scene = Scene {
                ground: &mut self.ground,
                chance: &mut self.chance,
                people: &people,
                may_stroll,
                footballers,
                news: Vec::new(),
                now,
            };
            if companion.rider.is_some() {
                continue;
            }
            companion.grow(&mut scene);
            companion.live(cycles, &mut scene);
            if companion.step(&mut scene) {
                moved.push(Who::Pet(companion.pet.id));
            }
            heard.extend(scene.news.into_iter().map(|news| (companion.pet.id, news)));
        }
        for (pet, news) in heard {
            self.pass_on(pet, news);
        }
    }

    /// Has something happen to a pet outside of its turn.
    pub(super) fn with_companion(
        &mut self,
        id: PetId,
        what: impl FnOnce(&mut Companion, &mut Scene<'_>),
    ) {
        let people = self.people();
        let footballers = self.footballers();
        let may_stroll = !self.ground.arrangement.keeps_pets();
        let Some(companion) = self.companions.iter_mut().find(|c| c.pet.id == id) else {
            return;
        };
        let mut scene = Scene {
            ground: &mut self.ground,
            chance: &mut self.chance,
            people: &people,
            may_stroll,
            footballers,
            news: Vec::new(),
            now: now(),
        };
        what(companion, &mut scene);
        for news in scene.news {
            self.pass_on(id, news);
        }
    }

    pub(in crate::room) fn companion(&self, id: PetId) -> Option<&Companion> {
        self.companions.iter().find(|c| c.pet.id == id)
    }

    fn people(&self) -> Vec<Person> {
        self.visitors
            .iter()
            .map(|v| (v.visit, v.unit.position(), v.unit.body()))
            .collect()
    }

    /// The owner of a gnome or a leprechaun gets further with it. Whether it is either.
    pub(super) fn feat_of_dwarf(
        &self,
        pet: &Pet,
        gnome: &'static str,
        leprechaun: &'static str,
        times: i32,
    ) -> bool {
        let name = match pet.species.number {
            GNOME => gnome,
            LEPRECHAUN => leprechaun,
            _ => return false,
        };
        self.feat_if_here(pet.owner.id, name, times);
        true
    }

    /// Tells the room, and the hotel, what a pet has done.
    fn pass_on(&mut self, id: PetId, news: News) {
        if let News::Paired(nest) = news {
            self.pair_up(nest);
            return;
        }
        let Some(companion) = self.companion(id) else {
            return;
        };
        let (pet, unit) = (&companion.pet, companion.unit.id());
        match news {
            News::Says(text) => self.voice(id, text),
            News::Learnt(amount) => self.tell(packet::learnt(id, unit, amount)),
            News::Grew => {
                self.tell(packet::grown(id, unit, pet.level()));
                let lodging = Box::new(companion.lodging());
                self.ledger.enter(Entry::Pet(PetEntry::Grew(lodging)));
                self.feat_if_here(pet.owner.id, "PetLevelUp", 1);
                self.feat_of_dwarf(pet, "GnomeLevelUp", "LeprechaunLevelUp", 1);
                self.strive_for(pet.owner.id, Goal::LevelPet);
            }
            News::Fed(amount) => {
                self.strive_for(pet.owner.id, Goal::FeedPet);
                if !self.feat_of_dwarf(pet, "GnomeFeeding", "LeprechaunFeeding", amount) {
                    self.feat_if_here(pet.owner.id, "PetFeeding", amount);
                }
            }
            News::Drank(amount) => self.feat_if_here(pet.owner.id, "PetFeeding", amount),
            News::IsOneTooMany(visit) => {
                self.ledger
                    .enter(Entry::Objected(visit, Objection::PetsPlayAlready));
            }
            News::Used(item) => self.tell_of_fixture(item),
            News::Left(nest) => self.show_anew(nest),
            News::NoNest(visit, why) => self.tell_one(visit, packet::no_nest(why)),
            News::Sprouted => {
                let stage = pet.plant().map_or(0, |plant| plant.stage);
                self.tell(packet::grown(id, unit, stage));
                self.show_plant(id);
            }
            News::Died => {
                self.feat_if_here(pet.owner.id, "MonsterPlantGardenOfDeath", 1);
                self.write_down_pet(id);
                self.show_plant(id);
            }
            News::Paired(_) => {}
        }
    }
}
