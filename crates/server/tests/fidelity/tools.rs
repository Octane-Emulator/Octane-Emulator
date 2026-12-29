//! What somebody does in the creator tools and what they are told, in the words of a recording. See `moves.rs`.

use std::fmt::Write as _;

use polaris_game::{
    BoardWish, ByHand, CellQuery, HolderQuery, ItemId, PieceWish, SetNumber, ToolWish, Upkeep,
    VisitId, WiredCommand,
};
use polaris_protocol::PacketReader;

/// What they are told by.
pub(crate) const HEADERS: [u16; 9] = [238, 289, 2425, 2933, 5103, 5108, 5111, 9461, 9462];

/// What they are told of boards by, whether they have just asked for something or not.
const BOARDS: [u16; 2] = [1494, 3979];

/// Whether a packet is of the tools or of the boards beside variables. All of those are told when somebody has just asked for
/// something in the tools, and at other times only what is of boards.
pub(crate) fn is_told(header: u16, is_in_tools: bool) -> bool {
    BOARDS.contains(&header) || (is_in_tools && HEADERS.contains(&header))
}

/// Something somebody wants, in the tools or with a board.
#[derive(Debug)]
pub(crate) enum Wish {
    Tool(ToolWish),
    Board(BoardWish),
}

impl Wish {
    /// What the room is told of it.
    pub(crate) fn of(self, visit: VisitId) -> WiredCommand {
        match self {
            Self::Tool(wish) => WiredCommand::Tool(visit, wish),
            Self::Board(wish) => WiredCommand::Board(visit, wish),
        }
    }
}

/// The room there is in these tests.
const ROOM: &str = "1";

fn number(word: &str) -> i32 {
    let word = if word == "room" { ROOM } else { word };
    word.parse().unwrap()
}

/// A text at the end of a line, without what stands around it there.
fn unquoted(words: &[&str]) -> String {
    let text = words.join(" ");
    let text = text.strip_prefix('\'').and_then(|t| t.strip_suffix('\''));
    text.unwrap().to_owned()
}

/// What somebody wants, and whether they mean somebody by the number they go by in the room.
pub(crate) fn wish(
    header: &str,
    words: &[&str],
    unit: impl Fn(i32) -> i32,
) -> (Option<Wish>, bool) {
    let given = |word: &str| match word.strip_prefix('u') {
        Some(who) => unit(who.parse().unwrap()),
        None => number(word),
    };
    let numbers = |count: usize| -> Vec<i32> { words[..count].iter().map(|w| given(w)).collect() };
    let text = |from: usize| words[from..].join(" ");
    if header == "2833" {
        return (Some(Wish::Board(board_wish(words))), false);
    }
    let wish = match header {
        "10024" => ToolWish::ShowAll,
        "10025" => {
            let [sort, target, variable, number] = numbers(4)[..] else {
                panic!("not enough: {words:?}");
            };
            let name = if words.len() > 4 {
                unquoted(&words[4..])
            } else {
                String::new()
            };
            ToolWish::Set(Some(Box::new(SetNumber {
                sort,
                target,
                variable,
                number,
                name,
            })))
        }
        "10026" => {
            let [action, sort, target, variable, number] = numbers(5)[..] else {
                panic!("not enough: {words:?}");
            };
            ToolWish::Keep(Some(ByHand {
                what: Upkeep::sent(action),
                sort,
                target,
                variable,
                number,
            }))
        }
        "2480" => ToolWish::Clear(text(0)),
        "3661" => ToolWish::Inspect {
            sort: number(words[0]),
            number: given(words[1]),
        },
        "2973" => ToolWish::ShowHolders(text(0)),
        "975" => {
            let [page, size, order, people] = numbers(4)[..] else {
                panic!("not enough: {words:?}");
            };
            ToolWish::PageHolders(HolderQuery {
                variable: text(4),
                page,
                size,
                order,
                people,
            })
        }
        "2035" => ToolWish::ShowKept(number(words[0])),
        "627" => {
            let [holder, number, action] = numbers(3)[..] else {
                panic!("not enough: {words:?}");
            };
            ToolWish::SetKept {
                holder,
                variable: text(3),
                number,
                action,
            }
        }
        "10034" | "10035" => match cells(header, words, numbers) {
            Some(wish) => wish,
            None => return (None, false),
        },
        "10028" => ToolWish::Piece(PieceWish {
            item: ItemId::new(number(words[0])),
            action: number(words[1]),
            number: number(words[2]),
            name: unquoted(&words[3..]),
        }),
        _ => panic!("nothing one can want: {header}"),
    };
    (
        Some(Wish::Tool(wish)),
        words
            .iter()
            .any(|word| word.starts_with('u') && word.len() == 2),
    )
}

