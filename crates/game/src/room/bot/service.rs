//! What barkeepers and doormen do when somebody talks to them.

use super::{BotEntry, BotId, Briefing, Resident, Serve, Trade};
use crate::floor::{Direction, Position};
use crate::room::clock::{Countdown, seconds};
use crate::room::ground::Ground;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};
use crate::room::{Rights, Room};
use crate::walking::Status;

/// How long a barkeeper with somebody in reach takes to hand something over.
const HAND_OVER_AFTER: u32 = seconds(1);

/// Where a barkeeper may stand in front of somebody. Of two squares as near to it, it takes the first.
const SIDES: [Direction; 8] = [
    Direction::South,
    Direction::North,
    Direction::East,
    Direction::West,
    Direction::NorthEast,
    Direction::NorthWest,
    Direction::SouthEast,
    Direction::SouthWest,
];

/// Something a barkeeper is bringing to somebody.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Errand {
    guest: VisitId,
    serve: Serve,
    stage: Stage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The guest is near enough, and it takes what they want in its hand.
    Pouring(Countdown),
    /// It is on its way to this square, which is next to them.
    Walking(Position),
}

/// How it goes with an errand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progress {
    Underway,
    Arrived,
    /// There is no way on, or something else has sent the bot elsewhere.
    Stuck,
}

impl Resident {
    /// Lets some cycles go by for what it is bringing to somebody.
    fn progress(&mut self, cycles: u32, reach: i32) -> Progress {
        let Some(errand) = &mut self.errand else {
            return Progress::Underway;
        };
        match &mut errand.stage {
            Stage::Pouring(countdown) => {
                if countdown.pass(cycles) {
                    Progress::Arrived
                } else {
                    Progress::Underway
                }
            }
            Stage::Walking(goal) if self.unit.goal() != *goal => Progress::Stuck,
            Stage::Walking(goal) if is_within(self.unit.position(), *goal, reach) => {
                Progress::Arrived
            }
            Stage::Walking(_) => {
                let has_stopped =
                    self.unit.path().next().is_none() && self.unit.status(Status::Move).is_none();
                if has_stopped {
                    Progress::Stuck
                } else {
                    Progress::Underway
                }
            }
        }
    }
}

impl<C: Client> Room<C> {
    /// Has the bots listen to something somebody has said aloud.
    pub(in crate::room) fn overhear(&mut self, visit: VisitId, said: &str) {
        let heard = said.to_lowercase();
        let listeners: Vec<(BotId, Trade)> = self
            .residents
            .iter()
            .map(|resident| (resident.bot.id, resident.bot.trade))
            .collect();
        for (bot, trade) in listeners {
            match trade {
                Trade::None => {}
                Trade::Barkeeper => self.take_order(bot, visit, &heard),
                Trade::Doorman => self.report(bot, visit, &heard),
            }
        }
    }

    /// Has a barkeeper see to somebody, if they are near enough and have asked for something it has.
    fn take_order(&mut self, bot: BotId, visit: VisitId, heard: &str) {
        let rules = &self.settings.bots;
        let serving = &rules.serving;
        let Some(guest) = self.visitors.iter().find(|v| v.visit == visit) else {
            return;
        };
        let to = guest.unit.position();
        let Some(resident) = self.residents.iter_mut().find(|r| r.bot.id == bot) else {
            return;
        };
        let from = resident.unit.position();
        let is_busy = resident.errand.is_some() || resident.unit.status(Status::Move).is_some();
        if is_busy || !is_within(from, to, serving.hears) {
            return;
        }
        let Some(serve) = serving
            .menu
            .iter()
            .find(|s| has_word(heard, &s.word))
            .cloned()
        else {
            return;
        };
        let mut errand = Errand {
            guest: visit,
            serve,
            stage: Stage::Pouring(Countdown::of(HAND_OVER_AFTER)),
        };
        if !resident.bot.roams || !rules.may_walk {
            self.hand_over(bot, &errand);
            return;
        }

        resident.unit.look_at(to);
        let held = resident.bearing.hold(resident.unit.id(), errand.serve.item);
        let mut is_stuck = false;
        if !is_within(from, to, serving.reaches) {
            let goal = square_beside(&self.ground, to, from);
            if let Some(goal) = goal {
                self.ground.drive(&mut resident.unit, goal);
                errand.stage = Stage::Walking(goal);
            }
            is_stuck = goal.is_none_or(|goal| resident.unit.goal() != goal);
        }
        resident.errand = Some(errand);
        self.tell(held);
        if is_stuck {
            self.finish_errand(bot);
        }
    }

    /// Lets some cycles go by for everything that is being brought to somebody.
    pub(super) fn run_errands(&mut self, cycles: u32) {
        let reach = self.settings.bots.serving.reaches;
        let done: Vec<(BotId, Progress)> = self
            .residents
            .iter_mut()
            .map(|resident| (resident.bot.id, resident.progress(cycles, reach)))
            .filter(|(_, progress)| *progress != Progress::Underway)
            .collect();
        for (bot, progress) in done {
            if progress == Progress::Stuck {
                self.finish_errand(bot);
            } else if let Some(errand) = self.drop_errand(bot) {
                self.hand_over(bot, &errand);
            }
        }
    }

