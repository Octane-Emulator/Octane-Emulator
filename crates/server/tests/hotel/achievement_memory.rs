//! Achievements, without a database.

use std::collections::BTreeMap;

use octane_server::achievement::{Achievement, Badge, Due, Level, Progress, Step, Worn};
use octane_server::talent::StoredLevel;

/// What there is to achieve, and who has.
#[derive(Debug, Default)]
pub(crate) struct Achieved {
    pub(crate) achievements: Vec<Achievement>,
    /// What people become by that.
    pub(crate) talents: Vec<StoredLevel>,
    /// At which level they are, by their numbers and the names of the tracks. It is -1 for whoever is not here.
    pub(crate) standing: BTreeMap<(i32, &'static str), i32>,
    /// How far users are, by their numbers and the names of the achievements.
    pub(crate) progress: BTreeMap<(i32, String), i32>,
    /// What waits for them, by the numbers of the achievements.
    pub(crate) waiting: BTreeMap<(i32, i32), i32>,
    pub(crate) scores: BTreeMap<i32, i32>,
    /// Which badge of an achievement they have, and at which place they wear it.
    pub(crate) badges: BTreeMap<(i32, String), (String, i32)>,
    /// On how many days in a row they have come.
    pub(crate) days: BTreeMap<i32, i32>,
}

impl Achieved {
    /// How far somebody is with something.
    pub(crate) fn of(&self, user: i32, name: &str) -> i32 {
        self.progress
            .get(&(user, name.to_owned()))
            .copied()
            .unwrap_or(0)
    }

    pub(crate) fn look_up(&self, user: i32, known: &mut Progress) {
        for ((of, name), progress) in &self.progress {
            if *of == user {
                known.of.insert(name.clone(), *progress);
            }
        }
        let waiting = self.waiting.iter();
        let waiting = waiting.filter(|((of, _), amount)| *of == user && **amount > 0);
        known
            .waiting
            .extend(waiting.map(|((_, number), _)| *number));
    }

    pub(crate) fn advance(
        &mut self,
        user: i32,
        achievement: &Achievement,
        due: Due,
    ) -> Option<(i32, Vec<Level>)> {
        let before = self.of(user, &achievement.name);
        let by = match due {
            Due::Now(Step::By(by)) => by,
            Due::Now(Step::UpTo(to)) => to - before,
            Due::Waiting => self.waiting.remove(&(user, achievement.id)).unwrap_or(0),
        };
        let (after, levels) = achievement.advance(before, by)?;
        self.progress
            .insert((user, achievement.name.clone()), after);
        Some((after, levels))
    }

    pub(crate) fn honour(
        &mut self,
        user: i32,
        achievement: &Achievement,
        levels: &[Level],
    ) -> Option<(i32, Badge)> {
        let code = achievement.badge(levels.last()?.level);
        let score = self.scores.entry(user).or_insert(0);
        let points = levels.iter().map(|level| level.points);
        *score = score.saturating_add(points.fold(0, i32::saturating_add));
        let badges = self.badges.entry((user, achievement.name.clone()));
        let (badge, slot) = badges.or_default();
        badge.clone_from(&code);
        let worn = Worn {
            slot: *slot,
            code: code.clone(),
            owners: 1,
        };
        let badge = Badge {
            id: achievement.id + 1000,
            code,
            owners: 1,
            worn: if *slot > 0 { vec![worn] } else { Vec::new() },
        };
        Some((*score, badge))
    }

    pub(crate) fn put_by(&mut self, user: i32, achievement: &Achievement, step: Step) {
        let progress = self.of(user, &achievement.name);
        let waits = self.waiting.entry((user, achievement.id)).or_insert(0);
        match step {
            Step::By(by) => *waits += by,
            Step::UpTo(to) => *waits = (*waits).max(to - progress),
        }
    }
}
