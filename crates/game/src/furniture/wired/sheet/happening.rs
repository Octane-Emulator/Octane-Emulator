//! What is on the forms of triggers that wait for what people do, or what is done with them.

use polaris_protocol::{PacketWriter, WriteError};

use super::{Sheet, length};
use crate::furniture::ItemId;
use crate::furniture::wired::happening::Happening;
use crate::furniture::wired::menu::Button;

/// The number of the part of a form that lists the buttons there are in the menus of the room.
const BUTTONS: i32 = 11;

impl Sheet {
    pub(super) fn of_happening(happening: &Happening) -> Self {
        match happening {
            Happening::DozesOff
            | Happening::WakesUp
            | Happening::BeginsDancing
            | Happening::StopsDancing
            | Happening::SkipsScene
            | Happening::RoomOpens => Self::default(),
            Happening::TakesItem(number)
            | Happening::DiceRests(number)
            | Happening::PressesKey(number) => Self::default().and(&[*number]),
            Happening::SaysOwnName(keyword) => Self::of_keyword(keyword),
            Happening::ClicksTile(picks) | Happening::EndsWindow(picks) => Self::with(picks),
            Happening::ClicksSomebody(tap) => {
                Self::default().and(&[tap.blocks_menu.into(), tap.keeps_still.into()])
            }
            Happening::ChangesGroup(change) => {
                let group = change.group.map(|group| group.to_string());
                Self::written(&group.unwrap_or_default()).and(&[change.number()])
            }
            Happening::ChoosesButton(choice) => {
                Self::written(&choice.button).and(&[choice.is_for_people.into()])
            }
            Happening::AnswersWindow(answers) => Self {
                text: answers.inputs.join("\t"),
                ..Self::with(&answers.picks)
            },
        }
    }
}

/// The buttons there are, by the numbers of their boxes.
pub(super) fn buttons(
    packet: &mut PacketWriter,
    buttons: &[(ItemId, &Button)],
) -> Result<(), WriteError> {
    packet.write_i32(1);
    packet.write_i32(BUTTONS);
    let there = buttons.iter().filter(|(_, button)| button.is_there());
    packet.write_i32(length(there.clone().count()));
    for (id, button) in there {
        packet.write_i32(id.get());
        packet.write_string(&button.name)?;
        packet.write_bool(button.is_for_people());
    }
    Ok(())
}
