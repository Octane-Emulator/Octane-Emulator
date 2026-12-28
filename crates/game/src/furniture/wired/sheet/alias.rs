//! What is on the forms of boxes that have a variable go by another name.

use super::Sheet;
use crate::furniture::wired::variable::{Echo, Pointer, Variable};

impl Sheet {
    pub(super) fn of_echo(echo: &Echo) -> Self {
        let of = echo.of.as_ref().map(|of| (echo.made.of, of));
        Self {
            variables: Variable::list(&[of]),
            ..Self::written(&echo.made.name)
        }
    }

    pub(super) fn of_pointer(pointer: &Pointer) -> Self {
        Self {
            variables: pointer.by.iter().map(ToString::to_string).collect(),
            ..Self::written(&pointer.made.name)
        }
        .and(&[pointer.made.of.on_the_wire()])
    }
}
