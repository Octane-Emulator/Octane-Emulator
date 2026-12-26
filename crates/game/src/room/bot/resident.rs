//! A bot in a room, and what it does there of its own accord.

use super::service::Errand;
use super::{Account, Bot, BotRules, Lodger};
use crate::floor::{Position, Tile, TileState};
use crate::room::Room;
use crate::room::bearing::Bearing;
use crate::room::chance::Chance;
use crate::room::clock::{Countdown, seconds};
use crate::room::ground::Ground;
use crate::room::visitor::Client;
use crate::walking::{Status, StatusRecord, Unit};

/// How often a bot that may go anywhere looks for a square to go to before it lets it be.
const TRIES: u32 = 10;

/// The longest a bot stands about before it strolls on is less than twice as many seconds as this.
const LONGEST_STAND: usize = 20;

/// The shortest, in seconds.
const SHORTEST_STAND: u32 = 5;

/// What is taken for the shortest when chance has it, in seconds.
const SHORT: u32 = 10;

/// A bot in the room.
#[derive(Debug)]
pub(in crate::room) struct Resident {
    pub(in crate::room) bot: Bot,
    pub(in crate::room) unit: Unit,
    pub(in crate::room) bearing: Bearing,
    /// Where it was put, and strolls around.
    pub(super) home: Position,
    /// How long it stands about before it strolls on.
    stand: Countdown,
    /// How long it waits before its next line.
    pause: Countdown,
    /// Which line that is.
    next_line: usize,
    /// What it is bringing to somebody.
    pub(super) errand: Option<Errand>,
    /// What it has to tell the owner of the room.
    pub(super) account: Option<Account>,
    /// It has told them.
    pub(super) has_reported: bool,
}

impl Resident {
    pub(super) fn new(bot: Bot, unit: Unit) -> Self {
        let mut bearing = Bearing::wearing(bot.effect);
        bearing.set_dance(bot.dance);
        Self {
            home: unit.position(),
            bearing,
            unit,
            stand: Countdown::default(),
            pause: Countdown::of(seconds(bot.patter.every)),
            next_line: 0,
            errand: None,
            account: None,
            has_reported: false,
            bot,
        }
    }

    /// The bot as it is to be written down.
    pub(super) fn lodger(&self) -> Lodger {
        Lodger {
            bot: Bot {
                dance: self.bearing.dancing(),
                effect: self.bearing.effect(),
                ..self.bot.clone()
            },
            position: self.unit.position(),
            height: self.unit.height(),
            facing: self.unit.body(),
        }
    }

    /// Starts on its lines anew.
    pub(super) fn rehearse(&mut self) {
        self.next_line = 0;
        self.pause = Countdown::of(seconds(self.bot.patter.every));
    }

    /// Lets some cycles go by for a bot that strolls, and has it set off when it is time.
    pub(super) fn stroll(
        &mut self,
        cycles: u32,
        ground: &mut Ground,
        rules: &BotRules,
        chance: &mut Chance,
    ) {
        let is_due = self.stand.pass(cycles);
        let is_free = self.errand.is_none() && !self.unit.is_walking();
        if !rules.may_walk || !self.bot.roams || !is_free || !is_due {
            return;
        }
        let goal = match rules.stroll {
            Some(radius) => square_near(ground, self.home, radius, chance),
            None => square_anywhere(ground, chance),
        };
        if let Some(goal) = goal {
            ground.drive(&mut self.unit, goal);
        }
        let stand = u32::try_from(chance.below(LONGEST_STAND) * 2).unwrap_or(SHORTEST_STAND);
        let stand = if stand < SHORT { SHORTEST_STAND } else { stand };
        self.stand = Countdown::of(seconds(stand));
    }

    /// Lets some cycles go by for a bot with lines to say. Gives back the one it is time for.
    pub(super) fn recite(&mut self, cycles: u32, chance: &mut Chance) -> Option<String> {
        let patter = &self.bot.patter;
        if !self.pause.pass(cycles) || !patter.is_spoken || patter.lines.is_empty() {
            return None;
        }
        let count = patter.lines.len();
        let line = patter.lines.get(self.next_line % count).cloned();
        self.next_line = if patter.is_shuffled {
            chance.below(count)
        } else {
            (self.next_line + 1) % count
        };
        self.pause = Countdown::of(seconds(patter.every));
        line
    }

    /// Whether it sits, be it on a chair or on the floor.
    pub(in crate::room) fn is_seated(&self) -> bool {
        self.unit.status(Status::Sit).is_some()
    }
}

impl<C: Client> Room<C> {
    /// Every bot's turn: it sets off if it is time to, takes a step, and says its next line. Adds what
    /// the clients have to hear of where they are.
    pub(in crate::room) fn run_bots(&mut self, cycles: u32, records: &mut Vec<StatusRecord>) {
        let rules = &self.settings.bots;
        let mut lines = Vec::new();
        let mut stopped = Vec::new();
        for resident in &mut self.residents {
            if !rules.may_walk && resident.unit.is_walking() {
                resident.unit.stop();
            }
            resident.stroll(cycles, &mut self.ground, rules, &mut self.chance);
            if let Some(line) = resident.recite(cycles, &mut self.chance) {
                lines.push((resident.bot.id, resident.bot.name.clone(), line));
            }
            let was_seated = resident.is_seated();
            if self.ground.step(&mut resident.unit) {
                records.push(resident.unit.announce());
            }
            if resident.is_seated() && !was_seated {
                stopped.extend(resident.bearing.stop_dancing(resident.unit.id()));
            }
        }

        for packet in stopped {
            self.tell(packet);
        }
        self.run_errands(cycles);
        for (bot, name, line) in lines {
            let line = self.fill_in(&line, &name);
            self.speak(bot, line);
        }
    }
}

/// A square a bot may choose to go to, whether somebody is on it or not.
const fn may_go_to(tile: &Tile) -> bool {
    !matches!(tile.state(), TileState::Blocked | TileState::Invalid)
}

/// Some square no further than this from another, along the walls.
fn square_near(
    ground: &Ground,
    centre: Position,
    radius: u16,
    chance: &mut Chance,
) -> Option<Position> {
    let near: Vec<Position> = ground
        .layout
        .tiles()
        .filter(|tile| {
            let at = tile.position();
            at.x.abs_diff(centre.x) <= radius && at.y.abs_diff(centre.y) <= radius
        })
        .filter(|tile| may_go_to(tile))
        .map(|tile| tile.position())
        .collect();
    chance.pick(&near).copied()
}

/// Some square of the floor. In a room with little floor there may be none found.
fn square_anywhere(ground: &Ground, chance: &mut Chance) -> Option<Position> {
    let layout = &ground.layout;
    let mut coordinate = |limit: u16| {
        let at = chance.below(usize::from(limit));
        u16::try_from(at).unwrap_or_default()
    };
    (0..TRIES)
        .map(|_| Position::new(coordinate(layout.width()), coordinate(layout.length())))
        .find(|&at| layout.tile(at).is_some_and(may_go_to))
}
