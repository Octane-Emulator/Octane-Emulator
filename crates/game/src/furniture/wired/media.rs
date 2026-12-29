//! What boxes are set to that have a room heard and seen: sounds, videos and what it is advertised with.

use std::collections::BTreeSet;

use super::letters::cut;
use super::source::{FurniSource, Picks, UserSource};
use super::variable::{Holder, Operand};
use crate::furniture::{Arrangement, Definition};

/// What such a box does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaKind {
    /// It plays a sound out of a pack for jukeboxes.
    Jingle,
    /// It puts a video on for the whole room.
    Broadcast,
    /// It has the room listed among those where something is on.
    Advert,
}

/// What one does, with all it is set to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Media {
    /// People hear a sound.
    Jingle(Jingle),
    /// Everybody sees a video, or none any more.
    Broadcast(Broadcast),
    /// The room is advertised.
    Advert(Advert),
}

/// Why such a box could not be set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaFault {
    /// There is no such sound, or nothing says which it is.
    Sound,
    /// The pack it is in is not in the room.
    NoPack,
    /// The effect cannot wait for less than half a second.
    Delay,
}

impl MediaFault {
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::Sound => "wiredfurni.error.trax_sound.invalid_configuration",
            Self::NoPack => "wiredfurni.error.trax_sound.pack_not_in_room",
            Self::Delay => "Delay too long",
        }
    }
}

/// A sound that people hear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jingle {
    /// The number of the pack it is in. It is remembered though the box goes by furniture.
    pub pack: i32,
    /// Whether it is in a pack that is a piece of furniture, and not in that one.
    pub is_by_furniture: bool,
    /// That furniture. If there are several any of them will do.
    pub packs: Picks,
    /// Which sound of the pack it is, or the variable that says so.
    pub number: Operand,
    /// Whether only some hear it, and not everybody.
    pub is_for_some: bool,
    /// Those who do.
    pub listeners: UserSource,
}

impl Default for Jingle {
    fn default() -> Self {
        let mut number = Operand {
            number: 1,
            ..Operand::default()
        };
        number.what.holder = Holder::Furni;
        Self {
            pack: SoundPack::FIRST,
            is_by_furniture: false,
            packs: Picks {
                source: FurniSource::Picked,
                items: Vec::new(),
            },
            number,
            is_for_some: false,
            listeners: UserSource::Trigger,
        }
    }
}

/// A pack of sounds that songs for jukeboxes are made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SoundPack(u8);

impl SoundPack {
    /// The one that a box plays from unless somebody says otherwise.
    const FIRST: i32 = 80;

    /// The last of those whose sounds are numbered one after the other.
    const LAST_IN_LINE: u8 = 72;

    /// The numbers of the first sounds of the two that are not.
    const APART: [(u8, i32); 2] = [(80, 737), (81, 746)];

    /// How many sounds there are in each.
    const SOUNDS: i32 = 9;

    /// How the names of furniture begin that is one.
    const NAME: &str = "sound_set_";

    /// The pack with a number, if there is one.
    #[must_use]
    pub fn of(number: i32) -> Option<Self> {
        let pack = u8::try_from(number).ok()?;
        let is_there = (1..=Self::LAST_IN_LINE).contains(&pack)
            || Self::APART.iter().any(|&(apart, _)| apart == pack);
        is_there.then_some(Self(pack))
    }

    /// The pack that some furniture is.
    #[must_use]
    pub fn of_furniture(what: &Definition) -> Option<Self> {
        let name = what.name.to_lowercase();
        Self::of(name.strip_prefix(Self::NAME)?.parse().ok()?)
    }

    /// Whether any furniture in a room is it.
    pub(crate) fn is_in(self, arrangement: &Arrangement) -> bool {
        let floor = arrangement.floor_items().map(|lies| &lies.item);
        let walls = arrangement.wall_items().map(|hangs| &hangs.item);
        let mut items = floor.chain(walls);
        items.any(|item| Self::of_furniture(&item.definition) == Some(self))
    }

