//! What the badges of groups are made of.

use std::collections::BTreeMap;

use crate::shop::in_map_order;

/// How many parts a badge has at most.
const MOST_PARTS: usize = 5;

/// What a part of a badge is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PartKind {
    /// What everything else is on.
    Base,
    /// Something on it.
    Symbol,
    /// A colour for the parts of a badge.
    BaseColour,
    /// The first colour of a group.
    SymbolColour,
    /// The second colour of a group.
    BackgroundColour,
}

impl PartKind {
    /// The one that the database calls this.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "base" => Self::Base,
            "symbol" => Self::Symbol,
            "base_color" => Self::BaseColour,
            "symbol_color" => Self::SymbolColour,
            "background_color" => Self::BackgroundColour,
            _ => return None,
        })
    }
}

/// Something that a badge can be made of, or a colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// What it is.
    pub kind: PartKind,
    /// The number it is known by among those of its kind.
    pub id: i32,
    /// Its picture, or what the colour is.
    pub first: String,
    /// A picture that goes over that one.
    pub second: String,
}

/// Everything that badges can be made of.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Parts {
    known: BTreeMap<(PartKind, i32), Part>,
    /// Which there are, in the order in which they were read.
    order: Vec<(PartKind, i32)>,
}

impl FromIterator<Part> for Parts {
    fn from_iter<All: IntoIterator<Item = Part>>(parts: All) -> Self {
        let mut all = Self::default();
        for part in parts {
            let key = (part.kind, part.id);
            if all.known.insert(key, part).is_none() {
                all.order.push(key);
            }
        }
        all
    }
}

impl Parts {
    /// One of them.
    #[must_use]
    pub fn get(&self, kind: PartKind, id: i32) -> Option<&Part> {
        self.known.get(&(kind, id))
    }

    /// All of a kind, in the order in which the emulator goes through them.
    #[must_use]
    pub fn all(&self, kind: PartKind) -> Vec<&Part> {
        let ids = self.order.iter().filter(|(of, _)| *of == kind);
        let ids = in_map_order(ids.map(|&(_, id)| id).collect());
        ids.into_iter()
            .filter_map(|id| self.get(kind, id))
            .collect()
    }

    /// Whether a group may have these two colours.
    #[must_use]
    pub fn have_colours(&self, (first, second): (i32, i32)) -> bool {
        self.get(PartKind::SymbolColour, first).is_some()
            && self.get(PartKind::BackgroundColour, second).is_some()
    }

    /// Whether every part of a badge is one there is. Of a hotel that knows none that is not asked.
    #[must_use]
    pub fn make(&self, badge: &[Piece]) -> bool {
        if !self.known.keys().any(|&(kind, _)| kind == PartKind::Base) {
            return true;
        }
        badge.iter().enumerate().all(|(place, piece)| {
            let kind = if place == 0 {
                PartKind::Base
            } else {
                PartKind::Symbol
            };
            // No symbol at all, whatever its colour.
            if kind == PartKind::Symbol && piece.id == 0 {
                return true;
            }
            self.get(kind, piece.id)
                .is_some_and(|part| is_a_picture(&part.first))
                && self.get(PartKind::BaseColour, piece.colour).is_some()
        })
    }
}

/// Whether a code is that of a badge there can be: one of these bases, with these symbols on it.
#[must_use]
pub fn is_badge(code: &str, parts: &Parts) -> bool {
    let (codes, rest) = code.as_bytes().as_chunks::<7>();
    if !rest.is_empty() || !(1..=MOST_PARTS).contains(&codes.len()) {
        return false;
    }
    let mut pieces = Vec::with_capacity(codes.len());
    let mut are_in_place = true;
    for (at, [letter, digits @ ..]) in codes.iter().enumerate() {
        let right = if at == 0 { b'b' } else { b's' };
        are_in_place &= letter.eq_ignore_ascii_case(&right);
        if !letter.is_ascii_alphabetic() || !digits.iter().all(u8::is_ascii_digit) {
            return false;
        }
        let number = digits.iter().fold(0_i32, |number, digit| {
            let digit = i32::from(digit.saturating_sub(b'0'));
            number.saturating_mul(10).saturating_add(digit)
        });
        pieces.push(Piece {
            id: number.div_euclid(1000),
            colour: number.div_euclid(10).rem_euclid(100),
            place: number.rem_euclid(10),
        });
    }
    // A hotel that knows no parts cannot say which there are.
    let knows_any = parts.known.keys().any(|&(kind, _)| kind == PartKind::Base);
    (are_in_place || !knows_any) && parts.make(&pieces)
}

/// Whether something is the name of a picture, and leads nowhere else.
fn is_a_picture(name: &str) -> bool {
    picture_name(name).is_some()
}

/// The name of a picture without its ending, unless it leads somewhere else.
pub(crate) fn picture_name(name: &str) -> Option<&str> {
    let name = name.trim();
    let end = name.len().saturating_sub(4);
    let name = match (name.get(..end), name.get(end..)) {
        (Some(start), Some(end))
            if end.eq_ignore_ascii_case(".png") || end.eq_ignore_ascii_case(".gif") =>
        {
            start
        }
        _ => name,
    };
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-');
    ((1..=64).contains(&name.len()) && name.chars().all(is_plain)).then_some(name)
}

/// One part of a badge, as somebody has put it together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    /// Which base or symbol.
    pub id: i32,
    /// In which colour.
    pub colour: i32,
    /// In which of nine places.
    pub place: i32,
}

