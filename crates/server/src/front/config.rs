//! What else there is to something in front. Whoever looks after the hotel writes it, and the hotel adds what changes: how many
//! have chosen what, and until when something is there.

use std::collections::HashMap;

use jiff::Timestamp;

use super::{Countdown, Slot};
use crate::json::Json;
use crate::navigator::trim;

/// How long it may be.
const LONGEST: usize = 3000;
/// How many have chosen each.
const COUNTS: &str = "voteCounts";
/// What whoever looks at it has chosen.
const CHOICE: &str = "userVote";
/// What there is to choose from.
const OPTIONS: &str = "voteOptions";
/// Until when it is there.
const ENDS: &str = "endsAt";
/// Which page it leads to.
const PAGE: &str = "catalogPage";
/// The next rare thing.
const NEXT_RARE: &str = "nextlimitedrarecountdown";

/// A page of the shop that is only there for a while.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Featured {
    /// Until when, in seconds since 1970, or not at all.
    pub until: i32,
    /// What the page is called.
    pub name: String,
    /// Its number.
    pub page: i32,
}

/// Puts things in the order a `HashMap` of Java has them in, by their numbers.
pub(super) fn as_hashed<T>(things: &mut [T], number: impl Fn(&T) -> i32) {
    let mut room = 16_usize;
    while things.len() > room.saturating_sub(room >> 2) {
        room = room.saturating_mul(2);
    }
    let mask = u32::try_from(room.saturating_sub(1)).unwrap_or(u32::MAX);
    things.sort_by_key(|thing| {
        let number = number(thing).cast_unsigned();
        (number ^ (number >> 16)) & mask
    });
}

fn object(text: &str) -> Option<Json> {
    let json: Json = serde_json::from_str(text).ok()?;
    matches!(json, Json::Object(_)).then_some(json)
}

/// What a client has written, as it is kept. What the hotel adds to it is left out.
#[must_use]
pub fn kept(written: &str) -> String {
    let is_short = written.encode_utf16().count() <= LONGEST;
    let Some(mut config) = object(written).filter(|_| is_short) else {
        return "{}".to_owned();
    };
    config.take_out(COUNTS);
    config.take_out(CHOICE);
    config.to_string()
}

/// The same with how many have chosen each of what there is to choose from, if there is anything.
#[must_use]
pub fn counted(kept: &str, mut counts: Vec<(i32, i32)>) -> String {
    let Some(mut config) = object(kept) else {
        return "{}".to_owned();
    };
    if config.get(OPTIONS).is_some() {
        as_hashed(&mut counts, |(option, _)| *option);
        let counts = counts
            .into_iter()
            .map(|(option, count)| (option.to_string(), Json::Number(count.into())));
        config.take_out(CHOICE);
        config.put(COUNTS, Json::Object(counts.collect()));
    }
    config.to_string()
}

/// The same with until when it is there, if that is something the hotel knows.
#[must_use]
pub(super) fn timed(
    kind: &str,
    config: String,
    countdown: &Countdown,
    featured: &HashMap<i32, Featured>,
) -> String {
    let is_rare = kind == NEXT_RARE;
    if !is_rare && !matches!(kind, "expiringcatalogpage" | "expiringcatalogpagesmall") {
        return config;
    }
    let mut json = object(&config).unwrap_or(Json::Object(Vec::new()));
    let (until, page) = if is_rare {
        let follows = match json.get("useServerLTD") {
            None => true,
            Some(follows) => match follows.words() {
                Some(word) => word.eq_ignore_ascii_case("true"),
                None => return config,
            },
        };
        if !follows || !countdown.is_on {
            return json.to_string();
        }
        let page = (countdown.page > 0).then(|| countdown.page.to_string());
        (countdown.at, page)
    } else {
        let Some(slot) = json.get("featuredSlot") else {
            return json.to_string();
        };
        let Some(slot) = slot.whole() else {
            return config;
        };
        let Some(page) = featured.get(&slot).filter(|_| slot >= 1) else {
            return json.to_string();
        };
        let named = (!page.name.trim().is_empty()).then(|| page.name.clone());
        let numbered = (page.page > 0).then(|| page.page.to_string());
        (page.until, named.or(numbered))
    };
    if until > 0 {
        let until = Timestamp::from_second(until.into()).unwrap_or_default();
        json.put(ENDS, Json::Text(until.to_string()));
    }
    if let Some(page) = page {
        json.put(PAGE, Json::Text(page));
    }
    json.to_string()
}

