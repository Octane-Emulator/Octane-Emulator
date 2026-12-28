//! The texts of boxes about what people are made to do.

use polaris_game::furniture::wired::{
    Being, Bidding, Check, CheckKind, Deed, Freeze, FurniSource, Picks, Push, Resume, UserSource,
};

use super::{Source, Text};

impl Source<'_> {
    /// `4\thello`: how long the effect waits, and what people are told.
    pub(super) fn bid(&self, what: Bidding) -> Deed {
        let mut old = self.old.split('\t');
        let has_delay = old.next().is_some_and(|delay| delay.parse::<i32>().is_ok());
        let old = old.next().filter(|_| has_delay);
        let message = self.field(|text| &text.message);
        Deed::Bid {
            what,
            users: self.users(),
            message: message.or(old.map(str::to_owned)).unwrap_or_default(),
        }
    }

    /// A push. One without its fields goes the first way there is, and there are no old texts.
    pub(super) fn push(&self) -> Push {
        if self.text.is_none() {
            return Push::default();
        }
        Push::stored(
            self.field(|text| &text.movement_direction)
                .unwrap_or_default(),
            self.field(|text| &text.rotation_direction)
                .unwrap_or_default(),
        )
    }

    /// Whether people walk on once they have been moved. They always did before that could be chosen.
    pub(super) fn resume(&self) -> Resume {
        let resume = self.field(|text| &text.walk_mode).and_then(Resume::of);
        resume.unwrap_or(Resume::Always)
    }

    pub(super) fn freeze(&self) -> Freeze {
        let glow = self.field(|text| &text.effect_id);
        Freeze {
            ends_elsewhere: self.is_ticked(|text| &text.cancel_on_teleport),
            ..Freeze::default()
        }
        .with(glow.unwrap_or_default())
    }

    /// Furniture that goes to other furniture. An old text has only the first lot, if all of it is there.
    pub(super) fn gather(&self) -> Deed {
        let old = || {
            let ids = self.old_effect().1.split([';', ',', '\t']);
            let ids: Vec<i32> = ids.filter_map(|id| id.trim().parse().ok()).collect();
            let present = self.present(ids.iter().copied());
            if present.len() == ids.len() {
                present
            } else {
                Vec::new()
            }
        };
        let items = match self.field(|text| &text.item_ids) {
            Some(ids) => self.present(ids),
            None => old(),
        };
        let others = self.field(|text| &text.target_item_ids);
        let others = self.present(others.unwrap_or_default());
        let source = |number: Option<i32>, items: &[_], lot: FurniSource| match number
            .and_then(FurniSource::of)
            .unwrap_or_default()
        {
            FurniSource::Trigger if !items.is_empty() => lot,
            FurniSource::Picked | FurniSource::SecondPicks => lot,
            source => source,
        };
        Deed::Gather {
            picks: Picks {
                source: source(
                    self.field(|text| &text.move_source),
                    &items,
                    FurniSource::Picked,
                ),
                items,
            },
            onto: Picks {
                source: source(
                    self.field(|text| &text.target_source),
                    &others,
                    FurniSource::SecondPicks,
                ),
                items: others,
            },
        }
    }

    /// Whether something is so of people. An old text is a number, and for the ways they face the people and
    /// whether it is about all of them as well.
    pub(super) fn people(&self, kind: CheckKind) -> Check {
        let any = |is_for_any: bool| super::quantifier(is_for_any);
        let quantifier = self.field(|text| &text.quantifier);
        let number =
            |stored: Option<i32>| Being::number(stored.or(self.old_number()).unwrap_or_default());
        let effect = || number(self.field(|text| &text.effect_id));
        let (are, quantifier) = match kind {
            CheckKind::Frozen => (Being::Frozen(effect()), any(quantifier.unwrap_or(1) == 1)),
            CheckKind::Holding => {
                let thing = number(self.field(|text| &text.hand_item_id));
                (Being::Holding(thing), any(quantifier == Some(1)))
            }
            CheckKind::Facing => return self.facing(quantifier),
            _ => (Being::Wearing(effect()), any(quantifier.unwrap_or(1) == 1)),
        };
        Check::People {
            are,
            users: self.users(),
            quantifier,
        }
    }

    /// `17\t200\t1`, of which the last two may be left out. If one of them is no number, none counts.
    fn facing(&self, quantifier: Option<i32>) -> Check {
        let old: Result<Vec<i32>, _> = self.old.split('\t').map(str::parse).collect();
        let old = old.unwrap_or_default();
        let old = |index: usize| old.get(index).copied();
        let ways = self.field(|text| &text.direction_mask).or(old(0));
        let users = self.field(|text| &text.user_source).or(old(1));
        Check::People {
            are: Being::Facing(Being::ways(ways.unwrap_or_default())),
            users: users.and_then(UserSource::of).unwrap_or_default(),
            quantifier: super::quantifier(quantifier.or(old(2)) == Some(1)),
        }
    }
}

impl Text {
    pub(super) fn with_and_about(picks: &Picks, users: UserSource) -> Self {
        Self {
            user_source: Some(users.number()),
            ..Self::with(picks)
        }
    }

    /// Furniture that goes to other furniture.
    pub(super) fn of_gathering(picks: &Picks, onto: &Picks) -> Self {
        Self {
            item_ids: Some(super::numbers(&picks.items)),
            target_item_ids: Some(super::numbers(&onto.items)),
            move_source: Some(picks.source.number()),
            target_source: Some(onto.source.number()),
            ..Self::default()
        }
    }

    pub(super) fn about(users: UserSource) -> Self {
        Self {
            user_source: Some(users.number()),
            ..Self::default()
        }
    }

    pub(super) fn of_push(users: UserSource, push: Push) -> Self {
        Self {
            movement_direction: Some(push.way()),
            rotation_direction: Some(push.stored_spin()),
            ..Self::about(users)
        }
    }

    pub(super) fn of_people(are: Being, users: UserSource) -> Self {
        let about = Self::about(users);
        match are {
            Being::Frozen(effect) | Being::Wearing(effect) => Self {
                effect_id: Some(effect.into()),
                ..about
            },
            Being::Holding(thing) => Self {
                hand_item_id: Some(thing.into()),
                ..about
            },
            Being::Facing(ways) => Self {
                direction_mask: Some(ways.into()),
                ..about
            },
        }
    }
}
