//! What a client is told of the games.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

const GAMES: Header = Header::new(222);
const NO_GAME: Header = Header::new(444);
const HUB: Header = Header::new(2246);
const ACHIEVEMENTS: Header = Header::new(2265);
const PLAYS_LEFT: Header = Header::new(2893);
const STANDING: Header = Header::new(3805);

/// As often as somebody likes, for a client.
pub(crate) const NO_LIMIT: i32 = -1;

fn numbers(header: Header, numbers: &[i32]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    for &number in numbers {
        packet.write_i32(number);
    }
    Packet::seal(packet)
}

/// Which games there are, which is none.
///
/// # Errors
///
/// None that can happen: this packet and the others are a few bytes long.
pub fn games() -> Result<Packet, WriteError> {
    numbers(GAMES, &[0])
}

/// Which achievements there are in games, which is none.
///
/// # Errors
///
/// See [`games`].
pub fn achievements() -> Result<Packet, WriteError> {
    numbers(ACHIEVEMENTS, &[0])
}

/// How often somebody can still play a game.
///
/// # Errors
///
/// See [`games`].
pub fn plays_left(game: i32, plays: i32) -> Result<Packet, WriteError> {
    numbers(PLAYS_LEFT, &[game, plays, 1])
}

/// That there is nothing wrong with a game.
///
/// # Errors
///
/// See [`games`].
pub fn in_order(game: i32) -> Result<Packet, WriteError> {
    numbers(STANDING, &[game, 0])
}

/// That there is no such game to join.
///
/// # Errors
///
/// See [`games`].
pub fn no_game() -> Result<Packet, WriteError> {
    numbers(NO_GAME, &[])
}

/// That nothing is wrong with the hub, that nobody is kept out of it, and that they play as often as they like.
///
/// # Errors
///
/// See [`games`].
pub fn hub() -> Result<Packet, WriteError> {
    numbers(HUB, &[0, 0, 0, NO_LIMIT])
}