    /// Ends an errand that has got no further. The guest is handed what they wanted all the same, if
    /// they are not too far off.
    fn finish_errand(&mut self, bot: BotId) {
        let Some(errand) = self.drop_errand(bot) else {
            return;
        };
        let reach = self.settings.bots.serving.hands_over;
        let guest = self.visitor(errand.guest).map(|v| v.unit.position());
        let is_near = self
            .resident(bot)
            .zip(guest)
            .is_some_and(|(resident, guest)| is_within(resident.unit.position(), guest, reach));
        if is_near {
            self.hand_over(bot, &errand);
        } else {
            self.empty_hand(bot);
        }
    }

    fn drop_errand(&mut self, bot: BotId) -> Option<Errand> {
        let resident = self.residents.iter_mut().find(|r| r.bot.id == bot)?;
        resident.errand.take()
    }

    /// Puts what somebody asked for in their hand. If they have left there is nobody to talk to.
    fn hand_over(&mut self, bot: BotId, errand: &Errand) {
        let Errand { guest, serve, .. } = errand;
        let guest = self.visitors.iter_mut().find(|v| v.visit == *guest);
        let handed = guest.map(|guest| {
            let packet = guest.bearing.hold(guest.unit.id(), serve.item);
            (guest.profile.name.clone(), packet)
        });
        let Some((name, packet)) = handed else {
            self.empty_hand(bot);
            return;
        };
        self.tell(packet);
        self.empty_hand(bot);
        let served = &self.settings.bots.phrases.served;
        let text = served
            .replace("%key%", &serve.word)
            .replace("%username%", &name);
        self.speak(bot, text);
    }

    fn empty_hand(&mut self, bot: BotId) {
        if let Some(resident) = self.residents.iter_mut().find(|r| r.bot.id == bot)
            && resident.bearing.is_holding()
        {
            let packet = resident.bearing.hold(resident.unit.id(), 0);
            self.tell(packet);
        }
    }

    /// Asks the hotel who has called, if somebody is the owner of the room and there is a doorman to
    /// tell them.
    pub(in crate::room) fn meet_owner(&self, visit: VisitId) {
        let is_owner = self
            .visitor(visit)
            .is_some_and(|visitor| visitor.profile.id == self.settings.owner.id);
        let is_expected = self
            .residents
            .iter()
            .any(|r| r.bot.trade == Trade::Doorman && !r.has_reported);
        if is_owner && is_expected {
            self.ledger.enter(Entry::Bot(BotEntry::OwnerIsHere(visit)));
        }
    }

    /// Gives the first doorman who has not reported yet what it has to tell.
    pub(in crate::room) fn brief(&mut self, briefing: Briefing) {
        let doorman = self
            .residents
            .iter_mut()
            .find(|r| r.bot.trade == Trade::Doorman && !r.has_reported);
        if let Some(doorman) = doorman {
            doorman.account = briefing.account;
            let bot = doorman.bot.id;
            self.speak(bot, briefing.greeting);
        }
    }

    /// Has a doorman tell what it knows, once, if it was the owner of the room who asked.
    fn report(&mut self, bot: BotId, visit: VisitId, heard: &str) {
        let is_owner = self.visitor(visit).is_some_and(|visitor| {
            visitor.rights == Rights::Owner && visitor.profile.id == self.settings.owner.id
        });
        let Some(doorman) = self.residents.iter_mut().find(|r| r.bot.id == bot) else {
            return;
        };
        if is_owner
            && let Some(account) = doorman
                .account
                .take_if(|account| account.password.to_lowercase() == heard)
        {
            doorman.has_reported = true;
            self.speak(bot, account.text);
        }
    }
}

fn is_within(from: Position, to: Position, squares: i32) -> bool {
    from.distance(to) <= f64::from(squares)
}

/// The free square beside somebody that is nearest to whoever comes from elsewhere.
fn square_beside(ground: &Ground, guest: Position, from: Position) -> Option<Position> {
    SIDES
        .into_iter()
        .filter_map(|side| ground.layout.step(guest, side, 0))
        .filter(|&square| {
            let is_free = ground.layout.tile(square).is_some_and(|t| t.is_walkable());
            is_free && !ground.occupied.contains(square)
        })
        .min_by(|&one, &other| from.distance(one).total_cmp(&from.distance(other)))
}

/// Whether a text has a word in it that is not a part of a longer one.
///
/// Letters are letters in any script. The reference implementation knows only those without accents,
/// and so never finds a word that begins or ends with another.
fn has_word(text: &str, word: &str) -> bool {
    let is_letter = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let (first, last) = (word.chars().next(), word.chars().next_back());
    first.is_some()
        && text.char_indices().any(|(start, _)| {
            let (before, rest) = text.split_at(start);
            rest.strip_prefix(word).is_some_and(|after| {
                is_letter(before.chars().next_back()) != is_letter(first)
                    && is_letter(after.chars().next()) != is_letter(last)
            })
        })
}

#[cfg(test)]
mod tests {
    use super::has_word;

    #[test]
    fn a_word_is_found_only_as_a_whole() {
        for text in ["tea", "a tea please", "tea!", "one steak, one tea"] {
            assert!(has_word(text, "tea"), "{text}");
        }
        for text in ["", "steak", "teapot", "my_tea", "te a"] {
            assert!(!has_word(text, "tea"), "{text}");
        }
        assert!(has_word("a can of turkey", "can of turkey"));
        assert!(has_word("un caffè", "caffè") && !has_word("caffèlatte", "caffè"));
        assert!(!has_word("anything", ""));
    }
}
