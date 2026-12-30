//! The camera: photos people take of rooms, and the pictures of rooms the navigator shows.
//!
//! A client either draws the picture itself and sends that, or sends what there is to see and leaves the drawing to the
//! hotel. Whoever has taken a photo can buy it, for on a wall, publish it, or enter it into the competition of the day.

pub mod darkroom;
pub mod fetch;
pub mod packet;
pub mod picture;
pub(crate) mod table;

use crate::guild::painter::PainterCare;
use crate::purse::{Booking, Currency};
use darkroom::DarkroomCare;

/// How many photos somebody may take in a day.
const MOST_A_DAY: i32 = 50;

const A_DAY: i64 = 86_400;

/// The largest picture of a room somebody may send, in bytes.
pub const LARGEST_PHOTO: usize = 2 * 1024 * 1024;
/// The largest one for the navigator, in bytes.
pub const LARGEST_THUMBNAIL: usize = 1024 * 1024;

/// Who draws the pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Clients do.
    Upload,
    /// The hotel does.
    Server,
    /// Either, as the client likes.
    #[default]
    Auto,
}

/// What a client has sent, by how it begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Payload {
    /// A picture.
    Picture,
    /// What there is to see, for the hotel to draw.
    Scene,
    /// Neither.
    Unknown,
}

/// Why nothing is done with what a client has sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// It has drawn the picture, which is not wanted.
    #[error("it is a picture, but camera.render.mode is 'server'")]
    Picture,
    /// It has not, but it should have.
    #[error("it is for the hotel to draw, but camera.render.mode is 'upload'")]
    Scene,
    /// The hotel has nothing to draw with.
    #[error("it is for the hotel to draw, which has no camera.render.assets.* to draw with")]
    NothingToDrawWith,
    /// It is nothing anybody knows.
    #[error("it is neither a picture nor something to draw")]
    Unknown,
}

impl Mode {
    /// What a hotel is set to.
    #[must_use]
    pub fn parse(setting: &str) -> Self {
        match setting.trim().to_lowercase().as_str() {
            "upload" | "png" | "client" => Self::Upload,
            "server" | "json" | "air" => Self::Server,
            _ => Self::Auto,
        }
    }

    /// Whether what a client has sent is for the hotel to draw.
    ///
    /// # Errors
    ///
    /// [`Refused`] when nothing is done with it.
    pub const fn leaves_drawing(self, sent: Payload, can_draw: bool) -> Result<bool, Refused> {
        match (sent, self) {
            (Payload::Picture, Self::Server) => Err(Refused::Picture),
            (Payload::Picture, _) => Ok(false),
            (Payload::Scene, Self::Upload) => Err(Refused::Scene),
            (Payload::Scene, _) if can_draw => Ok(true),
            (Payload::Scene, _) => Err(Refused::NothingToDrawWith),
            (Payload::Unknown, _) => Err(Refused::Unknown),
        }
    }
}

impl Payload {
    /// What this is the beginning of.
    #[must_use]
    pub fn of(sent: &[u8]) -> Self {
        match *sent {
            [0x89, b'P', b'N', b'G', ..] => Self::Picture,
            [first, second, ..]
                if first & 0x0f == 8
                    && first >> 4 <= 7
                    && u16::from_be_bytes([first, second]) % 31 == 0 =>
            {
                Self::Scene
            }
            _ => Self::Unknown,
        }
    }
}

/// What is settled about the camera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraCare {
    /// Who draws.
    pub mode: Mode,
    /// What a photo costs in credits.
    pub credits: i32,
    /// What it costs besides.
    pub points: i32,
    /// In which currency.
    pub currency: Currency,
    /// What it costs to publish one.
    pub publish_points: i32,
    /// In which currency.
    pub publish_currency: Currency,
    /// How many seconds there are at least between two photos somebody publishes.
    pub publish_pause: i64,
    /// How many seconds there are at least between two they take.
    pub pause: i64,
    /// The furniture a photo is.
    pub article: i32,
    /// What such a piece of furniture says of its photo, with signs for what is different for each.
    pub data: String,
    /// Where clients find the photos.
    pub address: String,
    /// The folder they are in.
    pub photos: String,
    /// The folder with the pictures for the navigator.
    pub thumbnails: String,
    /// How many photos somebody may enter into the competition in a day.
    pub entries: i32,
    /// How the hotel makes photos itself.
    pub darkroom: DarkroomCare,
    /// How the badges of groups are drawn, if they are.
    pub painter: PainterCare,
}

impl CameraCare {
    /// The folder that pictures for this are in.
    #[must_use]
    pub fn folder(&self, purpose: Purpose) -> &str {
        match purpose {
            Purpose::Photo => &self.photos,
            Purpose::Thumbnail => &self.thumbnails,
        }
    }
}

