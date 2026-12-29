//! Which texts and icons somebody can have beside their name, and what they pay for them.

use unicode_normalization::UnicodeNormalization as _;
use unicode_normalization::char::is_combining_mark;

use super::{Finery, NickIcon, Offers, Prefix};
use crate::chat::WordFilter;
use crate::navigator::trim;
use crate::purse::{Currency, Purse};

const FONTS: [&str; 4] = ["", "pixel", "cherry", "vampiro"];
const EFFECTS: [&str; 22] = [
    "",
    "glow",
    "shadow",
    "italic",
    "outline",
    "underline",
    "pulse",
    "bounce",
    "wave",
    "shake",
    "discord-neon",
    "cartoon",
    "toon",
    "pop",
    "bold-glow",
    "rainbow",
    "frost",
    "gold",
    "glitch",
    "fire",
    "matrix",
    "sparkle",
];
/// The longest icon beside a text.
const LONGEST_ICON: usize = 16;
/// The longest text and the longest list of colours there is room for.
const LONGEST_TEXT: i32 = 50;
const LONGEST_COLOUR: usize = 255;
/// How many somebody can have, unless the hotel says otherwise.
const MOST: i32 = 60;

const LOCKED: &str = "Your account has a safety lock.";
const TOO_POOR: &str = "Not enough points.";
const LOW_RANK: &str = "Your rank is too low to purchase prefixes.";

/// Whoever wants to buy something.
#[derive(Debug, Clone)]
pub struct Buyer {
    /// The number of their rank.
    pub rank: i32,
    /// Whether nothing of theirs is to be spent.
    pub is_locked: bool,
    /// What they have.
    pub purse: Purse,
}

impl Buyer {
    fn has(&self, currency: i32, amount: i32) -> bool {
        amount <= 0 || self.purse.amount(Currency::new(currency)) >= amount
    }
}

/// A text somebody has made up, as they have written it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wish {
    /// What it says.
    pub text: String,
    /// Its colours.
    pub colour: String,
    /// The icon beside it.
    pub icon: String,
    /// How it moves.
    pub effect: String,
    /// Its font.
    pub font: String,
}

/// What somebody pays: of what, how much, and what sets this part of it apart in the books.
pub type Cost = (Currency, i32, &'static str);

/// Why something cannot be had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// They hear this.
    Said(String),
    /// It is not for sale.
    Unavailable,
    /// It is theirs already.
    Theirs,
}

fn said(why: &str) -> Refusal {
    Refusal::Said(why.to_owned())
}

fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Signs that are not seen, which join others or say which way a text goes.
const fn is_format(sign: char) -> bool {
    matches!(sign,
        '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}' | '\u{890}' | '\u{891}'
        | '\u{8e2}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}'
        | '\u{110bd}' | '\u{110cd}' | '\u{13430}'..='\u{1343f}' | '\u{1bca0}'..='\u{1bca3}'
        | '\u{1d173}'..='\u{1d17a}' | '\u{e0001}' | '\u{e0020}'..='\u{e007f}')
}

/// A text in small letters, without accents and what is not seen.
#[must_use]
pub fn fold(text: &str) -> String {
    let bare: String = text
        .nfkd()
        .filter(|&sign| !is_combining_mark(sign) && !is_format(sign))
        .collect();
    bare.to_lowercase()
}

/// Whether there is one of these words in a text, however it is written.
#[must_use]
pub fn is_reserved(text: &str, words: &[String]) -> bool {
    let folded = fold(text);
    let is_word = |word: &&String| !word.trim_matches(char::is_whitespace).is_empty();
    !text.is_empty()
        && words
            .iter()
            .filter(is_word)
            .any(|word| folded.contains(&fold(word)))
}

/// The same for somebody who wants to have it. What is empty around a word does not count for them.
fn is_for_staff(text: &str, offers: &Offers) -> bool {
    let words = offers.reserved.iter().map(|word| trim(word).to_owned());
    is_reserved(text, &words.collect::<Vec<_>>())
}

/// Whether there is something in a text that hides words from the filter, or that clients take for more than a text.
fn is_odd(text: &str) -> bool {
    text.chars().any(|sign| {
        matches!(sign, '\0'..='\u{1f}' | '\u{7f}' | '<' | '>')
            || sign <= '\u{ffff}' && is_format(sign)
    })
}

fn is_icon(icon: &str) -> bool {
    let is_odd = |sign| matches!(sign, '\0'..='\u{1f}' | '\u{7f}' | '<' | '>');
    length(icon) <= LONGEST_ICON && !icon.contains(is_odd)
}

