//! What Frank does: he brings people things like any barkeeper, has an answer to some of what they say, and shows
//! those to the door who ask for it. After each he goes back to where he stands, and until he is there he is busy.

use std::collections::HashMap;
use std::sync::Arc;

use super::service::{has_word, is_within};
use super::{BotId, Resident};
use crate::floor::{Direction, Position};
use crate::room::chat::{Emotion, Line, Voice};
use crate::room::clock::{Countdown, seconds};
use crate::room::profile::NameStyle;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::Who;
use crate::room::{Order, Room, packet};
use crate::walking::Status;

/// Nothing longer than this is listened to, as the clients count.
const LONGEST: usize = 256;

/// The bubble he tells people in that he is busy.
const BUSY_BUBBLE: i32 = 2;

/// How long he leaves somebody alone whom he has told so.
const BETWEEN_EXCUSES: u32 = seconds(5);

/// How often he looks whether he is done with what somebody asked for.
const LOOKS_EVERY: u32 = 2;

/// How often he looks at most: half a minute long.
const LOOKS: u32 = 30;

/// How long he waits before he shows somebody out if he cannot get to the door: a second and a half.
const BEFORE_THE_DOOR: u32 = 3;

/// How long he sees somebody out at most.
const SEES_OUT_FOR: u32 = seconds(8);

/// What he says, and to what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manners {
    /// Words by which somebody asks to be shown out, in small letters.
    pub farewells: Vec<String>,
    /// What he says to them: any of these.
    pub door_lines: Vec<String>,
    /// What he tells people while he is busy.
    pub excuse: String,
    /// Words he has an answer to, in small letters, and what it may be.
    pub replies: Vec<(String, Arc<[String]>)>,
}

impl Default for Manners {
    fn default() -> Self {
        let all = |texts: &[&str]| texts.iter().map(|&text| text.to_owned()).collect();
        Self {
            farewells: all(&[
                "show me the door",
                "kick me",
                "i want to leave",
                "let me out",
            ]),
            door_lines: all(&[
                "Right this way - mind the step!",
                "And out you go. Come back soon!",
                "Allow me to escort you to the exit.",
                "There's the door. Farewell, true believer!",
            ]),
            excuse: "Sorry, I am currently busy. Please wait until I am available.".to_owned(),
            replies: Vec::new(),
        }
    }
}

impl Manners {
    /// Whether somebody asks to be shown out by saying this, in small letters.
    #[must_use]
    pub fn hears_a_farewell(&self, heard: &str) -> bool {
        self.farewells.iter().any(|word| has_word(heard, word))
    }

    /// What there is to say to this, in small letters. The first is what he picks a line from.
    pub fn replies_to(&self, heard: &str) -> impl Iterator<Item = &[String]> {
        let replies = self.replies.iter();
        let replies = replies.filter(move |(word, _)| has_word(heard, word));
        replies.map(|(_, lines)| &**lines)
    }
}

/// What he is busy with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Duty {
    /// Somebody has said something, and he brings them what they want if there is any. How often he looks yet whether
    /// he is done.
    Heeding(Countdown, u32),
    /// He goes to the door, for this person.
    ToTheDoor(i32),
    /// He cannot get there, and waits a little.
    ByTheDoor(i32, Countdown),
    /// They are on their way out.
    SeeingOut(i32, Countdown),
    /// He walks back.
    GoingHome,
}

/// Where he stands, and what he does.
#[derive(Debug, Default)]
pub(super) struct Escort {
    /// Where he was put, or was when somebody first said something.
    home: Option<(Position, Direction)>,
    duty: Option<Duty>,
    /// Whom he has told that he is busy, and how long he does not do so again.
    excused: HashMap<i32, Countdown>,
}

impl Escort {
    /// He stands here from now on.
    pub(super) const fn settle(&mut self, position: Position, facing: Direction) {
        self.home = Some((position, facing));
    }

    /// He looks this way from now on.
    pub(super) const fn face(&mut self, facing: Direction) {
        if let Some((_, home)) = &mut self.home {
            *home = facing;
        }
    }
}

impl Resident {
    /// Somebody has put them here by hand, and this is where they belong from now on.
    pub(in crate::room) const fn stay_here(&mut self, position: Position, facing: Direction) {
        self.home = position;
        self.escort.settle(position, facing);
    }