/// The same for somebody who has chosen this.
#[must_use]
pub fn chosen(slot: &Slot, option: i32) -> Slot {
    let config = object(&slot.config).map(|mut config| {
        config.put(CHOICE, Json::Number(option.into()));
        config.to_string()
    });
    Slot {
        config: config.unwrap_or_else(|| slot.config.clone()),
        ..slot.clone()
    }
}

/// What somebody gets for choosing something.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Thanks {
    /// A badge.
    pub badge: Option<String>,
    /// Which furniture.
    pub furniture: Option<i32>,
    /// Money: which, and how much.
    pub money: Option<(i32, i32)>,
}

/// What comes of choosing this, or `None` when it is not among what there is to choose from.
#[must_use]
pub fn thanks(config: &str, option: i32) -> Option<Thanks> {
    let config = object(config)?;
    let numbered = config.list(OPTIONS).iter().filter_map(|one| {
        // One whose number cannot be read ends the search for the emulator.
        one.get("id").map(|id| (one, id.whole()))
    });
    let (option, _) = numbered
        .take_while(|(_, id)| id.is_some())
        .find(|(_, id)| *id == Some(option))?;
    let badge = option.get("badgeCode").and_then(Json::words);
    let number = |name| option.get(name).and_then(Json::whole);
    let amount = number("currencyAmount").filter(|amount| *amount > 0);
    let currency = number("currencyType").filter(|currency| *currency >= 0);
    Some(Thanks {
        badge: badge
            .map(|badge| trim(&badge).to_owned())
            .filter(|badge| !badge.trim().is_empty()),
        furniture: number("furniId").filter(|id| *id > 0),
        money: currency.zip(amount),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{Countdown, Featured, Thanks, counted, kept, thanks, timed};

    #[test]
    fn what_the_hotel_adds_is_not_kept() {
        let written = r#"{"a": 1, "voteCounts": {"1": 5}, "userVote": 2, "b": null}"#;
        assert_eq!(kept(written), r#"{"a":1,"b":null}"#);
        assert_eq!(kept("[1]"), "{}");
        assert_eq!(kept("nothing"), "{}");
        assert_eq!(kept(&format!("{{\"a\":\"{}\"}}", "x".repeat(3000))), "{}");
    }

    #[test]
    fn only_what_can_be_chosen_from_is_counted() {
        assert_eq!(counted(r#"{"a":1}"#, vec![(1, 2)]), r#"{"a":1}"#);
        let config = r#"{"voteOptions":[{"id":1}],"userVote":1}"#;
        assert_eq!(
            counted(config, vec![(1, 2), (17, 1), (2, 3)]),
            r#"{"voteOptions":[{"id":1}],"voteCounts":{"1":2,"17":1,"2":3}}"#
        );
    }

    #[test]
    fn a_page_says_until_when_it_is_there() {
        let countdown = Countdown {
            is_on: true,
            at: 60,
            page: 7,
            ..Countdown::default()
        };
        let page = Featured {
            until: 120,
            name: "rares".to_owned(),
            page: 3,
        };
        let pages = HashMap::from([(1, page)]);
        let say = |kind: &str, config: &str| timed(kind, config.to_owned(), &countdown, &pages);
        assert_eq!(
            say("nextlimitedrarecountdown", "{}"),
            r#"{"endsAt":"1970-01-01T00:01:00Z","catalogPage":"7"}"#
        );
        let own = r#"{"useServerLTD":false}"#;
        assert_eq!(say("nextlimitedrarecountdown", own), own);
        assert_eq!(
            say("expiringcatalogpage", r#"{"featuredSlot":"1"}"#),
            r#"{"featuredSlot":"1","endsAt":"1970-01-01T00:02:00Z","catalogPage":"rares"}"#
        );
        assert_eq!(say("promotion", "x"), "x");
    }

    #[test]
    fn choosing_is_worth_something() {
        let config = r#"{"voteOptions":[{"id":1,"badgeCode":" ABC ","furniId":0},{"id":"2","currencyType":5,"currencyAmount":10,"furniId":3}]}"#;
        let first = Thanks {
            badge: Some("ABC".to_owned()),
            ..Thanks::default()
        };
        let second = Thanks {
            badge: None,
            furniture: Some(3),
            money: Some((5, 10)),
        };
        assert_eq!(thanks(config, 1), Some(first));
        assert_eq!(thanks(config, 2), Some(second));
        assert_eq!(thanks(config, 3), None);
    }
}