/// What somebody wants with a table, if the number they have typed is any. `numbers` has so many of the words as numbers.
fn cells(header: &str, words: &[&str], numbers: impl Fn(usize) -> Vec<i32>) -> Option<ToolWish> {
    if header == "10034" {
        let [sort, owner, variable, page, size] = numbers(5)[..] else {
            panic!("not enough: {words:?}");
        };
        return Some(ToolWish::InspectCells(CellQuery {
            sort,
            owner,
            variable,
            page,
            size,
        }));
    }
    let [sort, owner, variable, place, column, page, size] = numbers(7)[..] else {
        panic!("not enough: {words:?}");
    };
    let number = unquoted(&words[7..]).trim().parse().ok()?;
    Some(ToolWish::SetCell {
        query: CellQuery {
            sort,
            owner,
            variable,
            page,
            size,
        },
        cell: (place, column),
        number,
    })
}

/// What somebody wants with the boards.
fn board_wish(words: &[&str]) -> BoardWish {
    let [board, revision, variable, parts @ ..] = words else {
        panic!("not enough: {words:?}");
    };
    if parts.is_empty() {
        return BoardWish::Hello;
    }
    BoardWish::Follow {
        board: number(board),
        revision: number(revision),
        variable: (*variable).to_owned(),
        parts: parts.iter().map(|part| number(part)).collect(),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

/// All that is left of a packet.
fn rest(body: &mut PacketReader<'_>) -> Vec<u8> {
    body.read_bytes(body.remaining()).unwrap().to_vec()
}

/// The number that stands for some bytes.
fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |digest, &byte| {
        (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn time(body: &mut PacketReader<'_>) -> String {
    let at = body.read_bytes(8).unwrap();
    let at = i64::from_be_bytes(at.try_into().unwrap());
    format!("{at}({})", body.read_string().unwrap())
}

/// What we have told with all variables there are only by what those come to, where the recording has no more.
///
/// The boxes that a piece was picked for are more here than there, for the emulator only knows of those that write it down
/// under one name.
///
/// Since then the emulator says more: what is there by itself of whatever somebody looks at. That is in none of these
/// recordings, and is left out here. A test of its own has the tools of the emulator as it is now.
pub(crate) fn as_told_there(mut ours: Vec<String>, theirs: &[String]) -> Vec<String> {
    const ALL: &str = "0 2704 tool 5103 ";
    const KEPT: &str = "0 2704 tool 2933 ";
    const INSPECTED: &str = "0 2704 tool 238 ";
    const ONE: &str = "0 2704 tool 238 0 ";
    for (ours, theirs) in ours.iter_mut().zip(theirs) {
        if ours.starts_with(INSPECTED) {
            let is_by_itself = |word: &&str| {
                let is_named = word.starts_with(['@', '~', '-']) && word.contains('=');
                !is_named
            };
            let words: Vec<&str> = ours.split(' ').filter(is_by_itself).collect();
            *ours = words.join(" ");
        }
        // Nor did it tell pets and bots from people, or say whose they are.
        for sort in ["2", "4"] {
            if let Some(rest) = ours.strip_prefix(&format!("{KEPT}{sort} ")) {
                let (face, _) = rest.rsplit_once(" of ").unwrap();
                let (who, _) = face.rsplit_once(' ').unwrap();
                let held = rest.split_once(" ; ");
                let held = held.map_or(String::new(), |(_, held)| format!(" ; {held}"));
                *ours = format!("{KEPT}1 {who} -{held}");
            }
        }
        if let (Some(hex), Some(there)) = (ours.strip_prefix(ALL), theirs.strip_prefix(ALL)) {
            let bytes: Vec<u8> = (0..hex.len())
                .step_by(2)
                .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
                .collect();
            *ours = if there.starts_with("all ") {
                format!("{ALL}all {hex}")
            } else {
                format!("{ALL}{} {:x}", bytes.len(), digest(&bytes))
            };
        } else if ours.starts_with(ONE)
            && let (Some((own, boxes)), Some((_, there))) =
                (ours.split_once(" |"), theirs.split_once(" |"))
        {
            let boxes: Vec<&str> = boxes.split(' ').collect();
            if there.split(' ').all(|id| boxes.contains(&id)) {
                *ours = format!("{own} |{there}");
            }
        }
    }
    ours
}

/// What somebody is told in a packet, `who` being the number the recording has for whoever goes by one in the room.
pub(crate) fn told(
    header: u16,
    body: &mut PacketReader<'_>,
    who: impl Fn(i32) -> i32,
    asks_by_unit: bool,
) -> String {
    let mut told = String::new();
    match header {
        5103 | 9462 => {
            assert_eq!(body.read_i32().unwrap().to_string(), ROOM);
            told = hex(&rest(body));
        }
        289 => told = body.read_i16().unwrap().to_string(),
        2425 => told = body.read_u8().unwrap().to_string(),
        5111 => {
            told = body.read_string().unwrap().into_owned();
            if asks_by_unit {
                let (before, after) = told.split_once("\"requestedOwnerId\":").unwrap();
                let (_, after) = after.split_once(',').unwrap();
                told = format!("{before}\"requestedOwnerId\":\"unit\",{after}");
            }
        }
        238 => {
            let sort = body.read_i32().unwrap();
            write!(told, "{sort}").unwrap();
            match sort {
                0 => write!(told, " {}", body.read_i32().unwrap()).unwrap(),
                1 => write!(told, " u{}", who(body.read_i32().unwrap())).unwrap(),
                _ => {}
            }
            for _ in 0..body.read_i32().unwrap() {
                let name = body.read_string().unwrap();
                write!(told, " {name}={}", body.read_i32().unwrap()).unwrap();
            }
            if sort == 0 {
                told.push_str(" |");
                for _ in 0..body.read_i32().unwrap() {
                    write!(told, " {}", body.read_i32().unwrap()).unwrap();
                }
            }
        }
        9461 => {
            told = body.read_string().unwrap().into_owned();
            for _ in 0..3 {
                write!(told, " {}", body.read_i32().unwrap()).unwrap();
            }
            for _ in 0..body.read_i32().unwrap() {
                let [sort, number] = [(); 2].map(|()| body.read_i32().unwrap());
                let number = if sort == 0 {
                    assert_eq!(number.to_string(), ROOM);
                    "room".to_owned()
                } else {
                    number.to_string()
                };
                let name = body.read_string().unwrap().into_owned();
                let value = body.read_i32().unwrap();
                let times = [(); 2].map(|()| time(body)).join(" ");
                write!(told, " ; {sort} {number} {name} {value} {times}").unwrap();
            }
            let [people, order] = [(); 2].map(|()| body.read_i32().unwrap());
            write!(told, " ; {people} {order}").unwrap();
        }
        3979 => {
            write!(told, "{}", rows(body)).unwrap();
        }
        2933 => {
            let [sort, holder] = [(); 2].map(|()| body.read_i32().unwrap());
            let [name, look] = [(); 2].map(|()| body.read_string().unwrap());
            let look = if look.is_empty() { "-" } else { "look" };
            write!(told, "{sort} {holder} '{name}' {look}").unwrap();
            if sort != 1 {
                let owner = body.read_i32().unwrap();
                let [name, look] = [(); 2].map(|()| body.read_string().unwrap());
                let look = if look.is_empty() { "-" } else { "look" };
                write!(told, " of {owner} '{name}' {look}").unwrap();
            }
            for _ in 0..body.read_i32().unwrap() {
                let name = body.read_string().unwrap().into_owned();
                let value = body.read_i32().unwrap();
                let times = [(); 2].map(|()| time(body)).join(" ");
                write!(told, " ; {name}={value} {times}").unwrap();
            }
        }
        _ => told = hex(&rest(body)),
    }
    told
}

/// Some rows of a board.
fn rows(body: &mut PacketReader<'_>) -> String {
    let number = |body: &mut PacketReader<'_>| body.read_i32().unwrap();
    let text = |body: &mut PacketReader<'_>| body.read_string().unwrap().into_owned();
    let mut told = format!("{} {} {}", number(body), number(body), text(body));
    write!(told, " {} {}", number(body), number(body)).unwrap();
    for _ in 0..number(body) {
        write!(
            told,
            " ; {} {} '{}'",
            number(body),
            number(body),
            text(body)
        )
        .unwrap();
        told.push_str(if text(body).is_empty() { " -" } else { " look" });
        write!(told, " '{}'", text(body)).unwrap();
        for _ in 0..2 {
            let at = body.read_bytes(8).unwrap();
            write!(told, " {}", i64::from_be_bytes(at.try_into().unwrap())).unwrap();
        }
        for _ in 0..2 {
            if body.read_u8().unwrap() == 1 {
                write!(told, " '{}'", text(body)).unwrap();
            } else {
                told.push_str(" -");
            }
        }
    }
    told
}
