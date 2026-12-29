//! Small choices of a hotel about how it treats people: what it says to those who come in, in which window it tells
//! somebody something, what it does with a song.

use std::time::Duration;

use crate::command::packet::Window;
use crate::house::Settings;

/// What it has chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Habits {
    /// What somebody is told who comes in, if anything.
    pub welcome: Option<Welcome>,
    /// Where people are told something that is for them alone.
    pub window: Window,
    /// Where they are told which plugins there are.
    pub plugin_window: Window,
    /// Whether the staff read in their chat who has used a word that is reported.
    pub tells_staff: bool,
    /// Whether there are pirates and crocodiles.
    pub has_eggs: bool,
    /// Whether it is written down who comes to which room.
    pub logs_visits: bool,
}

/// What somebody is told who comes in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Welcome {
    /// The words. `%username%` and `%user%` are whoever it is.
    pub text: String,
    /// How long after they have come.
    pub after: Duration,
    /// Where.
    pub window: Window,
}

impl Habits {
    pub(crate) fn read(settings: &Settings) -> Self {
        let window = Window::older(settings.flag("hotel.alert.oldstyle", false));
        let older = settings.flag("commands.plugins.oldstyle", false);
        let is_welcoming = settings.flag("hotel.welcome.alert.enabled", false);
        Self {
            welcome: is_welcoming.then(|| Welcome::read(settings)),
            window,
            plugin_window: if older { Window::Scroll } else { window },
            tells_staff: settings.flag("notify.staff.chat.auto.report", false),
            has_eggs: settings.flag("easter_eggs.enabled", false),
            logs_visits: settings.flag("hotel.room.enter.logs", true),
        }
    }
}

impl Default for Habits {
    fn default() -> Self {
        Self::read(&Settings::default())
    }
}

impl Welcome {
    fn read(settings: &Settings) -> Self {
        let text = settings.text("hotel.welcome.alert.message", "");
        let signs = [
            ("<br>", "<br/>"),
            ("<br />", "<br/>"),
            ("\\r", "\r"),
            ("\\n", "\n"),
            ("\\t", "\t"),
        ];
        Self {
            text: signs
                .iter()
                .fold(text, |text, (written, meant)| text.replace(written, meant)),
            after: Duration::from_millis(settings.number("hotel.welcome.alert.delay", 5000)),
            window: Window::older(settings.flag("hotel.welcome.alert.oldstyle", false)),
        }
    }

    /// What they read who are called this: all of it in one piece, or a piece for each line.
    #[must_use]
    pub fn pieces(&self, name: &str) -> Vec<String> {
        let text = self
            .text
            .replace("%username%", name)
            .replace("%user%", name);
        if self.window == Window::Plain {
            return vec![text];
        }
        let mut lines: Vec<String> = text.split("<br/>").map(str::to_owned).collect();
        // Java leaves out what is empty at the end, but not when that is all there is.
        let ends = lines.iter().rposition(|line| !line.is_empty());
        if !text.is_empty() {
            lines.truncate(ends.map_or(0, |at| at.saturating_add(1)));
        }
        lines
    }
}

/// What somebody says to sing it.
pub const PIRATE: &str = "i am a pirate";
/// What somebody says of themselves to be a crocodile.
pub const CROCODILE: &str = "crickey!";
/// The bubble a pirate sings in.
pub const SINGS_IN: i32 = 29;

/// The song, line by line. An empty one is no line at all.
pub const SONG: [&str; 60] = [
    "Do what you want, 'cause a pirate is free,",
    "You are a pirate!",
    "",
    "Yar har, fiddle di dee,",
    "Being a pirate is all right with me,",
    "Do what you want 'cause a pirate is free, ",
    "You are a pirate!",
    "Yo Ho, ahoy and avast,",
    "Being a pirate is really badass!",
    "Hang the black flag at the end of the mast!",
    "You are a pirate!",
    "",
    "You are a pirate! - Yay!",
    "",
    "We've got us a map, (a map! )",
    "To lead us to a hidden box,",
    "That's all locked up with locks! (with locks! )",
    "And buried deep away!",
    "",
    "We'll dig up the box, (the box! )",
    "We know it's full of precious booty! ",
    "Burst open the locks!",
    "And then we'll say hooray! ",
    "",
    "Yar har, fiddle di dee,",
    "Being a pirate is all right with me!",
    "Do what you want 'cause a pirate is free, ",
    "",
    "You are a pirate!",
    "Yo Ho, ahoy and avast,",
    "Being a Pirate is really badass!",
    "Hang the black flag",
    "At the end of the mast!",
    "You are a pirate!",
    "",
    "Hahaha!",
    "",
    "",
    "We're sailing away (set sail! ), ",
    "Adventure awaits on every shore!",
    "We set sail and explore (ya-har! )",
    "And run and jump all day (Yay! )",
    "We float on our boat (the boat! )",
    "Until it's time to drop the anchor, ",
    "Then hang up our coats (aye-aye! )",
    "Until we sail again!",
    "",
    "Yar har, fiddle di dee,",
    "Being a pirate is all right with me!",
    "Do what you want 'cause a pirate is free, ",
    "You are a pirate!",
    "",
    "Yar har, wind at your back, lads,",
    "Wherever you go!",
    "",
    "",
    "Blue sky above and blue ocean below,",
    "You are a pirate!",
    "",
    "You are a pirate!",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn welcome(text: &str, window: Window) -> Vec<String> {
        Welcome {
            text: text.to_owned(),
            after: Duration::ZERO,
            window,
        }
        .pieces("ada")
    }

    #[test]
    fn a_welcome_is_one_text_or_a_line_for_each() {
        let text = "Hi %user%<br/><br/>It is %username%<br/><br/>";
        let whole = "Hi ada<br/><br/>It is ada<br/><br/>";
        assert_eq!(welcome(text, Window::Plain), [whole]);
        assert_eq!(welcome(text, Window::Scroll), ["Hi ada", "", "It is ada"]);
        assert_eq!(welcome("", Window::Scroll), [""]);
        assert_eq!(welcome("<br/>", Window::Scroll), [""; 0]);
    }
}
