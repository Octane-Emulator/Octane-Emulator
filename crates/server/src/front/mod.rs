//! What people see who are in no room: pictures, up to five things in front of them with what whoever looks after the hotel
//! has put there, the news and who has done best.

pub mod config;
pub mod packet;
pub mod records;
mod table;

use std::collections::HashMap;
use std::sync::LazyLock;

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::TimeZone;

use crate::goal::GoalCare;
use crate::house::Settings;
use crate::navigator::trim;
use crate::purse::Currency;

/// Whoever holds this looks after it.
pub const ARRANGES: &str = "acc_hotelview_edit";
/// What the competition of old is called, whose best people are kept with the news.
pub const COMPETITION: &str = "xmasRoomComp";
/// The numbers the things in front can have.
pub const PLACES: std::ops::RangeInclusive<i32> = 1..=5;
/// How long what a client asks about dates may be.
const LONGEST_SCHEDULE: usize = 1024;
/// How long the name may be by which a badge is asked for.
const LONGEST_REQUEST: usize = 32;

/// What can be in front.
const KINDS: [&str; 24] = [
    "bonus",
    "promotion",
    "catalogpromo",
    "catalogpromosmall",
    "expiringcatalogpage",
    "expiringcatalogpagesmall",
    "communitygoal",
    "dailyquest",
    "roomhoppernetwork",
    "nextlimitedrarecountdown",
    "achievementcompetition_hall_of_fame",
    "achievementcompetition_prizes",
    "habbotalentspromo",
    "habbowaypromo",
    "safetyquizpromo",
    "habbomoderationpromo",
    "promoarticle",
    "avatarimage",
    "generic",
    "communitygoalvsmode",
    "communitygoalvsmodevote",
    "widgetcontainer",
    "concurrentusersgoal",
    "requestbadge",
];

/// Which of the things in front somebody has chosen what of.
pub type Choices = HashMap<i32, i32>;

/// How the hotel has its front.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontCare {
    /// The badges that can be asked for, by the name for that, and whether anybody gets them now.
    pub badges: HashMap<String, (String, bool)>,
    /// What people get for spending enough.
    pub bonus: Bonus,
    /// What asks the database who has done best.
    pub question: String,
    /// The next rare thing.
    pub countdown: Countdown,
    /// What everybody works for together.
    pub goals: GoalCare,
}

/// What people get for spending enough.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bonus {
    /// What it is called.
    pub name: String,
    /// Its number.
    pub id: i32,
    /// How much it takes.
    pub costs: i32,
    /// Of what.
    pub currency: Currency,
    /// Of what a box gives that is to get people nearer to it: where a hotel does not say of what, that is not the same.
    pub given: Currency,
}

/// When the next rare thing is there, and where.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Countdown {
    /// Whether it is told.
    pub is_on: bool,
    /// When, in seconds since 1970.
    pub at: i32,
    /// Which offer it is.
    pub item: i32,
    /// On which page.
    pub page: i32,
    /// What it is called.
    pub name: String,
}

impl FrontCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        let mut badges: HashMap<String, (String, bool)> = HashMap::new();
        for (name, value) in settings.named("hotelview.badgereward.") {
            if let Some(request) = name.strip_suffix(".badge") {
                value.clone_into(&mut badges.entry(request.to_owned()).or_default().0);
            } else if let Some(request) = name.strip_suffix(".enabled") {
                badges.entry(request.to_owned()).or_default().1 =
                    settings.flag(&format!("hotelview.badgereward.{name}"), false);
            }
        }
        Self {
            badges,
            bonus: Bonus {
                name: settings.text(
                    "hotelview.promotional.reward.name",
                    "prizetrophy_breed_gold",
                ),
                id: settings.number("hotelview.promotional.reward.id", 0),
                costs: settings.number("hotelview.promotional.points", 120),
                currency: Currency::new(settings.number("hotelview.promotional.points.type", 0)),
                given: Currency::new(settings.number("hotelview.promotional.points.type", 5)),
            },
            question: settings.text("hotelview.halloffame.query", ""),
            countdown: Countdown {
                is_on: settings.flag("hotel.view.ltdcountdown.enabled", false),
                at: settings.number("hotel.view.ltdcountdown.timestamp", 0),
                item: settings.number("hotel.view.ltdcountdown.itemid", 0),
                page: settings.number("hotel.view.ltdcountdown.pageid", 0),
                name: settings.text("hotel.view.ltdcountdown.itemname", ""),
            },
            goals: GoalCare::read(settings),
        }
    }

    /// The badge that is asked for by this name, if there is one, and whether anybody gets it now.
    #[must_use]
    pub fn badge(&self, request: &str) -> (&str, bool) {
        self.badges
            .get(request)
            .map_or(("", false), |(badge, is_given)| (badge, *is_given))
    }
}

impl Default for FrontCare {
    fn default() -> Self {
        Self::read(&Settings::default())
    }
}

