//! One copy of a piece of furniture, on its own and with a place in a room.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use super::chest::Chest;
use super::crest::Crest;
use super::definition::Definition;
use super::dial::Dial;
use super::highscore::HighScores;
use super::kind::{Clock, Footing, Nature, Usage};
use super::window::Window;
use crate::floor::{Direction, Position};

/// The state of a piece that is open, or on.
const OPEN: &str = "1";

/// Furniture that is moved by other means and never offered to be used, whatever its kind.
const WITHOUT_USE_BUTTON: [&str; 13] = [
    "wf_arrowplate",
    "wf_arrowplate_8dir",
    "wf_blob",
    "wf_blob2",
    "wf_box",
    "wf_button",
    "wf_button_red",
    "wf_button_x",
    "wf_pressureplate",
    "wf_pyramid",
    "wf_ringplate",
    "wf_tile1",
    "wf_tile2",
];

/// The number of one copy of a piece of furniture. No two copies in a hotel have the same.
///
/// What is on loan from the builders' club goes by another number with the clients, which tell by that alone that it is.
/// Two of these are the same copy when the hotel's own numbers are, whatever a client calls it.
#[derive(Clone, Copy)]
pub struct ItemId {
    id: i32,
    shown: i32,
}

impl ItemId {
    /// The first of the numbers that clients know what is on loan by. All after it are for that too.
    pub const FIRST_ON_LOAN: i32 = 2_147_418_112;
    /// The first of the numbers of what is only a double of something else. The client knows by them that it is one,
    /// and nothing in the database has any of them.
    pub const FIRST_DOUBLE: i32 = 2_147_401_728;
    /// The last of them.
    pub const LAST_DOUBLE: i32 = 2_147_418_111;

    /// Whether it is that of a double, which is there for as long as the room is open. Two rooms may each have one
    /// with the same number.
    #[must_use]
    pub const fn is_double(self) -> bool {
        self.id >= Self::FIRST_DOUBLE && self.id <= Self::LAST_DOUBLE
    }

    /// The first and the last of the numbers of what a room is only filled with to see how much it can carry.
    const FOR_LOAD: (i32, i32) = (i32::MAX - 21_000_000, i32::MAX - 1_000_000);

    /// The so manieth of what a room is filled with to see how much it can carry. They count down.
    pub(crate) const fn for_load(place: i32) -> Self {
        let (first, last) = Self::FOR_LOAD;
        let id = last.saturating_sub(place);
        Self::new(if id < first { first } else { id })
    }

    /// Whether it is only there for as long as the room is open: a double, or what a room is filled with to see how much
    /// it can carry. Nothing in the database has its number.
    #[must_use]
    pub const fn is_passing(self) -> bool {
        let (first, last) = Self::FOR_LOAD;
        self.is_double() || self.id >= first && self.id <= last
    }

    /// The copy with this number, which clients call the same.
    #[must_use]
    pub const fn new(id: i32) -> Self {
        Self { id, shown: id }
    }

    /// The copy with this number, which is on loan. In its room it is the so manieth that is. After so many as there are
    /// numbers for, it is the first again.
    #[must_use]
    pub const fn on_loan(id: i32, place: u16) -> Self {
        // There are as many as a `u16` counts.
        let shown = Self::FIRST_ON_LOAN.saturating_add(place as i32);
        Self { id, shown }
    }

    /// The number the hotel has for it.
    #[must_use]
    pub const fn get(self) -> i32 {
        self.id
    }

    /// The number the clients have for it.
    #[must_use]
    pub const fn shown(self) -> i32 {
        self.shown
    }

    /// Whether it is on loan from the builders' club.
    #[must_use]
    pub const fn is_on_loan(self) -> bool {
        self.shown != self.id
    }
}

impl fmt::Debug for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut tuple = f.debug_tuple("ItemId");
        tuple.field(&self.id);
        if self.is_on_loan() {
            tuple.field(&self.shown);
        }
        tuple.finish()
    }
}

impl PartialEq for ItemId {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for ItemId {}

impl Hash for ItemId {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

impl PartialOrd for ItemId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ItemId {
    fn cmp(&self, other: &Self) -> Ordering {
        self.id.cmp(&other.id)
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.id.fmt(f)
    }
}

/// Whose a copy is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    /// The user.
    pub id: i32,
    /// Their name, which the room shows.
    pub name: Arc<str>,
}

/// Which copy of a limited edition this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limited {
    /// Its number in the edition.
    pub number: i32,
    /// How many there are.
    pub of: i32,
}

