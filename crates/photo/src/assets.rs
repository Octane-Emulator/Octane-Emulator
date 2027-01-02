//! Where drawings are, and finding the one with a name.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use octane_badge::{BadgeCode, Elements};
use serde_json::Value;

use crate::library::{Bounds, Library, Palette, is_safe, text};
use crate::picture::Picture;

/// How the name of the badge of a guild begins. Its code comes after that.
pub(crate) const BADGE: &str = "group_badge:";

/// The endings a bundle can have. The first that is there is read.
const ENDINGS: [&str; 2] = ["nitro", "hab"];

/// The most parts of a name that are taken for the name of a bundle.
const MOST_PARTS: usize = 12;

/// The longest list there may be of which bundle has what of a figure, in bytes.
const LONGEST_MAP: u64 = 32 * 1024 * 1024;

/// The most points a sheet has.
const LARGEST_SHEET: u64 = 16 * 1024 * 1024;

/// How long it is believed that there is no such drawing. A hotel gets new furniture and clothes while it is open.
const BELIEVED: Duration = Duration::from_secs(60);

/// How many bytes of overlays are kept at hand.
const OVERLAYS: usize = 16 * 1024 * 1024;

/// The folders and files with drawings. None of them has to be there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    /// Drawings one by one, each a PNG. They come before all others.
    pub sprites: Option<PathBuf>,
    /// What can be laid over a photo, each a PNG.
    pub overlays: Option<PathBuf>,
    /// Bundles of furniture.
    pub furniture: Option<PathBuf>,
    /// Bundles of what people wear.
    pub figures: Option<PathBuf>,
    /// Which of those has what.
    pub figure_map: Option<PathBuf>,
    /// Bundles of effects.
    pub effects: Option<PathBuf>,
    /// Which of those has what.
    pub effect_map: Option<PathBuf>,
    /// Bundles of pets.
    pub pets: Option<PathBuf>,
    /// Walls, floors, doors and what is behind windows: a bundle or a folder.
    pub room: Option<PathBuf>,
    /// The colours of wallpapers that are not to be as clients have them.
    pub wall_colours: Option<PathBuf>,
    /// About how many bytes of drawings are kept at hand.
    pub kept: usize,
    /// The longest bundle that is read, in bytes.
    pub longest: u64,
}

/// All drawings a hotel has.
#[derive(Debug)]
pub struct Assets {
    places: Places,
    /// What badges of guilds are made of.
    badges: Mutex<Elements>,
    libraries: Mutex<Shelf<PathBuf, Library>>,
    pictures: Mutex<Shelf<String, Picture>>,
    overlays: Mutex<Shelf<String, Picture>>,
    maps: Mutex<Option<(Stamps, Arc<Maps>)>>,
    walls: HashMap<String, [u8; 3]>,
}

impl Assets {
    /// The drawings that are there. Nothing is read yet but the colours of walls.
    #[must_use]
    pub fn new(places: Places) -> Self {
        let eighth = places.kept.div_euclid(8);
        Self {
            libraries: Mutex::new(Shelf::new(eighth.saturating_mul(5))),
            pictures: Mutex::new(Shelf::new(eighth.saturating_mul(3))),
            overlays: Mutex::new(Shelf::new(OVERLAYS)),
            maps: Mutex::default(),
            walls: places
                .wall_colours
                .as_deref()
                .map(walls)
                .unwrap_or_default(),
            places,
            badges: Mutex::default(),
        }
    }

    /// Whether there is anything to draw a photo with.
    #[must_use]
    pub fn is_there(&self) -> bool {
        let is_there =
            |place: &Option<PathBuf>, is: fn(&Path) -> bool| place.as_deref().is_some_and(is);
        let places = &self.places;
        [
            &places.sprites,
            &places.furniture,
            &places.figures,
            &places.pets,
        ]
        .into_iter()
        .any(|place| is_there(place, Path::is_dir))
            || is_there(&places.room, Path::exists)
    }

    /// Makes the badges of guilds of this from now on.
    pub fn learn_badges(&self, badges: Elements) {
        *lock(&self.badges) = badges;
        lock(&self.pictures).forget(|name| name.starts_with(BADGE));
    }

    /// The colour of a wallpaper that is not to be as clients have it.
    pub(crate) fn wall(&self, paper: &str) -> Option<[u8; 3]> {
        self.walls.get(paper).copied()
    }