    /// The number of the first of its sounds.
    fn first(self) -> i32 {
        let apart = Self::APART.iter().find(|&&(pack, _)| pack == self.0);
        apart.map_or((i32::from(self.0) - 1) * Self::SOUNDS + 1, |&(_, first)| {
            first
        })
    }

    /// The number of one of its sounds, which are counted from one.
    #[must_use]
    pub fn sound(self, place: i32) -> Option<i32> {
        (1..=Self::SOUNDS)
            .contains(&place)
            .then(|| self.first() + place - 1)
    }

    /// The pack that a sound is in.
    fn with(sound: i32) -> Option<Self> {
        let in_line = (sound - 1).div_euclid(Self::SOUNDS) + 1;
        let apart = Self::APART.iter().map(|&(pack, _)| i32::from(pack));
        let mut packs = std::iter::once(in_line).chain(apart).filter_map(Self::of);
        packs.find(|pack| (0..Self::SOUNDS).contains(&(sound - pack.first())))
    }

    /// The packs whose sounds are in a song, by its notes: layers with colons between them, and in each a sound and
    /// how long it lasts, and so on.
    #[must_use]
    pub fn in_song(notes: &str) -> BTreeSet<Self> {
        let layers = notes.split(':').filter(|layer| layer.contains(','));
        let sounds = layers.flat_map(|layer| layer.split(';'));
        let sounds = sounds.filter_map(|note| note.split_once(',')?.0.trim().parse().ok());
        sounds
            .filter(|&sound: &i32| sound > 0)
            .filter_map(Self::with)
            .collect()
    }
}

/// A video for the whole room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Broadcast {
    /// Which one, by its number among all videos.
    pub video: String,
    /// Whether it is put on, and not taken off.
    pub is_on: bool,
}

impl Broadcast {
    /// How long the name of a video can be, in the client's units.
    const LONGEST: usize = 100;

    /// What somebody has typed for one.
    #[must_use]
    pub fn typed(text: &str) -> String {
        cut(&text.replace('\t', ""), Self::LONGEST)
    }

    /// The video that everybody sees, if any.
    #[must_use]
    pub fn shown(&self) -> Option<&str> {
        (self.is_on && !self.video.is_empty()).then_some(self.video.as_str())
    }
}

impl Default for Broadcast {
    fn default() -> Self {
        Self {
            video: String::new(),
            is_on: true,
        }
    }
}

/// What a room is advertised with.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Advert {
    /// What it says in the first place.
    pub title: String,
    /// What more it says.
    pub text: String,
    /// What it is listed under.
    pub category: i32,
}

/// How long its texts may be, in the client's units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdvertLimits {
    /// The first.
    pub title: usize,
    /// What more it says.
    pub text: usize,
}

impl Default for AdvertLimits {
    fn default() -> Self {
        Self {
            title: 60,
            text: 200,
        }
    }
}

impl Advert {
    /// The highest number of a category.
    const LAST_CATEGORY: i32 = 50;

    /// The category nearest to a number.
    #[must_use]
    pub fn category(number: i32) -> i32 {
        number.clamp(0, Self::LAST_CATEGORY)
    }

    /// As much of one of its texts as there is room for, on one line.
    #[must_use]
    pub fn line(text: &str, longest: usize) -> String {
        let text = text.replace(['\t', '\r'], "").replace('\n', " ");
        cut(text.trim_matches(|letter| letter <= ' '), longest)
    }

    /// What somebody has typed for one, with a tab between its two texts.
    #[must_use]
    pub fn typed(text: &str, category: i32, limits: AdvertLimits) -> Self {
        let mut texts = text.split('\t');
        let mut next = |longest| Self::line(texts.next().unwrap_or_default(), longest);
        Self {
            title: next(limits.title),
            text: next(limits.text),
            category: Self::category(category),
        }
    }

    /// The same with no more in it than there may be.
    pub(super) fn within(self, limits: AdvertLimits) -> Self {
        Self {
            title: Self::line(&self.title, limits.title),
            text: Self::line(&self.text, limits.text),
            ..self
        }
    }

