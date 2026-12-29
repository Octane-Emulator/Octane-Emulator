//! What a client may ask in the creator tools about the variables of a room, and about what has them.

use polaris_game::{
    BoardWish, ByHand, CellQuery, Change, HolderQuery, ItemId, PieceWish, SetNumber, ToolWish,
    Upkeep,
};
use polaris_protocol::{Header, PacketReader, ReadError};

const NEW_KEY: Header = Header::new(2819);
const SET_KEPT: Header = Header::new(627);
const PAGE_HOLDERS: Header = Header::new(975);
const SHOW_KEPT: Header = Header::new(2035);
const CLEAR: Header = Header::new(2480);
const FOLLOW_BOARD: Header = Header::new(2833);
const SHOW_HOLDERS: Header = Header::new(2973);
const INSPECT: Header = Header::new(3661);
const CHANGE: Header = Header::new(3978);
const SHOW_AGAIN: Header = Header::new(9495);
const SHOW_ALL: Header = Header::new(10_024);
const SET: Header = Header::new(10_025);
const KEEP: Header = Header::new(10_026);
const SHIFT: Header = Header::new(10_027);
const PIECE: Header = Header::new(10_028);
const INSPECT_CELLS: Header = Header::new(10_034);
const SET_CELL: Header = Header::new(10_035);

/// How many bytes there are to a number, and to the length of a text.
const NUMBER: usize = 4;
const LENGTH: usize = 2;

/// How long the name of a variable can be that is there by itself: in bytes where its number is set, and in the client's
/// units where it is about a piece.
const LONGEST_NAME: usize = 64;
const NAME_AND_LENGTH: usize = LENGTH + LONGEST_NAME;

/// How many thousandths of a second it is to wait before it asks the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<u64> {
    Some(match header {
        INSPECT | SHOW_ALL => 50,
        SHIFT | PIECE | INSPECT_CELLS => 100,
        SET | KEEP | SET_KEPT | SET_CELL | CHANGE => 150,
        PAGE_HOLDERS | SHOW_KEPT | SHOW_HOLDERS => 250,
        CLEAR | NEW_KEY => 500,
        SHOW_AGAIN => 5_000,
        _ => return None,
    })
}

/// Reads what somebody wants. `None` is something else, or nothing that anybody could want.
pub(super) fn read(
    header: Header,
    body: &mut PacketReader<'_>,
) -> Result<Option<ToolWish>, ReadError> {
    Ok(Some(match header {
        SHOW_ALL => ToolWish::ShowAll,
        // If there is not enough of it they are only shown how all of it is.
        SET if body.remaining() < 4 * NUMBER => ToolWish::Set(None),
        SET => return Ok(number(body)?.map(|wish| ToolWish::Set(Some(Box::new(wish))))),
        KEEP if body.remaining() < 5 * NUMBER => ToolWish::Keep(None),
        KEEP => ToolWish::Keep(Some(ByHand {
            what: Upkeep::sent(body.read_i32()?),
            sort: body.read_i32()?,
            target: body.read_i32()?,
            variable: body.read_i32()?,
            number: body.read_i32()?,
        })),
        CLEAR => ToolWish::Clear(body.read_string()?.into_owned()),
        INSPECT => ToolWish::Inspect {
            sort: body.read_i32()?,
            number: body.read_i32()?,
        },
        CHANGE => ToolWish::Change(Box::new(Change {
            sort: body.read_i32()?,
            number: body.read_i32()?,
            variable: body.read_string()?.into_owned(),
            value: body.read_i32()?,
            action: body.read_i32()?,
        })),
        SHOW_HOLDERS => ToolWish::ShowHolders(body.read_string()?.into_owned()),
        PAGE_HOLDERS => ToolWish::PageHolders(HolderQuery {
            variable: body.read_string()?.into_owned(),
            page: body.read_i32()?,
            size: body.read_i32()?,
            order: body.read_i32()?,
            people: body.read_i32()?,
        }),
        SHOW_KEPT => {
            // What sort of thing it is, which is always somebody.
            body.read_i32()?;
            ToolWish::ShowKept(body.read_i32()?)
        }
        SET_KEPT => {
            body.read_i32()?;
            ToolWish::SetKept {
                holder: body.read_i32()?,
                variable: body.read_string()?.into_owned(),
                number: body.read_i32()?,
                action: body.read_i32()?,
            }
        }
        INSPECT_CELLS => {
            let [sort, owner, variable] = numbers(body)?;
            let [page, size] = numbers(body)?;
            ToolWish::InspectCells(CellQuery {
                sort,
                owner,
                variable,
                page,
                size,
            })
        }
        SET_CELL => return cell(body),
        PIECE => return piece(body),
        SHIFT => {
            let [unit, x, y, way] = numbers(body)?;
            let to = (x, y);
            ToolWish::Shift { unit, to, way }
        }
        SHOW_AGAIN => ToolWish::ShowAgain(ItemId::new(body.read_i32()?)),
        _ => return Ok(None),
    }))
}

