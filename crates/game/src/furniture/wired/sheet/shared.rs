//! The forms of boxes that are about more than their own room, or about all of it.

use polaris_protocol::{PacketWriter, WriteError};
use serde::Serialize;

use super::{Sheet, length};
use crate::furniture::wired::shared::{
    Neighbour, Notice, Offered, Reference, SharedId, Ticks, Words,
};
use crate::furniture::wired::variable::{Described, Listed, Variable};

/// The number of the part that lists what can be chosen.
const SHARED: i32 = 4;

/// The texts there are to choose from, as the client reads them.
#[derive(Debug, Serialize)]
struct Choice<'a> {
    rooms: Vec<RoomChoice<'a>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RoomChoice<'a> {
    room_id: i32,
    room_name: &'a str,
    placeholders: Vec<&'a str>,
}

impl<'a> Choice<'a> {
    fn of(neighbours: &'a [Neighbour]) -> Self {
        let mut rooms: Vec<RoomChoice<'_>> = Vec::new();
        for (neighbour, name, _) in Neighbour::notices(neighbours) {
            let room_id = neighbour.offer.room;
            match rooms.iter_mut().find(|room| room.room_id == room_id) {
                Some(room) => room.placeholders.push(name),
                None => rooms.push(RoomChoice {
                    room_id,
                    room_name: &neighbour.title,
                    placeholders: vec![name],
                }),
            }
        }
        Self { rooms }
    }

    /// As the reference implementation writes it, which leaves out signs that mean something to browsers.
    fn written(&self) -> String {
        let text = serde_json::to_string(self).unwrap_or_default();
        let mut written = String::with_capacity(text.len());
        for sign in text.chars() {
            match sign {
                '<' => written.push_str(r"\u003c"),
                '>' => written.push_str(r"\u003e"),
                '&' => written.push_str(r"\u0026"),
                '=' => written.push_str(r"\u003d"),
                '\'' => written.push_str(r"\u0027"),
                '\u{2028}' => written.push_str(r"\u2028"),
                '\u{2029}' => written.push_str(r"\u2029"),
                _ => written.push(sign),
            }
        }
        written
    }
}

impl Sheet {
    pub(super) fn of_notice(notice: &Notice, neighbours: &[Neighbour]) -> Self {
        let (room, second) = match &notice.words {
            Words::Typed(words) => (None, words),
            Words::Of { room, name, .. } => (Some(*room), name),
        };
        let choice = Choice::of(neighbours).written();
        Self::written(&format!("{}\t{second}\t{choice}", notice.name)).and(&[
            room.is_some().into(),
            0,
            room.unwrap_or_default(),
        ])
    }

    pub(super) fn of_ticks(ticks: Ticks) -> Self {
        let ticks = [ticks.names, ticks.parts, ticks.drawings];
        Self::default().and(&ticks.map(i32::from))
    }

    pub(super) fn of_reference(reference: &Reference) -> Self {
        let there = Variable::Made(reference.of.item);
        let is_set = reference.of != SharedId::NONE;
        let there = is_set.then_some((reference.made.of, &there));
        Self {
            variables: Variable::list(&[there]),
            ..Self::written(&reference.made.name)
        }
        .and(&[reference.is_read_only.into()])
    }
}

/// The variables of other rooms there are to choose from, and the one that was chosen, though it may be one no more.
pub(super) fn choices(
    packet: &mut PacketWriter,
    reference: &Reference,
    neighbours: &[Neighbour],
) -> Result<(), WriteError> {
    let all = Neighbour::variables(neighbours);
    let is_chosen = |(_, offered): &(&Neighbour, &_)| is_it(offered, reference);
    let is_gone = reference.of != SharedId::NONE && !all.iter().any(is_chosen);

    packet.write_i32(1);
    packet.write_i32(SHARED);
    packet.write_i32(length(all.len() + usize::from(is_gone)));
    for (neighbour, offered) in all {
        packet.write_i32(neighbour.offer.room);
        packet.write_string(&neighbour.title)?;
        Listed::made(Described::offered(offered)).write(packet)?;
    }
    if is_gone {
        packet.write_i32(reference.of.room);
        packet.write_string(&reference.room_title)?;
        Listed::made(Described::referred_to(reference)).write(packet)?;
    }
    Ok(())
}

/// Whether a variable is the one that was chosen, whichever room it is of.
fn is_it(offered: &Offered, reference: &Reference) -> bool {
    offered.item == reference.of.item && offered.made.of == reference.made.of
}
