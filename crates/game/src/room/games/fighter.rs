//! What somebody has in a round of Freeze: lives, snowballs, and what they have found.

use super::freeze::FreezeRules;
use crate::furniture::TeamColour;

/// The lives everybody begins with.
const LIVES: i32 = 3;

/// The most squares a snowball reaches further than the first.
const REACH: i32 = 5;

/// The effect of whoever cannot move, for a snowball has hit them.
const FROZEN: i32 = 12;

/// The effect of a team is this and its number, and that of somebody in it whom nothing hits so many more.
const EFFECT: i32 = 39;
const SHIELDED: i32 = 9;

/// Which way a snowball bursts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Blast {
    /// To the sides.
    #[default]
    Straight,
    /// Across.
    Slanted,
    /// Both.
    Both,
}

/// Somebody who plays. They have nothing before the first round begins.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Fighter {
    pub(super) lives: i32,
    snowballs: i32,
    reach: i32,
    shielded_for: i32,
    frozen_for: i32,
    pub(super) blast: Blast,
    /// Whether the next snowball reaches as far as any can.
    is_massive: bool,
}

impl Fighter {
    /// Somebody as a round begins.
    pub(super) const fn ready() -> Self {
        Self {
            lives: LIVES,
            snowballs: 1,
            reach: 0,
            shielded_for: 0,
            frozen_for: 0,
            blast: Blast::Straight,
            is_massive: false,
        }
    }

    const fn is_frozen(&self) -> bool {
        self.frozen_for > 0
    }

    pub(super) const fn may_throw(&self) -> bool {
        self.snowballs > 0 && !self.is_frozen()
    }

    pub(super) const fn may_be_hit(&self) -> bool {
        !self.is_frozen() && self.shielded_for <= 0
    }

    /// Whether they have no lives left, and are not frozen any more.
    pub(super) const fn is_out(&self) -> bool {
        self.lives <= 0 && !self.is_frozen()
    }

    /// They throw a snowball. Gives back how much further than the first square it reaches.
    pub(super) const fn throw(&mut self) -> i32 {
        if self.snowballs > 0 {
            self.snowballs -= 1;
        }
        if self.is_massive {
            self.is_massive = false;
            REACH
        } else {
            self.reach
        }
    }

    /// They have another snowball, if they do not have as many as they can.
    pub(super) const fn add_snowball(&mut self, rules: &FreezeRules) {
        if self.snowballs < rules.most_snowballs {
            self.snowballs += 1;
        }
    }

    /// A snowball hits them.
    pub(super) fn freeze(&mut self, rules: &FreezeRules) {
        self.lives = self.lives.saturating_sub(1).max(0);
        self.frozen_for = rules.frozen_for;
        self.snowballs = self.snowballs.saturating_sub(rules.loses_snowballs).max(1);
        self.reach = self.reach.saturating_sub(rules.loses_reach).clamp(0, REACH);
    }

    /// Whether they have as many lives as anybody begins with, and so leave another where it is.
    pub(super) const fn needs_no_life(&self) -> bool {
        self.lives >= LIVES
    }

    /// They have found something that helps them.
    pub(super) const fn find(&mut self, what: i32, rules: &FreezeRules) {
        match what {
            2 if self.reach < REACH => self.reach += 1,
            3 => self.add_snowball(rules),
            4 => self.blast = Blast::Slanted,
            5 => {
                self.blast = Blast::Both;
                self.is_massive = true;
            }
            6 if self.lives < rules.most_lives => self.lives += 1,
            7 if self.shielded_for <= 0 || rules.shields_add_up => {
                self.shielded_for = self.shielded_for.saturating_add(rules.shielded_for);
            }
            _ => {}
        }
    }

    /// A second goes by. Says whether they may walk again, and whether they look otherwise.
    pub(super) const fn pass_second(&mut self) -> (bool, bool) {
        let mut looks_otherwise = false;
        let mut may_walk = false;
        if self.shielded_for > 0 {
            self.shielded_for -= 1;
            looks_otherwise = self.shielded_for == 0;
        }
        if self.frozen_for > 0 {
            self.frozen_for -= 1;
            // Whoever is out stays where they are until they are taken away.
            if self.frozen_for == 0 && self.lives > 0 {
                may_walk = true;
                looks_otherwise = true;
            }
        }
        (may_walk, looks_otherwise)
    }

    /// The effect they have.
    pub(super) const fn effect(&self, colour: TeamColour) -> i32 {
        if self.is_frozen() {
            return FROZEN;
        }
        let effect = EFFECT + colour.number();
        if self.shielded_for > 0 {
            effect + SHIELDED
        } else {
            effect
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: FreezeRules = FreezeRules {
        for_finding: 3,
        for_block: 1,
        for_hit: 10,
        finds_in: 33,
        shielded_for: 10,
        shields_add_up: true,
        frozen_for: 5,
        loses_snowballs: 5,
        loses_reach: 3,
        most_lives: 3,
        most_snowballs: 5,
    };

    /// Lets some seconds go by, and says after which somebody looked otherwise.
    fn changes(fighter: &mut Fighter, seconds: i32) -> Vec<i32> {
        let changed = |second: &i32| {
            let _ = second;
            fighter.pass_second().1
        };
        (1..=seconds).filter(changed).collect()
    }

    #[test]
    fn whoever_is_hit_loses_a_life_and_most_of_what_they_have_found() {
        let mut fighter = Fighter::ready();
        for what in [2, 2, 2, 2, 3, 3] {
            fighter.find(what, &RULES);
        }
        fighter.freeze(&RULES);
        assert_eq!((fighter.lives, fighter.snowballs, fighter.reach), (2, 1, 1));
        assert!(!fighter.may_be_hit() && !fighter.may_throw());
        assert_eq!(fighter.effect(TeamColour::Red), 12);
        assert_eq!(changes(&mut fighter, 6), [5]);
        assert!(fighter.may_be_hit() && fighter.may_throw());
        assert_eq!(fighter.effect(TeamColour::Red), 40);
    }

    #[test]
    fn two_shields_last_twice_as_long_if_that_is_settled_so() {
        let lasts = |rules| {
            let mut fighter = Fighter::ready();
            fighter.find(7, &rules);
            fighter.find(7, &rules);
            assert_eq!(fighter.effect(TeamColour::Yellow), 52);
            assert!(!fighter.may_be_hit());
            changes(&mut fighter, 30)
        };
        assert_eq!(lasts(RULES), [20]);
        let rules = FreezeRules {
            shields_add_up: false,
            ..RULES
        };
        assert_eq!(lasts(rules), [10]);
    }

    #[test]
    fn the_largest_snowball_is_only_thrown_once() {
        let mut fighter = Fighter::ready();
        fighter.find(5, &RULES);
        assert_eq!(fighter.blast, Blast::Both);
        assert_eq!((fighter.throw(), fighter.throw()), (5, 0));
        assert!(!fighter.may_throw());
    }

    #[test]
    fn nobody_has_more_than_there_is_to_be_had() {
        let mut fighter = Fighter::ready();
        for what in [2, 3, 6].repeat(9) {
            fighter.find(what, &RULES);
        }
        assert_eq!((fighter.lives, fighter.snowballs, fighter.reach), (3, 5, 5));
        assert!(fighter.needs_no_life());
    }
}
