//! What is on the forms of effects that tell people something, or have them say or do it, and of buttons in menus.

use polaris_protocol::PacketWriter;

use super::Sheet;
use crate::furniture::wired::directive::Directive;
use crate::furniture::wired::menu::{Button, VARIABLES};
use crate::furniture::wired::variable::Variable;

/// The number of the part of a form that says whether a trigger beside the box waits for somebody to say something.
const SPEECH: i32 = 12;

/// What stands for a variable where none was chosen, but others may have been.
const NO_VARIABLE: &str = "n";

impl Sheet {
    pub(super) fn of_directive(directive: &Directive) -> Self {
        let sheet = match directive {
            Directive::Alert(message) | Directive::Utter(message) => Self::of_message(message),
            Directive::Command(order) => Self::written(&order.line),
            Directive::Mute(mute) => Self::written(&mute.message).and(&[mute.minutes.into()]),
            Directive::Audience(hearers) => Self::default().and(&[hearers.colour]),
            Directive::Clicks(clicks) => Self::default().and(&clicks.numbers()),
        };
        sheet.about(directive.users())
    }

    /// All variables have a place on this form, be there one or not.
    pub(super) fn of_button(button: &Button) -> Self {
        let named = button.named().into_iter();
        let shown = named.map(|asked| {
            asked.map_or_else(
                || NO_VARIABLE.to_owned(),
                |(holder, variable): (_, &Variable)| variable.on_the_wire(holder),
            )
        });
        let is_blank = !button.is_there() && button.label.is_empty();
        Self {
            text: if is_blank {
                String::new()
            } else {
                button.text()
            },
            variables: shown.collect(),
            furni_sources: vec![0; VARIABLES],
            user_sources: button.users.iter().map(|users| users.number()).collect(),
            ..Self::default()
        }
        .and(&button.numbers)
    }
}

/// Whether a trigger beside a box waits for somebody to say something.
pub(super) fn speech(packet: &mut PacketWriter, is_awaited: bool) {
    packet.write_i32(1);
    packet.write_i32(SPEECH);
    packet.write_bool(is_awaited);
}