/// What is going on with a copy that is not saved: how far somebody is with a gift, or through a teleporter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stage {
    /// Nothing.
    #[default]
    Untouched,
    /// It is a box that bursts open.
    Bursting,
    /// It has come out of a box, and has not been put down since.
    Unwrapped,
    /// It is a teleporter whose door is open, or a gate into a game that has not begun.
    Open,
    /// It is a teleporter that flashes, for somebody goes through it.
    Busy,
}

/// One copy of a piece of furniture.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Its number.
    pub id: ItemId,
    /// What it is a copy of.
    pub definition: Arc<Definition>,
    /// Whose it is.
    pub owner: Owner,
    /// Who has it on loan from the builders' club, if it is. It is the club's own then.
    pub borrower: Option<i32>,
    /// Its state, in whatever form its kind keeps it. For most it is the number of a look.
    pub state: String,
    /// Which copy of a limited edition it is, if it is one.
    pub limited: Option<Limited>,
    /// How many seconds it is still rented for, or `-1` if it is not rented. Whoever has it counts them down.
    pub rented_for: i32,
    /// Whether people may walk under it where it is high enough, in a room that does not allow it
    /// everywhere.
    pub allows_underpass: bool,
    /// What is going on with it.
    pub stage: Stage,
    /// The teleporter it leads to, if it is one that leads anywhere.
    pub leads_to: Option<ItemId>,
    /// The group it belongs to, if it is furniture of one.
    pub crest: Option<Arc<Crest>>,
    /// The colour somebody has given it, if it comes in any of several.
    pub colour: Option<[u8; 3]>,
    /// The video that is on, if it is a screen. That is not written down.
    pub video: Option<String>,
    /// How long it still has, if it is a plant in a room. The room counts that down.
    pub growth: Option<Growth>,
    /// What is in it, if it is a chest.
    pub chest: Option<Arc<Chest>>,
    /// What is on it, if it is a board for the best scores.
    pub scores: Option<Arc<HighScores>>,
    /// The window it has, if it has one and somebody has said what is in that.
    pub window: Option<Arc<Window>>,
}

/// How long a plant still has, in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Growth {
    /// Until it takes water.
    pub thirsty_in: i32,
    /// Until it dies, or `-1` if it has.
    pub dies_in: i32,
}

impl Item {
    /// What it is a copy of has changed. It goes on behaving as it did, until it is read again.
    pub fn redefine(&mut self, to: &Arc<Definition>) {
        let was = &self.definition;
        self.definition = if to.kind == was.kind && to.mount == was.mount {
            Arc::clone(to)
        } else {
            Arc::new(Definition {
                kind: was.kind,
                mount: was.mount,
                ..(**to).clone()
            })
        };
    }

    /// A copy with nothing out of the ordinary about it.
    #[must_use]
    pub const fn plain(
        id: ItemId,
        definition: Arc<Definition>,
        owner: Owner,
        state: String,
    ) -> Self {
        Self {
            id,
            definition,
            owner,
            borrower: None,
            state,
            limited: None,
            rented_for: -1,
            allows_underpass: false,
            stage: Stage::Untouched,
            leads_to: None,
            crest: None,
            colour: None,
            video: None,
            growth: None,
            chest: None,
            scores: None,
            window: None,
        }
    }

    /// The window it has, if it has any: a new one, if nobody has said what is in it.
    #[must_use]
    pub fn window(&self) -> Option<Arc<Window>> {
        let Nature::Window(kind) = self.definition.kind.nature else {
            return None;
        };
        let own = self.window.clone();
        let own = own.filter(|window| window.kind() == kind);
        Some(own.unwrap_or_else(|| Arc::new(Window::new(kind))))
    }

