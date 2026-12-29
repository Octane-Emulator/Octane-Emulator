//! A crowd that walks in to see how a client holds up: bots who all look different, walk about and talk.
//!
//! They do not talk by the cycles of the room as other bots do, for then all of them would at once. Each has a clock of
//! its own, that starts at any moment.

use std::collections::BTreeSet;

use super::Beat;
use super::figures::{Look, different};
use crate::furniture::Owner;
use crate::room::bot::{Bot, BotId, Patter, Trade};
use crate::room::games::Task;
use crate::room::visitor::{Client, VisitId};
use crate::room::{Room, packet};

/// How many come in at once.
const AT_ONCE: usize = 10;

/// How long it is until the next do, in thousandths of a second.
const APART: u64 = 250;

/// How long it is between two things one of them says, in thousandths of a second.
const SPEAKS_EVERY: u32 = 5000;

/// The number of the first of them. The others count down from it.
const FIRST: i32 = i32::MAX - 1;

/// The bubble they talk in.
const BUBBLE: i32 = 31;

const LINES: [&str; 9] = [
    "Nog meer test",
    "dit is een test",
    "Wat een test",
    "Ehhh test 1 2 3",
    "Welke test???????",
    "Ik wil wel testen !!!!",
    "hoeveel !",
    "ah oke een test",
    "Ja",
];

/// Those of the crowd who are in the room.
#[derive(Debug, Default)]
pub(in crate::room) struct Crowd(BTreeSet<BotId>);

/// Some who come in together.
#[derive(Debug)]
pub(in crate::room) struct Group {
    owner: Owner,
    /// The number of the first.
    first: i32,
    looks: Vec<Look>,
}

impl<C: Client> Room<C> {
    /// Has so many walk in, some at a time.
    pub(super) fn gather_crowd(&mut self, owner: &Owner, count: usize) {
        let here = i32::try_from(self.crowd.0.len()).unwrap_or(i32::MAX);
        let mut first = FIRST.saturating_sub(here);
        let looks = different(count, &mut self.chance);
        let mut after = 0;
        for looks in looks.chunks(AT_ONCE) {
            let group = Group {
                owner: owner.clone(),
                first,
                looks: looks.to_vec(),
            };
            self.timetable.plan(after, Task::Load(Beat::Arrive(group)));
            first = first.saturating_sub(i32::try_from(looks.len()).unwrap_or_default());
            after += APART;
        }
    }

    pub(super) fn let_group_in(&mut self, group: Group) {
        let (door, height, facing) = self.at_the_door();
        let mut id = group.first;
        for look in group.looks {
            // Those who came in while others were still on their way have numbers of theirs.
            while self.crowd.0.contains(&BotId::new(id)) {
                id = id.saturating_sub(1);
            }
            let bot = BotId::new(id);
            let home = self.ground.square_anywhere(&mut self.chance);
            let named = FIRST.saturating_sub(id).saturating_add(1);
            let one = Bot {
                id: bot,
                name: format!("Test{named}"),
                motto: "Load test".to_owned(),
                figure: look.figure,
                gender: look.gender,
                owner: group.owner.clone(),
                trade: Trade::None,
                dance: 0,
                effect: 0,
                bubble: BUBBLE,
                roams: true,
                patter: Patter::default(),
            };
            self.install(one, door, height, facing);
            self.crowd.0.insert(bot);
            self.show_bot(bot);
            let here = self.residents.last_mut().filter(|one| one.bot.id == bot);
            if let Some(resident) = here {
                let status = resident.unit.announce();
                // Each has a square of its own to walk to, and stays around it.
                resident.home = home.unwrap_or(door);
                if let Some(home) = home {
                    self.ground.drive(&mut resident.unit, home);
                }
                self.tell(packet::user_status(&[status]));
            }
            let every = usize::try_from(SPEAKS_EVERY).unwrap_or_default();
            let first = u64::try_from(self.chance.below(every)).unwrap_or_default();
            self.timetable
                .plan(first.max(1), Task::Load(Beat::Chatter(bot)));
        }
    }

    /// One of them says something, unless it has gone.
    pub(super) fn have_chatter(&mut self, bot: BotId) {
        if !self.crowd.0.contains(&bot) || self.resident(bot).is_none() {
            self.crowd.0.remove(&bot);
            return;
        }
        if let Some(line) = self.chance.pick(&LINES) {
            self.speak(bot, (*line).to_owned());
        }
        self.timetable
            .plan(SPEAKS_EVERY.into(), Task::Load(Beat::Chatter(bot)));
    }

    /// Has all go who are here. Those who are still on their way come in all the same.
    pub(super) fn disperse_crowd(&mut self, visit: VisitId, text: &str) {
        let crowd = std::mem::take(&mut self.crowd.0);
        let gone = crowd
            .into_iter()
            .rev()
            .filter(|&bot| self.dismiss(bot).is_some());
        let gone = gone.count();
        self.notify(visit, text.replace("%amount%", &gone.to_string()));
    }
}