/// Everything about it that the hotel keeps.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Front {
    /// What it looks like.
    pub view: View,
    /// Who has done best, first to last.
    pub winners: Vec<Winner>,
    /// The news, the last first.
    pub news: Vec<News>,
}

/// What it looks like.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct View {
    /// What is behind it all.
    pub scene: Scene,
    /// What is in front.
    pub slots: Vec<Slot>,
}

/// The pictures, and people who stand among them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scene {
    /// Where to find the picture that is behind everything, the one on the left, the one on the right and the drape.
    pub pictures: [String; 4],
    /// Where the left one, the right one, the drape and the people are, across and down. -1 is where they usually are.
    pub places: [i32; 8],
    /// Whether people are to be seen.
    pub shows_people: bool,
    /// Which people.
    pub fame: Fame,
    /// Of what those have most who have most of something.
    pub currency: i32,
    /// Those people.
    pub people: Vec<Face>,
    /// Whether it goes on behind the bar at the bottom.
    pub is_under_bar: bool,
    /// Whether there is snow and light.
    pub is_festive: bool,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            pictures: Default::default(),
            places: [-1; 8],
            shows_people: false,
            fame: Fame::Newest,
            currency: 0,
            people: Vec::new(),
            is_under_bar: true,
            is_festive: false,
        }
    }
}

/// Which ten people are to be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fame {
    /// Who have last come to be here.
    #[default]
    Newest,
    /// Who have been here longest.
    Present,
    /// Who have achieved most.
    Achieving,
    /// Who have most of something.
    Rich,
}

impl Fame {
    /// What this is a name of. Anything else is the newest.
    #[must_use]
    pub fn called(name: &str) -> Self {
        match name {
            "online_time" => Self::Present,
            "achievement_score" => Self::Achieving,
            "currency" => Self::Rich,
            _ => Self::Newest,
        }
    }

    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Newest => "latest_registered",
            Self::Present => "online_time",
            Self::Achieving => "achievement_score",
            Self::Rich => "currency",
        }
    }
}

/// Somebody who is to be seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    /// Who.
    pub id: i32,
    /// What they are called.
    pub name: String,
    /// What they look like.
    pub figure: String,
    /// How they are drawn.
    pub gender: String,
}

/// Something in front.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Slot {
    /// Which of them.
    pub id: i32,
    /// Whether it is to be seen.
    pub is_on: bool,
    /// What it is.
    pub kind: String,
    /// What is above it.
    pub title: String,
    /// What it says.
    pub text: String,
    /// Where to find its picture.
    pub picture: String,
    /// What is on its button.
    pub button: String,
    /// Where that leads.
    pub link: String,
    /// How far something has come, of a hundred.
    pub progress: i32,
    /// What is said of that.
    pub progress_text: String,
    /// What else there is to it, as JSON.
    pub config: String,
}

impl Slot {
    /// Whether it is something that can be in front.
    #[must_use]
    pub fn is_known(&self) -> bool {
        KINDS.contains(&self.kind.as_str())
    }
}

/// Somebody who has done well.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Winner {
    /// Who.
    pub id: i32,
    /// What they are called.
    pub name: String,
    /// What they look like.
    pub figure: String,
    /// Which they are: 1 is best.
    pub rank: i32,
    /// How well they have done.
    pub points: i32,
}

/// Puts those who have done well in their order, and says which they are. Of two who are as good the one comes first whom the
/// emulator finds first among its numbers.
#[must_use]
pub fn ranked(found: Vec<Winner>) -> Vec<Winner> {
    let mut winners: Vec<Winner> = Vec::with_capacity(found.len());
    for winner in found {
        match winners.iter_mut().find(|known| known.id == winner.id) {
            Some(known) => *known = winner,
            None => winners.push(winner),
        }
    }
    config::as_hashed(&mut winners, |winner| winner.id);
    winners.sort_by_key(|winner| std::cmp::Reverse(winner.points));
    for (winner, rank) in winners.iter_mut().zip(1..) {
        winner.rank = rank;
    }
    winners
}

/// Something new.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct News {
    /// Its number.
    pub id: i32,
    /// What is above it.
    pub title: String,
    /// What it says.
    pub text: String,
    /// What is on its button.
    pub button: String,
    /// Whether that leads to somewhere in the client. Otherwise it is a page on the web.
    pub is_inside: bool,
    /// Where it leads.
    pub link: String,
    /// Its picture.
    pub picture: String,
}

/// Whether a badge can be asked for by this name.
#[must_use]
pub fn is_request(name: &str) -> bool {
    !name.is_empty()
        && name.encode_utf16().count() <= LONGEST_REQUEST
        && name
            .chars()
            .all(|char| char.is_alphanumeric() || matches!(char, '_' | '-'))
}

