//! What is in an offer, as the database has it: numbers of furniture, and of other offers.

use std::collections::{HashMap, HashSet};

/// What an offer that stands for all that is in another begins with.
const ANOTHER: char = '@';
/// How deep offers can be in one another.
const MAX_DEPTH: u32 = 5;
/// How many of the same there can be in one.
const MAX_AMOUNT: i64 = 1000;

/// What is written for an offer, and how many of it there are.
pub(super) type Written<'a> = (&'a str, i32);

/// What is in an offer, once all it speaks of has been looked up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Contents {
    /// Every piece in it, by its number and once each.
    pub articles: Vec<i32>,
    /// How many there are of those that say so. Of the others there are as many as the offer says.
    pub amounts: HashMap<i32, i32>,
    /// The piece it is, when it is one and nothing else.
    pub lone: Option<i32>,
}

impl Contents {
    /// Reads what is written for an offer. `look_up` says what is written for another.
    pub(super) fn read<'a>(
        written: Written<'a>,
        look_up: impl Fn(i32) -> Option<Written<'a>>,
    ) -> Self {
        if !written.0.contains(ANOTHER) {
            return Self::plain(written.0);
        }
        let mut found = Found::default();
        found.collect(written, 1, 0, &look_up);
        if !found.missing.is_empty() {
            tracing::warn!(offers = ?found.missing, "what a bundle is made of is not there");
        }
        let mut text = String::new();
        for (article, amount) in found.articles {
            text.extend([&article.to_string(), ":", &amount.to_string(), ";"]);
        }
        Self::plain(&text)
    }

    /// Reads what speaks of no other offers.
    fn plain(text: &str) -> Self {
        let mut articles = Vec::new();
        for entry in text.split(';') {
            let number = entry.split(':').next().and_then(|id| id.parse().ok());
            if let Some(number) = number.filter(|&number: &i32| number > 0)
                && !articles.contains(&number)
            {
                articles.push(number);
            }
        }
        if !text.contains(';') {
            return Self {
                articles,
                amounts: HashMap::new(),
                lone: text.parse().ok(),
            };
        }
        let mut amounts = HashMap::new();
        for entry in text.split(';').filter(|entry| !entry.is_empty()) {
            let Some((article, amount)) = entry.split_once(':') else {
                let Ok(article) = entry.parse() else { break };
                amounts.insert(article, 1);
                continue;
            };
            let amount = amount.split(':').next().unwrap_or_default();
            if amount.is_empty() {
                continue;
            }
            // Nothing after what cannot be read counts.
            let (Ok(article), Ok(amount)) = (article.parse::<i32>(), amount.parse::<i32>()) else {
                break;
            };
            if article > 0 && amount > 0 {
                amounts.insert(article, amount);
            }
        }
        Self {
            articles,
            amounts,
            lone: None,
        }
    }
}

/// What has been found in an offer that is made of others.
#[derive(Default)]
struct Found {
    articles: Vec<(i32, i64)>,
    missing: Vec<i32>,
    path: HashSet<i32>,
}

impl Found {
    fn collect<'a>(
        &mut self,
        (text, of_it): Written<'a>,
        times: i64,
        depth: u32,
        look_up: &impl Fn(i32) -> Option<Written<'a>>,
    ) {
        // One piece by itself counts as many times as the offer says.
        let is_single = !text.contains(';');
        for entry in text.split(';').map(str::trim) {
            let (entry, is_offer) = match entry.strip_prefix(ANOTHER) {
                Some(entry) => (entry, true),
                None => (entry, false),
            };
            let mut parts = entry.split(':');
            let Some(Ok(id)) = parts.next().map(|id| id.trim().parse::<i32>()) else {
                continue;
            };
            let count = match parts.next().map(|count| count.trim().parse()) {
                Some(Ok(count)) => count,
                Some(Err(_)) => continue,
                None if is_single && !is_offer => of_it,
                None => 1,
            };
            if id <= 0 || count <= 0 || parts.next().is_some() {
                continue;
            }
            let count = times.saturating_mul(i64::from(count)).min(MAX_AMOUNT);
            if is_offer {
                let is_reachable = depth < MAX_DEPTH && !self.path.contains(&id);
                let Some(other) = look_up(id).filter(|_| is_reachable) else {
                    if !self.missing.contains(&id) {
                        self.missing.push(id);
                    }
                    continue;
                };
                self.path.insert(id);
                self.collect(other, count, depth.saturating_add(1), look_up);
                self.path.remove(&id);
            } else if let Some((_, amount)) = self.articles.iter_mut().find(|(of, _)| *of == id) {
                *amount = amount.saturating_add(count).min(MAX_AMOUNT);
            } else {
                self.articles.push((id, count));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Contents {
        Contents::read((text, 3), |offer| match offer {
            1 => Some(("10", 5)),
            2 => Some(("10:2;11", 1)),
            3 => Some(("@3;12", 1)),
            _ => None,
        })
    }

    #[test]
    fn one_piece_is_one_piece() {
        let contents = read("7");
        assert_eq!(contents.articles, [7]);
        assert_eq!(contents.lone, Some(7));
        assert_eq!(contents.amounts.len(), 0);
    }

    #[test]
    fn many_pieces_say_how_many() {
        let contents = read("7:2;8;9:;7:4");
        assert_eq!(contents.articles, [7, 8, 9]);
        assert_eq!(contents.amounts, [(7, 4), (8, 1)].into());
        assert_eq!(contents.lone, None);
    }

    #[test]
    fn nothing_after_what_cannot_be_read_counts() {
        let contents = read("7:2;x:1;8:3");
        assert_eq!(contents.articles, [7, 8]);
        assert_eq!(contents.amounts, [(7, 2)].into());
    }

    #[test]
    fn another_offer_stands_for_what_is_in_it() {
        assert_eq!(
            read("@1:2;@2;12").amounts,
            [(10, 12), (11, 1), (12, 1)].into()
        );
    }

    #[test]
    fn an_offer_in_itself_is_left_out() {
        assert_eq!(read("@3;@4").amounts, [(12, 1)].into());
    }
}