    fn is_on_the_move(&self) -> bool {
        self.unit.status(Status::Move).is_some()
    }

    fn has_stopped(&self) -> bool {
        self.unit.path().next().is_none() && !self.is_on_the_move()
    }
}

impl<C: Client> Room<C> {
    /// Has Frank listen to somebody.
    pub(super) fn attend(&mut self, bot: BotId, visit: VisitId, said: &str, heard: &str) {
        if said.encode_utf16().count() > LONGEST {
            return;
        }
        let guest = self.visitor(visit);
        let Some((user, to)) = guest.map(|guest| (guest.profile.id, guest.unit.position())) else {
            return;
        };
        let serving = &self.settings.bots.serving;
        let (reach, manners) = (serving.hears, Arc::clone(&serving.manners));
        let Some(frank) = self.resident_mut(bot) else {
            return;
        };
        let (at, facing) = (frank.unit.position(), frank.unit.body());
        if frank.escort.home.is_none() {
            frank.escort.settle(at, facing);
        }
        if frank.escort.duty.is_some() || frank.is_on_the_move() {
            self.excuse(bot, visit, user, &manners);
            return;
        }
        if is_within(at, to, reach) {
            if manners.hears_a_farewell(heard) {
                self.show_to_door(bot, user, to, &manners);
                return;
            }
            if let Some(lines) = manners.replies_to(heard).next() {
                if let Some(line) = self.chance.pick(lines).cloned() {
                    self.speak(bot, line);
                }
                return;
            }
        }
        self.take_up(bot, Duty::Heeding(Countdown::of(LOOKS_EVERY), LOOKS));
        self.take_order(bot, visit, heard);
    }

    /// Tells somebody that he is busy, unless he has just done so.
    fn excuse(&mut self, bot: BotId, visit: VisitId, user: i32, manners: &Manners) {
        let Some(frank) = self.resident_mut(bot) else {
            return;
        };
        if manners.excuse.is_empty() || frank.escort.excused.contains_key(&user) {
            return;
        }
        let pause = Countdown::of(BETWEEN_EXCUSES);
        frank.escort.excused.insert(user, pause);
        let unit = frank.unit.id();
        let line = Line {
            voice: Voice::Whisper(user),
            emotion: Emotion::None,
            text: manners.excuse.clone(),
            bubble: BUSY_BUBBLE,
            colour: String::new(),
            stirs: None,
        };
        self.tell_one(visit, packet::line(&line, unit, &NameStyle::default()));
    }

    fn show_to_door(&mut self, bot: BotId, user: i32, to: Position, manners: &Manners) {
        let door = self.ground.layout.door();
        let may_walk = self.settings.bots.may_walk;
        if let Some(frank) = self.resident_mut(bot) {
            frank.unit.look_at(to);
        }
        if let Some(line) = self.chance.pick(&manners.door_lines).cloned() {
            self.speak(bot, line);
        }
        let Some(frank) = self.residents.iter_mut().find(|r| r.bot.id == bot) else {
            return;
        };
        let walks = may_walk && frank.bot.roams && frank.unit.position() != door;
        frank.escort.duty = Some(if walks {
            self.ground.drive(&mut frank.unit, door);
            Duty::ToTheDoor(user)
        } else {
            Duty::ByTheDoor(user, Countdown::of(BEFORE_THE_DOOR))
        });
    }

    /// Lets some cycles go by for everybody who shows people out.
    pub(super) fn run_escorts(&mut self, cycles: u32) {
        let door = self.ground.layout.door();
        let mut due = Vec::new();
        for frank in &mut self.residents {
            let excused = &mut frank.escort.excused;
            excused.retain(|_, pause| !pause.pass(cycles));
            if let Some(duty) = frank.escort.duty {
                due.push((frank.bot.id, duty));
            }
        }
        for (bot, duty) in due {
            match duty {
                Duty::Heeding(mut pause, looks) => {
                    if pause.pass(cycles) {
                        self.look_around(bot, looks);
                    } else {
                        self.take_up(bot, Duty::Heeding(pause, looks));
                    }
                }
                Duty::ToTheDoor(user) => self.walk_to_door(bot, user, door),
                Duty::ByTheDoor(user, mut pause) => {
                    if pause.pass(cycles) {
                        self.see_out(bot, user);
                    } else {
                        self.take_up(bot, Duty::ByTheDoor(user, pause));
                    }
                }
                Duty::SeeingOut(user, mut pause) => {
                    let is_over = pause.pass(cycles);
                    let is_here = self.visitors.iter().any(|v| v.profile.id == user);
                    if is_over || !is_here {
                        self.go_home(bot, true);
                    } else {
                        self.take_up(bot, Duty::SeeingOut(user, pause));
                    }
                }
                Duty::GoingHome => self.come_home(bot),
            }
        }
    }

