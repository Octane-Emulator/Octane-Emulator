//! What there is to know of the room and the time.

use jiff::civil::Date;
use jiff::{Timestamp, ZonedDateTime};

use crate::furniture::TeamColour;
use crate::furniture::wired::Timing;
use crate::room::Room;
use crate::room::visitor::Client;

/// The week of the year a day is in, as calendars count them that begin with Monday and with the week most of
/// which is in that year.
fn week_of(date: Date) -> i32 {
    date.iso_week_date().week().into()
}

/// The team a name begins with.
fn team(name: &str) -> Option<TeamColour> {
    Some(match name.strip_prefix("@team_")? {
        "red" => TeamColour::Red,
        "green" => TeamColour::Green,
        "blue" => TeamColour::Blue,
        "yellow" => TeamColour::Yellow,
        _ => return None,
    })
}

/// The team whose score this is the name of.
pub(super) fn scored_by(name: &str) -> Option<TeamColour> {
    team(name.strip_suffix("_score")?)
}

impl<C: Client> Room<C> {
    /// What time it is where the room is.
    fn clock_on_the_wall(&self) -> Option<ZonedDateTime> {
        let now = Timestamp::from_millisecond(self.wired.time()).ok()?;
        Some(now.to_zoned_datetime(self.settings.wired.zone.clone()))
    }

    /// Whether it is the time that a condition asks for.
    pub(in crate::room::wired) fn is_time(&self, timing: &Timing) -> bool {
        let now = Timestamp::from_millisecond(self.wired.time());
        now.is_ok_and(|now| timing.holds(now, &self.settings.wired.zone))
    }

    /// The number of something about the room or the time.
    pub(super) fn fact_of_room(&self, name: &str) -> Option<i32> {
        let count = |many: usize| i32::try_from(many).unwrap_or(i32::MAX);
        let arrangement = &self.ground.arrangement;
        Some(match name {
            "@furni_count" => {
                count(arrangement.floor_items().count() + arrangement.wall_items().count())
            }
            "@user_count" => count(self.visitors.len()),
            "@wired_timer" => i32::try_from(self.wired.elapsed()).unwrap_or(i32::MAX),
            // The client sees to what time it is where it is.
            "@timezone_client" => 0,
            "@room_id" => self.id.get(),
            "@group_id" => self.settings.group,
            name => {
                let team = self.fact_of_team(name);
                return team.or_else(|| self.fact_of_time(name));
            }
        })
    }

    /// The score of a team of the game the room has, or how many are in it.
    fn fact_of_team(&self, name: &str) -> Option<i32> {
        if let Some(colour) = scored_by(name) {
            return Some(self.standing(None, colour).0);
        }
        let colour = team(name.strip_suffix("_size")?)?;
        i32::try_from(self.standing(None, colour).1).ok()
    }

    fn fact_of_time(&self, name: &str) -> Option<i32> {
        let now = self.clock_on_the_wall()?;
        Some(match name {
            "@timezone_server" => now.offset().seconds().div_euclid(60),
            "@current_time" => i32::try_from(now.timestamp().as_second()).unwrap_or(i32::MAX),
            "@current_time.milliseconds_of_seconds" => now.millisecond().into(),
            "@current_time.seconds_of_minute" => now.second().into(),
            "@current_time.minute_of_hour" => now.minute().into(),
            "@current_time.hour_of_day" => now.hour().into(),
            "@current_time.day_of_week" => now.weekday().to_monday_one_offset().into(),
            "@current_time.day_of_month" => now.day().into(),
            "@current_time.day_of_year" => now.day_of_year().into(),
            "@current_time.week_of_year" => week_of(now.date()),
            "@current_time.month_of_year" => now.month().into(),
            "@current_time.year" => now.year().into(),
            _ => return None,
        })
    }
}
