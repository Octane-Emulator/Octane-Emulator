//! The form of a box that writes something down.

use super::{Fault, Reading};
use crate::furniture::wired::log::{LogLevel, Note};

impl Reading<'_> {
    /// What is to be written down. It is for those who build with the box, so nobody looks at what it says.
    pub(super) fn note(&self, is_negative: bool) -> Result<Note, Fault> {
        Ok(Note {
            text: Note::typed(&self.form.text).ok_or_else(|| self.incomplete())?,
            level: self.number(0).and_then(LogLevel::of).unwrap_or_default(),
            users: self.users(),
            is_negative,
        })
    }
}