    /// The drawing with this name.
    pub(crate) fn picture(&self, name: &str) -> Option<Arc<Picture>> {
        let name = without_colour(name);
        let badge = name.strip_prefix(BADGE);
        if badge.is_none() && !is_safe(&name) {
            return None;
        }
        kept(&self.pictures, &name, Picture::weight, || {
            if let Some(code) = badge {
                return self.badge(code);
            }
            loose(self.places.sprites.as_deref(), &name, self.bounds())
                .or_else(|| self.library(&name)?.picture(&name))
        })
    }

    /// What can be laid over a photo.
    pub(crate) fn overlay(&self, name: &str) -> Option<Arc<Picture>> {
        if !is_safe(name) {
            return None;
        }
        kept(&self.overlays, name, Picture::weight, || {
            loose(self.places.overlays.as_deref(), name, self.bounds())
        })
    }

    /// The colours with this name that go with a drawing.
    pub(crate) fn palette(&self, name: &str, palette: &str) -> Option<Palette> {
        let name = without_colour(name);
        if !is_safe(&name) {
            return None;
        }
        self.library(&name)?.palette(palette).cloned()
    }

    fn bounds(&self) -> Bounds {
        Bounds {
            longest: self.places.longest,
            largest: LARGEST_SHEET,
        }
    }

    fn badge(&self, code: &str) -> Option<Picture> {
        let code = code.parse().ok().or_else(|| BadgeCode::older(code))?;
        let badge = lock(&self.badges).draw(&code)?;
        Some(Picture {
            width: u32::try_from(badge.width()).ok()?,
            height: u32::try_from(badge.height()).ok()?,
            points: badge.pixels().to_vec(),
        })
    }

    /// The set of drawings that one with this name is in: of rooms, of what people wear, or else the one that its own
    /// name begins with.
    fn library(&self, name: &str) -> Option<Arc<Library>> {
        let places = &self.places;
        let has = |library: &Arc<Library>| library.has(name);
        let room = places.room.as_deref();
        if let Some(room) = room.and_then(|room| self.open(room)).filter(has) {
            return Some(room);
        }
        let worn = worn(name);
        let maps = worn.as_ref().map(|_| self.maps());
        let worn = match worn.zip(maps.as_deref()) {
            Some((Worn::Effect(number), maps)) => {
                Some((&places.effects, [maps.effects.get(number), None]))
            }
            Some((Worn::Part(part), maps)) => {
                let number = part.split_once(':').map_or("", |(_, number)| number);
                // The back of the hair and the sleeves of a shirt are often in no list, but clients have loaded the bundle
                // for the hair or the shirt itself, which goes by the same number.
                let lists = [maps.parts.get(&part), maps.numbers.get(number)];
                Some((&places.figures, lists))
            }
            None => None,
        };
        if let Some((Some(folder), lists)) = worn {
            let names = lists.into_iter().flatten().flatten();
            let mut names = names.filter(|name| is_safe(name));
            let library = names.find_map(|name| self.bundle(folder, name).filter(has));
            if library.is_some() {
                return library;
            }
        }
        let folders = [&places.furniture, &places.pets].into_iter().flatten();
        folders.filter(|folder| folder.is_dir()).find_map(|folder| {
            let cuts = name.match_indices('_').map(|(at, _)| at).take(MOST_PARTS);
            let mut cuts: Vec<usize> = cuts.collect();
            cuts.reverse();
            // Some have the very name of their bundle.
            cuts.push(name.len());
            let mut names = cuts.into_iter().filter_map(|cut| name.get(..cut));
            names.find_map(|start| self.bundle(folder, start).filter(has))
        })
    }

    fn bundle(&self, folder: &Path, name: &str) -> Option<Arc<Library>> {
        let mut files = ENDINGS
            .map(|ending| folder.join(format!("{name}.{ending}")))
            .into_iter();
        self.open(&files.find(|file| file.is_file())?)
    }

    fn open(&self, path: &Path) -> Option<Arc<Library>> {
        kept(&self.libraries, path, Library::weight, || {
            Library::open(path, self.bounds()).unwrap_or_else(|error| {
                tracing::warn!(file = %path.display(), %error, "drawings cannot be read");
                None
            })
        })
    }