/// A photo somebody has taken last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Photo {
    /// Where clients find it.
    pub address: String,
    /// When it was taken, in seconds since 1970.
    pub taken: i64,
    /// In which room.
    pub room: i32,
    /// What the furniture says of it.
    pub data: String,
}

impl Photo {
    /// A photo in a file of this name.
    #[must_use]
    pub fn new(care: &CameraCare, by: (i32, &str), room: i32, taken: i64, file: &str) -> Self {
        let address = format!("{}{file}", care.address);
        Self {
            data: described(&care.data, (taken, room, &address), by),
            address,
            taken,
            room,
        }
    }

    /// Whether anything can be done with it. It has to say when it was taken.
    #[must_use]
    pub fn is_sound(&self) -> bool {
        self.taken != 0 && self.data.contains(&self.taken.to_string())
    }
}

/// Somebody's photo, and what they do with it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Album {
    /// The last one they took.
    pub(crate) photo: Option<Photo>,
    /// Whether they are buying it, and it is not known what comes of that.
    pub(crate) is_buying: bool,
}

/// Fills in what the furniture says of a photo: when it was taken, in which room and where it is, and who took it. Their
/// name is added where a hotel has not thought of it.
#[must_use]
pub fn described(
    signs: &str,
    (taken, room, address): (i64, i32, &str),
    (user, name): (i32, &str),
) -> String {
    let mut filled = signs.to_owned();
    if let Some(end) = signs.rfind('}').filter(|&end| end > 0)
        && !signs.contains("\"n\"")
        && !signs.contains("%username%")
    {
        let (before, after) = signs.split_at(end);
        let gap = if before.trim() == "{" { "" } else { "," };
        filled = format!("{before}{gap}\"n\":\"%username%\"{after}");
    }
    filled
        .replace("%timestamp%", &taken.to_string())
        .replace("%room_id%", &room.to_string())
        .replace("%url%", address)
        .replace("%user_id%", &user.to_string())
        .replace("%username%", &within_quotes(name))
}

/// A text as it is between quotes in JSON, the way the emulator writes that.
fn within_quotes(text: &str) -> String {
    let mut written = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '"' => written.push_str("\\\""),
            '\\' => written.push_str("\\\\"),
            '\t' => written.push_str("\\t"),
            '\u{8}' => written.push_str("\\b"),
            '\n' => written.push_str("\\n"),
            '\r' => written.push_str("\\r"),
            '\u{c}' => written.push_str("\\f"),
            '\0'..='\u{1f}' | '\u{2028}' | '\u{2029}' => {
                written.push_str("\\u");
                let number = u32::from(letter);
                let digits = [12, 8, 4, 0].map(|at| (number >> at) & 0xf);
                written.extend(
                    digits
                        .iter()
                        .filter_map(|&digit| char::from_digit(digit, 16)),
                );
            }
            letter => written.push(letter),
        }
    }
    written
}

/// Who took a photo, by the name of its file, which is all that says so. `None` when that says nothing.
#[must_use]
pub fn photographer(data: &str) -> Option<i32> {
    let is_digit = |letter: &char| letter.is_ascii_digit();
    let starts = std::iter::once(0).chain(
        data.char_indices()
            .filter(|(_, letter)| matches!(letter, '/' | '\\' | '"'))
            .map(|(at, _)| at.saturating_add(1)),
    );
    let user = starts.filter_map(|at| data.get(at..)).find_map(|rest| {
        let user: String = rest.chars().take_while(is_digit).collect();
        let rest = rest.get(user.len()..)?.strip_prefix('_')?;
        let digits = rest.chars().take_while(is_digit).count();
        let rest = rest.get(digits..)?;
        let rest = rest.strip_prefix("_small").unwrap_or(rest);
        let is_one = (1..=10).contains(&user.len()) && digits > 0 && rest.starts_with(".png");
        is_one.then_some(user)
    })?;
    user.parse().ok().filter(|&user| user > 0)
}

/// How somebody has used the camera. That is not forgotten when they leave.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Takes {
    /// When they last wanted a photo, in seconds since 1970.
    tried: Option<i64>,
    /// When they last wanted a picture for the navigator, likewise.
    tried_thumbnail: Option<i64>,
    /// When their day began, and how many photos they have taken since.
    day: (i64, i32),
    /// When they last published one, in seconds since 1970.
    pub(crate) published_at: i64,
    /// Whether the hotel is making something for them.
    pub(crate) is_drawing: bool,
}

/// What somebody uses the camera for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// For a photo.
    Photo,
    /// For the picture of a room in the navigator.
    Thumbnail,
}

impl Takes {
    /// For how many seconds they have to wait, if they do.
    pub(crate) fn wait(&self, purpose: Purpose, now: i64, pause: i64) -> Option<i64> {
        let last = match purpose {
            Purpose::Photo => self.tried,
            Purpose::Thumbnail => self.tried_thumbnail,
        };
        let since = now.saturating_sub(last?);
        (since < pause).then(|| pause.saturating_sub(since))
    }

