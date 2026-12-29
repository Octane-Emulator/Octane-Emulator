//! Where the hotel makes photos of what clients say there is to see.
//!
//! Drawing takes a while, and so threads of its own do it. Only so many photos wait for them. Whoever comes with one more is
//! sent away at once.

use std::io::Read as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::Builder;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use flate2::read::ZlibDecoder;
use polaris_badge::{Colour, Element, Elements};
use polaris_photo::{
    Assets, Brief, Fetching, Late, Limits, NotAScene, Picture, Places, Scene, client_clock,
    is_sealed,
};

use super::Purpose;
use super::fetch::{FetchCare, Fetcher};
use super::picture::{PHOTO, PictureError, SMALL, keep_photo, keep_thumbnail};
use crate::guild::badge::{PartKind, Parts, picture_name};

/// The longest picture of a part of a badge, in bytes, and how wide and how high one is at most.
const LONGEST_PART: u64 = 64 * 1024;
const LARGEST_PART: u32 = 39;

/// How the hotel makes photos.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DarkroomCare {
    /// How many are made at the same time.
    pub workers: usize,
    /// How many wait at most.
    pub queue: usize,
    /// How long one may take.
    pub patience: Duration,
    /// How long what a client says may be, in bytes, as it is sent.
    pub longest: usize,
    /// How long it may be once it is unpacked.
    pub longest_unpacked: u64,
    /// How much there may be to see.
    pub limits: Limits,
    /// The most points that what is on one wall or floor may have.
    pub largest_texture: i64,
    /// Whether it has to be sealed as the client seals it.
    pub checks_seal: bool,
    /// How many seconds the clock of a client may be wrong. With none it may be anything.
    pub most_skew: i64,
    /// Where the drawings are.
    pub places: Places,
    /// The folder with what badges of guilds are made of.
    pub badge_parts: String,
    /// How pictures from elsewhere are got, if they are.
    pub fetching: Option<FetchCare>,
}

