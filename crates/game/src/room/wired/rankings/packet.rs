//! What clients are told of the boards of a room.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{NONE, Panel, Row};
use crate::furniture::wired::{Head, Holder, Leaderboard, Variable, order_number};

const BOARDS: Header = Header::new(1494);
const ROWS: Header = Header::new(3979);

fn length(length: usize) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}

/// All the boards there are. A client shows none any more that is not among them.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send at once, which no four boards are.
pub(super) fn boards(panels: &[Panel]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BOARDS);
    packet.write_i32(length(panels.len()));
    for (number, panel) in (1..).zip(panels) {
        let board = &panel.board;
        packet.write_i32(number);
        packet.write_i32(panel.revision);
        packet.write_string(&board.title)?;
        packet.write_string(&board.line)?;
        for number in [
            board.tile.0,
            board.tile.1,
            board.offset,
            board.altitude,
            order_number(board.order),
        ] {
            packet.write_i32(number);
        }
        packet.write_i32(length(board.columns.len()));
        for column in &board.columns {
            packet.write_i32(column.head.number());
            packet.write_string(&column.name)?;
            packet.write_i32(column.width);
        }
        packet.write_i32(length(panel.choices.len()));
        let name = |id| Variable::Made(id).on_the_wire(Holder::User);
        for (id, called) in &panel.choices {
            packet.write_string(&name(*id))?;
            packet.write_string(called)?;
        }
        let first = panel.choices.first().map(|(id, _)| name(*id));
        packet.write_string(first.as_deref().unwrap_or(NONE))?;
        packet.write_i32(board.page_size);
    }
    Packet::seal(packet)
}

/// Which rows they are, and of what.
#[derive(Debug, Clone, Copy)]
pub(super) struct Shown<'a> {
    pub(super) number: usize,
    pub(super) revision: i32,
    pub(super) variable: &'a str,
    pub(super) part: usize,
    pub(super) all: usize,
}

/// Some rows of a board.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send at once, which so few rows are not.
pub(super) fn rows(
    shown: Shown<'_>,
    board: &Leaderboard,
    rows: &[Row],
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ROWS);
    packet.write_i32(length(shown.number));
    packet.write_i32(shown.revision);
    packet.write_string(shown.variable)?;
    packet.write_i32(length(shown.part));
    packet.write_i32(length(shown.all));
    packet.write_i32(length(rows.len()));
    // When somebody got it is only said where there is a column for that.
    let time = |head: Head, seconds: i32| {
        let is_told = board.has(head);
        if is_told {
            i64::from(seconds) * 1_000
        } else {
            0
        }
    };
    for row in rows {
        packet.write_i32(length(row.place));
        packet.write_i32(row.user);
        packet.write_string(&row.name)?;
        packet.write_string(&row.figure)?;
        let number = row.held.number.map(|number| number.to_string());
        packet.write_string(&number.unwrap_or_default())?;
        packet.write_raw(&time(Head::Got, row.held.since).to_be_bytes());
        packet.write_raw(&time(Head::Changed, row.held.changed).to_be_bytes());
        let level = row.level.map(|level| level.to_string());
        for more in [&level, &row.caption] {
            packet.write_bool(more.is_some());
            if let Some(more) = more {
                packet.write_string(more)?;
            }
        }
    }
    Packet::seal(packet)
}
