//! The forms of boards beside variables.

use polaris_protocol::{PacketWriter, WriteError};

use super::{Sheet, length};
use crate::furniture::wired::leaderboard::Leaderboard;
use crate::furniture::wired::setup::Setup;
use crate::furniture::wired::shared::Offers;
use crate::furniture::wired::variable::{Holder, Maker, Trimmings, Variable, setups_beside};
use crate::furniture::{Arrangement, ItemId};

/// The number of the part that lists what can be ranked.
const RANKED: i32 = 8;

/// How many variables are listed at most.
const MOST: usize = 50;

/// A variable that lies with a board, which it can rank people by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ranked {
    /// The box that makes it.
    pub id: ItemId,
    /// What it is called.
    pub name: String,
    /// Whether it is remembered for good.
    pub is_kept: bool,
    /// Whether it is a number.
    pub has_number: bool,
    /// Whether it gets people to levels.
    pub has_levels: bool,
}

/// What there is around a board that is said on its form.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RankedHere {
    /// Which of the boards that are shown it is, counted from one, or zero if it is not shown.
    pub number: i32,
    /// The variables that lie with it, from the floor up.
    pub variables: Vec<Ranked>,
}

/// The variable of a box that a board can rank people by: one that people have and that is no table, be it another room's.
pub(crate) fn rankable(setup: &Setup) -> Option<&Maker> {
    let made = match setup {
        Setup::Maker(made) => made,
        Setup::Reference(reference) => &reference.made,
        _ => return None,
    };
    (made.of == Holder::User && made.table.is_none()).then_some(made)
}

impl RankedHere {
    /// What lies with a box, `number` being that of the board and `setup` what any box in the room is set to.
    #[must_use]
    pub fn beside<'a>(
        (id, number): (ItemId, i32),
        arrangement: &Arrangement,
        offers: &'a Offers,
        setup: impl Fn(ItemId) -> Option<&'a Setup>,
    ) -> Self {
        let lies = arrangement.floor_item(id);
        let beside = lies.map(|lies| setups_beside(lies, arrangement, &setup));
        let variables = beside.unwrap_or_default().into_iter();
        let variables = variables.filter_map(|(id, beside)| {
            let made = rankable(beside)?;
            let lies = arrangement.floor_item(id)?;
            let trimmings = Trimmings::beside(lies, arrangement, offers, &setup);
            Some(Ranked {
                id,
                name: made.name.clone(),
                is_kept: made.lasts.is_kept(),
                has_number: made.has_value,
                has_levels: trimmings.standing(0).is_some(),
            })
        });
        Self {
            number,
            variables: variables.collect(),
        }
    }
}

impl Sheet {
    pub(super) fn of_leaderboard(board: &Leaderboard) -> Self {
        Self {
            variables: board.variables(),
            ..Self::written(&board.text())
        }
        .and(&board.numbers())
    }
}

/// The variables a board on some square can rank people by.
pub(super) fn ranked(
    packet: &mut PacketWriter,
    here: &RankedHere,
    (x, y): (i32, i32),
) -> Result<(), WriteError> {
    let shown = here.variables.len().min(MOST);
    packet.write_i32(1);
    packet.write_i32(RANKED);
    packet.write_i32(here.number);
    packet.write_i32(x);
    packet.write_i32(y);
    packet.write_i32(length(here.variables.len()));
    packet.write_i32(length(shown));
    for variable in here.variables.iter().take(shown) {
        packet.write_string(&Variable::Made(variable.id).on_the_wire(Holder::User))?;
        packet.write_string(&variable.name)?;
        packet.write_bool(variable.is_kept);
        packet.write_bool(variable.has_number);
        packet.write_i32(variable.has_levels.into());
    }
    Ok(())
}