/// Why nothing comes of what a client says there is to see.
#[derive(Debug, thiserror::Error)]
pub enum NotDeveloped {
    /// It is too long.
    #[error("it has {0} bytes, which are too many")]
    TooLong(usize),
    /// It cannot be unpacked.
    #[error("it cannot be unpacked, or is too long then")]
    Packed,
    /// It cannot be read.
    #[error(transparent)]
    Unreadable(#[from] NotAScene),
    /// It is of a room they are not in.
    #[error("it is of room {0}")]
    WrongRoom(i32),
    /// It is not as the client sealed it.
    #[error("it is not sealed as clients do that")]
    Unsealed,
    /// The clock of the client is wrong.
    #[error("their clock is {0} seconds off")]
    WrongTime(i64),
    /// It takes too long.
    #[error(transparent)]
    Late(#[from] Late),
    /// It cannot be put where it belongs.
    #[error(transparent)]
    Unkept(#[from] PictureError),
    /// Something is broken in here.
    #[error("the drawing broke down")]
    Broken,
}

/// A photo to make.
#[derive(Debug)]
pub struct Negative {
    /// What for.
    pub purpose: Purpose,
    /// What the client says, packed.
    pub sent: Vec<u8>,
    /// Which room it is in.
    pub room: i32,
    /// The colour behind that.
    pub background: [u8; 3],
    /// Its wallpaper.
    pub wallpaper: String,
    /// The folder it is to go in.
    pub folder: String,
    /// What it is called there, for a photo.
    pub name: String,
}

type Answer = Box<dyn FnOnce(Result<String, NotDeveloped>) + Send>;

/// The threads that make photos. They go when they have nothing left to do and the darkroom is gone.
#[derive(Debug)]
pub struct Darkroom {
    /// Where photos wait, if there is anything to make them with.
    waiting: Option<SyncSender<Order>>,
    /// What badges are made of, until somebody has looked at the pictures.
    parts: Arc<Mutex<Option<Parts>>>,
}

struct Order(Negative, Answer);

impl std::fmt::Debug for Order {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

/// What is in the darkroom.
struct Bench {
    care: DarkroomCare,
    assets: Assets,
    fetcher: Option<Fetcher>,
    parts: Arc<Mutex<Option<Parts>>>,
    /// Whoever looks at the pictures of parts has this.
    looks: Mutex<()>,
}

impl Darkroom {
    /// Opens it. It stays closed when there is nothing to draw with.
    ///
    /// # Errors
    ///
    /// When a thread cannot be started.
    pub fn open(care: &DarkroomCare, parts: Parts) -> std::io::Result<Self> {
        let assets = Assets::new(care.places.clone());
        let parts = Arc::new(Mutex::new(Some(parts)));
        if !assets.is_there() {
            return Ok(Self {
                waiting: None,
                parts,
            });
        }
        let (waiting, orders) = sync_channel(care.queue);
        let orders = Arc::new(Mutex::new(orders));
        let bench = Arc::new(Bench {
            care: care.clone(),
            assets,
            fetcher: care.fetching.as_ref().map(Fetcher::new),
            parts: Arc::clone(&parts),
            looks: Mutex::default(),
        });
        for number in 1..=care.workers.max(1) {
            let (orders, bench) = (Arc::clone(&orders), Arc::clone(&bench));
            Builder::new()
                .name(format!("darkroom-{number}"))
                .spawn(move || work(&orders, &bench))?;
        }
        tracing::info!(workers = care.workers, "photos can be made here");
        Ok(Self {
            waiting: Some(waiting),
            parts,
        })
    }

    /// Whether it is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.waiting.is_some()
    }

    /// Makes badges of something else from now on.
    pub fn learn(&self, parts: Parts) {
        *self.parts.lock().unwrap_or_else(PoisonError::into_inner) = Some(parts);
    }

    /// Hands in a photo, and says whether there is room for it. The name of its file is given to `answer`, which is empty for
    /// the picture of a room.
    pub fn hand_in(
        &self,
        negative: Negative,
        answer: impl FnOnce(Result<String, NotDeveloped>) + Send + 'static,
    ) -> bool {
        let order = Order(negative, Box::new(answer));
        self.waiting
            .as_ref()
            .is_some_and(|waiting| waiting.try_send(order).is_ok())
    }
}

fn work(orders: &Mutex<Receiver<Order>>, bench: &Bench) {
    loop {
        let next = orders.lock().unwrap_or_else(PoisonError::into_inner).recv();
        let Ok(Order(negative, answer)) = next else {
            return;
        };
        let made = catch_unwind(AssertUnwindSafe(|| bench.make(&negative)));
        answer(made.unwrap_or(Err(NotDeveloped::Broken)));
    }
}

impl Bench {
    /// Draws a photo and puts it where web pages find it.
    fn make(&self, negative: &Negative) -> Result<String, NotDeveloped> {
        let picture = self.draw(negative)?;
        Ok(match negative.purpose {
            Purpose::Photo => {
                let small = picture.resized((SMALL.into(), SMALL.into()));
                keep_photo((&picture, &small), &negative.folder, &negative.name)?
            }
            Purpose::Thumbnail => {
                keep_thumbnail(&picture, &negative.folder, negative.room)?;
                String::new()
            }
        })
    }

    fn draw(&self, negative: &Negative) -> Result<Picture, NotDeveloped> {
        let care = &self.care;
        let now = Instant::now();
        let until = now.checked_add(care.patience).unwrap_or(now);
        let scene = self.read(negative)?;
        self.look_at_parts();
        let size = match negative.purpose {
            Purpose::Photo => PHOTO,
            Purpose::Thumbnail => SMALL,
        };
        let fetching = care.fetching.as_ref().zip(self.fetcher.as_ref());
        let fetching = fetching.map(|(care, by)| Fetching {
            by,
            most: care.most,
            largest: care.largest,
            until: now.checked_add(care.patience).unwrap_or(now),
        });
        let brief = Brief {
            size: (size.into(), size.into()),
            background: negative.background,
            wallpaper: &negative.wallpaper,
            largest_texture: care.largest_texture,
            fetching,
            until,
        };
        Ok(scene.draw(&self.assets, &brief)?)
    }

    /// Reads what a client says there is to see, if it may be believed.
    fn read(&self, negative: &Negative) -> Result<Scene, NotDeveloped> {
        let care = &self.care;
        if negative.sent.len() > care.longest {
            return Err(NotDeveloped::TooLong(negative.sent.len()));
        }
        let text = unpacked(&negative.sent, care.longest_unpacked).ok_or(NotDeveloped::Packed)?;
        let text = String::from_utf8_lossy(&text);
        let scene = Scene::read(&text, care.limits)?;
        if scene.room != negative.room {
            return Err(NotDeveloped::WrongRoom(scene.room));
        }
        if care.checks_seal && !is_sealed(&text, scene.room) {
            return Err(NotDeveloped::Unsealed);
        }
        if care.most_skew > 0 {
            let since = SystemTime::now().duration_since(UNIX_EPOCH);
            let now = since.map_or(0, |since| since.as_millis());
            let now = i64::try_from(now).unwrap_or(i64::MAX);
            let skew = now.abs_diff(client_clock(scene.time)).div_euclid(1000);
            let skew = i64::try_from(skew).unwrap_or(i64::MAX);
            if skew > care.most_skew {
                return Err(NotDeveloped::WrongTime(skew));
            }
        }
        Ok(scene)
    }

    /// Looks at the pictures of what badges are made of, if there are new ones.
    fn look_at_parts(&self) {
        let _looks = self.looks.lock().unwrap_or_else(PoisonError::into_inner);
        // The hotel is never kept from handing in others.
        let parts = self
            .parts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(parts) = parts {
            let folder = Path::new(self.care.badge_parts.trim());
            self.assets.learn_badges(elements(&parts, folder));
        }
    }
}

fn unpacked(packed: &[u8], longest: u64) -> Option<Vec<u8>> {
    let mut text = Vec::new();
    let packed = ZlibDecoder::new(packed);
    let length = packed
        .take(longest.saturating_add(1))
        .read_to_end(&mut text)
        .ok()?;
    let is_short = u64::try_from(length).is_ok_and(|length| length <= longest);
    is_short.then_some(text)
}

/// What badges are made of, with the pictures from a folder.
pub(crate) fn elements(parts: &Parts, folder: &Path) -> Elements {
    let mut elements = Elements::default();
    let number = |id: i32| u16::try_from(id).ok();
    for part in parts.all(PartKind::BaseColour) {
        if let Some(id) = number(part.id) {
            elements.colours.insert(id, Colour::from_hex(&part.first));
        }
    }
    for (kind, family) in [
        (PartKind::Base, &mut elements.bases),
        (PartKind::Symbol, &mut elements.symbols),
    ] {
        for part in parts.all(kind) {
            let element = Element {
                tinted: layer(folder, &part.first),
                plain: layer(folder, &part.second),
            };
            family.extend(number(part.id).map(|id| (id, element)));
        }
    }
    elements
}

/// The picture of a part of a badge.
fn layer(folder: &Path, name: &str) -> Option<polaris_badge::Picture> {
    if name.is_empty() || folder.as_os_str().is_empty() {
        return None;
    }
    let file = folder.join(format!("badgepart_{}.png", picture_name(name)?));
    if std::fs::metadata(&file).ok()?.len() > LONGEST_PART {
        return None;
    }
    let fits = |side: u32| (1..=LARGEST_PART).contains(&side);
    let picture = Picture::read(&std::fs::read(&file).ok()?, |width, height| {
        fits(width) && fits(height)
    });
    let picture = picture.inspect_err(
        |error| tracing::info!(file = %file.display(), %error, "a part of badges is not used"),
    );
    let picture = picture.ok()?;
    let side = |side: u32| usize::try_from(side).ok();
    polaris_badge::Picture::new(side(picture.width)?, side(picture.height)?, picture.points)
}
