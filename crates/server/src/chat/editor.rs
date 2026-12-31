use octane_game::Emotion;

use super::{Bubble, Bubbles, Etiquette, Judgement, Word, WordFilter};
use crate::account::Account;

/// Whoever holds this may use any word.
pub const UNFILTERED: &str = "acc_chat_no_filter";

/// What a client writes in the place of a colour, which only those in the club may use.
const COLOUR_TAGS: [&str; 5] = ["@red@", "@cyan@", "@blue@", "@green@", "@purple@"];

/// What the client reads as a colour between two `@` where a line begins, the short names as well.
const LEADING_COLOURS: [&str; 20] = [
    "red", "orange", "yellow", "green", "cyan", "blue", "purple", "pink", "white", "brown", "r",
    "o", "y", "g", "c", "b", "pr", "pk", "w", "br",
];

/// Makes what somebody writes fit to be said.
#[derive(Debug, Clone)]
pub struct Editor {
    max_length: usize,
    filter: WordFilter,
    /// Whether the hotel looks at what is said in rooms.
    filters_rooms: bool,
    /// The bubbles there are.
    pub bubbles: Bubbles,
}

/// How something is said that somebody has written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wording {
    /// What they wrote, as much as there may be of it.
    pub written: String,
    /// What is said of that, which may be nothing at all.
    pub text: String,
    /// The face they make.
    pub emotion: Emotion,
    /// The bubble it is shown in.
    pub bubble: i32,
    /// Whether they are to answer for it.
    pub is_reported: Option<String>,
}

impl Editor {
    /// An editor who goes by these rules, and knows these words and bubbles.
    #[must_use]
    pub fn new(etiquette: &Etiquette, words: Vec<Word>, bubbles: Vec<Bubble>) -> Self {
        Self {
            max_length: etiquette.max_length,
            filter: WordFilter::new(words, etiquette.sees_through),
            filters_rooms: etiquette.filters_rooms,
            bubbles: Bubbles::new(bubbles, etiquette.banned_bubbles.clone()),
        }
    }

    /// Goes by these rules from now on.
    pub fn follow(&mut self, etiquette: &Etiquette) {
        self.max_length = etiquette.max_length;
        self.filters_rooms = etiquette.filters_rooms;
        self.filter.sees_through = etiquette.sees_through;
        self.bubbles.banned.clone_from(&etiquette.banned_bubbles);
    }

    /// The words it knows.
    #[must_use]
    pub const fn words(&self) -> &WordFilter {
        &self.filter
    }

    /// Goes by these words from now on.
    pub fn learn_words(&mut self, words: Vec<Word>) {
        self.filter = self.filter.with_words(words);
    }

    /// Knows these bubbles from now on.
    pub fn learn_bubbles(&mut self, bubbles: Vec<Bubble>) {
        self.bubbles = self.bubbles.with_listed(bubbles);
    }

    /// What is left of a text that somebody writes for somebody else to say, or `None` when nothing is or it may
    /// not be said. It is not reported, for whoever says it has not written it.
    #[must_use]
    pub fn quote(&self, text: &str, author: &Account) -> Option<String> {
        match self.judge(text, author) {
            Judgement::Shown(text) => Some(text),
            Judgement::Reported(_) => Some(self.censor(text)),
            Judgement::Hidden => None,
        }
        .filter(|text| !text.is_empty())
    }

    fn judge(&self, text: &str, author: &Account) -> Judgement {
        if self.filters_rooms && !author.rank.holds(UNFILTERED) {
            self.filter.judge(text)
        } else {
            Judgement::Shown(text.to_owned())
        }
    }

    /// A text that is there to stay, such as a name, with every word taken out that the hotel does
    /// not want to read. That is so whoever has written it, and wherever else the hotel looks.
    #[must_use]
    pub fn censor(&self, text: &str) -> String {
        self.filter.replace(text)
    }

    /// What is left of something written to a friend, and for how many seconds each word that was taken
    /// out is muted for.
    pub(crate) fn reword(&self, text: &str) -> (String, Vec<i32>) {
        let (text, found) = self.filter.replace_and_find(text);
        let mutes = found.into_iter().map(|word| word.mute_for);
        (text, mutes.filter(|&seconds| seconds > 0).collect())
    }

    /// How a text is said that somebody has written and asks to be shown in this bubble.
    #[must_use]
    pub fn word(&self, text: &str, bubble: i32, account: &Account, now: i64) -> Wording {
        let written = shorten(text, self.max_length);
        let text = if account.is_in_club(now) {
            written.to_owned()
        } else {
            without_colours(written)
        };
        let (text, is_reported) = match self.judge(&text, account) {
            Judgement::Shown(text) => (text, None),
            Judgement::Hidden => (String::new(), None),
            Judgement::Reported(word) => (String::new(), Some(word)),
        };
        Wording {
            text,
            is_reported,
            // Taken out words do not change the face they were written with.
            emotion: Emotion::of(written),
            bubble: self.bubbles.shown(bubble, account, now),
            written: written.to_owned(),
        }
    }
}

/// A text without the marks that colour it, also those that only come about when another is taken out.
fn without_colours(text: &str) -> String {
    let mut text = text.to_owned();
    loop {
        let plainer = COLOUR_TAGS
            .iter()
            .fold(text.clone(), |text, tag| text.replace(tag, ""));
        let plainer = without_leading_colour(&plainer).to_owned();
        if plainer.len() == text.len() {
            return plainer;
        }
        text = plainer;
    }
}

/// A text without the colour the client would read where it begins.
fn without_leading_colour(text: &str) -> &str {
    let tag = text.strip_prefix('@').and_then(|tag| tag.split_once('@'));
    tag.filter(|(name, _)| LEADING_COLOURS.contains(name))
        .map_or(text, |(_, rest)| rest)
}

/// The beginning of a text, as much as there may be of it. A sign the client counts as two is not
/// cut in half, as the reference implementation does.
pub(crate) fn shorten(text: &str, max_length: usize) -> &str {
    let mut length = 0;
    let end = text.char_indices().find_map(|(index, c)| {
        length += c.len_utf16();
        (length > max_length).then_some(index)
    });
    end.and_then(|end| text.get(..end)).unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use super::{shorten, without_colours};

    #[test]
    fn a_text_is_cut_where_the_client_would_count_too_much() {
        assert_eq!(shorten("hello", 5), "hello");
        assert_eq!(shorten("hello", 4), "hell");
        assert_eq!(shorten("héllo", 2), "hé");
        assert_eq!(shorten("a😀b", 3), "a😀");
        assert_eq!(shorten("a😀b", 2), "a", "not half a smiley");
    }

    #[test]
    fn colours_are_taken_out_and_nothing_else() {
        assert_eq!(without_colours("@red@a@@blue@b @pink@"), "a@b @pink@");
        for hidden in [
            "@r@red@ed@hi",
            "@r@hi",
            "@pink@hi",
            "@@red@r@hi",
            "@y@@w@hi",
        ] {
            assert_eq!(without_colours(hidden), "hi", "{hidden}");
        }
        for plain in ["@Bob@hi", "@Red@hi", "hi @r@", "@red", "@"] {
            assert_eq!(without_colours(plain), plain);
        }
    }
}
