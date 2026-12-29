//! All boxes of a room drawn up, for them to be built again in another.
//!
//! In a room everything has a number, which means nothing anywhere else. On a blueprint a box goes by its place among the
//! boxes there, and any other piece by what it is and where it lies. Whatever says of a box more than its form does, such as
//! what it has counted or remembers, is not on it: it is what somebody would fill in to have one just like it.

use super::form::Form;
use super::kind::{BoxKind, Family};

/// What stands before the number of a box where a variable is named in a text, and where it is one of those on a blueprint.
const MADE: &str = "custom:";
const DRAWN: &str = "custom:#";

/// What can stand before the number of the box that makes a variable where one is chosen.
const SORTS: [&str; 5] = [MADE, "user:", "furni:", "room:", "ctx:"];

/// What stands there where there is none, or none that anybody can tell.
const NONE: &str = "n";

/// How many digits the number of a box has at most, and its place on a blueprint.
const NUMBER: usize = 10;
const PLACE: usize = 4;

/// All boxes of a room but those with keys, for they are nobody else's business.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Blueprint {
    /// The square that all others are counted from: the least row and the least column with a box on it.
    pub corner: (i32, i32),
    /// The boxes, stack by stack, each from the floor up.
    pub boxes: Vec<DrawnBox>,
    /// What else was picked for them. What cannot be made out is not there.
    pub pieces: Vec<Option<DrawnPiece>>,
}

/// A box on a blueprint.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DrawnBox {
    /// What the hotel calls that piece of furniture.
    pub name: String,
    /// What clients call its [family](Family::title).
    pub family: String,
    /// How far it is from the corner.
    pub offset: (i32, i32),
    /// The way it faces.
    pub rotation: i32,
    /// Whether nobody has set it.
    pub is_fresh: bool,
    /// The form that sets another like this, without what is picked on it. Variables of other boxes are named by the place
    /// of those here. It is nothing if it is none that anybody could fill in.
    pub form: Option<Form>,
    /// What is picked on it.
    pub picks: Vec<Pick>,
    /// The second lot of that.
    pub second_picks: Vec<Pick>,
}

/// Another piece of furniture on a blueprint.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DrawnPiece {
    /// What the hotel calls it.
    pub name: String,
    /// How far it is from the corner.
    pub offset: (i32, i32),
    /// How many others of the same name lie on that square and further down.
    pub below: usize,
}

/// Something that is picked for a box, by its place on the blueprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// One of the boxes.
    Box(usize),
    /// One of the other pieces.
    Piece(usize),
}

impl Blueprint {
    /// How many boxes there can be on one.
    pub const MOST_BOXES: usize = 300;
    /// How many other pieces.
    pub const MOST_PIECES: usize = 1_000;
}

impl Family {
    /// What clients call it.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Trigger => "TRIGGER",
            Self::Effect => "ACTION",
            Self::Condition => "CONDITION",
            Self::Extra => "ADDON",
            Self::Selector => "SELECTOR",
            Self::Maker => "VARIABLE",
        }
    }

    /// When a box of it is set among all that are built at once. Those that others go by come first.
    pub(crate) const fn turn(self) -> u8 {
        match self {
            Self::Maker => 0,
            Self::Extra => 1,
            Self::Selector => 2,
            Self::Trigger => 3,
            Self::Condition => 4,
            Self::Effect => 5,
        }
    }
}

impl Form {
    /// Everything that is typed on it, in whichever way it is worded.
    fn texts(&mut self) -> [&mut String; 15] {
        [
            &mut self.text,
            &mut self.keyword,
            &mut self.message,
            &mut self.farewell,
            &mut self.captions,
            &mut self.notice,
            &mut self.line,
            &mut self.praise,
            &mut self.board,
            &mut self.tag,
            &mut self.hush,
            &mut self.label,
            &mut self.script,
            &mut self.advert.title,
            &mut self.advert.text,
        ]
    }

    /// Names the variables of boxes by the place these have on a blueprint. Those of others are none, but for the ones of
    /// other rooms.
    pub(crate) fn draw(&mut self, place: impl Fn(i32) -> Option<usize>) {
        for text in self.texts() {
            *text = renamed(text, MADE, NUMBER, |number| {
                let place = number.parse().ok().and_then(&place);
                place.map_or_else(|| format!("{MADE}0"), |place| format!("{DRAWN}{place}"))
            });
        }
        for variable in &mut self.variables {
            if variable.is_empty() {
                NONE.clone_into(variable);
                continue;
            }
            let (sort, number) = parted(variable);
            if !is_number(number, NUMBER) {
                continue;
            }
            match number.parse().ok().and_then(&place) {
                Some(place) => *variable = format!("{sort}#{place}"),
                None if sort.is_empty() || sort == MADE => NONE.clone_into(variable),
                None => {}
            }
        }
    }

