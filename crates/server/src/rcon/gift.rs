//! What a website can have the hotel give somebody besides money, and how that is read.

use super::data::Data;
use super::order::{Order, granted, is_plain};
use super::thing::{self, Thing};
use super::{RconCare, Reply};
use crate::club::Club;
use crate::finery::rules::icon_key;
use crate::soundboard::folder::{is_blank, strip};

/// How long one of an effect lasts if nothing is said of it: a day.
const A_DAY: i32 = 86_400;
/// How many of an effect are given at once at most.
const MOST_EFFECTS: i32 = 100;
/// The most signs in the code of a badge.
const BADGE: usize = 32;
/// The longest name of an icon.
const ICON: usize = 50;

/// Something of which there is a number and a name. The number goes first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    /// The one with this number.
    Number(i32),
    /// The one that is called this.
    Name(String),
}

/// Something for somebody.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gift {
    /// Badges, by their codes. None is in it twice.
    Badges(Vec<String>),
    /// Achievement points.
    Score(i32),
    /// Points on a reward track.
    TrackPoints {
        /// Which track, or nothing for the first that is on.
        track: String,
        /// How many.
        points: i32,
    },
    /// Turns at the wheel of fortune.
    Spins(i32),
    /// A bubble to talk in.
    Bubble(i32),
    /// An effect to wear.
    Effect {
        /// Which, by the client's number.
        effect: i32,
        /// How many seconds one lasts, or 0 for good.
        lasts: i32,
        /// How many of it.
        count: i32,
    },
    /// A secret recipe.
    Recipe(Named),
    /// Tokens for the marketplace.
    Tokens(i32),
    /// A rank for a while.
    Rank {
        /// Which.
        rank: i32,
        /// For how many seconds.
        seconds: i32,
    },
    /// So much more done for an achievement.
    Progress {
        /// Its number.
        achievement: i32,
        /// How much.
        by: i32,
    },
    /// All that is missing for a level of an achievement.
    Level {
        /// Which achievement.
        achievement: Named,
        /// Which level, or 0 for the next.
        level: i32,
    },
    /// A habbicon.
    Habbicon(i32),
    /// Clothing.
    Clothing(i32),
    /// The text of this offer, for before their name.
    Prefix(i32),
    /// An icon for beside their name.
    NickIcon(String),
    /// More time in a club, or less.
    Club {
        /// Which club.
        club: Club,
        /// Whether it is less.
        is_less: bool,
        /// How many seconds. -1 is all that is left.
        seconds: i32,
    },
    /// Something for their inventory.
    Thing(Thing),
}

fn badges(data: &mut Data<'_>) -> Result<Gift, Reply> {
    const FAULT: &str = "invalid badge";
    let written = data.words("badge", 512, FAULT);
    data.insist(is_plain(&written, &['_', '-', ';']), "badge", FAULT);
    data.verdict()?;
    let mut codes: Vec<String> = Vec::new();
    for code in written.split(';') {
        if code.is_empty() || code.len() > BADGE {
            return Err(Reply::refused(FAULT));
        }
        if !codes.iter().any(|known| known.eq_ignore_ascii_case(code)) {
            codes.push(code.to_owned());
        }
    }
    Ok(Gift::Badges(codes))
}

fn nick_icon(data: &mut Data<'_>) -> Result<Gift, Reply> {
    const FAULT: &str = "invalid nick icon";
    let written = data.short("icon_key", Some(""), 64, FAULT);
    data.verdict()?;
    let written = written.unwrap_or_default();
    let key = icon_key(written.trim()).filter(|key| key.len() <= ICON);
    key.map(Gift::NickIcon).ok_or_else(|| Reply::refused(FAULT))
}

fn effect(data: &mut Data<'_>) -> Result<Gift, Reply> {
    let effect = data.number("effect_id", -1);
    let lasts = data.number("duration", A_DAY);
    let count = data.number("amount", 1);
    data.verdict()?;
    if effect <= 0 {
        return Err(Reply::refused("invalid effect"));
    }
    if lasts < 0 {
        return Err(Reply::refused("invalid duration"));
    }
    granted(count, 1, "amount", MOST_EFFECTS)?;
    Ok(Gift::Effect {
        effect,
        lasts,
        count,
    })
}

fn track_points(data: &mut Data<'_>, most: i32) -> Result<Gift, Reply> {
    let track = data.short("track_id", Some(""), 64, "invalid track");
    let track = track.unwrap_or_default();
    let points = data.number("amount", 0);
    data.verdict()?;
    granted(points, 1, "amount", most)?;
    Ok(Gift::TrackPoints {
        track: strip(&track).to_owned(),
        points,
    })
}

/// Something with a name, if that is one.
pub(super) fn name(written: Option<String>) -> Option<Named> {
    let written = written.filter(|name| !is_blank(name))?;
    Some(Named::Name(strip(&written).to_owned()))
}

fn recipe(data: &mut Data<'_>) -> Result<Gift, Reply> {
    const FAULT: &str = "invalid recipe";
    let number = data.number("recipe_id", -1);
    let called = data.short("recipe_name", Some(""), 128, FAULT);
    data.verdict()?;
    let recipe = if number > 0 {
        Some(Named::Number(number))
    } else {
        name(called)
    };
    recipe
        .map(Gift::Recipe)
        .ok_or_else(|| Reply::refused(FAULT))
}

fn level(data: &mut Data<'_>) -> Result<Gift, Reply> {
    const FAULT: &str = "invalid achievement";
    let number = data.number("achievement_id", 0);
    let called = data.short("achievement", None, 64, FAULT);
    let level = data.number("level", 0);
    data.verdict()?;
    let achievement = match number {
        0 => name(called),
        number => (number > 0).then_some(Named::Number(number)),
    };
    let achievement = achievement.ok_or_else(|| Reply::refused(FAULT))?;
    if level < 0 {
        return Err(Reply::refused("invalid level"));
    }
    Ok(Gift::Level { achievement, level })
}

