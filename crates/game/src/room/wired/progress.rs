//! Boxes that get people further with what the whole hotel counts, and those about groups.
//!
//! The room says who is to get how far with what. Whether they may is the hotel's to know, and so is what comes of it.

use super::stack::Scene;
use crate::furniture::ItemId;
use crate::furniture::wired::{Enrolling, Progress, UserSource};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};

/// How many people one effect gets further at once.
const MOST_PEOPLE: usize = 50;

/// People are to get further with something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advancement {
    /// Who.
    pub who: Vec<VisitId>,
    /// With what.
    pub what: Gain,
}

/// What they get further with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gain {
    /// One step with an achievement, whatever the hotel lets wired do.
    Step(String),
    /// So much of one.
    Achievement {
        /// What it is called.
        name: String,
        /// How much.
        amount: i32,
        /// Whether they get as far as that, and not so much further.
        is_raised: bool,
    },
    /// So much of a task of a reward track.
    Task {
        /// The track.
        track: String,
        /// The task.
        task: String,
        /// How many times.
        times: i32,
        /// Whether that is added to what they have done.
        is_added: bool,
    },
    /// They have done nothing of a track.
    Reset(String),
}

impl<C: Client> Room<C> {
    /// Has the hotel get people further.
    pub(super) fn advance(&self, scene: &Scene, progress: &Progress) {
        let (what, users) = match progress {
            Progress::Achieve { name, users } => {
                let who = self.visitors_for(*users, scene);
                let what = Gain::Step(name.clone());
                return self.enter_advancement(who, what);
            }
            Progress::Advance {
                name,
                is_raised,
                amount,
                users,
            } => {
                let is_named = self.named_achievements().any(|named| named == name);
                let amount = self.number_beside(amount, &[], scene);
                let Some(amount) = amount.filter(|&amount| is_named && amount > 0) else {
                    return;
                };
                let what = Gain::Achievement {
                    name: name.clone(),
                    amount,
                    is_raised: *is_raised,
                };
                (what, users)
            }
            Progress::Track {
                track,
                task,
                is_added,
                amount,
                users,
            } => {
                let times = self.number_beside(amount, &[], scene);
                let Some(times) = times.filter(|&times| times > 0) else {
                    return;
                };
                let what = Gain::Task {
                    track: track.clone(),
                    task: task.clone(),
                    times: Progress::times(times),
                    is_added: *is_added,
                };
                (what, users)
            }
            Progress::Reset { track, users } => (Gain::Reset(track.clone()), users),
        };
        let mut who = self.each_for(*users, scene);
        who.truncate(MOST_PEOPLE);
        self.enter_advancement(who, what);
    }

    /// The people a box is about, each once.
    fn each_for(&self, users: UserSource, scene: &Scene) -> Vec<VisitId> {
        let mut each = Vec::new();
        for visit in self.visitors_for(users, scene) {
            if !each.contains(&visit) {
                each.push(visit);
            }
        }
        each
    }

    fn enter_advancement(&self, who: Vec<VisitId>, what: Gain) {
        if !who.is_empty() {
            let advancement = Box::new(Advancement { who, what });
            self.ledger.enter(Entry::Advanced(advancement));
        }
    }

    /// Has the hotel ask people to join a group, or put them out of it.
    pub(super) fn enrol_by_wired(&self, scene: &Scene, id: ItemId, enrolling: Enrolling) {
        let lies = self.ground.arrangement.floor_item(id);
        let who = self.each_for(enrolling.users, scene);
        if let Some(lies) = lies.filter(|_| enrolling.guild > 0 && !who.is_empty()) {
            let owner = lies.item.owner.id;
            self.ledger.enter(Entry::Enrolled(owner, who, enrolling));
        }
    }
}
