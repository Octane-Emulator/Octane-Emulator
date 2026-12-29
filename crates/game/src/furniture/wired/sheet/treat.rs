//! What is on the forms of boxes that do something for people.

use super::Sheet;
use crate::furniture::wired::treat::Treat;

impl Sheet {
    pub(super) fn of_treat(treat: &Treat) -> Self {
        match treat {
            Treat::Hold(message) => Self::of_message(message),
            Treat::Dress { figure, users } => Self::written(figure).about(*users),
            Treat::Open { link, users } => Self::written(link).about(*users),
            Treat::SendOff(send_off) => Self {
                text: send_off.room.clone(),
                ..Self::with(&send_off.picks)
            }
            .about(send_off.users),
        }
    }
}