fn is_colour(colour: &str) -> bool {
    let digits = colour.strip_prefix('#');
    digits.is_some_and(|digits| {
        digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

/// The colours in a list of them. Empty ones at its end are none, but nothing at all is one that is empty.
pub fn colours(list: &str) -> impl Iterator<Item = &str> + Clone {
    let count = if list.is_empty() {
        1
    } else {
        list.trim_end_matches(',')
            .split(',')
            .filter(|_| !list.trim_end_matches(',').is_empty())
            .count()
    };
    list.split(',').take(count)
}

/// Whether these are colours.
#[must_use]
pub fn are_colours(list: &str) -> bool {
    colours(list).all(is_colour)
}

/// What is wrong with a text, if anything is. Whoever gives it away may use words that are reserved.
fn flaw(wish: &Wish, offers: &Offers, words: &WordFilter, is_given: bool) -> Option<String> {
    let most = offers.setting("max_length", 15).min(LONGEST_TEXT);
    let long = i32::try_from(length(&wish.text)).unwrap_or(i32::MAX);
    if long == 0 || long > most {
        return Some(format!(
            "Prefix text is invalid or too long (max {most} characters)."
        ));
    }
    let count = i32::try_from(colours(&wish.colour).count()).unwrap_or(i32::MAX);
    let why = if is_odd(&wish.text) {
        "Prefix text contains invalid characters."
    } else if words.finds(&wish.text, fold) || !is_given && is_for_staff(&wish.text, offers) {
        "This prefix contains a blocked word."
    } else if count > long || wish.colour.len() > LONGEST_COLOUR || !are_colours(&wish.colour) {
        "Invalid color format."
    } else if !is_icon(&wish.icon) {
        "Invalid prefix icon."
    } else if !EFFECTS.contains(&wish.effect.as_str()) {
        "Invalid prefix effect."
    } else if !FONTS.contains(&wish.font.as_str()) {
        "Invalid font format."
    } else {
        return None;
    };
    Some(why.to_owned())
}

/// Whether somebody cannot have one more.
fn has_most(owned: usize, offers: &Offers) -> Option<String> {
    let most = offers.setting("max_prefixes", MOST);
    let is_full = most > 0 && i32::try_from(owned).unwrap_or(i32::MAX) >= most;
    is_full.then(|| format!("You already own the maximum number of prefixes ({most})."))
}

/// A text somebody makes up, and what it costs.
///
/// # Errors
///
/// [`Refusal`] when they cannot have it.
pub fn made_up(
    wish: &Wish,
    (finery, offers): (&Finery, &Offers),
    words: &WordFilter,
    buyer: &Buyer,
) -> Result<(Prefix, Vec<Cost>), Refusal> {
    if let Some(why) = has_most(finery.prefixes.len(), offers) {
        return Err(Refusal::Said(why));
    }
    let wish = Wish {
        text: trim(&wish.text).to_owned(),
        colour: wish.colour.clone(),
        icon: trim(&wish.icon).to_owned(),
        effect: trim(&wish.effect).to_lowercase(),
        font: trim(&wish.font).to_lowercase(),
    };
    if let Some(why) = flaw(&wish, offers, words, false) {
        return Err(Refusal::Said(why));
    }
    if buyer.rank < offers.setting("min_rank_to_buy", 1) {
        return Err(said(LOW_RANK));
    }
    let currency = offers.setting("points_type", 0);
    let has_font = !wish.font.is_empty();
    let of_font = |name, otherwise| {
        if has_font {
            offers.setting(name, otherwise)
        } else {
            0
        }
    };
    let font_points = of_font("font_price_points", 0).max(0);
    let font_currency = offers.setting("font_points_type", currency);
    let is_same = font_currency == currency;
    let credits = offers
        .setting("price_credits", 5)
        .saturating_add(of_font("font_price_credits", 10));
    let same = if is_same { font_points } else { 0 };
    let points = offers.setting("price_points", 0).saturating_add(same);
    let apart = if is_same { 0 } else { font_points };
    if !buyer.has(Currency::CREDITS.get(), credits) {
        return Err(said("Not enough credits."));
    }
    if !buyer.has(currency, points) || !buyer.has(font_currency, apart) {
        return Err(said(TOO_POOR));
    }
    if buyer.is_locked {
        return Err(said(LOCKED));
    }
    let prefix = Prefix {
        name: wish.text.clone(),
        points,
        currency: if points <= 0 && font_points > 0 {
            font_currency
        } else {
            currency
        },
        is_own: true,
        ..Prefix::from(wish)
    };
    let mut costs = vec![
        (Currency::CREDITS, credits, ":credits"),
        (Currency::new(currency), points, ":points"),
        (Currency::new(font_currency), apart, ":font-points"),
    ];
    costs.retain(|&(_, amount, _)| amount > 0);
    Ok((prefix, costs))
}

impl From<Wish> for Prefix {
    fn from(wish: Wish) -> Self {
        Self {
            text: wish.text,
            colour: wish.colour,
            icon: wish.icon,
            effect: wish.effect,
            font: wish.font,
            ..Self::default()
        }
    }
}

/// A text from the shop. Whoever is given it needs no rank for it, and pays nothing.
///
/// # Errors
///
/// [`Refusal`] when they cannot have it.
pub fn from_shop(
    offer: i32,
    (finery, offers): (&Finery, &Offers),
    buyer: Option<&Buyer>,
) -> Result<(Prefix, Vec<Cost>), Refusal> {
    if finery.prefixes.iter().any(|prefix| prefix.offer == offer) {
        return Err(Refusal::Theirs);
    }
    if let Some(why) = has_most(finery.prefixes.len(), offers) {
        return Err(Refusal::Said(why));
    }
    if buyer.is_some_and(|buyer| buyer.rank < offers.setting("min_rank_to_buy", 1)) {
        return Err(said(LOW_RANK));
    }
    let prefix = offers.prefixes.iter().find(|prefix| prefix.offer == offer);
    let prefix = prefix.filter(|prefix| !is_for_staff(&prefix.text, offers));
    let mut prefix = prefix.ok_or(Refusal::Unavailable)?.clone();
    if prefix.name.is_empty() {
        prefix.name.clone_from(&prefix.text);
    }
    let Some(buyer) = buyer else {
        return Ok((prefix, Vec::new()));
    };
    if !buyer.has(prefix.currency, prefix.points) {
        return Err(said(TOO_POOR));
    }
    if buyer.is_locked {
        return Err(said(LOCKED));
    }
    let costs = (prefix.points > 0).then(|| (Currency::new(prefix.currency), prefix.points, ""));
    Ok((prefix, costs.into_iter().collect()))
}

/// What an icon costs somebody.
///
/// # Errors
///
/// What they are told, when they cannot have it.
pub fn icon_costs(
    key: &str,
    (icons, offers): (&[NickIcon], &Offers),
    buyer: &Buyer,
) -> Result<Vec<Cost>, &'static str> {
    if icons.iter().any(|icon| icon.key.to_lowercase() == key) {
        return Err("You already own this nick icon.");
    }
    let offer = offers.icon(key).ok_or("This nick icon is not available.")?;
    if !buyer.has(offer.currency, offer.points) {
        return Err(TOO_POOR);
    }
    if buyer.is_locked {
        return Err(LOCKED);
    }
    let costs = (offer.points > 0).then(|| (Currency::new(offer.currency), offer.points, ""));
    Ok(costs.into_iter().collect())
}

/// A text that the staff give somebody.
///
/// # Errors
///
/// What they are told, when it cannot be given.
pub fn given(
    wish: &Wish,
    (finery, offers): (&Finery, &Offers),
    words: &WordFilter,
) -> Result<Prefix, String> {
    if let Some(why) = has_most(finery.prefixes.len(), offers) {
        return Err(why);
    }
    let effect = trim(&wish.effect).to_lowercase();
    let checked = Wish {
        text: trim(&wish.text).to_owned(),
        icon: trim(&wish.icon).to_owned(),
        effect: effect.clone(),
        ..wish.clone()
    };
    if let Some(why) = flaw(&checked, offers, words, true) {
        return Err(why);
    }
    Ok(Prefix {
        name: wish.text.clone(),
        is_own: true,
        effect,
        ..Prefix::from(wish.clone())
    })
}

/// The name of an icon as the shop has it, or `None` when it can be none.
#[must_use]
pub fn icon_key(asked: &str) -> Option<String> {
    let key = asked.to_lowercase();
    let key = key.strip_suffix(".gif").unwrap_or(&key);
    let is_of_one = |sign: u8| matches!(sign, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-');
    (!key.is_empty() && key.bytes().all(is_of_one)).then(|| key.to_owned())
}