    /// Its state as it is written down: with its colour, if it has one.
    #[must_use]
    pub fn saved_state(&self) -> Cow<'_, str> {
        match self.colour {
            Some([red, green, blue]) => Cow::Owned(format!("{}|{red},{green},{blue}", self.state)),
            None => Cow::Borrowed(&self.state),
        }
    }

    /// Whose it is as it is written down, which for what is on loan is whoever has it.
    #[must_use]
    pub fn kept_by(&self) -> i32 {
        self.borrower.unwrap_or(self.owner.id)
    }

    /// Whether whoever has it only has it for a while: they rent it, or have it on loan. It is not theirs to use up.
    #[must_use]
    pub const fn is_borrowed(&self) -> bool {
        self.rented_for >= 0 || self.id.is_on_loan()
    }

    /// The number a client knows it by that has it in an inventory. What has just come out of a gift
    /// has its own negated.
    #[must_use]
    pub const fn shown_id(&self) -> i32 {
        match self.stage {
            Stage::Unwrapped => self.id.shown().wrapping_neg(),
            Stage::Untouched | Stage::Bursting | Stage::Open | Stage::Busy => self.id.shown(),
        }
    }

    /// Whether wired puts it back into the state it was in. It does with a chest whose lid it moves.
    #[must_use]
    pub fn is_restorable(&self) -> bool {
        let is_steered = self.chest.as_ref().is_some_and(|chest| chest.is_steered());
        let is_clock = matches!(self.definition.kind.nature, Nature::Clock(_));
        (self.definition.kind.yields.to_restoring && !is_clock) || is_steered
    }

    /// Its state, as wired compares it with that of others. That of a clock is what it is set to, whatever is on it.
    #[must_use]
    pub fn settled_state(&self) -> Cow<'_, str> {
        self.settled(&self.state)
    }

    /// Whether it is in a state that was recorded, as wired sees it.
    #[must_use]
    pub fn is_in_state(&self, recorded: &str) -> bool {
        if self.definition.kind.nature == Nature::Clock(Clock::Down) {
            // The emulator forgets what a clock was set to when the room opens, and records what was on it.
            let (own, then) = (Dial::read(&self.state), Dial::read(recorded));
            if then.set_to == 0 {
                return own.set_to == 0 || own.set_to == then.now;
            }
        }
        self.settled_state() == self.settled(recorded)
    }

    fn settled<'a>(&self, state: &'a str) -> Cow<'a, str> {
        match self.definition.kind.nature {
            Nature::Clock(clock) => Cow::Owned(Dial::read(state).reset(clock).text()),
            _ => Cow::Borrowed(state),
        }
    }

    /// How high it is in the state it is in.
    #[must_use]
    pub fn height(&self) -> f64 {
        if self.definition.kind.has_heights {
            let state = if self.state.is_empty() {
                Some(0)
            } else {
                self.state.parse::<usize>().ok()
            };
            let height = state
                .and_then(|state| state.checked_rem(self.definition.heights.len()))
                .and_then(|state| self.definition.heights.get(state));
            if let Some(&height) = height {
                return height;
            }
        }
        self.definition.height
    }

    /// Whether it can be walked on in the state it is in.
    #[must_use]
    pub fn is_walkable(&self) -> bool {
        match self.definition.kind.footing {
            Footing::AsDefined => self.definition.allows_walking,
            Footing::Always => true,
            Footing::Never => false,
            Footing::WhenOpen => self.state == OPEN,
            Footing::WhenBroken => !matches!(self.state.as_str(), "" | "0"),
            Footing::BetweenGames => self.stage == Stage::Open,
        }
    }

    /// Whether people can be on it: walking, sitting or lying.
    #[must_use]
    pub fn holds_people(&self) -> bool {
        self.is_walkable() || self.definition.holds_people()
    }

    /// Whom the client offers to use it: nobody, whoever has rights, or everybody.
    #[must_use]
    pub fn usage(&self) -> Usage {
        let name = self.definition.name.as_str();
        let has_no_button = WITHOUT_USE_BUTTON
            .iter()
            .any(|other| other.eq_ignore_ascii_case(name));
        match self.definition.kind.usage {
            _ if has_no_button => Usage::Nobody,
            Usage::ByStates if self.definition.states > 1 => Usage::Rights,
            Usage::ByStates => Usage::Nobody,
            usage => usage,
        }
    }

    /// Goes on to the next of a number of states. A state that is no number counts as the first.
    pub(crate) fn advance(&mut self, states: i32) {
        let state = self.state.parse::<i32>().unwrap_or(0);
        if let Some(next) = state.wrapping_add(1).checked_rem(states) {
            self.state = next.to_string();
        }
    }
}

