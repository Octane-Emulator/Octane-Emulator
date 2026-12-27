//! What is written on a gift, and what is in it.

/// What is on the card of a gift that says nothing that can be read.
const SPOILT: &str = "Please delete this present. Thanks!";
/// What stands before money among what is in a gift.
const MONEY: &str = "c:";
/// The most money that is ever in one.
const MOST_MONEY: i32 = 1_000_000;
/// Credits, among the kinds of money.
const CREDITS: i32 = -1;

/// A gift, as the state of the box says it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Gift {
    /// The numbers of the copies in it, or `None` when they cannot be read, and it cannot be opened.
    pub contents: Option<Vec<i32>>,
    /// The colour of the box, by the client's number.
    pub colour: i32,
    /// The ribbon around it, by the client's number.
    pub ribbon: i32,
    /// Whether the card says whom it is from.
    pub is_signed: bool,
    /// What the card says.
    pub message: String,
    /// Whom it is from: their name, and what they look like. Of one that is not signed it is not read.
    pub sender: (String, String),
    /// Whether it is from the hotel, so that its card can be trusted.
    pub is_trusted: bool,
    /// The kind of money in it, and how much, if there is any.
    pub money: Option<(i32, i32)>,
}

impl Gift {
    /// Reads it. One that is spoilt says what could be made out until there.
    #[must_use]
    pub fn read(state: &str) -> Self {
        let mut gift = Self::default();
        let parts: Vec<&str> = state.trim_end_matches('\t').split('\t').collect();
        if !state.contains('\t') || parts.len() < 5 {
            gift.contents = Some(Vec::new());
            SPOILT.clone_into(&mut gift.message);
            return gift;
        }
        // What cannot be made out ends it.
        let _ = gift.make_out(&parts);
        gift
    }

    fn make_out(&mut self, parts: &[&str]) -> Option<()> {
        let mut parts = parts.iter();
        let count: usize = parts.next()?.parse().ok()?;
        // What comes before the number that is none is in it.
        let numbers: Vec<Option<i32>> = parts
            .by_ref()
            .take(count)
            .map(|id| id.parse().ok())
            .collect();
        self.contents = Some(numbers.iter().map_while(|&id| id).collect());
        if numbers.len() < count || numbers.contains(&None) {
            return None;
        }
        self.colour = parts.next()?.parse().ok()?;
        self.ribbon = parts.next()?.parse().ok()?;
        self.is_signed = *parts.next()? == "1";
        (*parts.next()?).clone_into(&mut self.message);

        let (name, figure) = (parts.next()?, parts.next()?);
        if self.is_signed {
            self.sender = ((*name).to_owned(), (*figure).to_owned());
        }
        self.is_trusted = *parts.next()? == "1";
        self.money = money(parts.next()?);
        Some(())
    }

    /// Writes it down, for the state of a box.
    #[must_use]
    pub fn write(&self) -> String {
        let contents = self.contents.as_deref().unwrap_or_default();
        let mut parts = vec![contents.len().to_string()];
        parts.extend(contents.iter().map(ToString::to_string));
        let flag = |is_set| if is_set { "1" } else { "0" }.to_owned();
        parts.extend([
            self.colour.to_string(),
            self.ribbon.to_string(),
            flag(self.is_signed),
            self.message.replace('\t', ""),
            self.sender.0.clone(),
            self.sender.1.clone(),
            flag(self.is_trusted),
        ]);
        if let Some((kind, amount)) = self.money {
            parts.push(format!("{MONEY}{kind}:{amount}"));
        }
        parts.join("\t")
    }

    /// What it looks like, as one number for the client.
    #[must_use]
    pub const fn look(&self) -> i32 {
        self.colour.wrapping_mul(1000).wrapping_add(self.ribbon)
    }
}

/// The kind of money that is written like this, and how much.
fn money(text: &str) -> Option<(i32, i32)> {
    let (kind, amount) = text.strip_prefix(MONEY)?.split_once(':')?;
    let (kind, amount) = (kind.parse().ok()?, amount.parse().ok()?);
    (kind >= CREDITS && (1..=MOST_MONEY).contains(&amount)).then_some((kind, amount))
}

#[cfg(test)]
mod tests {
    use super::Gift;

    #[test]
    fn a_gift_is_read_as_it_was_written() {
        let gift = Gift {
            contents: Some(vec![7, 8]),
            colour: 3,
            ribbon: 10,
            is_signed: true,
            message: "for you".to_owned(),
            sender: ("Bea".to_owned(), "hd-180-1".to_owned()),
            is_trusted: true,
            money: Some((5, 20)),
        };
        let written = gift.write();
        assert_eq!(
            written,
            "2\t7\t8\t3\t10\t1\tfor you\tBea\thd-180-1\t1\tc:5:20"
        );
        assert_eq!(Gift::read(&written), gift);
        assert_eq!(gift.look(), 3010);
    }

    #[test]
    fn whom_a_gift_is_from_is_not_said_when_it_is_not_signed() {
        let gift = Gift::read("1\t7\t3\t10\t0\tfor you\tBea\thd-180-1\t0");
        assert_eq!(gift.sender, (String::new(), String::new()));
        assert!(!gift.is_trusted);
    }

    #[test]
    fn a_spoilt_gift_says_what_can_be_made_out() {
        let spoilt = Gift::read("0");
        assert_eq!(spoilt.contents, Some(Vec::new()));
        assert_eq!(spoilt.message, "Please delete this present. Thanks!");
        assert_eq!(Gift::read("x\t7\t3\t10\t0").contents, None);
        assert_eq!(
            Gift::read("9\t7\t3\t10\t5").contents,
            Some(vec![7, 3, 10, 5])
        );
        assert_eq!(Gift::read("2\t7\tx\t10\t0").contents, Some(vec![7]));

        let old = Gift::read("1\t7\t3\t10\t1\tfor you");
        assert_eq!((old.message.as_str(), old.money), ("for you", None));
        assert_eq!(Gift::read("0\t0\t0\t0\tx\t0\t0\t1\tc:-2:5").money, None);
        assert_eq!(
            Gift::read("0\t0\t0\t0\tx\t0\t0\t1\tc:-1:5").money,
            Some((-1, 5))
        );
    }
}