fn progress(data: &mut Data<'_>, most: i32) -> Result<Gift, Reply> {
    let achievement = data.positive("achievement_id", "invalid achievement");
    let by = data.positive("progress", "invalid progress");
    data.verdict()?;
    if by > most {
        return Err(Reply::refused(format!(
            "progress must be between 1 and {most}"
        )));
    }
    Ok(Gift::Progress { achievement, by })
}

fn rank(data: &mut Data<'_>, highest: i32) -> Result<Gift, Reply> {
    let rank = data.positive("rank", "invalid rank");
    let seconds = data.positive("duration", "invalid duration");
    data.verdict()?;
    if rank > highest {
        return Err(Reply::refused("rank exceeds rcon ceiling"));
    }
    Ok(Gift::Rank { rank, seconds })
}

fn club(data: &mut Data<'_>) -> Result<Gift, Reply> {
    let kind = data.words("type", 64, "invalid subscription type");
    let is_right = is_plain(&kind, &['_']);
    data.insist(is_right, "type", "invalid subscription type");
    let action = data.words("action", 16, "invalid action");
    let is_one = |of: [&str; 3]| of.iter().any(|name| action.eq_ignore_ascii_case(name));
    let is_less = is_one(["remove", "r", "-"]);
    let is_right = is_less || is_one(["add", "a", "+"]);
    data.insist(is_right, "action", "invalid action");
    let seconds = data.number("duration", -1);
    data.verdict()?;
    let mut clubs = [Club::Habbo, Club::Builders].into_iter();
    let Some(club) = clubs.find(|club| club.name() == kind) else {
        return Err(Reply::refused(format!(
            "{kind} is not a valid subscription type"
        )));
    };
    Ok(Gift::Club {
        club,
        is_less,
        seconds,
    })
}

/// So much of something.
fn amount(data: &mut Data<'_>, most: i32) -> Result<i32, Reply> {
    let amount = data.number("amount", 0);
    data.verdict()?;
    granted(amount, 1, "amount", most)?;
    Ok(amount)
}

/// Which of something, by its number.
fn number(data: &mut Data<'_>, name: &'static str, fault: &'static str) -> Result<i32, Reply> {
    let number = data.positive(name, fault);
    data.verdict().map(|()| number)
}

/// Something for somebody, if this is a name of that.
pub(super) fn read(
    key: &str,
    data: &mut Data<'_>,
    care: &RconCare,
) -> Option<Result<Order, Reply>> {
    let user = data.user();
    let most = &care.most;
    let gift = match key {
        "giveachievement" => level(data),
        "giveachievementscore" => amount(data, most.score).map(Gift::Score),
        "givebadge" => badges(data),
        "givechatstyle" => number(data, "style_id", "invalid chat style").map(Gift::Bubble),
        "giveeffect" => effect(data),
        "givehabbicon" => number(data, "habbicon_id", "invalid habbicon").map(Gift::Habbicon),
        "givemarketplacetokens" => amount(data, most.tokens).map(Gift::Tokens),
        "givenickicon" => nick_icon(data),
        "giveprefix" => number(data, "prefix_id", "invalid prefix").map(Gift::Prefix),
        "giverecipe" => recipe(data),
        "giverewardtrackpoints" => track_points(data, most.track_points),
        "givetemporaryrank" => rank(data, most.temporary_rank),
        "giveuserclothing" => number(data, "clothing_id", "invalid clothing").map(Gift::Clothing),
        "givewheelspins" => amount(data, most.spins).map(Gift::Spins),
        "modifysubscription" => club(data),
        "progressachievement" => progress(data, most.progress),
        key => thing::read(key, data, care)?.map(Gift::Thing),
    };
    Some(gift.map(|gift| Order::Give { user, gift }))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Gift, Named};
    use crate::rcon::order::Order;
    use crate::rcon::{RconCare, Reply};

    fn read(key: &str, data: &Value) -> Result<Gift, Reply> {
        match Order::read(key, data, &RconCare::default())? {
            Order::Give { gift, .. } => Ok(gift),
            other => Err(Reply::refused(format!("{other:?}"))),
        }
    }

    #[test]
    fn badges_are_named_together_and_none_twice() {
        let of = |badge: &str| read("givebadge", &json!({"user_id": 1, "badge": badge}));
        let codes = |codes: &[&str]| {
            Ok(Gift::Badges(
                codes.iter().map(|&code| code.to_owned()).collect(),
            ))
        };
        assert_eq!(of("A;b;a"), codes(&["A", "b"]));
        for odd in ["", ";", "A;", "A B", "é", &"x".repeat(33)] {
            assert_eq!(of(odd), Err(Reply::refused("invalid badge")), "{odd}");
        }
    }

    #[test]
    fn a_number_goes_before_a_name() {
        let of = |data| read("giverecipe", &data);
        let both = json!({"user_id": 1, "recipe_id": 3, "recipe_name": "x"});
        assert_eq!(of(both), Ok(Gift::Recipe(Named::Number(3))));
        let named = json!({"user_id": 1, "recipe_name": " x "});
        assert_eq!(of(named), Ok(Gift::Recipe(Named::Name("x".to_owned()))));
        let of = |data| read("giveachievement", &data);
        let below = json!({"user_id": 1, "achievement_id": -1, "achievement": "x"});
        assert_eq!(of(below), Err(Reply::refused("invalid achievement")));
    }
}