    /// Whether it says anything.
    #[must_use]
    pub fn says_anything(&self) -> bool {
        !self.title.is_empty() || !self.text.is_empty()
    }
}

impl Media {
    pub(super) fn fresh(kind: MediaKind) -> Self {
        match kind {
            MediaKind::Jingle => Self::Jingle(Jingle::default()),
            MediaKind::Broadcast => Self::Broadcast(Broadcast::default()),
            MediaKind::Advert => Self::Advert(Advert::default()),
        }
    }

    /// The same with no more in it than there may be.
    pub(super) fn within(self, limits: AdvertLimits) -> Self {
        match self {
            Self::Advert(advert) => Self::Advert(advert.within(limits)),
            other => other,
        }
    }

    pub(super) const fn kind(&self) -> MediaKind {
        match self {
            Self::Jingle(_) => MediaKind::Jingle,
            Self::Broadcast(_) => MediaKind::Broadcast,
            Self::Advert(_) => MediaKind::Advert,
        }
    }

    /// Whether it is about whoever set the trigger off.
    pub(super) const fn needs_somebody(&self) -> bool {
        match self {
            Self::Jingle(jingle) => {
                (jingle.is_for_some && matches!(jingle.listeners, UserSource::Trigger))
                    || (jingle.number.is_variable && jingle.number.what.needs_somebody())
            }
            Self::Broadcast(_) | Self::Advert(_) => false,
        }
    }

    /// The furniture that was picked for it.
    pub(super) fn picks(&self) -> impl Iterator<Item = &Picks> {
        let jingle = match self {
            Self::Jingle(jingle) => Some([&jingle.packs, &jingle.number.what.furni]),
            Self::Broadcast(_) | Self::Advert(_) => None,
        };
        jingle.into_iter().flatten()
    }

    pub(super) fn picks_mut(&mut self) -> impl Iterator<Item = &mut Picks> {
        let jingle = match self {
            Self::Jingle(jingle) => Some([&mut jingle.packs, &mut jingle.number.what.furni]),
            Self::Broadcast(_) | Self::Advert(_) => None,
        };
        jingle.into_iter().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::{Advert, SoundPack};

    #[test]
    fn the_sounds_of_a_pack_are_nine_in_a_row() {
        let sound = |pack, place| SoundPack::of(pack).and_then(|pack| pack.sound(place));
        assert_eq!(sound(1, 1), Some(1));
        assert_eq!(sound(72, 9), Some(648));
        assert_eq!([sound(80, 1), sound(80, 9)], [Some(737), Some(745)]);
        assert_eq!([sound(81, 1), sound(81, 9)], [Some(746), Some(754)]);
        assert_eq!([sound(80, 0), sound(80, 10)], [None, None]);
        for pack in [0, 73, 79, 82, -1, 336] {
            assert_eq!(SoundPack::of(pack), None, "{pack}");
        }
        for pack in (1..=72).chain([80, 81]) {
            for place in 1..=9 {
                let pack = SoundPack::of(pack);
                let sound = pack.and_then(|pack| pack.sound(place));
                assert_eq!(sound.and_then(SoundPack::with), pack);
            }
        }
        for sound in [0, 649, 736, 755, -5, i32::MAX] {
            assert_eq!(SoundPack::with(sound), None, "{sound}");
        }
    }

    #[test]
    fn a_song_is_made_of_the_packs_its_notes_are_in() {
        let packs = |notes| {
            let packs = SoundPack::in_song(notes).into_iter();
            packs.map(|SoundPack(pack)| pack).collect::<Vec<_>>()
        };
        assert_eq!(packs("1:1,2;10,1; 737 ,4:2:x,1;0,3;20,1"), [1, 2, 3, 80]);
        assert_eq!(packs(""), Vec::<u8>::new());
        assert_eq!(packs("1:28:,5;28"), Vec::<u8>::new());
    }

    #[test]
    fn what_a_room_is_advertised_with_is_on_one_line() {
        assert_eq!(Advert::line(" a\tb\r\nc ", 10), "ab c");
        assert_eq!(Advert::line("abcdef", 3), "abc");
    }
}
