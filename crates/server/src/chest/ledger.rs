//! What went into the chests of a room and came out of them, for whoever looks after it.

use polaris_game::ItemId;
use polaris_game::furniture::chest::{Keeps, Stowed};

/// How many things there are on a page at most.
pub const LARGEST_PAGE: i32 = 100;

/// For how long anything of it is kept, in seconds.
pub const KEPT_FOR: i64 = 30 * 86_400;

/// How many sorts of furniture somebody is told of that went one way.
const MOST_LINES: usize = 200;

/// Something that went into one chest, or came out of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The room.
    pub room: i32,
    /// The chest.
    pub chest: ItemId,
    /// What it is for.
    pub keeps: Keeps,
    /// Who put it in or got it.
    pub user: i32,
    /// What they are called.
    pub name: String,
    /// How much went in, or, below zero, came out.
    pub amount: i32,
    /// Whether wired gave it to them.
    pub is_by_wired: bool,
    /// What it was, if it was furniture.
    pub goods: String,
    /// When, in seconds since 1970.
    pub at: i64,
    /// The transaction it was a part of, if it was one of several.
    pub part_of: Option<Deed>,
}

/// Something that was done with several chests at once, or by a box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deed {
    /// A number all parts of it have, and nothing else.
    pub key: i64,
    /// What was done, by the client's number for it.
    pub method: i32,
    /// What did it, and how much of it.
    pub about: String,
}

/// Which page of it somebody wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Query {
    /// The room.
    pub room: i32,
    /// How much there is on a page.
    pub size: i32,
    /// Which page.
    pub number: i32,
    /// What it is about, or `None` for everything.
    pub about: Option<Keeps>,
    /// The chest it is about, or zero for all of them.
    pub chest: ItemId,
    /// When, in seconds since 1970.
    pub now: i64,
}

impl Query {
    /// The one that a client means by these numbers.
    #[must_use]
    pub fn of(room: i32, (size, number, about): (i32, i32, i32), chest: ItemId, now: i64) -> Self {
        Self {
            room,
            size: size.clamp(1, LARGEST_PAGE),
            number: number.max(1),
            about: match about {
                1 => Some(Keeps::Coins),
                2 => Some(Keeps::Furniture),
                _ => None,
            },
            chest,
            now,
        }
    }
}

/// A page of all that.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Overview {
    /// How much there is in all.
    pub total: i32,
    /// Which page it is.
    pub number: i32,
    /// How much there is on one.
    pub size: i32,
    /// What is on it.
    pub deeds: Vec<Summary>,
}

/// One thing that was done, in short.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Summary {
    /// Its number.
    pub id: i32,
    /// The room.
    pub room: i32,
    /// What was done, by the client's number for it.
    pub method: i32,
    /// What did it.
    pub about: String,
    /// Who it was for.
    pub user: i32,
    /// What they are called.
    pub name: String,
    /// When, in seconds since 1970.
    pub at: i64,
    /// How many chests it was about.
    pub chests: i32,
    /// How much furniture came out, and how much went in.
    pub furniture: (i32, i32),
    /// How many coins came out, and how many went in.
    pub coins: (i32, i32),
}

/// Everything about it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Details {
    /// The same in short.
    pub summary: Summary,
    /// The chests.
    pub chests: Vec<ItemId>,
    /// What came out.
    pub out: Vec<Goods>,
    /// What went in.
    pub into: Vec<Goods>,
    /// Whether there was more than that.
    pub is_cut: bool,
}

/// So much of some sort of furniture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Goods {
    /// Whether it hangs on walls.
    pub is_wall: bool,
    /// The number of its picture.
    pub sprite: i32,
    /// Which poster it is, if it is one.
    pub poster: String,
    /// How much of it.
    pub count: i32,
}

/// How furniture is written down there: `88:1,-4001~a%3Ab:2`, those that hang on walls below zero.
#[must_use]
pub fn write_goods<'a>(furniture: impl IntoIterator<Item = &'a Stowed>) -> String {
    let mut goods: Vec<Goods> = Vec::new();
    for stowed in furniture {
        add(
            &mut goods,
            Goods {
                is_wall: stowed.is_wall,
                sprite: stowed.sprite,
                poster: stowed.sort().poster,
                count: 1,
            },
        );
    }
    let goods = goods.iter().map(|goods| {
        let sign = if goods.is_wall { "-" } else { "" };
        let (sprite, count) = (goods.sprite, goods.count);
        if goods.poster.is_empty() {
            format!("{sign}{sprite}:{count}")
        } else {
            format!("{sign}{sprite}~{}:{count}", encoded(&goods.poster))
        }
    });
    goods.collect::<Vec<_>>().join(",")
}

/// What that says. What cannot be read is left out.
#[must_use]
pub fn read_goods(text: &str) -> Vec<Goods> {
    let mut all = Vec::new();
    for pair in text.split(',') {
        let Some((what, count)) = pair.split_once(':') else {
            continue;
        };
        let (sprite, poster) = what.split_once('~').unwrap_or((what, ""));
        let numbers = sprite
            .trim()
            .parse::<i32>()
            .ok()
            .zip(count.trim().parse().ok());
        let Some((sprite, count)) = numbers.filter(|&(sprite, count)| sprite != 0 && count > 0)
        else {
            continue;
        };
        add(
            &mut all,
            Goods {
                is_wall: sprite < 0,
                sprite: sprite.saturating_abs(),
                poster: decoded(poster),
                count,
            },
        );
    }
    all
}

fn add(all: &mut Vec<Goods>, goods: Goods) {
    let known = all.iter_mut().find(|known| {
        (known.is_wall, known.sprite) == (goods.is_wall, goods.sprite)
            && known.poster == goods.poster
    });
    match known {
        Some(known) => known.count = known.count.saturating_add(goods.count),
        None => all.push(goods),
    }
}

