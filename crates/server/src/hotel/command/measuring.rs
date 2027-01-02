//! What developers type: a packet of their own making, what has gone wrong, and a crowd to see how a client holds up.

use octane_game::furniture::Owner;
use octane_game::{Command, LoadCommand};
use octane_protocol::{Header, Packet, PacketWriter};

use super::{Outcome, Typist, number};
use crate::command::Typed;
use crate::command::packet::Window;
use crate::hotel::Hotel;
use crate::problems;

/// Whoever may look after the hotel.
const SUPPORTS: &str = "acc_supporttool";

/// How many come if nobody says how many, and how many do at most.
const USUALLY: i32 = 500;
const AT_MOST: i32 = 2000;

/// The last of the bytes of a number, for a field that has no more.
fn low<const N: usize>(number: i32) -> [u8; N] {
    let mut low = [0; N];
    for (to, from) in low.iter_mut().rev().zip(number.to_be_bytes().iter().rev()) {
        *to = *from;
    }
    low
}

/// The packet that somebody has written down: `b` for yes or no, `s` for a text, `i`, `sh` and `by` for numbers of four
/// bytes, of two and of one, each with a colon behind it and what it is. There is none if one of them says nothing.
fn written(header: i32, fields: &[String]) -> Option<Packet> {
    let header = Header::new(u16::from_be_bytes(low(header)));
    let mut packet = PacketWriter::with_capacity(header, 64);
    for field in fields {
        let field = field.trim_end_matches(':');
        if field.is_empty() {
            return None;
        }
        let mut parts = field.split(':');
        let kind = parts.next()?;
        let value = parts.next();
        match kind.to_lowercase().as_str() {
            "b" => packet.write_bool(value? == "1"),
            "s" => packet.write_string(value.unwrap_or_default()).ok()?,
            "i" if kind == "i" => packet.write_i32(number(value)?),
            "by" => packet.write_raw(&low::<1>(number(value)?)),
            "sh" => packet.write_raw(&low::<2>(number(value)?)),
            _ => {}
        }
    }
    Packet::seal(packet).ok()
}

/// How many are to come, or nothing if that makes no sense.
fn amount(word: Option<&str>) -> Option<i32> {
    match word {
        None => Some(USUALLY),
        word => number(word)
            .filter(|&amount| amount > 0)
            .map(|amount| amount.min(AT_MOST)),
    }
}

impl Hotel {
    /// Sends them the packet they have written down.
    pub(super) fn send_as_written(&self, by: &Typist, typed: &Typed) -> Outcome {
        let guest = self.guest(by.id);
        let may = guest.is_some_and(|guest| guest.account.rank.holds(SUPPORTS));
        if !may || !self.house.is_debugging {
            return Outcome::Said;
        }
        let Some(header) = number(typed.argument(0)) else {
            return Outcome::Said;
        };
        let Some(packet) = written(header, typed.from(1)) else {
            return Outcome::Failed;
        };
        self.tell(by.id, Ok(packet));
        Outcome::Done
    }

    /// Shows what has gone wrong since the hotel opened.
    pub(super) fn list_problems(&self, by: &Typist) {
        let mut told = problems::told_in_hotel();
        if told.is_empty() {
            told.push(
                self.texts
                    .say("commands.success.cmd_errors.none", problems::NONE),
            );
        }
        self.tell(by.id, Window::Scroll.show_all(&told));
    }

    /// Has a crowd walk into the room, or go again.
    pub(super) fn bring_crowd(&self, by: &Typist, typed: &Typed) {
        if !self.house.brings_crowds {
            return self.answer(
                by,
                "commands.error.cmd_debug_load.disabled",
                "The load test is switched off (emulator setting debug_load).",
            );
        }
        let word = typed.argument(0);
        if word.is_some_and(|word| word.eq_ignore_ascii_case("clear")) {
            let text = self.texts.say(
                "commands.success.cmd_debug_load.cleared",
                "%amount% test bots removed.",
            );
            let disperse = LoadCommand::Disperse(by.visit, text);
            return self.tell_room(by.room, Command::Load(disperse));
        }
        let Some(amount) = amount(word) else {
            return self.answer(
                by,
                "commands.error.cmd_debug_load.usage",
                "Use :debugload, :debugload <amount> or :debugload clear.",
            );
        };
        let owner = Owner {
            id: by.user,
            name: by.name.as_str().into(),
        };
        let count = usize::try_from(amount).unwrap_or_default();
        self.tell_room(by.room, Command::Load(LoadCommand::Gather(owner, count)));
        self.answer_about(
            by,
            "commands.success.cmd_debug_load",
            "%amount% test bots are walking in. :debugload clear removes them.",
            ("%amount%", &amount.to_string()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{amount, written};

    fn bytes(header: i32, fields: &[&str]) -> Option<Vec<u8>> {
        let fields: Vec<String> = fields.iter().map(|&field| field.to_owned()).collect();
        let packet = written(header, &fields)?;
        packet.frame().get(4..).map(<[u8]>::to_vec)
    }

    #[test]
    fn a_packet_is_made_of_what_is_written() {
        let all = [
            "b:1",
            "B:0",
            "s:hi:there",
            "s",
            "i:-2",
            "by:258",
            "SH:65537",
            "x:9",
            "I:7",
        ];
        let made = [
            1, 2, 1, 0, 0, 2, b'h', b'i', 0, 0, 255, 255, 255, 254, 2, 0, 1,
        ];
        assert_eq!(bytes(258, &all), Some(made.to_vec()));
        // More than there are headers goes round.
        assert_eq!(bytes(65_537, &[]), Some(vec![0, 1]));
        for bad in ["b", "b:", "i", "i:x", ":", "::", "by:", "sh:1.5"] {
            assert_eq!(bytes(1, &[bad]), None, "{bad}");
        }
        assert_eq!(bytes(1, &[":x"]), Some(vec![0, 1]));
    }

    #[test]
    fn as_many_come_as_is_said_within_reason() {
        assert_eq!(amount(None), Some(500));
        assert_eq!(amount(Some("25")), Some(25));
        assert_eq!(amount(Some("99999")), Some(2000));
        for bad in ["0", "-3", "lots", ""] {
            assert_eq!(amount(Some(bad)), None, "{bad}");
        }
    }
}
