use crate::chat::shorten;
use crate::room::{GroupRank, Standing};

/// Everybody, who may only ever look.
const EVERYBODY: i32 = 1;
/// Whoever has been given rights.
const WITH_RIGHTS: i32 = 2;
/// Whoever is in the group of the room.
const GROUP_MEMBERS: i32 = 4;
/// Whoever runs it.
const GROUP_ADMINS: i32 = 8;

/// What somebody may do with the boxes in a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Access {
    /// Look into them.
    pub inspect: bool,
    /// Set them.
    pub modify: bool,
}

/// Whom the owner of a room lets at its boxes, as the database has it: a bit for each sort of people.
/// The owner always may.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Masks {
    /// Who may look into them.
    pub inspect: i32,
    /// Who may set them.
    pub modify: i32,
}

/// How long the name of a place may be that boxes go by the clocks of, in the client's units.
const LONGEST_PLACE: usize = 64;

/// As much as there can be of such a name.
#[must_use]
pub fn place_of(typed: &str) -> &str {
    let typed = typed.trim_matches(|letter: char| letter <= ' ');
    shorten(typed, LONGEST_PLACE)
}

impl Masks {
    /// What they are where the owner has not said anything.
    #[must_use]
    pub const fn unsaid(group_admins: bool) -> Self {
        let who = if group_admins { GROUP_ADMINS } else { 0 };
        Self {
            inspect: who,
            modify: who,
        }
    }

    /// The same with only those there are. Whoever runs a group is in it, so they may do what its members may.
    #[must_use]
    pub const fn settled(self) -> Self {
        const LOOK: i32 = EVERYBODY | SET;
        const SET: i32 = WITH_RIGHTS | GROUP_MEMBERS | GROUP_ADMINS;
        const fn with_admins(mask: i32) -> i32 {
            if mask & GROUP_MEMBERS == 0 {
                mask
            } else {
                mask | GROUP_ADMINS
            }
        }
        Self {
            inspect: with_admins(self.inspect & LOOK),
            modify: with_admins(self.modify & SET),
        }
    }

    /// The same as somebody chooses them: whoever may set boxes may look into them.
    #[must_use]
    pub const fn chosen(self) -> Self {
        let Self { inspect, modify } = self.settled();
        Self {
            inspect: inspect | modify,
            modify,
        }
    }

    /// What somebody may do who is this to the room.
    #[must_use]
    pub fn access(self, standing: Standing, is_owner: bool) -> Access {
        if is_owner {
            return Access {
                inspect: true,
                modify: true,
            };
        }
        let allows = |mask: i32| {
            let runs_group = matches!(standing.group, Some(GroupRank::Owner | GroupRank::Admin));
            (mask & WITH_RIGHTS != 0 && standing.has_rights)
                || (mask & GROUP_MEMBERS != 0 && standing.group.is_some())
                || (mask & GROUP_ADMINS != 0 && runs_group)
        };
        let modify = allows(self.modify);
        Access {
            // Whoever may set one has to see what it is set to.
            inspect: modify || self.inspect & EVERYBODY != 0 || allows(self.inspect),
            modify,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Access, Masks};
    use crate::room::{GroupRank, Standing};

    fn access(inspect: i32, modify: i32, standing: Standing) -> (bool, bool) {
        let Access { inspect, modify } = Masks { inspect, modify }.access(standing, false);
        (inspect, modify)
    }

    #[test]
    fn only_the_owner_is_let_at_them_unless_the_owner_says_so() {
        let with_rights = Standing {
            has_rights: true,
            ..Standing::default()
        };
        assert_eq!(access(0, 0, with_rights), (false, false));
        assert_eq!(access(2, 0, with_rights), (true, false));
        assert_eq!(access(0, 2, with_rights), (true, true));
        assert_eq!(access(1, 1, Standing::default()), (true, false));
        let owner = Masks::default().access(Standing::default(), true);
        assert!(owner.inspect && owner.modify);
    }

    #[test]
    fn only_those_there_are_can_be_let_at_them() {
        let masks = |inspect, modify| Masks { inspect, modify };
        assert_eq!(masks(-1, -1).settled(), masks(15, 14));
        assert_eq!(masks(4, 5).settled(), masks(12, 12));
        assert_eq!(masks(1, 3).chosen(), masks(3, 2));
        assert_eq!(masks(16, 0).chosen(), Masks::default());
    }

    #[test]
    fn a_group_has_members_and_those_who_run_it() {
        let of = |rank| Standing {
            group: Some(rank),
            ..Standing::default()
        };
        assert_eq!(access(8, 8, of(GroupRank::Member)), (false, false));
        assert_eq!(access(8, 8, of(GroupRank::Admin)), (true, true));
        assert_eq!(access(4, 0, of(GroupRank::Member)), (true, false));
        assert_eq!(access(4, 4, of(GroupRank::Owner)), (true, true));
        assert_eq!(
            Masks::unsaid(true),
            Masks {
                inspect: 8,
                modify: 8
            }
        );
        assert_eq!(Masks::unsaid(false), Masks::default());
    }
}