/// What a client has put together, if it can be a badge: a base, and up to four symbols on it.
#[must_use]
pub fn pieces(numbers: &[i32]) -> Option<Vec<Piece>> {
    let (pieces, rest) = numbers.as_chunks::<3>();
    let can_be = rest.is_empty() && (1..=MOST_PARTS).contains(&pieces.len());
    let pieces = pieces.iter().map(|&[id, colour, place]| {
        let is_one =
            (0..=999).contains(&id) && (0..=99).contains(&colour) && (0..=8).contains(&place);
        is_one.then_some(Piece { id, colour, place })
    });
    can_be.then(|| pieces.collect()).flatten()
}

/// The code of a badge.
#[must_use]
pub fn code(pieces: &[Piece]) -> String {
    use std::fmt::Write;

    let mut code = String::with_capacity(pieces.len().saturating_mul(7));
    for (place, piece) in pieces.iter().enumerate() {
        let letter = if place == 0 { 'b' } else { 's' };
        // Nothing can go wrong when writing to a text.
        let _ = write!(
            code,
            "{letter}{:03}{:02}{}",
            piece.id, piece.colour, piece.place
        );
    }
    code
}

/// What the code of a badge is made of, for the window in which it is put together. Older codes have
/// a digit less for each part, and a third letter for symbols from 100 on.
#[must_use]
pub fn taken_apart(code: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut rest = code;
    while let Some(letter) = rest.chars().next() {
        let after = rest.get(letter.len_utf8()..).unwrap_or_default();
        let digits = after.bytes().take(6).take_while(u8::is_ascii_digit).count();
        if !matches!(letter, 'b' | 's' | 't') || digits < 4 {
            rest = after;
            continue;
        }
        let part = |from: usize, to: usize| {
            let digits = after.get(from..to.min(digits)).unwrap_or_default();
            digits.parse().unwrap_or(0)
        };
        // With less it has two for what it is, and with four none for its place.
        let start = if digits < 6 { 2 } else { 3 };
        let id: i32 = part(0, start);
        pieces.push(Piece {
            id: if letter == 't' {
                id.saturating_add(100)
            } else {
                id
            },
            colour: part(start, start.saturating_add(2)),
            place: part(start.saturating_add(2), start.saturating_add(3)),
        });
        if pieces.len() == MOST_PARTS {
            break;
        }
        rest = after.get(digits..).unwrap_or_default();
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(id: i32, colour: i32, place: i32) -> Piece {
        Piece { id, colour, place }
    }

    #[test]
    #[expect(clippy::unwrap_used, reason = "there is no badge otherwise")]
    fn a_badge_is_a_base_with_symbols_on_it() {
        let badge = pieces(&[1, 2, 0, 120, 13, 8]).unwrap();
        assert_eq!(code(&badge), "b001020s120138");
        assert_eq!(taken_apart("b001020s120138"), badge);
        assert_eq!(pieces(&[]), None);
        assert_eq!(pieces(&[1, 2]), None);
        assert_eq!(pieces(&[1; 18]), None);
        assert_eq!(pieces(&[1000, 1, 1]), None);
        assert_eq!(pieces(&[1, 100, 1]), None);
        assert_eq!(pieces(&[1, 1, 9]), None);
    }

    #[test]
    fn an_older_badge_is_taken_apart_as_well() {
        let old = taken_apart("b01024s05133t07012");
        assert_eq!(old, [piece(1, 2, 4), piece(5, 13, 3), piece(107, 1, 2)]);
        let placeless = taken_apart("b0503Xs09114");
        assert_eq!(placeless, [piece(5, 3, 0), piece(9, 11, 4)]);
    }

    #[test]
    fn a_code_is_a_badge_if_it_is_made_of_what_there_is() {
        let part = |kind, id| Part {
            kind,
            id,
            first: "a_part.gif".to_owned(),
            second: String::new(),
        };
        let parts: Parts = [
            part(PartKind::Base, 1),
            part(PartKind::Symbol, 100),
            part(PartKind::BaseColour, 2),
        ]
        .into_iter()
        .collect();
        for code in ["b001020", "B001029s100028", "b001020s000990"] {
            assert!(is_badge(code, &parts), "{code}");
        }
        for code in [
            "",
            "b00102",
            "s100020",
            "b001020b001020",
            "b001020s001020",
            "b001030",
            "b001020../../x",
        ] {
            assert!(!is_badge(code, &parts), "{code}");
        }
        assert!(is_badge("x999999", &Parts::default()));
        assert!(!is_badge("..99999", &Parts::default()));
    }

    #[test]
    fn every_part_has_to_be_there_unless_none_is_known() {
        let part = |kind, id, first: &str| Part {
            kind,
            id,
            first: first.to_owned(),
            second: String::new(),
        };
        let parts: Parts = [
            part(PartKind::Base, 1, "base_1.gif"),
            part(PartKind::Base, 2, "../secret"),
            part(PartKind::Symbol, 1, "symbol_1.PNG"),
            part(PartKind::BaseColour, 1, "ffffff"),
        ]
        .into_iter()
        .collect();
        assert!(parts.make(&[piece(1, 1, 0), piece(1, 1, 4), piece(0, 50, 0)]));
        assert!(!parts.make(&[piece(2, 1, 0)]));
        assert!(!parts.make(&[piece(1, 2, 0)]));
        assert!(!parts.make(&[piece(1, 1, 0), piece(2, 1, 0)]));
        assert!(Parts::default().make(&[piece(9, 9, 0)]));
    }
}