/// A copy that stands on the floor of a room.
#[derive(Debug, Clone, PartialEq)]
pub struct FloorItem {
    /// The copy.
    pub item: Item,
    /// The square its corner is on.
    pub position: Position,
    /// Which way it faces.
    pub rotation: Direction,
    /// How high it stands.
    pub z: f64,
}

impl FloorItem {
    /// How high its top is.
    #[must_use]
    pub fn top(&self) -> f64 {
        self.z + self.item.height()
    }

    /// The squares it covers.
    pub fn footprint(&self) -> impl Iterator<Item = Position> + use<> {
        footprint(&self.item.definition, self.position, self.rotation)
    }
}

/// The squares a piece covers with its corner on one square, facing some way. Some of them may be
/// off the floor.
///
/// Facing east or west it is as wide as it is otherwise long. For the four directions in between the
/// reference implementation counts all of its squares where it keeps a room's furniture, and only
/// the corner where it decides what may stand there; here it is always all of them.
pub(super) fn footprint(
    definition: &Definition,
    corner: Position,
    rotation: Direction,
) -> impl Iterator<Item = Position> + use<> {
    let (width, length) = (definition.width.max(1), definition.length.max(1));
    let (across, down) = match rotation {
        Direction::East | Direction::West => (length, width),
        _ => (width, length),
    };
    (0..down).flat_map(move |y| {
        (0..across)
            .map(move |x| Position::new(corner.x.saturating_add(x), corner.y.saturating_add(y)))
    })
}

/// Where on a wall something hangs, as the client writes it: `:w=3,4 l=12,30 l`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WallPlace(String);

impl WallPlace {
    /// Reads a place on a wall, or nothing where the text is not one.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split(' ');
        let wall = parts.next()?.strip_prefix(":w=")?;
        let along = parts.next()?.strip_prefix("l=")?;
        let side = parts.next()?;

        let is_place = is_pair(wall, 3)
            && is_pair(along, 4)
            && matches!(side, "l" | "r")
            && parts.next().is_none();
        is_place.then(|| Self(text.to_owned()))
    }

    /// Takes a place as the database has it, unread: an old one may be written in another way, and
    /// the client makes of it what it can.
    #[must_use]
    pub fn stored(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The place as the client writes it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether a text is two whole numbers of so many digits with a comma between them.
fn is_pair(text: &str, digits: usize) -> bool {
    let is_number = |text: &str| {
        let text = text.strip_prefix('-').unwrap_or(text);
        (1..=digits).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())
    };
    text.split_once(',')
        .is_some_and(|(x, y)| is_number(x) && is_number(y))
}

/// A copy that hangs on a wall of a room.
#[derive(Debug, Clone, PartialEq)]
pub struct WallItem {
    /// The copy.
    pub item: Item,
    /// Where it hangs.
    pub place: WallPlace,
}

/// Where in a room something is, or is meant to go.
#[derive(Debug, Clone, PartialEq)]
pub enum Spot {
    /// On the floor.
    Floor {
        /// The square its corner is on.
        position: Position,
        /// Which way it faces.
        rotation: Direction,
        /// How high it stands. Not looked at when it is only meant to go there.
        z: f64,
    },
    /// On a wall.
    Wall(WallPlace),
}

/// What is saved of a copy when something about it changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// The copy.
    pub id: ItemId,
    /// Whose it is.
    pub owner: i32,
    /// Where it is.
    pub spot: Spot,
    /// Its state.
    pub state: String,
    /// Whether people may walk under it.
    pub allows_underpass: bool,
}

impl From<&FloorItem> for Record {
    fn from(floor: &FloorItem) -> Self {
        Self {
            id: floor.item.id,
            owner: floor.item.kept_by(),
            spot: Spot::Floor {
                position: floor.position,
                rotation: floor.rotation,
                z: floor.z,
            },
            state: floor.item.saved_state().into_owned(),
            allows_underpass: floor.item.allows_underpass,
        }
    }
}

impl From<&WallItem> for Record {
    fn from(wall: &WallItem) -> Self {
        Self {
            id: wall.item.id,
            owner: wall.item.kept_by(),
            spot: Spot::Wall(wall.place.clone()),
            state: wall.item.saved_state().into_owned(),
            allows_underpass: wall.item.allows_underpass,
        }
    }
}