    fn take_up(&mut self, bot: BotId, duty: Duty) {
        if let Some(frank) = self.resident_mut(bot) {
            frank.escort.duty = Some(duty);
        }
    }

    /// Sees whether he is done with what somebody has asked for, and where he should be.
    fn look_around(&mut self, bot: BotId, looks: u32) {
        let Some(frank) = self.resident_mut(bot) else {
            return;
        };
        let looks = looks.saturating_sub(1);
        match frank.escort.home {
            Some((home, facing)) if frank.unit.position() == home => {
                frank.escort.duty = None;
                if frank.unit.body() != facing {
                    self.be_home(bot, false);
                }
            }
            Some(_) if frank.has_stopped() => self.go_home(bot, false),
            Some(_) if looks > 0 => {
                frank.escort.duty = Some(Duty::Heeding(Countdown::of(LOOKS_EVERY), looks));
            }
            _ => frank.escort.duty = None,
        }
    }

    fn walk_to_door(&mut self, bot: BotId, user: i32, door: Position) {
        let Some(frank) = self.resident_mut(bot) else {
            return;
        };
        if frank.unit.position() == door {
            self.see_out(bot, user);
        } else if frank.unit.goal() != door || frank.has_stopped() {
            let pause = Countdown::of(BEFORE_THE_DOOR);
            frank.escort.duty = Some(Duty::ByTheDoor(user, pause));
        }
    }

    /// Shows somebody out, if they are still there.
    fn see_out(&mut self, bot: BotId, user: i32) {
        self.take_up(bot, Duty::SeeingOut(user, Countdown::of(SEES_OUT_FOR)));
        let guest = self.visitors.iter().find(|v| v.profile.id == user);
        if let Some(visit) = guest.map(|guest| guest.visit) {
            self.order(visit, Order::GetOut);
        }
    }

    /// Has him go back to where he stands: on foot, if there is anybody to see it and he need not be there at once.
    fn go_home(&mut self, bot: BotId, at_once: bool) {
        let walks = !at_once && !self.visitors.is_empty() && self.settings.bots.may_walk;
        let Some(frank) = self.residents.iter_mut().find(|r| r.bot.id == bot) else {
            return;
        };
        let Some((home, _)) = frank.escort.home else {
            frank.escort.duty = None;
            return;
        };
        if walks && frank.bot.roams && frank.unit.position() != home {
            frank.escort.duty = Some(Duty::GoingHome);
            self.ground.drive(&mut frank.unit, home);
        } else {
            self.be_home(bot, true);
        }
    }

    fn come_home(&mut self, bot: BotId) {
        let Some(frank) = self.resident(bot) else {
            return;
        };
        let home = frank.escort.home.map(|(home, _)| home);
        if home == Some(frank.unit.position()) {
            self.be_home(bot, false);
        } else if home != Some(frank.unit.goal()) || frank.has_stopped() {
            self.be_home(bot, true);
        }
    }

    /// He is back, and looks where he should. If need be he is put there.
    fn be_home(&mut self, bot: BotId, is_put_there: bool) {
        let Some(frank) = self.residents.iter_mut().find(|r| r.bot.id == bot) else {
            return;
        };
        frank.escort.duty = None;
        let Some((home, facing)) = frank.escort.home else {
            return;
        };
        let from = frank.unit.position();
        if is_put_there && from != home {
            self.ground.leap(&mut frank.unit, home);
        }
        frank.unit.turn_to(facing);
        if let Some(status) = frank.unit.report(self.wired.seen()) {
            self.tell(packet::user_status(&[status]));
        }
        self.be_put(Who::Bot(bot), Some(from));
        self.write_down(bot);
    }

    fn resident_mut(&mut self, bot: BotId) -> Option<&mut Resident> {
        self.residents.iter_mut().find(|r| r.bot.id == bot)
    }
}
