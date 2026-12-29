//! What somebody can want with the variables of a room.

use super::HolderQuery;
use crate::furniture::ItemId;

/// Something somebody in the creator tools wants with the variables of a room, or with what has them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolWish {
    /// To see all variables, and what has them.
    ShowAll,
    /// To change the number of one. If it cannot be made out what they want they are only shown how all of it is.
    Set(Option<Box<SetNumber>>),
    /// To give one, or to take it. The same goes for that.
    Keep(Option<ByHand>),
    /// To take one from all that have it, by the client's name for it.
    Clear(String),
    /// To see what a piece, somebody or the room has.
    Inspect {
        /// What sort of thing it is, by the client's number.
        sort: i32,
        /// The number of the piece, or the one somebody goes by in the room.
        number: i32,
    },
    /// To change what a piece, somebody or the room has of one variable, and to see all it has then.
    Change(Box<Change>),
    /// To see what is in a table.
    InspectCells(CellQuery),
    /// To change a number in one.
    SetCell {
        /// Which table, and what to show of it afterwards.
        query: CellQuery,
        /// The place of the row, and the number of the column.
        cell: (i32, i32),
        /// The number.
        number: i64,
    },
    /// To know something about a piece that is there by itself, or to change it.
    Piece(PieceWish),
    /// To see all that have a variable, by the client's name for it.
    ShowHolders(String),
    /// The same page by page.
    PageHolders(HolderQuery),
    /// To see what somebody has for good, by the number people, pets and bots are told apart by.
    ShowKept(i32),
    /// To change some of that.
    SetKept {
        /// Whose it is.
        holder: i32,
        /// The client's name for the variable.
        variable: String,
        /// The number.
        number: i32,
        /// What is to be done: `0` sets the number, `1` gives them the variable, and `2` takes it.
        action: i32,
    },
    /// To have somebody be somewhere else, or face another way.
    Shift {
        /// The number they go by in the room.
        unit: i32,
        /// The column and the row.
        to: (i32, i32),
        /// The way they are to face, by the client's number.
        way: i32,
    },
    /// To have everybody shown again what is drawn of the variables beside a box.
    ShowAgain(ItemId),
}

impl ToolWish {
    /// The number the client has for looking at a piece of furniture.
    pub(crate) const A_PIECE: i32 = 0;
    /// The number by which it is stored that furniture has a variable.
    pub(crate) const KEPT_BY_PIECES: i32 = 1;
}

/// A number somebody types for a variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetNumber {
    /// What sort of thing has it, by the number it is stored by.
    pub sort: i32,
    /// Which.
    pub target: i32,
    /// The box that makes it, or zero if it is there by itself.
    pub variable: i32,
    /// The number.
    pub number: i32,
    /// What it is called if it is there by itself, or nothing.
    pub name: String,
}

/// Something somebody changes about the one thing they look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// What sort of thing it is, by the client's number.
    pub sort: i32,
    /// The number of the piece, or the one somebody goes by in the room.
    pub number: i32,
    /// The client's name for the variable.
    pub variable: String,
    /// The number it is to be.
    pub value: i32,
    /// What is to be done: `0` sets the number, `1` gives the variable, and `2` takes it.
    pub action: i32,
}

/// What somebody wants done with a variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Upkeep {
    /// To give it to something.
    Give,
    /// To take it from something.
    Take,
    /// To take it from everything.
    Clear,
}

impl Upkeep {
    /// What a client means by a number.
    #[must_use]
    pub const fn sent(number: i32) -> Self {
        match number {
            1 => Self::Take,
            2 => Self::Clear,
            _ => Self::Give,
        }
    }
}

/// A variable somebody gives or takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByHand {
    /// What is to be done.
    pub what: Upkeep,
    /// What sort of thing it is about, by the number it is stored by.
    pub sort: i32,
    /// Which.
    pub target: i32,
    /// The box that makes the variable.
    pub variable: i32,
    /// The number it is given with.
    pub number: i32,
}

/// A page of a table somebody wants to see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellQuery {
    /// What sort of thing has the table, by the number boxes for tables know it by.
    pub sort: i32,
    /// Which. Somebody can be meant by the number they go by in the room, or by their own.
    pub owner: i32,
    /// The box that makes the variable.
    pub variable: i32,
    /// Which page, counted from nothing.
    pub page: i32,
    /// How many places there are to be on it.
    pub size: i32,
}

/// Something about a piece that is there by itself, which somebody wants to know or to change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceWish {
    /// The piece.
    pub item: ItemId,
    /// `0` is to know it, and `1` to change it.
    pub action: i32,
    /// What it is called.
    pub name: String,
    /// What it is to be.
    pub number: i32,
}