/// The time something like `2026-07-01 18:30` is. A day the month does not have is its last, as Java reads it.
#[must_use]
pub fn moment(text: &str) -> Option<DateTime> {
    let (day, time) = text.split_once(' ')?;
    let mut day = day.splitn(3, '-');
    let year: i16 = digits(day.next()?, 4)?.try_into().ok()?;
    let month: i8 = digits(day.next()?, 2)?.try_into().ok()?;
    let day = digits(day.next()?, 2).filter(|day| (1..=31).contains(day))?;
    let (hour, minute) = time.split_once(':')?;
    // The end of a day is the beginning of the next.
    let (hour, minute) = (digits(hour, 2)?, digits(minute, 2)?);
    let is_end = (hour, minute) == (24, 0);
    let hour = if is_end { 0 } else { hour.try_into().ok()? };
    let time = Time::new(hour, minute.try_into().ok()?, 0, 0).ok()?;
    let first = Date::new(year, month, 1).ok().filter(|_| year > 0)?;
    let day = i8::try_from(day).ok()?.min(first.days_in_month());
    let day = first.with().day(day).build().ok()?;
    let day = if is_end { day.tomorrow().ok()? } else { day };
    Some(day.to_datetime(time))
}

fn digits(text: &str, count: usize) -> Option<i32> {
    let is_number = text.len() == count && text.bytes().all(|byte| byte.is_ascii_digit());
    text.parse().ok().filter(|_| is_number)
}

/// What goes on now, by a list of dates and what begins on each. It is empty when nothing has begun yet, or when it cannot be
/// read.
#[must_use]
pub fn current(schedule: &str, now: DateTime) -> &str {
    if schedule.encode_utf16().count() > LONGEST_SCHEDULE {
        return "";
    }
    let mut last: Option<DateTime> = None;
    let mut found = "";
    for entry in schedule.split(';') {
        let Some((at, code)) = entry.rsplit_once(',') else {
            continue;
        };
        let code = trim(code);
        let at = moment(trim(at)).filter(|at| *at <= now && !code.is_empty());
        if let Some(at) = at.filter(|at| last.is_none_or(|last| *at > last)) {
            last = Some(at);
            found = code;
        }
    }
    found
}

static UTC: LazyLock<TimeZone> = LazyLock::new(|| TimeZone::UTC);

/// The clocks of the hotel, which are set to UTC where nobody knows of such a place.
#[must_use]
pub fn clocks(timezone: &str) -> TimeZone {
    TimeZone::get(timezone).unwrap_or_else(|_| UTC.clone())
}

/// How many seconds there are until then, or `None` when it is no time.
#[must_use]
pub fn seconds_until(text: &str, timezone: &TimeZone, now: i64) -> Option<i32> {
    let at = timezone
        .to_ambiguous_zoned_datetime(moment(text)?)
        .compatible()
        .ok()?;
    let left = at.timestamp().as_second().saturating_sub(now).max(0);
    Some(i32::try_from(left).unwrap_or(i32::MAX))
}

#[cfg(test)]
mod tests {
    use jiff::tz::TimeZone;

    use super::{Winner, current, is_request, moment, ranked, seconds_until};

    #[test]
    fn the_last_of_what_has_begun_goes_on() {
        let now = moment("2026-07-01 12:00").unwrap_or_default();
        let schedule = "2026-06-01 00:00,first; 2026-07-01 12:00 , second ;2026-07-01 12:01,third;x,y;2026-06-30 10:00,late;";
        assert_eq!(current(schedule, now), "second");
        assert_eq!(current("2027-01-01 00:00,later", now), "");
        assert_eq!(current("2026-06-01 0:00,short", now), "");
        assert_eq!(moment("2026-02-31 10:00"), moment("2026-02-28 10:00"));
        assert_eq!(moment("2026-02-28 24:00"), moment("2026-03-01 00:00"));
        assert_eq!(moment("2026-02-28 24:01"), None);
        assert_eq!(moment("2026-02-32 10:00"), None);
        assert_eq!(moment("2026-13-01 10:00"), None);
    }

    #[test]
    fn what_is_over_is_no_time_away() {
        let zone = TimeZone::UTC;
        assert_eq!(seconds_until("1970-01-01 00:02", &zone, 60), Some(60));
        assert_eq!(seconds_until("1970-01-01 00:02", &zone, 600), Some(0));
        assert_eq!(seconds_until("tomorrow", &zone, 0), None);
    }

    #[test]
    fn a_badge_has_a_plain_name_to_ask_for_it() {
        assert!(is_request("easter-2026_a"));
        assert!(!is_request("") && !is_request("a.b") && !is_request(&"a".repeat(33)));
    }

    #[test]
    fn those_who_are_as_good_stand_as_the_emulator_finds_them() {
        let winner = |id, points| Winner {
            id,
            name: String::new(),
            figure: String::new(),
            rank: 0,
            points,
        };
        let winners = ranked(vec![
            winner(17, 5),
            winner(2, 5),
            winner(3, 9),
            winner(33, 5),
        ]);
        let ranks: Vec<_> = winners.iter().map(|w| (w.id, w.rank)).collect();
        assert_eq!(ranks, [(3, 1), (17, 2), (33, 3), (2, 4)]);
    }
}
