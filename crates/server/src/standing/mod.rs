//! Who has the most badges, and the rarest, and who has achieved the most: `/api/badges/leaderboard`.
//!
//! The client shows it as a window of its own. Everybody is ranked at once and that holds for a moment, so however many
//! look at it, the database is asked once.

pub mod records;
mod table;

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use polaris_net::{WebReply, WebRequest};
use serde::Serialize;

use crate::pages::{Page, reply, wrong};
use crate::reception::guard::Guard;
use crate::store::{Store, StoreError};
use crate::whisper::Asked;
use records::{Collector, Worthy};

const PATH: &str = "/api/badges/leaderboard";
/// How long a ranking holds.
const HOLDS_FOR: Duration = Duration::from_secs(15);
/// How many people are shown at once.
pub const PAGE: usize = 100;
/// What the rarities are called, from the most common on.
pub const RARITIES: [&str; 6] = ["common", "rare", "epic", "mythical", "legendary", "unique"];

/// Who has how much of something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ranked {
    /// Who.
    pub person: Arc<Person>,
    /// How much.
    pub score: i32,
}

/// Somebody, as they are shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// Their number.
    pub user: i32,
    /// Their name.
    pub name: String,
    /// What they look like.
    pub look: String,
}

/// How somebody stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry<'a> {
    user_id: i32,
    username: &'a str,
    figure: &'a str,
    score: i32,
    rank: usize,
}

impl<'a> Entry<'a> {
    fn new(person: &'a Person, score: i32, rank: usize) -> Self {
        Self {
            user_id: person.user,
            username: &person.name,
            figure: &person.look,
            score,
            rank,
        }
    }
}

/// Which rarity a badge has that so many people have.
#[must_use]
pub const fn rarity(owners: i32) -> &'static str {
    match owners {
        11..=50 => "rare",
        7..=10 => "epic",
        4..=6 => "mythical",
        2..=3 => "legendary",
        1 => "unique",
        _ => "common",
    }
}

/// Whoever has any, those with the most first, and of as many whoever came first.
#[must_use]
pub fn rank(people: impl Iterator<Item = (Arc<Person>, i32)>) -> Vec<Ranked> {
    let people = people.filter(|(_, score)| *score > 0);
    let mut ranked: Vec<Ranked> = people
        .map(|(person, score)| Ranked { person, score })
        .collect();
    ranked.sort_by_key(|one| (std::cmp::Reverse(one.score), one.person.user));
    ranked
}

/// Those from a place on, with the place each of them has.
#[must_use]
pub fn page(ranked: &[Ranked], from: usize) -> Vec<Entry<'_>> {
    let places = ranked.iter().zip(1..).skip(from).take(PAGE);
    places
        .map(|(one, place)| Entry::new(&one.person, one.score, place))
        .collect()
}

/// From which place on somebody wants to see them. What is no number is from the first on.
#[must_use]
pub fn offset(written: &str) -> i32 {
    written.parse::<i32>().unwrap_or(0).max(0)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Known {
    badge_code: String,
    owner_count: i32,
    rarity: &'static str,
}

/// How everybody stands, on every list.
#[derive(Debug)]
pub struct Standing {
    badges: Vec<Known>,
    boards: HashMap<&'static str, Vec<Ranked>>,
}

impl Standing {
    /// Ranks these people by the badges they have and by what they have achieved.
    #[must_use]
    pub fn new(
        badges: Vec<(String, i32)>,
        collectors: &[Collector],
        achievers: Vec<Worthy>,
    ) -> Self {
        let by = |score: &dyn Fn(&Collector) -> i32| {
            let people = collectors.iter();
            rank(people.map(|one| (Arc::clone(&one.person), score(one))))
        };
        let mut boards = HashMap::from([
            ("totalBadges", by(&|one| one.badges)),
            (
                "achievementLevel",
                rank(achievers.into_iter().map(|one| (one.person, one.score))),
            ),
        ]);
        for (at, name) in RARITIES.into_iter().enumerate() {
            let score = |one: &Collector| one.by_rarity.get(at).copied().unwrap_or(0);
            boards.insert(name, by(&score));
        }
        let known = |(code, owners)| Known {
            badge_code: code,
            owner_count: owners,
            rarity: rarity(owners),
        };
        Self {
            badges: badges.into_iter().map(known).collect(),
            boards,
        }
    }

    /// One of the lists, if there is one of that name.
    #[must_use]
    pub fn board(&self, name: &str) -> Option<&[Ranked]> {
        self.boards.get(name).map(Vec::as_slice)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Slice<'a> {
    board: &'a str,
    offset: i32,
    ranked_players: usize,
    entries: Vec<Entry<'a>>,
}

/// The top of a list.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Board<'a> {
    entries: Vec<Entry<'a>>,
    total_players: usize,
    ranked_players: usize,
    viewer_entry: Viewer<'a>,
}

/// How whoever asks stands, or nothing when nobody knows who that is.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Viewer<'a> {
    Known(Entry<'a>),
    Unknown {},
}

/// A list as it is shown first: whoever is at the top of it, and how whoever asks stands.
#[must_use]
pub fn board<'a>(ranked: &'a [Ranked], viewer: Option<&'a Person>) -> Board<'a> {
    let entries = page(ranked, 0);
    let own = |viewer: &'a Person| {
        let mut places = ranked.iter().zip(1..);
        let own = places.find(|(one, _)| one.person.user == viewer.user);
        match own {
            Some((one, place)) => Entry::new(&one.person, one.score, place),
            None => Entry::new(viewer, 0, 0),
        }
    };
    Board {
        total_players: entries.len(),
        entries,
        ranked_players: ranked.len(),
        viewer_entry: viewer.map_or(Viewer::Unknown {}, |viewer| Viewer::Known(own(viewer))),
    }
}