    /// The lists of which bundle has what, which are read again once one of them is another file than it was.
    fn maps(&self) -> Arc<Maps> {
        let files = [&self.places.figure_map, &self.places.effect_map].map(Option::as_deref);
        let stamps = files.map(|file| {
            let file = fs::metadata(file?).ok()?;
            Some((file.modified().ok(), file.len()))
        });
        let mut kept = lock(&self.maps);
        if let Some((_, maps)) = kept.as_ref().filter(|(of, _)| *of == stamps) {
            return Arc::clone(maps);
        }
        let [figures, effects] = files;
        let (parts, numbers) = figure_map(figures);
        let maps = Arc::new(Maps {
            parts,
            numbers,
            effects: effect_map(effects),
        });
        *kept = Some((stamps, Arc::clone(&maps)));
        maps
    }
}

/// When the lists were written and how long they are, for those that are there.
type Stamps = [Option<(Option<SystemTime>, u64)>; 2];

/// Which bundles have what of a figure.
#[derive(Debug)]
struct Maps {
    /// By the kind of a part, a colon and its number.
    parts: Listed,
    /// By the number of a part, of whichever kind.
    numbers: Listed,
    /// By the number of the effect.
    effects: Listed,
}

/// The names of the bundles that have something, by what that is.
type Listed = HashMap<String, Vec<String>>;

/// What a drawing of somebody is of.
#[derive(Debug, PartialEq, Eq)]
enum Worn<'a> {
    /// An effect, by its number.
    Effect(&'a str),
    /// A part, as the map of them has it.
    Part(String),
}

/// What of somebody a drawing with this name is: `h_std_hd_180_2_0` is part 180 of the head.
fn worn(name: &str) -> Option<Worn<'_>> {
    let rest = name
        .strip_prefix("h_")
        .or_else(|| name.strip_prefix("sh_"))?;
    let (gesture, rest) = rest.split_once('_')?;
    let is_word =
        |word: &str| !word.is_empty() && word.bytes().all(|sign| sign.is_ascii_lowercase());
    let is_number = |word: &str| !word.is_empty() && word.bytes().all(|sign| sign.is_ascii_digit());
    if !is_word(gesture) {
        return None;
    }
    let parts: Vec<&str> = rest.split('_').collect();
    match parts[..] {
        [kind, _, ..] if kind.strip_prefix("fx").is_some_and(is_number) => {
            kind.strip_prefix("fx").map(Worn::Effect)
        }
        [kind, number, way, frame]
            if is_word(kind)
                && kind.len() <= 5
                && [number, way, frame].into_iter().all(is_number) =>
        {
            Some(Worn::Part(format!("{kind}:{number}")))
        }
        _ => None,
    }
}

/// Which bundles have a part, and which have any with its number.
fn figure_map(file: Option<&Path>) -> (Listed, Listed) {
    let (mut map, mut numbers) = (HashMap::new(), HashMap::new());
    for library in listed(file, "libraries") {
        let (Some(name), Some(parts)) = (text(&library, "id"), library.get("parts")) else {
            continue;
        };
        for part in parts.as_array().into_iter().flatten() {
            if let (Some(kind), Some(number)) = (text(part, "type"), text(part, "id")) {
                note(&mut map, format!("{kind}:{number}"), &name);
                note(&mut numbers, number, &name);
            }
        }
    }
    (map, numbers)
}

fn effect_map(file: Option<&Path>) -> Listed {
    let mut map = HashMap::new();
    for effect in listed(file, "effects") {
        if let (Some(number), Some(name)) = (text(&effect, "id"), text(&effect, "lib")) {
            note(&mut map, number, &name);
        }
    }
    map
}

fn note(map: &mut Listed, of: String, name: &str) {
    let names = map.entry(of).or_default();
    if !names.iter().any(|other| other == name) {
        names.push(name.to_owned());
    }
}

/// What a file has a list of under this name.
fn listed(file: Option<&Path>, name: &str) -> Vec<Value> {
    let Some(file) = file.filter(|file| file.is_file()) else {
        return Vec::new();
    };
    let is_short = fs::metadata(file).is_ok_and(|file| file.len() <= LONGEST_MAP);
    let map = is_short.then(|| fs::read_to_string(file).ok()).flatten();
    let map = map.and_then(|map| serde_json::from_str::<Value>(&map).ok());
    let Some(mut map) = map else {
        tracing::warn!(file = %file.display(), "it cannot be read what is in which bundle");
        return Vec::new();
    };
    match map.get_mut(name).map(Value::take) {
        Some(Value::Array(list)) => list,
        _ => Vec::new(),
    }
}

