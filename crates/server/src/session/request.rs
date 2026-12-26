//! What a client may ask.

use polaris_game::Position;
use polaris_protocol::{Header, PacketReader, ReadError};

const PONG_ASKED: Header = Header::new(295);
const LEAVE_ROOM: Header = Header::new(105);
const USER_DATA: Header = Header::new(357);
const ROOM_DATA: Header = Header::new(2230);
const ROOM_FLOOR: Header = Header::new(2300);
const LOAD_ROOM: Header = Header::new(2312);
const LOG_IN: Header = Header::new(2419);
const DISCONNECT: Header = Header::new(2445);
const MACHINE: Header = Header::new(2490);
const LOOK: Header = Header::new(3301);
const WALK: Header = Header::new(3320);
/// What a client asks in place of [`ROOM_FLOOR`] for the first room it is shown.
const FIRST_FLOOR: Header = Header::new(3898);
const RELEASE: Header = Header::new(4000);

/// The packet a client answers a ping with. It is not a request: whoever sent the ping sees to it.
pub const PONG: Header = Header::new(2596);

/// What a client sends all at once when it goes to a room, right after everything it sends on
/// logging in. See [`GlobalLimit::Exempt`](polaris_net::GlobalLimit::Exempt).
pub const ENTRY_BURST: [Header; 4] = [LOAD_ROOM, FIRST_FLOOR, ROOM_FLOOR, ROOM_DATA];

/// How much of a machine's name is kept, which is as much as the client makes up.
const MACHINE_LENGTH: usize = 64;

/// Something a client asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// It says which release it is.
    Release(String),
    /// It says which machine it is on.
    Machine(String),
    /// Somebody wants to come in with this ticket.
    LogIn(String),
    /// It wants this number back, to see how long that takes.
    Echo(i32),
    /// It wants to hear who it is.
    WhoAmI,
    /// It wants to hear about a room.
    RoomData {
        /// Which room.
        room: i32,
        /// Whether it is going there, rather than only curious.
        entering: bool,
    },
    /// It wants to go to a room.
    LoadRoom {
        /// Which room.
        room: i32,
        /// What was typed at the door, if anything.
        password: String,
    },
    /// It has the room's walls up and wants to be in it.
    EnterRoom,
    /// Somebody clicked a square to walk there. `None` is no square that any floor has.
    Walk(Option<Position>),
    /// Somebody clicked a square to look at it.
    Look(Option<Position>),
    /// It is going back to the front of the hotel.
    LeaveRoom,
    /// It is going.
    Disconnect,
}

impl Request {
    /// Reads a request. `None` is one the hotel does not know, which a client sends a good many of.
    ///
    /// # Errors
    ///
    /// [`ReadError`] when it is one the hotel knows and there is less in it than there should be.
    pub fn read(header: Header, body: &[u8]) -> Result<Option<Self>, ReadError> {
        let mut body = PacketReader::new(body);
        Ok(Some(match header {
            RELEASE => Self::Release(body.read_string()?.into_owned()),
            MACHINE => {
                let machine = body.read_string()?;
                Self::Machine(machine.chars().take(MACHINE_LENGTH).collect())
            }
            // How long the client took to load, and a token to take up an earlier session with,
            // follow. The first is of no use and the second comes with taking up sessions.
            LOG_IN => Self::LogIn(body.read_string()?.into_owned()),
            PONG_ASKED => Self::Echo(body.read_i32()?),
            USER_DATA => Self::WhoAmI,
            ROOM_DATA => Self::RoomData {
                room: body.read_i32()?,
                // Two numbers: whether it is entering and whether it was sent there by somebody. All
                // but one way of filling them in mean the same.
                entering: !(body.read_i32()? == 0 && body.read_i32()? == 1),
            },
            // The square to come in on may follow, which is not a client's to say.
            LOAD_ROOM => Self::LoadRoom {
                room: body.read_i32()?,
                password: body.read_string_clamped().into_owned(),
            },
            FIRST_FLOOR | ROOM_FLOOR => Self::EnterRoom,
            WALK => Self::Walk(position(&mut body)?),
            LOOK => Self::Look(position(&mut body)?),
            LEAVE_ROOM => Self::LeaveRoom,
            DISCONNECT => Self::Disconnect,
            _ => return Ok(None),
        }))
    }
}

fn position(body: &mut PacketReader<'_>) -> Result<Option<Position>, ReadError> {
    let (x, y) = (body.read_i32()?, body.read_i32()?);
    Ok(u16::try_from(x)
        .ok()
        .zip(u16::try_from(y).ok())
        .map(|(x, y)| Position::new(x, y)))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use polaris_game::Position;
    use polaris_protocol::{Header, PacketWriter, frame};

    use super::Request;

    /// Reads a packet with this body, as a client would have sent it.
    fn read(header: u16, write: impl Fn(&mut PacketWriter)) -> Option<Request> {
        let mut packet = PacketWriter::new(Header::new(header));
        write(&mut packet);
        let bytes = packet.finish().unwrap();
        let (frame, _) = frame::decode(&bytes).unwrap().unwrap();
        Request::read(frame.header, frame.body).unwrap()
    }

    #[test]
    fn a_login_is_its_ticket() {
        let request = read(2419, |body| {
            body.write_string("a ticket").unwrap();
            body.write_i32(1234);
            body.write_string("").unwrap();
        });
        assert_eq!(request, Some(Request::LogIn("a ticket".to_owned())));
    }

    #[test]
    fn a_room_may_be_asked_for_with_and_without_a_password() {
        let with = read(2312, |body| {
            body.write_i32(5);
            body.write_string("open sesame").unwrap();
            body.write_i32(1);
            body.write_i32(1);
        });
        let without = read(2312, |body| body.write_i32(5));

        assert_eq!(
            with,
            Some(Request::LoadRoom {
                room: 5,
                password: "open sesame".to_owned()
            })
        );
        assert_eq!(
            without,
            Some(Request::LoadRoom {
                room: 5,
                password: String::new()
            })
        );
    }

    #[test]
    fn a_square_no_floor_has_is_no_square() {
        let walk = |x, y| {
            read(3320, |body| {
                body.write_i32(x);
                body.write_i32(y);
            })
        };
        assert_eq!(walk(3, 4), Some(Request::Walk(Some(Position::new(3, 4)))));
        assert_eq!(walk(-1, 4), Some(Request::Walk(None)));
        assert_eq!(walk(3, 70_000), Some(Request::Walk(None)));
    }

    #[test]
    fn only_a_client_sent_somewhere_without_entering_is_curious() {
        let ask = |first, second| {
            read(2230, |body| {
                body.write_i32(9);
                body.write_i32(first);
                body.write_i32(second);
            })
        };
        let answer = |entering| Some(Request::RoomData { room: 9, entering });
        assert_eq!(ask(0, 1), answer(false));
        assert_eq!(ask(1, 0), answer(true));
        assert_eq!(ask(0, 0), answer(true));
        assert_eq!(ask(1, 1), answer(true));
    }

    #[test]
    fn a_machine_has_no_more_name_than_a_client_makes_up() {
        let request = read(2490, |body| {
            body.write_string(&"é".repeat(100)).unwrap();
        });
        assert_eq!(request, Some(Request::Machine("é".repeat(64))));
    }

    #[test]
    fn what_the_hotel_does_not_know_is_nothing_and_what_is_cut_short_is_an_error() {
        assert_eq!(Request::read(Header::new(9999), b"anything"), Ok(None));
        assert!(Request::read(Header::new(3320), &[0, 0, 0, 1]).is_err());
    }
}