/// How many people have to have a badge for it to be of each rarity.
#[derive(Serialize)]
struct Thresholds {
    #[serde(rename = "commonMinOwners")]
    common: u8,
    #[serde(rename = "rareMinOwners")]
    rare: u8,
    #[serde(rename = "epicMinOwners")]
    epic: u8,
    #[serde(rename = "mythicalMinOwners")]
    mythical: u8,
    #[serde(rename = "legendaryMinOwners")]
    legendary: u8,
    #[serde(rename = "uniqueOwners")]
    unique: u8,
}

const THRESHOLDS: Thresholds = Thresholds {
    common: 51,
    rare: 11,
    epic: 7,
    mythical: 4,
    legendary: 2,
    unique: 1,
};

#[derive(Serialize)]
struct ByRarity<'a> {
    common: Board<'a>,
    rare: Board<'a>,
    epic: Board<'a>,
    mythical: Board<'a>,
    legendary: Board<'a>,
    unique: Board<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Boards<'a> {
    total_badges: Board<'a>,
    achievement_level: Board<'a>,
    rarity: ByRarity<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct All<'a> {
    viewer_user_id: i32,
    badge_stats: &'a [Known],
    thresholds: Thresholds,
    leaderboards: Boards<'a>,
}

/// Shows them.
pub struct Standings {
    store: Arc<dyn Store>,
    guard: Guard,
    /// The last ones, and when they were made.
    last: Mutex<Option<(Instant, Arc<Standing>)>>,
}

impl fmt::Debug for Standings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Standings")
    }
}

impl Standings {
    /// Shows those of this hotel.
    #[must_use]
    pub fn new(store: Arc<dyn Store>, guard: Guard) -> Self {
        Self {
            store,
            guard,
            last: Mutex::new(None),
        }
    }

    fn standing(&self) -> Result<Arc<Standing>, StoreError> {
        // Whoever comes while they are made waits for them.
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((at, standing)) = &*last
            && at.elapsed() <= HOLDS_FOR
        {
            return Ok(Arc::clone(standing));
        }
        let standing = Arc::new(Standing::new(
            self.store.owners_of_badges()?,
            &self.store.collectors()?,
            self.store.achievers()?,
        ));
        *last = Some((Instant::now(), Arc::clone(&standing)));
        Ok(standing)
    }

    fn show(&self, request: &WebRequest) -> Result<WebReply, StoreError> {
        let standing = self.standing()?;
        let asked = Asked::read(&request.target);
        if let Some(name) = asked.as_ref().and_then(|asked| asked.any("board")) {
            let Some(ranked) = standing.board(name) else {
                return Ok(wrong(400, "Unknown board."));
            };
            let from = asked.as_ref().map_or("", |asked| asked.first("offset"));
            let offset = offset(from);
            return Ok(reply(
                200,
                &Slice {
                    board: name,
                    offset,
                    ranked_players: ranked.len(),
                    entries: page(ranked, usize::try_from(offset).unwrap_or(0)),
                },
            ));
        }
        let user = self.guard.asker(request);
        let viewer = match user {
            Some(user) => self.store.person(user)?,
            None => None,
        };
        let board = |name: &str| {
            let ranked = standing.board(name).unwrap_or_default();
            board(ranked, viewer.as_ref())
        };
        let [common, rare, epic, mythical, legendary, unique] = RARITIES.map(board);
        Ok(reply(
            200,
            &All {
                viewer_user_id: user.unwrap_or(0),
                badge_stats: &standing.badges,
                thresholds: THRESHOLDS,
                leaderboards: Boards {
                    total_badges: board("totalBadges"),
                    achievement_level: board("achievementLevel"),
                    rarity: ByRarity {
                        common,
                        rare,
                        epic,
                        mythical,
                        legendary,
                        unique,
                    },
                },
            },
        ))
    }
}

impl Page for Standings {
    fn answer(&self, request: &WebRequest) -> Option<WebReply> {
        let rest = request.path.strip_prefix(PATH)?;
        if !rest.is_empty() && !rest.starts_with('/') {
            return None;
        }
        let mut answer = if matches!(request.method.as_str(), "GET" | "HEAD") {
            self.show(request).unwrap_or_else(|error| {
                tracing::error!(%error, "nobody can say who has the most badges");
                wrong(500, "Server error.")
            })
        } else {
            wrong(405, "Use GET.")
        };
        let never = "no-store, no-cache, must-revalidate".to_owned();
        answer.headers.push(("Cache-Control", never));
        Some(answer)
    }
}