/// The colours of wallpapers, with one in each line: `101=0xFFCC00`.
fn walls(file: &Path) -> HashMap<String, [u8; 3]> {
    let Ok(lines) = fs::read(file) else {
        tracing::warn!(file = %file.display(), "the colours of walls cannot be read");
        return HashMap::new();
    };
    let lines = String::from_utf8_lossy(&lines);
    let lines = lines
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with(['#', '!']));
    let walls = lines.filter_map(|line| {
        let (paper, colour) = line.split_once(['=', ':', ' ', '\t'])?;
        let colour = colour.trim_start_matches([' ', '\t', '=', ':']).trim();
        let Some(number) = decoded(colour) else {
            tracing::warn!(paper, colour, "a wall has a colour that is none");
            return None;
        };
        let [_, red, green, blue] = number.to_be_bytes();
        Some((paper.trim().to_owned(), [red, green, blue]))
    });
    walls.collect()
}

/// A number as it is written in programs: `0xff`, `#ff`, `0377` or `255`.
fn decoded(text: &str) -> Option<i32> {
    let (is_less, number) = match text.strip_prefix('-') {
        Some(number) => (true, number),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let hexadecimal = ["0x", "0X", "#"]
        .into_iter()
        .find_map(|start| number.strip_prefix(start));
    let (digits, base) = match (hexadecimal, number.strip_prefix('0')) {
        (Some(digits), _) => (digits, 16),
        (None, Some(digits)) if !digits.is_empty() => (digits, 8),
        _ => (number, 10),
    };
    if digits.starts_with(['+', '-']) {
        return None;
    }
    let number = i64::from_str_radix(digits, base).ok()?;
    i32::try_from(if is_less { -number } else { number }).ok()
}

/// The name without the number of a colour, which bundles do not have: `chair*3_64_a_0_0`.
fn without_colour(name: &str) -> String {
    match name.split_once('*') {
        Some((start, rest)) => {
            let rest = rest.trim_start_matches(|sign: char| sign.is_ascii_digit());
            format!("{start}{rest}")
        }
        None => name.to_owned(),
    }
}

fn loose(folder: Option<&Path>, name: &str, bounds: Bounds) -> Option<Picture> {
    let file = folder?.join(format!("{name}.png"));
    file.is_file().then(|| bounds.picture(&file)).flatten()
}

/// Things that are kept at hand up to a weight. Those that nobody has asked for the longest go first.
#[derive(Debug)]
struct Shelf<K, V> {
    /// Each with its weight and when it was last asked for. That there is no such thing is kept as well, for a while.
    things: HashMap<K, (Option<Arc<V>>, usize, u64)>,
    /// Until when it is believed that there is no such thing, for those of which there is none.
    missing: HashMap<K, Instant>,
    /// What was asked for when.
    order: BTreeMap<u64, K>,
    weight: usize,
    most: usize,
    clock: u64,
}

/// Nobody has asked for something yet.
#[derive(Debug)]
struct Unasked;

/// What it weighs that there is no such thing.
const NOTHING: usize = 64;

impl<K: Hash + Eq + Clone, V> Shelf<K, V> {
    fn new(most: usize) -> Self {
        Self {
            things: HashMap::new(),
            missing: HashMap::new(),
            order: BTreeMap::new(),
            weight: 0,
            most,
            clock: 0,
        }
    }

    fn get<Q>(&mut self, key: &Q, now: Instant) -> Result<Option<Arc<V>>, Unasked>
    where
        K: std::borrow::Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        if self.missing.get(key).is_some_and(|&until| now >= until) {
            self.forget(|other| other.borrow() == key);
        }
        let (thing, _, asked) = self.things.get_mut(key).ok_or(Unasked)?;
        self.clock += 1;
        if let Some(key) = self.order.remove(asked) {
            self.order.insert(self.clock, key);
        }
        *asked = self.clock;
        Ok(thing.clone())
    }

    /// Puts away all with such a key.
    fn forget(&mut self, is_one: impl Fn(&K) -> bool) {
        let gone = self.things.extract_if(|key, _| is_one(key));
        for (_, (_, weight, asked)) in gone {
            self.order.remove(&asked);
            self.weight -= weight;
        }
        self.missing.retain(|key, _| !is_one(key));
    }

    fn put(&mut self, key: K, thing: Option<Arc<V>>, weight: usize, now: Instant) {
        if weight > self.most || self.things.contains_key(&key) {
            return;
        }
        self.clock += 1;
        if let Some(until) = now.checked_add(BELIEVED).filter(|_| thing.is_none()) {
            self.missing.insert(key.clone(), until);
        }
        self.order.insert(self.clock, key.clone());
        self.things.insert(key, (thing, weight, self.clock));
        self.weight += weight;
        while self.weight > self.most {
            let Some((_, oldest)) = self.order.pop_first() else {
                break;
            };
            self.missing.remove(&oldest);
            if let Some((_, weight, _)) = self.things.remove(&oldest) {
                self.weight -= weight;
            }
        }
    }
}

