//! What clients are told in the creator tools and of boards beside variables, in words.

use octane_protocol::PacketReader;

/// The packets that are read here.
pub(super) const HEADERS: [u16; 11] =
    [59, 238, 289, 1494, 2425, 2933, 3979, 5108, 5111, 9461, 9462];

fn number(body: &mut PacketReader<'_>) -> i32 {
    body.read_i32().unwrap()
}

fn text(body: &mut PacketReader<'_>) -> String {
    body.read_string().unwrap().into_owned()
}

/// When something was, in seconds. The same follows as people read it.
fn time(body: &mut PacketReader<'_>) -> i64 {
    let at = body.read_bytes(8).unwrap();
    let at = i64::from_be_bytes(at.try_into().unwrap());
    text(body);
    at.div_euclid(1_000)
}

pub(super) fn in_words(header: u16, body: &mut PacketReader<'_>) -> String {
    match header {
        238 => {
            let sort = number(body);
            let what = match sort {
                0 => format!("piece {}", number(body)),
                1 => format!("unit {}", number(body)),
                _ => "the room".to_owned(),
            };
            let values = (0..number(body)).map(|_| format!(" {}={}", text(body), number(body)));
            let values: String = values.collect();
            let boxes = if sort == 0 { number(body) } else { 0 };
            let boxes: Vec<i32> = (0..boxes).map(|_| number(body)).collect();
            format!("{what} has{values}, picked for {boxes:?}")
        }
        59 => {
            let (id, reads) = (number(body), body.read_bool().unwrap());
            format!("box {id} has {} for reading: {reads}", text(body))
        }
        289 => format!("menu error {}", body.read_i16().unwrap()),
        1494 => {
            let boards = (0..number(body)).map(|_| board(body));
            format!("boards:{}", boards.collect::<String>())
        }
        2425 => format!("changed for good: {}", body.read_bool().unwrap()),
        2933 => {
            let [sort, holder] = [(); 2].map(|()| number(body));
            let [name, look] = [(); 2].map(|()| text(body));
            let owner = if sort == 1 {
                String::new()
            } else {
                let owner = number(body);
                let [name, look] = [(); 2].map(|()| text(body));
                format!(" of {owner} '{name}' '{look}'")
            };
            let held = (0..number(body)).map(|_| {
                let (name, value) = (text(body), number(body));
                format!(" {name}={value} at {},{}", time(body), time(body))
            });
            let held: String = held.collect();
            format!("{holder} '{name}' '{look}'{owner} has for good{held}")
        }
        3979 => rows(body),
        5108 => {
            let mut told = Vec::new();
            told.push(number(body).to_string());
            told.push(text(body));
            told.push(number(body).to_string());
            told.push(body.read_bool().unwrap().to_string());
            told.push(body.read_bool().unwrap().to_string());
            format!("piece: {}", told.join(" "))
        }
        5111 => format!("cells {}", text(body)),
        9461 => {
            let name = text(body);
            let [all, page, size] = [(); 3].map(|()| number(body));
            let holders = (0..number(body)).map(|_| {
                let [_, id] = [(); 2].map(|()| number(body));
                let (called, value) = (text(body), number(body));
                time(body);
                time(body);
                format!(" {id} {called}={value}")
            });
            let holders: String = holders.collect();
            format!("page {page} of {name} by {size}, {all} in all:{holders}")
        }
        _ => {
            let rest = body.peek_rest();
            let (_, last) = rest.split_last_chunk::<8>().unwrap();
            let number = |at: usize| i32::from_be_bytes(last[at..at + 4].try_into().unwrap());
            format!("the last of its holders: {}={}", number(0), number(4))
        }
    }
}

/// A board: its number and its sense, what stands on it, and what it can go by.
fn board(body: &mut PacketReader<'_>) -> String {
    let (place, revision) = (number(body), number(body));
    let (title, _) = (text(body), text(body));
    let [x, y, _, _, order] = [(); 5].map(|()| number(body));
    let columns = (0..number(body)).map(|_| {
        number(body);
        let name = text(body);
        number(body);
        name
    });
    let columns: Vec<String> = columns.collect();
    let choices = (0..number(body)).map(|_| format!("{}={}", text(body), text(body)));
    let choices: Vec<String> = choices.collect();
    let (first, _) = (text(body), number(body));
    format!(" {place}/{revision} '{title}' at {x},{y} by {order} {columns:?} {choices:?} {first};")
}

fn rows(body: &mut PacketReader<'_>) -> String {
    let (place, revision, name) = (number(body), number(body), text(body));
    let (part, all) = (number(body), number(body));
    let rows = (0..number(body)).map(|_| {
        let (rank, user) = (number(body), number(body));
        let (called, look, value) = (text(body), text(body), text(body));
        body.read_bytes(16).unwrap();
        let more = [(); 2].map(|()| body.read_bool().unwrap().then(|| text(body)));
        let more: Vec<String> = more.into_iter().flatten().collect();
        let more = if more.is_empty() {
            String::new()
        } else {
            format!("/{}", more.join("/"))
        };
        format!(" {rank}. {user} {called} '{look}' {value}{more};")
    });
    let rows: String = rows.collect();
    format!("rows of {place}/{revision} {name}, part {part} of {all}:{rows}")
}
