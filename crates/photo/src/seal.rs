//! What the official client adds to a scene, by which one can tell that it has not been changed.
//!
//! It is no secret how that is made. It keeps out who sends just anything.

use std::fmt::Write as _;

/// The most that a rank can count for in it.
const HIGHEST_RANK: i64 = 1000;

const STATUS: &str = ",\"status\" : ";
const TIME: &str = ",\"timestamp\" : ";
const SUM: &str = ",\"checksum\" : ";
const END: &str = " }";

/// Whether a scene is as the client sealed it.
#[must_use]
pub fn is_sealed(scene: &str, room: i32) -> bool {
    check(scene, room).is_some()
}

fn check(scene: &str, room: i32) -> Option<()> {
    let (rest, sum) = scene.strip_suffix(END)?.rsplit_once(SUM)?;
    let (text, time) = rest.rsplit_once(TIME)?;
    let (_, status) = text.rsplit_once(STATUS)?;
    let [status, time, sum] = [status, time, sum].map(|number| number.parse::<i64>().ok());
    let (status, time, sum) = (status?, time.filter(|&time| time > 0)?, sum?);
    let tenths = time.div_euclid(100);
    let check = tenth_sum(text, tenths);
    let is_same = digest(text, check, room) == time.rem_euclid(100);
    let left = sum.div_euclid(check + 29) - 13;
    let is_whole = sum > 0 && sum.rem_euclid(check + 29) == 0 && (0..100).contains(&left);
    let rank = status - tenths.rem_euclid(23);
    (is_same && is_whole && (0..=HIGHEST_RANK).contains(&rank)).then_some(())
}

/// The clock of a client in thousandths of a second, from what a sealed scene says of the time.
#[must_use]
pub fn client_clock(time: i64) -> i64 {
    time - time.rem_euclid(100)
}

/// Seals a scene as the client does, for tests: `scene` is all of it up to the number of the room and the zoom.
#[must_use]
pub fn seal(scene: &str, room: i32, clock: i64, rank: i64) -> String {
    let (tenths, left) = (clock.div_euclid(100), clock.rem_euclid(100));
    let mut text = format!("{scene}{STATUS}{}", tenths.rem_euclid(23) + rank);
    let check = tenth_sum(&text, tenths);
    let time = tenths * 100 + digest(&text, check, room);
    let _ = write!(text, "{TIME}{time}{SUM}{}{END}", (left + 13) * (check + 29));
    text
}

fn tenth_sum(text: &str, tenths: i64) -> i64 {
    let length = i64::try_from(text.encode_utf16().count()).unwrap_or(i64::MAX);
    length
        .wrapping_add(tenths.wrapping_mul(17))
        .wrapping_rem(1493)
}

/// A sum over the low half of each sign of a text.
fn digest(text: &str, check: i64, room: i32) -> i64 {
    let (mut one, mut two) = (check, i64::from(room));
    for sign in text.encode_utf16() {
        let [low, _] = sign.to_le_bytes();
        one = (one + i64::from(low)) % 255;
        two = (one + two) % 255;
    }
    (one + two) % 100
}

#[cfg(test)]
mod tests {
    use super::{client_clock, is_sealed, seal};

    const SCENE: &str = "{ \"planes\" : [],\"roomid\" : 7";

    #[test]
    fn a_scene_is_as_it_was_sealed_until_it_is_changed() {
        let clock = 1_700_000_000_123;
        let sealed = seal(SCENE, 7, clock, 8);
        assert!(is_sealed(&sealed, 7), "{sealed}");
        assert!(!is_sealed(&sealed, 8));
        assert!(!is_sealed(&sealed.replacen("[]", "{}", 1), 7));
        assert!(!is_sealed(sealed.trim_end_matches('}'), 7));
        assert!(!is_sealed(SCENE, 7));
        assert!(!is_sealed(&seal(SCENE, 7, clock, 1001), 7));
        assert_eq!(client_clock(clock), 1_700_000_000_100);
    }
}