    /// They want one now.
    pub(crate) const fn note(&mut self, purpose: Purpose, now: i64) {
        match purpose {
            Purpose::Photo => self.tried = Some(now),
            Purpose::Thumbnail => self.tried_thumbnail = Some(now),
        }
    }

    /// They may try again at once, as nothing came of the last photo that was their doing.
    pub(crate) const fn forgive(&mut self) {
        self.tried = None;
    }

    /// Whether they have taken all photos they may today.
    pub(crate) const fn has_enough(&self, now: i64) -> bool {
        now.saturating_sub(self.day.0) < A_DAY && self.day.1 >= MOST_A_DAY
    }

    /// They have taken one.
    pub(crate) const fn count(&mut self, now: i64) {
        if self.day.1 == 0 || now.saturating_sub(self.day.0) >= A_DAY {
            self.day = (now, 1);
        } else {
            self.day.1 = self.day.1.saturating_add(1);
        }
    }
}

/// A photo somebody buys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Purchase {
    /// Who.
    pub user: i32,
    /// The furniture it is.
    pub article: i32,
    /// What that says of it, but for its own number.
    pub data: String,
    /// What they pay.
    pub price: Vec<Booking>,
}

/// A photo as others get to see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exposure {
    /// Whose it is.
    pub user: i32,
    /// In which room it was taken.
    pub room: i32,
    /// Where clients find it.
    pub address: String,
    /// When they show it, in seconds since 1970.
    pub now: i64,
}

#[cfg(test)]
mod tests {
    use super::{Mode, Payload, Purpose, Refused, Takes, described, photographer};

    #[test]
    fn a_photo_says_who_took_it() {
        let filled = |signs| described(signs, (12, 3, "http://x/7_12.png"), (7, "A \"b\"\\"));
        let whole = r#"{"t":12, "w":"http://x/7_12.png","n":"A \"b\"\\"}"#;
        assert_eq!(filled(r#"{"t":%timestamp%, "w":"%url%"}"#), whole);
        assert_eq!(filled("{ }"), r#"{ "n":"A \"b\"\\"}"#);
        assert_eq!(filled(r#"{"n":"","s":%room_id%}"#), r#"{"n":"","s":3}"#);
        assert_eq!(filled("}%user_id%"), "}7");
        assert_eq!(filled("%id%"), "%id%");
    }

    #[test]
    fn the_name_of_the_file_says_whose_photo_it_is() {
        assert_eq!(photographer("7_12.png"), Some(7));
        assert_eq!(
            photographer(r#"{"w":"http:\/\/x/77_12_small.png"}"#),
            Some(77)
        );
        assert_eq!(photographer("a7_12.png"), None);
        assert_eq!(photographer("x/7_.png y/8_1.png"), Some(8));
        assert_eq!(photographer("9999999999_1.png"), None);
        assert_eq!(photographer("0_1.png"), None);
    }

    #[test]
    fn what_was_sent_is_known_by_its_first_bytes() {
        assert_eq!(Payload::of(b"\x89PNG\r\n"), Payload::Picture);
        assert_eq!(Payload::of(&[0x78, 0x9c]), Payload::Scene);
        assert_eq!(Payload::of(&[0x78, 0x9d]), Payload::Unknown);
        assert_eq!(Payload::of(&[0x78]), Payload::Unknown);
        assert_eq!(
            Mode::Server.leaves_drawing(Payload::Picture, true),
            Err(Refused::Picture)
        );
        assert_eq!(Mode::parse(" AIR "), Mode::Server);
        assert_eq!(Mode::Auto.leaves_drawing(Payload::Scene, true), Ok(true));
    }

    #[test]
    fn nobody_takes_more_than_fifty_photos_a_day() {
        let mut takes = Takes::default();
        for _ in 0..50 {
            assert!(!takes.has_enough(1000));
            takes.count(1000);
        }
        assert!(takes.has_enough(87_399));
        assert!(!takes.has_enough(87_400));
        takes.count(87_400);
        assert!(!takes.has_enough(87_401));
    }

    #[test]
    fn one_waits_between_two_photos() {
        let mut takes = Takes::default();
        assert_eq!(takes.wait(Purpose::Photo, 5, 15), None);
        takes.note(Purpose::Photo, 5);
        assert_eq!(takes.wait(Purpose::Photo, 9, 15), Some(11));
        assert_eq!(takes.wait(Purpose::Thumbnail, 9, 15), None);
        assert_eq!(takes.wait(Purpose::Photo, 20, 15), None);
        takes.forgive();
        assert_eq!(takes.wait(Purpose::Photo, 9, 15), None);
    }
}
