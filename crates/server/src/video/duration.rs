//! How long something lasts, as `YouTube` writes it: `PT1H2M3S`, or `P1DT5S`.

/// How many seconds that is, or `None` if it is written in another way.
pub(super) fn seconds(written: &str) -> Option<i32> {
    let (days, time) = match written.strip_prefix('P')?.split_once('T') {
        Some((days, time)) => (days, time),
        None => (written.strip_prefix('P')?, ""),
    };
    let days = part(days, &[('D', 24 * 60 * 60)])?;
    let time = part(time, &[('H', 60 * 60), ('M', 60), ('S', 1)])?;
    days.checked_add(time)
}

/// The sum of numbers that each have a letter behind them, of which none has to be there.
fn part(mut written: &str, units: &[(char, i32)]) -> Option<i32> {
    let mut sum = 0_i32;
    for &(letter, unit) in units {
        if let Some((number, rest)) = written.split_once(letter) {
            let number: i32 = number.parse().ok()?;
            sum = sum.checked_add(number.checked_mul(unit)?)?;
            written = rest;
        }
    }
    written.is_empty().then_some(sum)
}

#[cfg(test)]
mod tests {
    use super::seconds;

    #[test]
    fn it_is_read_as_it_is_written() {
        for (written, right) in [
            ("PT1H2M3S", Some(3723)),
            ("PT4M", Some(240)),
            ("PT59S", Some(59)),
            ("P1DT5S", Some(86405)),
            ("P0D", Some(0)),
            ("PT", Some(0)),
            ("PT5", None),
            ("PT3S2M", None),
            ("5S", None),
            ("", None),
            ("P99999999999D", None),
        ] {
            assert_eq!(seconds(written), right, "{written}");
        }
    }
}
