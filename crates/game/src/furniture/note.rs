//! Notes that people stick on the walls.

/// The colours a note can have. Whatever is written on one of them stands behind its colour in its state.
pub const COLOURS: [&str; 8] = [
    "9CCEFF", "9CFF9C", "FF9CFF", "FF9C9C", "FFC69C", "C69CFF", "9CFFE8", YELLOW,
];

/// The colour of a note nobody has written on.
pub const YELLOW: &str = "FFFF33";

/// How long a state is at least that says something of a note.
const SHORTEST: usize = 6;

/// The colour that is written like this, in small letters or capitals.
#[must_use]
pub fn colour(text: &str) -> Option<&'static str> {
    let text = text.to_uppercase();
    COLOURS.into_iter().find(|colour| *colour == text)
}

/// The state of a note with something on it.
#[must_use]
pub fn write(colour: &str, text: &str) -> String {
    format!("{colour} {text}")
}

/// What everybody sees of a note without reading it: its colour.
pub(crate) fn seen(state: &str) -> &str {
    state.split(' ').next().unwrap_or_default()
}

/// Whether a state is too short to be that of a note.
pub(crate) fn is_blank(state: &str) -> bool {
    state.encode_utf16().count() < SHORTEST
}