/// Reads what a client wants with the boards beside variables. There is no pause to that, for it asks for each board there is
/// at once.
pub(super) fn read_board(
    header: Header,
    body: &mut PacketReader<'_>,
) -> Result<Option<BoardWish>, ReadError> {
    const MOST_PARTS: i32 = 2;
    const LONGEST: usize = 20;
    if header != FOLLOW_BOARD {
        return Ok(None);
    }
    let [board, revision] = numbers(body)?;
    let variable = body.read_string()?.into_owned();
    let count = body.read_i32()?;
    if !(0..=MOST_PARTS).contains(&count) || variable.encode_utf16().count() > LONGEST {
        return Ok(None);
    }
    let parts = (0..count).map(|_| body.read_i32());
    let parts = parts.collect::<Result<Vec<i32>, _>>()?;
    let is_hello = (board, revision, variable.as_str()) == (0, 0, "0");
    Ok(match (parts.is_empty(), is_hello) {
        (true, true) => Some(BoardWish::Hello),
        (true, false) => None,
        (false, _) => Some(BoardWish::Follow {
            board,
            revision,
            variable,
            parts,
        }),
    })
}

/// Reads which box somebody wants another key for programs in, and whether it is the one for reading.
pub(super) fn read_key(
    header: Header,
    body: &mut PacketReader<'_>,
) -> Result<Option<(ItemId, bool)>, ReadError> {
    if header != NEW_KEY {
        return Ok(None);
    }
    Ok(Some((ItemId::new(body.read_i32()?), body.read_bool()?)))
}

/// So many numbers, one after the other.
fn numbers<const COUNT: usize>(body: &mut PacketReader<'_>) -> Result<[i32; COUNT], ReadError> {
    let mut numbers = [0; COUNT];
    for number in &mut numbers {
        *number = body.read_i32()?;
    }
    Ok(numbers)
}

/// A number for a variable. After it there can be the name of one that is there by itself, and nothing else.
fn number(body: &mut PacketReader<'_>) -> Result<Option<SetNumber>, ReadError> {
    let [sort, target, variable, number] = numbers(body)?;
    let rest = body.remaining();
    let name = match rest {
        0 => String::new(),
        LENGTH..=NAME_AND_LENGTH => {
            let name = body.read_string()?.into_owned();
            if body.remaining() > 0 {
                return Ok(None);
            }
            name
        }
        _ => return Ok(None),
    };
    Ok(Some(SetNumber {
        sort,
        target,
        variable,
        number,
        name,
    }))
}

/// A number for a place in a table, which can be longer than any other and so is a text.
fn cell(body: &mut PacketReader<'_>) -> Result<Option<ToolWish>, ReadError> {
    let [sort, owner, variable] = numbers(body)?;
    let [place, column] = numbers(body)?;
    let number = body.read_string()?.trim_matches(|sign| sign <= ' ').parse();
    let [page, size] = numbers(body)?;
    let query = CellQuery {
        sort,
        owner,
        variable,
        page,
        size,
    };
    Ok(number.ok().map(|number| ToolWish::SetCell {
        query,
        cell: (place, column),
        number,
    }))
}

/// Something about a piece. Nothing is said of one that has a name nothing goes by.
fn piece(body: &mut PacketReader<'_>) -> Result<Option<ToolWish>, ReadError> {
    let [item, action] = numbers(body)?;
    let name = body.read_string()?.into_owned();
    let number = body.read_i32()?;
    let is_a_name = name.encode_utf16().count() <= LONGEST_NAME;
    Ok(is_a_name.then(|| {
        ToolWish::Piece(PieceWish {
            item: ItemId::new(item),
            action,
            name,
            number,
        })
    }))
}

#[cfg(test)]
mod tests {
    use polaris_protocol::PacketWriter;

    use super::*;

    /// What is read of a request with this in it.
    fn read(header: Header, write: impl FnOnce(&mut PacketWriter)) -> Option<ToolWish> {
        let mut packet = PacketWriter::new(header);
        write(&mut packet);
        let frame = packet.finish().unwrap_or_default();
        let mut body = PacketReader::new(frame.get(6..).unwrap_or_default());
        super::read(header, &mut body).ok().flatten()
    }