/// Something from a shelf, or else from where it is made. Nobody waits for that but whoever asks.
fn kept<K, V, Q>(
    shelf: &Mutex<Shelf<K, V>>,
    key: &Q,
    weight: impl Fn(&V) -> usize,
    make: impl FnOnce() -> Option<V>,
) -> Option<Arc<V>>
where
    K: Hash + Eq + Clone + std::borrow::Borrow<Q>,
    Q: Hash + Eq + ToOwned<Owned = K> + ?Sized,
{
    if let Ok(thing) = lock(shelf).get(key, Instant::now()) {
        return thing;
    }
    let thing = make().map(Arc::new);
    let weight = thing.as_deref().map_or(NOTHING, weight);
    lock(shelf).put(key.to_owned(), thing.clone(), weight, Instant::now());
    thing
}

/// A shelf is as good as before when somebody has stumbled over it.
fn lock<T>(shelf: &Mutex<T>) -> MutexGuard<'_, T> {
    shelf.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test may fail that way")]
mod tests {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use super::{BELIEVED, Shelf, Worn, decoded, without_colour, worn};

    #[test]
    fn a_drawing_of_somebody_says_what_it_is_of() {
        assert_eq!(worn("h_std_hd_180_2_0"), Some(Worn::Part("hd:180".into())));
        assert_eq!(worn("sh_wlk_ch_3_2_1"), Some(Worn::Part("ch:3".into())));
        assert_eq!(worn("h_std_fx29_1_2_0"), Some(Worn::Effect("29")));
        for name in [
            "chair_64_a_0_0",
            "h_std",
            "h_std_hd_180_2",
            "h_STD_hd_1_2_0",
            "h_std_fx29",
        ] {
            assert_eq!(worn(name), None, "{name}");
        }
    }

    #[test]
    fn the_number_of_a_colour_is_left_out() {
        assert_eq!(without_colour("chair*31_64_a_0_0"), "chair_64_a_0_0");
        assert_eq!(without_colour("chair*3"), "chair");
        assert_eq!(without_colour("chair"), "chair");
    }

    #[test]
    fn a_number_is_read_as_programs_have_it() {
        for (text, number) in [
            ("0xff", 255),
            ("#Ff", 255),
            ("017", 15),
            ("0", 0),
            ("-12", -12),
        ] {
            assert_eq!(decoded(text), Some(number), "{text}");
        }
        for text in ["", "0x", "red", "09", "0x-1", "4294967296"] {
            assert_eq!(decoded(text), None, "{text}");
        }
    }

    #[test]
    fn what_nobody_asks_for_goes_first() {
        let mut shelf = Shelf::new(10);
        let now = Instant::now();
        for name in ["a", "b"] {
            shelf.put(name, Some(Arc::new(1)), 4, now);
        }
        assert!(shelf.get("a", now).unwrap().is_some());
        shelf.put("c", None, 4, now);
        assert!(shelf.get("b", now).is_err());
        assert!(shelf.get("a", now).is_ok());
        assert!(shelf.get("c", now).unwrap().is_none());
        shelf.put("d", Some(Arc::new(1)), 11, now);
        assert!(
            shelf.get("d", now).is_err(),
            "it is too heavy for the shelf"
        );
    }

    #[test]
    fn it_is_not_believed_for_ever_that_there_is_no_such_thing() {
        let mut shelf = Shelf::new(10);
        let now = Instant::now();
        shelf.put("new", None, 4, now);
        shelf.put("old", Some(Arc::new(1)), 4, now);
        let soon = now + Duration::from_secs(59);
        assert!(shelf.get("new", soon).unwrap().is_none());
        let later = now + BELIEVED;
        assert!(shelf.get("new", later).is_err(), "it is looked for again");
        assert!(shelf.get("old", later).unwrap().is_some());
        shelf.put("new", Some(Arc::new(2)), 4, later);
        assert!(shelf.get("new", later + BELIEVED).unwrap().is_some());
        assert_eq!((shelf.weight, shelf.missing.len()), (8, 0));
    }
}
