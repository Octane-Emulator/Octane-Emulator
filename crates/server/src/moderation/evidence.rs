use super::Line;
use crate::navigator::trimmed;

/// Marks the lines somebody has picked who calls for help, in the hotel's own log.
///
/// Their client only sends a user and a text, which it could have made up. So nothing they pick
/// counts by itself: a line is marked when it is in the log, the newest first, and left out
/// otherwise. `shown` is what people read of a line: the log has it as it was typed.
pub fn highlight(log: &mut [Line], picked: &[(i32, String)], shown: impl Fn(&str) -> String) {
    for (user, wanted) in picked {
        let wanted = trimmed(wanted);
        if wanted.is_empty() {
            continue;
        }
        let found = log.iter_mut().find(|line| {
            !line.is_marked
                && line.user == *user
                && (trimmed(&line.text) == wanted || trimmed(&shown(&line.text)) == wanted)
        });
        if let Some(line) = found {
            line.is_marked = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Line, highlight};

    fn line(user: i32, text: &str) -> Line {
        Line {
            user,
            text: text.to_owned(),
            ..Line::default()
        }
    }

    #[test]
    fn a_line_is_only_marked_when_it_was_really_said() {
        let mut log = [
            line(1, "same"),
            line(2, "same"),
            line(1, "same"),
            line(1, "a rude word"),
        ];
        let picked = [
            (1, " same ".to_owned()),
            (1, "a bobba word".to_owned()),
            (2, "never said".to_owned()),
            (1, " ".to_owned()),
        ];
        highlight(&mut log, &picked, |text| text.replace("rude", "bobba"));
        let marked: Vec<bool> = log.iter().map(|line| line.is_marked).collect();
        assert_eq!(marked, [true, false, false, true]);
    }
}