/// A text as it stands in an address, with `+` for a space.
fn encoded(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                encoded.push(byte.into());
            }
            b' ' => encoded.push('+'),
            _ => {
                encoded.push('%');
                for digit in [byte >> 4, byte & 15] {
                    let digit = char::from_digit(digit.into(), 16).unwrap_or_default();
                    encoded.push(digit.to_ascii_uppercase());
                }
            }
        }
    }
    encoded
}

fn decoded(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        rest = after;
        let code = after.get(..2).filter(|_| byte == b'%');
        let code = code.and_then(|code| std::str::from_utf8(code).ok());
        if let Some(code) = code.and_then(|code| u8::from_str_radix(code, 16).ok()) {
            bytes.push(code);
            rest = after.get(2..).unwrap_or_default();
        } else {
            bytes.push(if byte == b'+' { b' ' } else { byte });
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// What was done with a chest that nobody has written down as what.
#[must_use]
pub const fn method(written: i32, is_by_wired: bool) -> i32 {
    if written >= 0 {
        written
    } else if is_by_wired {
        1
    } else {
        0
    }
}

/// Puts together what was done from all its parts. `None` when there are none.
#[must_use]
pub fn put_together(lines: &[(i32, Line)]) -> Option<Details> {
    let (id, first) = lines.first()?;
    let mut details = Details {
        summary: Summary {
            id: *id,
            room: first.room,
            method: -1,
            user: first.user,
            name: first.name.clone(),
            ..Summary::default()
        },
        ..Details::default()
    };
    let summary = &mut details.summary;
    let mut is_by_wired = false;
    for (_, line) in lines {
        if let Some(deed) = &line.part_of {
            summary.method = summary.method.max(deed.method);
            if summary.about.is_empty() {
                summary.about.clone_from(&deed.about);
            }
        }
        is_by_wired |= line.is_by_wired;
        summary.at = summary.at.max(line.at);
        if !details.chests.contains(&line.chest) {
            details.chests.push(line.chest);
        }
        let of = match line.keeps {
            Keeps::Coins => &mut summary.coins,
            Keeps::Furniture => &mut summary.furniture,
        };
        of.0 = of.0.saturating_add(line.amount.min(0).saturating_neg());
        of.1 = of.1.saturating_add(line.amount.max(0));
        let way = if line.amount < 0 {
            &mut details.out
        } else {
            &mut details.into
        };
        for goods in read_goods(&line.goods) {
            add(way, goods);
        }
    }
    summary.method = method(summary.method, is_by_wired);
    summary.chests = i32::try_from(details.chests.len()).unwrap_or(i32::MAX);
    let count = |goods: &[Goods]| -> i64 { goods.iter().map(|goods| i64::from(goods.count)).sum() };
    details.is_cut = count(&details.out) < summary.furniture.0.into()
        || count(&details.into) < summary.furniture.1.into()
        || details.out.len().max(details.into.len()) > MOST_LINES;
    details.out.truncate(MOST_LINES);
    details.into.truncate(MOST_LINES);
    Some(details)
}

#[cfg(test)]
mod tests {
    use polaris_game::ItemId;
    use polaris_game::furniture::chest::{Keeps, Stowed};

    use super::{Deed, Line, put_together, read_goods, write_goods};

    fn stowed(sprite: i32, poster: Option<&str>) -> Stowed {
        Stowed {
            article: sprite,
            sprite,
            is_wall: poster.is_some(),
            poster: poster.unwrap_or_default().to_owned(),
            ..Stowed::default()
        }
    }

    #[test]
    fn furniture_is_written_down_by_its_picture() {
        let furniture = [
            stowed(4001, Some("12")),
            stowed(4001, Some("a:b,c~d")),
            stowed(88, None),
            stowed(4001, Some("12")),
        ];
        let text = write_goods(&furniture);
        assert_eq!(text, "-4001~12:2,-4001~a%3Ab%2Cc%7Ed:1,88:1");
        let goods = read_goods(&text);
        let posters = goods.iter().map(|goods| (&*goods.poster, goods.is_wall));
        let posters: Vec<_> = posters.collect();
        assert_eq!(posters, [("12", true), ("a:b,c~d", true), ("", false)]);
        assert_eq!(read_goods("0:3,5:0,x:1,7,8:2,8:1").len(), 1);
        assert_eq!(write_goods([]), "");
    }

    #[test]
    fn the_parts_of_a_transaction_are_put_together() {
        let row = |id, chest, keeps, amount, goods: &str| {
            let line = Line {
                room: 1,
                chest: ItemId::new(chest),
                keeps,
                user: 7,
                name: "Ada".to_owned(),
                amount,
                is_by_wired: true,
                goods: goods.to_owned(),
                at: 100 + i64::from(id),
                part_of: Some(Deed {
                    key: 5,
                    method: 4,
                    about: "9, x2".to_owned(),
                }),
            };
            (id, line)
        };
        let rows = [
            row(3, 50, Keeps::Coins, 40, ""),
            row(4, 51, Keeps::Furniture, -3, "88:2"),
            row(5, 50, Keeps::Coins, -5, ""),
        ];
        let details = put_together(&rows);
        let summary = details.as_ref().map(|details| {
            let summary = &details.summary;
            assert!(details.is_cut, "a piece is not said which");
            (summary.id, summary.at, summary.chests)
        });
        assert_eq!(summary, Some((3, 105, 2)));
        let summary = details.as_ref().map(|details| {
            let summary = &details.summary;
            (summary.furniture, summary.coins, summary.method)
        });
        assert_eq!(summary, Some(((3, 0), (5, 40), 4)));
        assert_eq!(put_together(&[]), None);
    }
}
