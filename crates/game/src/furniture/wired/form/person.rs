//! The forms of conditions that ask something about people, and of the trigger that waits for them to do something.

use super::{Fault, Reading, Terms};
use crate::furniture::wired::person::{
    Company, LevelCheck, Likeness, Once, PersonCheck, PersonKind, Quality, Range,
};
use crate::furniture::wired::selector::{Action, Comparison, Sorts};
use crate::furniture::wired::source::UserSource;

impl Reading<'_> {
    /// What people are to do, which is waving where nobody has said.
    pub(super) fn action(&self) -> Action {
        let number = self.number(0).filter(|&number| Action::is_known(number));
        Action::chosen(number.unwrap_or_default(), &self.form.text)
    }

    pub(super) fn person(&self, kind: PersonKind, terms: &Terms<'_>) -> Result<PersonCheck, Fault> {
        let number = |index: usize, otherwise: i32| self.number(index).unwrap_or(otherwise);
        let what = match kind {
            PersonKind::Gender(gender) => Quality::Gender(gender),
            PersonKind::Entitled => Quality::Entitled,
            PersonKind::Ranked => Quality::Ranked {
                rank: Quality::rank(number(0, 1)),
                order: Quality::order(number(1, -1)),
            },
            PersonKind::Member => {
                let typed: Option<i32> = self.form.text.trim_matches(|c| c <= ' ').parse().ok();
                let group = typed.filter(|&group| group > 0);
                Quality::Member {
                    is_other: group.is_some(),
                    group: group.unwrap_or_default(),
                }
            }
            PersonKind::Motto => Quality::Motto(Quality::motto(&self.form.text)),
            PersonKind::Level => Quality::Level(LevelCheck {
                level: LevelCheck::level(number(0, 1)),
                order: LevelCheck::order(number(1, 1)),
                variable: self.form.text.trim_matches(|c| c <= ' ').to_owned(),
            }),
            PersonKind::Does => Quality::Does(self.action()),
            PersonKind::Near => {
                // Its form says by a number where the people come from.
                let range = Range {
                    comparison: Comparison::of(number(0, 1)),
                    hundredths: Range::typed(&self.form.text),
                };
                return Ok(PersonCheck::Is {
                    what: Quality::Near(range),
                    users: UserSource::of(number(1, 0)).unwrap_or_default(),
                    quantifier: self.quantifier(),
                });
            }
            PersonKind::Tagged => Quality::Tagged(Quality::tag(&self.form.text)),
            PersonKind::Among => return Ok(PersonCheck::Among(self.likeness())),
            PersonKind::Dressed => {
                return Ok(PersonCheck::Dressed {
                    outfit: self.chosen_outfit(terms)?,
                    quantifier: self.quantifier(),
                });
            }
            PersonKind::Rested => {
                return Ok(PersonCheck::Once(Once::Rested(Once::seconds(number(0, 1)))));
            }
            // Whoever has been let by has been, whatever anybody fills in.
            PersonKind::First | PersonKind::Daily => return Ok(PersonCheck::fresh(kind)),
        };
        Ok(PersonCheck::Is {
            what,
            users: self.users(),
            quantifier: self.quantifier(),
        })
    }

    /// Whom people are compared with is said by a number. The second source on the form is not looked at, for a client that
    /// only fills that in says nothing of a name.
    fn likeness(&self) -> Likeness {
        let name = Likeness::name(&self.form.text);
        Likeness {
            users: self.users(),
            quantifier: self.quantifier(),
            sorts: Sorts::of(self.number(0).unwrap_or(1)),
            among: Company::of(self.number(1).unwrap_or_default()),
            is_certain: !name.is_empty(),
            name,
        }
    }
}
