//! What clients are told to do with the view of whoever they belong to.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use crate::furniture::wired::{Guidance, Tint};
use crate::furniture::{FloorItem, ItemId};
use crate::walking::Unit;

const OPERATIONS: Header = Header::new(848);

/// What sort of thing the view goes to, or says something on it.
const FLOOR: i32 = 10;
const WALL: i32 = 20;
const SOMEBODY: i32 = 100;

/// What there is instead of a time where something never happens by itself.
const NEVER: i32 = -1;

/// Something or somebody the view goes to, or that says something on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Spot {
    /// What sort of thing it is, and which.
    pub(super) what: (i32, i32),
    /// Where it is, in thousandths of a square.
    at: [i32; 3],
}

/// Something to be done with the view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Operation {
    code: i32,
    numbers: Vec<i32>,
    text: Option<String>,
}

/// A bubble as clients are to show it.
#[derive(Debug, Clone)]
pub(super) struct Shown {
    /// The number they tell of it by.
    pub(super) id: i32,
    /// Who says it.
    pub(super) speaker: (i32, i32),
    /// After how many thousandths of a second it goes away.
    pub(super) closes_after: Option<u16>,
    /// After how many there is a button to go on with.
    pub(super) goes_on_after: Option<u16>,
    pub(super) is_gradual: bool,
    pub(super) is_right: bool,
    pub(super) text: String,
}

/// A place in thousandths: to the nearest, and up from half way.
fn thousandths(place: f64) -> i32 {
    let place = (place * 1_000.0 + 0.5).floor();
    format!("{place:.0}").parse().unwrap_or_default()
}

impl Spot {
    /// Something on the floor.
    pub(super) fn piece(item: &FloorItem) -> Self {
        let (x, y) = (item.position.x.into(), item.position.y.into());
        Self {
            what: (FLOOR, item.item.id.get()),
            at: [x, y, item.z].map(thousandths),
        }
    }

    /// Something on a wall. Clients know where that is.
    pub(super) const fn on_wall(id: ItemId) -> Self {
        Self {
            what: (WALL, id.get()),
            at: [0; 3],
        }
    }

    /// Somebody, be it a bot or a pet.
    pub(super) fn somebody(unit: &Unit) -> Self {
        let at = unit.position();
        Self {
            what: Self::who(unit.id()),
            at: [at.x.into(), at.y.into(), unit.height()].map(thousandths),
        }
    }

    /// Whoever goes by a number in the room.
    pub(super) const fn who(unit: i32) -> (i32, i32) {
        (SOMEBODY, unit)
    }

    /// Whether it is somebody, and by which number.
    pub(super) const fn unit((sort, id): (i32, i32)) -> Option<i32> {
        if sort == SOMEBODY { Some(id) } else { None }
    }
}

impl Operation {
    const fn new(code: i32, numbers: Vec<i32>) -> Self {
        Self {
            code,
            numbers,
            text: None,
        }
    }

    /// The view is taken hold of.
    pub(super) fn take(guidance: Guidance) -> Self {
        Self::new(76, guidance.numbers().to_vec())
    }

    /// It is given back in so many thousandths of a second, and everything that is shown on it may end.
    pub(super) fn give_back(time: u16, ends_all: bool) -> Self {
        Self::new(70, vec![time.into(), ends_all.into()])
    }

    pub(super) fn shake(time: u16, strength: u8) -> Self {
        Self::new(71, vec![time.into(), strength.into()])
    }

    pub(super) fn go_to(time: u16, easing: u8, to: Spot) -> Self {
        let [x, y, z] = to.at;
        let (sort, id) = to.what;
        Self::new(72, vec![time.into(), easing.into(), x, y, z, sort, id])
    }

    pub(super) fn follow(whom: Spot) -> Self {
        let (sort, id) = whom.what;
        Self::new(73, vec![sort, id])
    }

    pub(super) fn zoom(time: u16, size: u16) -> Self {
        Self::new(74, vec![time.into(), size.into()])
    }

    pub(super) fn tint(tint: Tint) -> Self {
        Self::new(75, tint.numbers().to_vec())
    }

    /// It gets dark, but for a spot that is on something or nowhere, or light again.
    pub(super) fn darken(numbers: [i32; 6], spot: Option<Spot>) -> Self {
        let (sort, id) = spot.map_or((0, NEVER), |spot| spot.what);
        Self::new(79, [&numbers[..], &[sort, id]].concat())
    }

    pub(super) fn speak(bubble: Shown) -> Self {
        let (sort, id) = bubble.speaker;
        let numbers = vec![
            sort,
            id,
            bubble.closes_after.map_or(0, i32::from),
            bubble.is_gradual.into(),
            bubble.goes_on_after.map_or(NEVER, i32::from),
            bubble.id,
            bubble.is_right.into(),
        ];
        Self {
            text: Some(bubble.text),
            ..Self::new(80, numbers)
        }
    }

    pub(super) fn silence((sort, id): (i32, i32)) -> Self {
        Self::new(86, vec![sort, id])
    }
}

/// Things that are done with somebody's view one after the other, in a room.
///
/// # Errors
///
/// [`WriteError`] when what is said is too long to send.
pub(super) fn operations(room: i32, operations: &[Operation]) -> Result<Packet, WriteError> {
    let count = |count: usize| i32::try_from(count).unwrap_or(i32::MAX);
    let mut packet = PacketWriter::with_capacity(OPERATIONS, 64);
    packet.write_i32(room);
    packet.write_i32(count(operations.len()));
    for operation in operations {
        packet.write_i32(operation.code);
        packet.write_i32(count(operation.numbers.len()));
        for &number in &operation.numbers {
            packet.write_i32(number);
        }
        if let Some(text) = &operation.text {
            packet.write_string(text)?;
        }
    }
    Packet::seal(packet)
}

#[cfg(test)]
mod tests {
    use super::thousandths;

    #[test]
    fn a_place_is_rounded_up_from_half_way() {
        assert_eq!(thousandths(1.25), 1_250);
        assert_eq!(thousandths(0.0005), 1);
        assert_eq!(thousandths(0.000_4), 0);
        assert_eq!(thousandths(-0.0005), 0);
    }
}
