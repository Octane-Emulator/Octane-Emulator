//! Commands that a wired box has people carry out.

use super::{Instruction, Typed, Verb, Vocabulary};
use crate::account::Rank;
use crate::wired::SUPERWIRED;

/// Takes a command apart that somebody has set a box to, with a colon before it or without one.
fn taken_apart(line: &str) -> Option<Typed> {
    let line = line.trim_matches(|sign| sign <= ' ');
    Typed::read(&format!(":{}", line.strip_prefix(':').unwrap_or(line)))
}

/// Whether somebody of a rank may have a box carry something out, or somebody of whom nobody knows which they have. What
/// people only do with themselves is for anybody who may do it, and all else for whoever may do anything with wired.
fn may_dictate(instruction: &Instruction, rank: Option<&Rank>) -> bool {
    let holds = |permission| rank.is_some_and(|rank| rank.holds(permission));
    let is_harmless = matches!(
        instruction.verb,
        Verb::Sit | Verb::Stand | Verb::Lie | Verb::Dance | Verb::Moonwalk | Verb::HandItem
    );
    instruction.permission.is_none_or(holds) && (is_harmless || holds(SUPERWIRED))
}

impl Vocabulary {
    /// The command a box is set to, if it is one and somebody of this rank may have a box carry it out. Without a rank it is
    /// for somebody who is not in the hotel.
    #[must_use]
    pub fn dictated(
        &self,
        line: &str,
        rank: Option<&Rank>,
    ) -> Option<(&'static Instruction, Typed)> {
        let typed = taken_apart(line)?;
        let instruction = self.meaning(typed.word())?;
        may_dictate(instruction, rank).then_some((instruction, typed))
    }
}

#[cfg(test)]
mod tests {
    use crate::account::{Grant, Rank};
    use crate::command::Vocabulary;
    use crate::knowledge::Texts;

    fn may(line: &str, permissions: Option<&[&str]>) -> bool {
        let rank = permissions.map(|permissions| Rank {
            permissions: permissions
                .iter()
                .map(|name| ((*name).to_owned(), Grant::Held))
                .collect(),
            ..Rank::default()
        });
        let vocabulary = Vocabulary::new(&Texts::default());
        vocabulary.dictated(line, rank.as_ref()).is_some()
    }

    #[test]
    fn anybody_may_have_people_sit_down() {
        for line in [":sit", "sit", " : SIT ", ":stand", ":lay"] {
            assert!(may(line, Some(&[])), "{line}");
            assert!(may(line, None), "{line}, though nobody knows them any more");
        }
    }

    #[test]
    fn whoever_may_not_do_something_has_no_box_do_it() {
        assert!(!may(":dance 2", Some(&[])));
        assert!(may(":dance 2", Some(&["cmd_dance"])));
        assert!(!may(":dance 2", None), "they are not in the hotel");
    }

    #[test]
    fn what_is_done_to_others_takes_more() {
        assert!(!may(":ban bob", Some(&["cmd_ban"])));
        assert!(!may(":ban bob", Some(&["acc_superwired"])));
        assert!(may(":ban bob", Some(&["cmd_ban", "acc_superwired"])));
    }

    #[test]
    fn what_is_no_command_is_none() {
        for line in ["", ":", "  ", ":nonsense", "::sit"] {
            assert!(!may(line, Some(&["acc_superwired"])), "{line}");
        }
    }
}
