//! The forms of boxes that get people further with what the whole hotel counts, and of those about groups.

use super::{Fault, Reading, Terms};
use crate::furniture::ItemId;
use crate::furniture::wired::enrolling::{Enrolling, EnrollingKind, Enrolment, GuildFault};
use crate::furniture::wired::gift::Bounty;
use crate::furniture::wired::progress::{Progress, ProgressKind};
use crate::furniture::wired::source::Picks;
use crate::furniture::wired::variable::{Holder, Operand, Subject, Variable};

impl Reading<'_> {
    /// Makes sure that whoever fills in the form may have boxes give people anything at all.
    fn check_bounty(&self, terms: &Terms<'_>) -> Result<(), Fault> {
        if terms.bounty == Bounty::Nothing {
            Err(self.incomplete())
        } else {
            Ok(())
        }
    }

    /// The box that makes the variable a number goes by. An older client has typed its number.
    fn numbered_or_chosen(&self, typed: Option<&str>) -> Option<ItemId> {
        if Variable::are_sent(&self.form.variables) {
            return self.made_variable();
        }
        let typed = typed?.trim_matches(|character| character <= ' ');
        let number: i32 = typed.parse().ok()?;
        (number > 0).then(|| ItemId::new(number))
    }

    pub(super) fn achievements(&self, terms: &Terms<'_>) -> Result<Vec<String>, Fault> {
        self.check_bounty(terms)?;
        Ok(Progress::names(&self.form.text))
    }

    pub(super) fn progress(
        &self,
        kind: ProgressKind,
        terms: &Terms<'_>,
    ) -> Result<Progress, Fault> {
        self.check_bounty(terms)?;
        let users = self.users_of(0);
        match kind {
            ProgressKind::Achieve => {
                let name = self.form.text.trim_matches(|character| character <= ' ');
                if name.is_empty() {
                    return Err(self.incomplete());
                }
                let name = name.to_owned();
                Ok(Progress::Achieve { name, users })
            }
            ProgressKind::Advance => self.advance(),
            ProgressKind::Track => self.track(),
            ProgressKind::Reset => {
                let track = Progress::reset_id(&self.form.text);
                let track = track.ok_or_else(|| self.incomplete())?;
                Ok(Progress::Reset { track, users })
            }
        }
    }

    fn advance(&self) -> Result<Progress, Fault> {
        let mut typed = self.form.text.splitn(2, '\t');
        let name = Progress::name(typed.next().unwrap_or_default());
        let name = name.ok_or_else(|| self.incomplete())?;
        let variable = self.numbered_or_chosen(typed.next());
        let is_variable = self.is_ticked(1);
        if is_variable && variable.is_none() {
            return Err(self.incomplete());
        }
        Ok(Progress::Advance {
            name,
            is_raised: self.number(0) == Some(0),
            amount: Operand {
                is_variable,
                number: self.number(2).unwrap_or(1).max(0),
                what: Subject {
                    variable: variable.map(Variable::Made),
                    holder: self.number(3).map_or(Holder::Furni, Holder::counted),
                    // Nothing is picked for it, so it comes to nothing where it is said to go by that.
                    furni: Picks {
                        source: self.furni_source(0),
                        items: Vec::new(),
                    },
                    users: self.users_of(1),
                    cell: None,
                },
                ..Operand::default()
            },
            users: self.users_of(0),
        })
    }

    fn track(&self) -> Result<Progress, Fault> {
        let typed: Vec<&str> = self.form.text.split('\t').collect();
        let (track, task, typed) = match *typed {
            [track, task] => (track, task, None),
            [track, task, number] if is_a_number(number) => (track, task, Some(number)),
            _ => return Err(self.incomplete()),
        };
        let (track, task) = Progress::id(track)
            .zip(Progress::id(task))
            .ok_or_else(|| self.incomplete())?;
        let is_variable = self.is_ticked(1);
        let variable = self.numbered_or_chosen(typed).filter(|_| is_variable);
        if is_variable && variable.is_none() {
            return Err(self.incomplete());
        }
        Ok(Progress::Track {
            track,
            task,
            is_added: self.number(0).is_some_and(|number| number != 0),
            amount: Operand {
                is_variable,
                number: Progress::times(self.number(2).unwrap_or(1)),
                what: Subject {
                    variable: variable.map(Variable::Made),
                    holder: Progress::holder(self.number(3).unwrap_or_default()),
                    ..Subject::default()
                },
                ..Operand::default()
            },
            users: self.users_of(0),
        })
    }

    /// What is to become of people and a group, which has to be one of whoever has the box.
    pub(super) fn enrolling(
        &self,
        kind: EnrollingKind,
        terms: &Terms<'_>,
    ) -> Result<Enrolling, Fault> {
        if !(0..=terms.limits.delay).contains(&self.form.delay) {
            return Err(Fault::Guild(GuildFault::Delay));
        }
        let guild = self.number(0).unwrap_or_default();
        if !terms.guilds.iter().any(|own| own.id == guild) {
            return Err(Fault::Guild(GuildFault::NotOwned));
        }
        Ok(Enrolling {
            guild,
            users: self.users(),
            what: match kind {
                EnrollingKind::Invite => Enrolment::Invited,
                EnrollingKind::Remove => Enrolment::Removed {
                    withdraws: self.number(1).unwrap_or_default(),
                },
            },
        })
    }
}

/// Whether something is a number as the oldest clients wrote it.
fn is_a_number(typed: &str) -> bool {
    let typed = typed.trim_matches(|character| character <= ' ');
    (1..=10).contains(&typed.len()) && typed.bytes().all(|byte| byte.is_ascii_digit())
}

impl Progress {
    /// Whose the variable is that says how often a task has been done: the room's, or it goes with the occasion.
    #[must_use]
    pub const fn holder(number: i32) -> Holder {
        match Holder::sent(number) {
            Holder::Context => Holder::Context,
            _ => Holder::Room,
        }
    }
}