    fn numbers(packet: &mut PacketWriter, numbers: &[i32]) {
        for number in numbers {
            packet.write_i32(*number);
        }
    }

    #[test]
    fn a_number_comes_with_a_name_or_with_nothing() {
        let set = |more: &[u8]| {
            read(SET, |packet| {
                numbers(packet, &[3, 0, 0, 7]);
                packet.write_raw(more);
            })
        };
        let named = |name: &str| {
            let wish = SetNumber {
                sort: 3,
                target: 0,
                variable: 0,
                number: 7,
                name: name.to_owned(),
            };
            Some(ToolWish::Set(Some(Box::new(wish))))
        };
        assert_eq!(set(&[]), named(""));
        assert_eq!(set(&[0, 2, b'h', b'i']), named("hi"));
        assert_eq!(set(&[0, 0]), named(""));
        for odd in [&[0][..], &[0, 1, b'h', b'i'], &[0, 3, b'h', b'i'], &[0; 67]] {
            assert_eq!(set(odd), None, "{odd:?}");
        }
    }

    #[test]
    fn what_ends_too_early_still_has_them_shown_how_all_of_it_is() {
        let short = |header| read(header, |packet| numbers(packet, &[1, 2, 3]));
        assert_eq!(short(SET), Some(ToolWish::Set(None)));
        assert_eq!(short(KEEP), Some(ToolWish::Keep(None)));
        assert_eq!(short(INSPECT_CELLS), None);
        assert_eq!(short(SHIFT), None);
    }

    #[test]
    fn a_change_to_what_somebody_looks_at_says_which_and_how() {
        let change = |ends_early: bool| {
            read(CHANGE, |packet| {
                numbers(packet, &[1, 900]);
                assert_eq!(packet.write_string("-12"), Ok(()));
                numbers(packet, &[7]);
                if !ends_early {
                    numbers(packet, &[2]);
                }
            })
        };
        let whole = Change {
            sort: 1,
            number: 900,
            variable: "-12".to_owned(),
            value: 7,
            action: 2,
        };
        assert_eq!(change(false), Some(ToolWish::Change(Box::new(whole))));
        assert_eq!(change(true), None);
        assert_eq!(pause_after(CHANGE), Some(150));
    }

    #[test]
    fn a_number_in_a_table_can_be_longer_than_others() {
        let set = |text: &str| {
            let wish = read(SET_CELL, |packet| {
                numbers(packet, &[1, 0, 9, 4, 2]);
                assert_eq!(packet.write_string(text), Ok(()));
                numbers(packet, &[0, 25]);
            });
            match wish {
                Some(ToolWish::SetCell { cell, number, .. }) => Some((cell, number)),
                _ => None,
            }
        };
        assert_eq!(set(" -9000000000 "), Some(((4, 2), -9_000_000_000)));
        assert_eq!(set("+5"), Some(((4, 2), 5)));
        for odd in ["", "x", "1.5", "9223372036854775808"] {
            assert_eq!(set(odd), None, "{odd}");
        }
    }

    #[test]
    fn a_client_says_hello_to_the_boards_or_which_it_looks_at() {
        let ask = |board: i32, name: &str, parts: &[i32]| {
            let mut packet = PacketWriter::new(FOLLOW_BOARD);
            numbers(&mut packet, &[board, board]);
            assert_eq!(packet.write_string(name), Ok(()));
            packet.write_i32(i32::try_from(parts.len()).unwrap_or_default());
            numbers(&mut packet, parts);
            let frame = packet.finish().unwrap_or_default();
            let mut body = PacketReader::new(frame.get(6..).unwrap_or_default());
            read_board(FOLLOW_BOARD, &mut body).ok().flatten()
        };
        assert_eq!(ask(0, "0", &[]), Some(BoardWish::Hello));
        assert_eq!(ask(1, "0", &[]), None);
        assert!(ask(1, "user:12", &[0, 1]).is_some());
        assert_eq!(ask(1, "user:12", &[0, 1, 2]), None);
        assert_eq!(ask(1, &"1".repeat(21), &[0]), None);
    }

    #[test]
    fn a_name_that_is_too_long_is_no_name_of_a_piece() {
        let ask = |name: &str| {
            read(PIECE, |packet| {
                numbers(packet, &[9, 0]);
                assert_eq!(packet.write_string(name), Ok(()));
                packet.write_i32(0);
            })
        };
        assert!(ask(&"x".repeat(64)).is_some());
        assert!(ask(&"x".repeat(65)).is_none());
    }
}
