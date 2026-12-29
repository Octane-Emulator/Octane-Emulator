//! What boxes want that no room can see to by itself.

use polaris_protocol::Packet;

use crate::floor::{Direction, Position};
use crate::furniture::wired::Advert;
use crate::furniture::{Item, ItemId};
use crate::room::visitor::VisitId;

/// Something a box wants of the hotel.
#[derive(Debug, Clone, PartialEq)]
pub enum Provision {
    /// Copies of an article are to be made for whoever owns the room, and put there. It is answered with
    /// [`WiredCommand::PutOut`](crate::WiredCommand::PutOut), be it with none.
    Make(Stock),
    /// This is out of the room, and back with its owner, whoever that is.
    Return(Box<Item>),
    /// Users are to get copies of an article, or to lose what they have of it.
    Endow(Bequest),
    /// Everybody in the room is to see this video, or none any more.
    Broadcast(Option<String>),
    /// The room is to be advertised with this, unless it is with something already.
    Advertise(Advert),
    /// People are to go to another room. It is answered with [`WiredCommand::SendOff`](crate::WiredCommand::SendOff)
    /// for each that may.
    SendOff(Dispatch),
}

/// What is to be made, and where it is to be put.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stock {
    /// Of which article.
    pub article: i32,
    /// How many copies at most.
    pub amount: u8,
    /// The square.
    pub square: Position,
    /// The way they face.
    pub facing: Direction,
}

/// What users get or lose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bequest {
    /// Who.
    pub users: Vec<i32>,
    /// Of which article.
    pub article: i32,
    /// How many copies, or how many at most if they lose them.
    pub amount: u8,
    /// Whether they lose them.
    pub is_taken: bool,
}

/// Who is to go to another room, and to which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dispatch {
    /// They.
    pub visits: Vec<VisitId>,
    /// The teleporter by which they go: to where the other one of its pair stands.
    pub by: Option<ItemId>,
    /// Where they go otherwise.
    pub or_to: Option<OtherRoom>,
}

/// A room to go to that is known by its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OtherRoom {
    /// Its number.
    pub room: i32,
    /// Whether it is what furniture leads to that links rooms.
    pub is_by_link: bool,
}

/// How somebody goes who may.
#[derive(Debug, Clone)]
pub enum Exit {
    /// To this teleporter, which is in the same room.
    Here(ItemId),
    /// To another room. Their client goes there once it is told this.
    Away(Packet),
}