    /// Whether what is typed on it can be short enough for a box of some kind once those on the blueprint have numbers.
    pub(crate) fn can_fit(&self, kind: BoxKind) -> bool {
        let mut shortest = Self {
            text: self.text.clone(),
            ..Self::default()
        };
        // No number is shorter than that of none.
        shortest.build(|_| None);
        shortest.is_short_enough(kind)
    }

    /// Names them by the numbers of the boxes that stand for those on the blueprint. What is said to be the number of a box
    /// already is none: whoever has written that knows nothing of this room.
    pub(crate) fn build(&mut self, number: impl Fn(usize) -> Option<i32>) {
        for text in self.texts() {
            *text = renamed(text, DRAWN, PLACE, |place| {
                let number = place.parse().ok().and_then(&number);
                format!("{MADE}{}", number.unwrap_or_default())
            });
        }
        for variable in &mut self.variables {
            let (sort, rest) = parted(variable);
            let place = rest
                .strip_prefix('#')
                .filter(|place| is_number(place, PLACE));
            if let Some(place) = place {
                let number = place.parse().ok().and_then(&number);
                *variable =
                    number.map_or_else(|| NONE.to_owned(), |number| format!("{sort}{number}"));
            } else if variable.is_empty()
                || is_number(variable, NUMBER)
                || variable.starts_with(MADE)
            {
                NONE.clone_into(variable);
            }
        }
    }
}

/// Whether something is written in digits, and no more than so many.
fn is_number(text: &str, most: usize) -> bool {
    (1..=most).contains(&text.len()) && text.bytes().all(|digit| digit.is_ascii_digit())
}

/// What a variable is by the sort before it, if there is any, and the rest of its name.
fn parted(name: &str) -> (&str, &str) {
    let sorts = SORTS.iter().filter(|sort| name.starts_with(**sort));
    let length = sorts.map(|sort| sort.len()).next().unwrap_or_default();
    name.split_at_checked(length).unwrap_or(("", name))
}

/// A text with something else wherever `mark` stands before a number, of which no more than so many digits count.
fn renamed(text: &str, mark: &str, most: usize, name: impl Fn(&str) -> String) -> String {
    let mut all = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(mark) {
        all.push_str(before);
        let digits = after.bytes().take(most);
        let digits = digits.take_while(u8::is_ascii_digit).count();
        let (number, others) = after.split_at_checked(digits).unwrap_or(("", after));
        if number.is_empty() {
            all.push_str(mark);
        } else {
            all.push_str(&name(number));
        }
        rest = others;
    }
    all.push_str(rest);
    all
}

#[cfg(test)]
mod tests {
    use super::super::form::Form;

    fn form(text: &str, variables: &[&str]) -> Form {
        Form {
            text: text.to_owned(),
            message: text.to_owned(),
            variables: variables
                .iter()
                .map(|&variable| variable.to_owned())
                .collect(),
            ..Form::default()
        }
    }

    /// The boxes `100`, `101` and so on, by their places.
    fn place(number: i32) -> Option<usize> {
        usize::try_from(number - 100)
            .ok()
            .filter(|&place| place < 3)
    }

    #[test]
    fn variables_go_by_the_place_of_their_box() {
        let mut drawn = form(
            "custom:101\tcustom:1010 custom: custom:7,custom:99999999999",
            &[
                "101",
                "custom:102",
                "user:100",
                "user:41",
                "41",
                "custom:41",
                "-125",
                "@x",
                "",
                "n",
                "ctx:@chat_type",
            ],
        );
        drawn.draw(place);
        // Of a number that is too long the first ten digits are one.
        assert_eq!(drawn.text, "custom:#1\tcustom:0 custom: custom:0,custom:09");
        assert_eq!(drawn.message, drawn.text);
        let names = [
            "#1",
            "custom:#2",
            "user:#0",
            "user:41",
            "n",
            "n",
            "-125",
            "@x",
            "n",
            "n",
            "ctx:@chat_type",
        ];
        assert_eq!(drawn.variables, names);
    }

    #[test]
    fn they_go_by_the_boxes_that_stand_for_those_again() {
        let mut built = form(
            "custom:#1 custom:#2 custom:#00015 custom:#x custom:77",
            &[
                "#1",
                "user:#1",
                "user:#2",
                "custom:55",
                "55",
                "user:41",
                "-125",
                "",
                "n",
                "#12345",
                "x#1",
            ],
        );
        built.build(|place| (place == 1).then_some(900));
        // What stands in a text for a box of some room is left as it is, and is of use to nobody.
        assert_eq!(
            built.text,
            "custom:900 custom:0 custom:9005 custom:#x custom:77"
        );
        assert_eq!(built.message, built.text);
        let names = [
            "900", "user:900", "n", "n", "n", "user:41", "-125", "n", "n", "#12345", "x#1",
        ];
        assert_eq!(built.variables, names);
    }
}
