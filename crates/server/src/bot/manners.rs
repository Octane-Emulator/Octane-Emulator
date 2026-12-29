//! What Frank says, as it is written down.

use std::sync::Arc;

use polaris_game::room::bot::Manners;

/// How many words he has an answer to at most.
const REPLIES: usize = 256;

/// In how many ways somebody can ask to be shown out at most.
const FAREWELLS: usize = 32;

/// What starts a row that is about him, and not an answer.
const ABOUT_HIM: &str = "__";

/// Makes sense of the rows: words with a semicolon between them, and lines. What is not in them is as it has always been.
#[must_use]
pub fn manners(rows: &[(String, String)]) -> Manners {
    let mut manners = Manners::default();
    for (words, lines) in rows {
        let lines: Vec<String> = lines
            .split('\n')
            .map(trimmed)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect();
        let Some(first_line) = lines.first() else {
            continue;
        };
        let first = trimmed(words.split(';').next().unwrap_or_default());
        match first {
            "__door_lines" => manners.door_lines = lines,
            "__busy_whisper" => manners.excuse.clone_from(first_line),
            "__door_triggers" => {
                manners.farewells = lines
                    .iter()
                    .take(FAREWELLS)
                    .map(|line| line.to_lowercase())
                    .collect();
            }
            _ if first.starts_with(ABOUT_HIM) => {
                tracing::warn!(first, "nobody knows what this says about Frank");
            }
            _ => {
                let lines: Arc<[String]> = lines.into();
                let room = REPLIES.saturating_sub(manners.replies.len());
                let words = words.split(';').map(|word| trimmed(word).to_lowercase());
                let words = words.filter(|word| !word.is_empty()).take(room);
                let replies = words.map(|word| (word, Arc::clone(&lines)));
                manners.replies.extend(replies);
            }
        }
    }
    manners
}

/// Without anything around it that the emulator takes for nothing.
fn trimmed(text: &str) -> &str {
    text.trim_matches(|c| c <= ' ')
}
