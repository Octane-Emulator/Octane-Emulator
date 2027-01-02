//! Reading a form somebody has filled in to set a box.

mod alias;
mod approach;
mod bot;
mod chest;
mod contract;
mod directive;
mod film;
mod game;
mod gauge;
mod gift;
mod happening;
mod leaderboard;
mod link;
mod log;
mod look;
mod media;
mod menu;
mod person;
mod place;
mod progress;
mod selector;
mod shared;
mod style;
mod supply;
mod table;
mod terms;
mod treat;
mod variable;
mod web;
mod window;
mod wording;

pub use table::{Holdings, TableFault};
pub use terms::Terms;

use super::approach::ApproachFault;
use super::bot::CueFault;
use super::chest::ChestFault;
use super::directive::DirectiveKind;
use super::enrolling::GuildFault;
use super::film::{FilmFault, Speech as FilmSpeech};
use super::flight::{Curve, Shape, Throw};
use super::game::{GameFault, PlayKind};
use super::gift::{GiftFault, GiftLimits};
use super::hours::Zone;
use super::kind::{BoxKind, CheckKind, EffectKind, ExtraKind, Family, SelectorKind, TriggerKind};
use super::label::Label;
use super::leaderboard::LeaderboardFault;
use super::letters::length;
use super::link::LinkFault;
use super::look::LookFault;
use super::media::{Advert, AdvertLimits, MediaFault};
use super::menu::MenuFault;
use super::path::{Detour, Heading, Turn};
use super::pursuit::Pursuit;
use super::push::{Being, Bidding, Freeze, Push, Resume};
use super::setup::{
    Aspects, Beat, Check, Condition, Course, Deed, Delay, Effect, Extra, Flock, Keyword, Lift,
    LiftWay, Looks, Matching, Message, Patrol, Physics, Quantifier, Rule, Setup, Snapshot, Tally,
    Trigger, Watch,
};
use super::sheet;
use super::signal::{Listening, Signal};
use super::source::{FurniSource, Picks, Reach, UserSource, WHOLE_ROOM};
use super::style::StyleFault;
use super::supply::SupplyFault;
use super::table::{LayoutFault, TableLimits};
use super::treat::TreatFault;
use super::variable::{Captions, Holder, NameFault, Variable};
use super::window::WindowFault;
use super::wording::InsertFault;
use crate::floor::Direction;
use crate::furniture::{Arrangement, Item, ItemId, Nature};

/// The longest delay the client's form has, in half seconds.
const LONGEST_DELAY: i32 = 120;

/// The longest time the clocks can be compared with, in half seconds: a day.
const LONGEST_TIME: i32 = 172_800;

/// How long what is typed may be, in the client's units. What numbers are called has a limit of its own, which
/// whoever typed it is told.
const LONGEST_TEXT: usize = 1_024;

/// The same for those that take more.
const LONGEST_LONG_TEXT: usize = 32_768;

/// How many sources of furniture there may be on a form, whether the box goes by them or not. Only that of an effect
/// that sends frames through Links has more.
const MOST_SOURCES: usize = 12;

/// A form as somebody has filled it in. What is not on the form of a box is not looked at.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Form {
    /// What was chosen on it, in the order the form has it.
    pub numbers: Vec<i32>,
    /// What was typed.
    pub text: String,
    /// The furniture that was picked. What hangs on a wall has its number below zero.
    pub picks: Vec<i32>,
    /// The furniture that was picked as the second lot.
    pub second_picks: Vec<i32>,
    /// Where furniture comes from, by the client's numbers.
    pub furni_sources: Vec<i32>,
    /// Where people come from, by the client's numbers.
    pub user_sources: Vec<i32>,
    /// The variables that were chosen, as the client calls them.
    pub variables: Vec<String>,
    /// How long an effect waits, as the client writes it.
    pub delay: i32,
    /// Whether a condition has to hold for all it is about, by the client's number.
    pub quantifier: i32,
    /// Whether a selector is to find nothing that has not been found already.
    pub narrows: bool,
    /// Whether it is to find all but what it seeks.
    pub inverts: bool,
    /// What was typed, as much of it as anybody can say.
    pub keyword: String,
    /// What was typed, as a message may say it in this hotel.
    pub message: String,
    /// What was typed, as somebody who is shown out may be told it.
    pub farewell: String,
    /// What was typed, as numbers may be called in this hotel.
    pub captions: String,
    /// What was typed after a name, as messages may have it in them.
    pub notice: String,
    /// What was typed after a name, as a bot may say it in this hotel.
    pub line: String,
    /// What was typed, as people may be told it who get something.
    pub praise: String,
    /// What was typed for a board, as everybody in the room may read it.
    pub board: String,
    /// What was typed, as a tag that people may have in this hotel.
    pub tag: String,
    /// The speech bubble that was chosen for a message, or another if it was not theirs to choose.
    pub bubble: i32,
    /// The same for what people are made to say, for whom all bubbles are for somebody to choose or not.
    pub own_bubble: i32,
    /// What was typed, as people may be told it who are not to say anything.
    pub hush: String,
    /// What was typed after a name, as it may be on a button that everybody sees in this hotel.
    pub label: String,
    /// The user who fills it in, if they may have a box carry out the command that was typed.
    pub commander: Option<i32>,
    /// What was typed, as a room may be advertised with it in this hotel.
    pub advert: Advert,
    /// What was typed, line by line as anybody may be shown it in this hotel.
    pub script: String,
    /// The clocks somebody has typed the name of, if there are any by that.
    pub zone: Option<Zone>,
}

/// How far people may go in setting boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormLimits {
    /// How many pieces of furniture they may pick for one.
    pub picks: usize,
    /// How long an effect may wait, in half seconds.
    pub delay: i32,
    /// How long the name of a bot may be on one, in the client's units.
    pub names: usize,
    /// How many variables of each sort a room may remember for good.
    pub lasting: Lastings,
    /// How much there may be of tables.
    pub tables: TableLimits,
    /// How much boxes may give people at once.
    pub gifts: GiftLimits,
    /// How long the two texts may be that a room is advertised with.
    pub adverts: AdvertLimits,
    /// Whether anybody may have boxes open anything in the clients of others, and not only what harms nobody.
    pub opens_anything: bool,
}

/// How many variables a room may remember for good, by what has them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lastings {
    /// Those of furniture.
    pub furni: usize,
    /// Those of people.
    pub users: usize,
    /// Those of the room itself.
    pub room: usize,
}

impl Default for Lastings {
    fn default() -> Self {
        Self {
            furni: 23,
            users: 93,
            room: 70,
        }
    }
}

impl Default for FormLimits {
    fn default() -> Self {
        Self {
            picks: 20,
            delay: LONGEST_DELAY,
            names: 100,
            lasting: Lastings::default(),
            tables: TableLimits::default(),
            gifts: GiftLimits::default(),
            adverts: AdvertLimits::default(),
            opens_anything: false,
        }
    }
}

/// Why a box could not be set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// Too much furniture was picked, which the client does not allow by itself.
    TooManyPicks,
    /// Something was picked that is only a double, and gone when the room closes.
    Double,
    /// The furniture is to come from somewhere it cannot for this box.
    FurniSource,
    /// The people are to come from somewhere they cannot.
    UserSource,
    /// The delay is none there is.
    Delay,
    /// A piece that was picked is not in the room.
    Missing(ItemId),
    /// Something other than conditions was picked for an extra that is about them.
    NotConditions,
    /// Something other than antennas was picked for a trigger that listens to them.
    NotAntennas,
    /// It was picked for an effect that sends signals to them.
    NoReceivers,
    /// More names were typed than there is room for.
    TooMuchText,
    /// One of them is longer than any there is.
    NameTooLong,
    /// There are too many of them.
    TooManyNames,
    /// The form of a selector does not say what it is to seek.
    Unsaid(SelectorKind),
    /// Something is missing from the form of a box of this family.
    Incomplete(Family),
    /// There are fewer numbers on the form of an effect that moves furniture than it has.
    TooFewNumbers(EffectKind),
    /// Furniture is to set out in a direction there is none of.
    StartDirection,
    /// It is to do something there is no such thing as when something is in the way.
    Detour,
    /// What was typed is no height.
    Height,
    /// People are to be frozen with an effect there is none of to choose.
    Freeze,
    /// What was typed is no name for a variable.
    Name(NameFault),
    /// The variable an extra is to go by is none, or none of those it can go by.
    Variable,
    /// No variable was chosen for an extra that is about one.
    NoVariable,
    /// What was typed is no place in messages, or nothing that can be between two.
    Insert(InsertFault),
    /// Something about Links.
    Link(LinkFault),
    /// Something about what bots or pets are to do.
    Cue(CueFault),
    /// Something about what a box is to give people.
    Gift(GiftFault),
    /// Something about chests.
    Chest(ChestFault),
    /// Something about games.
    Game(GameFault),
    /// Something about boards beside variables.
    Leaderboard(LeaderboardFault),
    /// Somebody wants a key out of a box that is not theirs, or that is in a room which is not.
    NoKey,
    /// Something about furniture that comes or goes.
    Supply(SupplyFault),
    /// Something about what a room is heard and seen by.
    Media(MediaFault),
    /// Something about what is done for people.
    Treat(TreatFault),
    /// Something about what finds its own way.
    Approach(ApproachFault),
    /// Something about groups.
    Guild(GuildFault),
    /// Something about how furniture and people are to look.
    Look(LookFault),
    /// Something about what people are to wear.
    Style(StyleFault),
    /// Something about buttons in menus.
    Menu(MenuFault),
    /// Something about the view of people.
    Film(FilmFault),
    /// Something about windows.
    Window(WindowFault),
    /// Something other than tiles that are there to be clicked was picked for a trigger that waits for that.
    NotClickTiles,
    /// There is no such colour for the mark on what somebody says.
    Colour,
    /// More was typed for what numbers are called than there is room for.
    TooManyCaptions,
    /// That is about the column of a table, and there is no such number for one.
    Column,
    /// There is no such table.
    NoColumn,
    /// The room remembers as many variables of that sort for good as it may.
    TooManyLasting,
    /// The variable of another room that was chosen is not one that others can go by.
    NotShared,
    /// Another box of the room has it be one of this already.
    ReferredTwice,
    /// The text of another room that was chosen is not there.
    NoNotice,
    /// The variable that was chosen only goes by one more name itself.
    EchoOfEcho,
    /// It only stands for something while a stack goes off, and the box goes by it all the time.
    NotOutOfStacks,
    /// What a gauge goes to is no more than what it goes from.
    Range,
    /// What was typed describes a variable in a way nobody can make out.
    Description,
    /// No table can be laid out like that.
    Layout(LayoutFault),
    /// Something about what is to be done with tables.
    Table(TableFault),
    /// What was typed is no place in a table.
    Address,
    /// What was typed is no number.
    Number,
    /// It is about who has rights in the room, and whoever fills it in may not say so.
    Rights,
    /// The form for a box of this family could not be read at all.
    Malformed(Family),
    /// There is no such effect or extra in the room.
    NoSuchBox(ItemId),
}

impl Fault {
    /// What whoever filled in the form is told: a key into the client's own texts, or a sentence. It
    /// is nothing for what no client of ours sends.
    #[must_use]
    pub fn text(&self) -> Option<String> {
        const fn named(family: Family) -> &'static str {
            match family {
                Family::Trigger => "trigger",
                Family::Effect | Family::Extra | Family::Selector | Family::Maker => "effect",
                Family::Condition => "condition",
            }
        }
        Some(match self {
            Self::TooManyPicks => return None,
            Self::Double => "wiredfurni.error.temp_furni_not_allowed".to_owned(),
            Self::FurniSource => "wiredfurni.error.invalid_furni_source".to_owned(),
            Self::UserSource => "wiredfurni.error.invalid_user_source".to_owned(),
            Self::Delay => "wiredfurni.error.invalid_delay".to_owned(),
            Self::Missing(id) => format!("Item {id} not found"),
            Self::NotConditions => "wiredfurni.error.condition_evaluation_furni".to_owned(),
            Self::NotAntennas => "You can only select antenna furni.".to_owned(),
            Self::NoReceivers => "wiredfurni.error.require_antenna_furni".to_owned(),
            Self::TooMuchText | Self::TooManyCaptions => {
                "wiredfurni.error.too_much_text".to_owned()
            }
            Self::NameTooLong => "wiredfurni.error.username_length".to_owned(),
            Self::TooManyNames => "wiredfurni.error.usernames_count".to_owned(),
            Self::Unsaid(SelectorKind::High) => {
                "wf_slc_furni_altitude requires 2 int params: altitude, comparison".to_owned()
            }
            Self::Unsaid(kind) => {
                let sought = match kind {
                    SelectorKind::PeopleNear => "users",
                    _ => "furni",
                };
                format!(
                    "wf_slc_{sought}_neighborhood: intParams must hold the type and the root tile"
                )
            }
            Self::Incomplete(family) => {
                format!("There was an error while saving that {}", named(*family))
            }
            Self::TooFewNumbers(
                EffectKind::Move
                | EffectKind::Join
                | EffectKind::StepTogether
                | EffectKind::Play(PlayKind::Enlist)
                | EffectKind::Direct(_),
            ) => "invalid data".to_owned(),
            Self::TooFewNumbers(_) => "Invalid data".to_owned(),
            Self::StartDirection => "Start direction is invalid".to_owned(),
            Self::Detour => "Blocked action is invalid".to_owned(),
            Self::Height => "Invalid altitude value".to_owned(),
            Self::Freeze => "Invalid freeze effect".to_owned(),
            Self::Name(fault) => fault.text().to_owned(),
            Self::Variable => "wiredfurni.params.variables.validation.invalid_variable".to_owned(),
            Self::NoVariable => {
                "wiredfurni.params.variables.validation.missing_variable".to_owned()
            }
            Self::Insert(fault) => fault.text().to_owned(),
            Self::Link(fault) => fault.text().to_owned(),
            Self::Cue(fault) => fault.text().to_owned(),
            Self::Gift(fault) => fault.text().to_owned(),
            Self::Chest(fault) => fault.text().to_owned(),
            Self::Game(fault) => fault.text()?.to_owned(),
            Self::Leaderboard(fault) => fault.text().to_owned(),
            Self::NoKey => "wiredfurni.error.invalid_api_keys".to_owned(),
            Self::Supply(fault) => fault.text().to_owned(),
            Self::Media(fault) => fault.text().to_owned(),
            Self::Treat(fault) => fault.text().to_owned(),
            Self::Approach(fault) => fault.text().to_owned(),
            Self::Guild(fault) => fault.text().to_owned(),
            Self::Look(fault) => fault.text().to_owned(),
            Self::Style(fault) => fault.text().to_owned(),
            Self::Menu(fault) => fault.text().to_owned(),
            Self::Film(fault) => fault.text().to_owned(),
            Self::Window(fault) => fault.text().to_owned(),
            Self::NotClickTiles => "wiredfurni.error.require_click_tiles".to_owned(),
            Self::Colour => "wiredfurni.error.speech_visibility.invalid_color".to_owned(),
            Self::Column => "Array connector field is invalid.".to_owned(),
            Self::NoColumn => "Array connector field is not present on this stack.".to_owned(),
            Self::TooManyLasting => "wiredfurni.error.variables.permanent_limit".to_owned(),
            Self::NotShared => "wiredfurni.error.variables.reference.valid".to_owned(),
            Self::ReferredTwice => "wiredfurni.error.variables.reference.already_exists".to_owned(),
            Self::EchoOfEcho => "wiredfurni.error.echo.self_reference".to_owned(),
            Self::NotOutOfStacks => {
                "wiredfurni.error.variables.requires_execution_context".to_owned()
            }
            Self::Range => "wiredfurni.params.variablefx.validation.range".to_owned(),
            Self::NoNotice => "Pick a placeholder that another of your rooms shares.".to_owned(),
            Self::Description => "Invalid variable definition metadata.".to_owned(),
            Self::Layout(fault) => fault.text(),
            Self::Table(fault) => fault.text().to_owned(),
            Self::Address => {
                "wiredfurni.params.variables.validation.invalid_array_address".to_owned()
            }
            Self::Number => "wiredfurni.params.variables.validation.invalid_value".to_owned(),
            Self::Rights => "Only the room owner may give or take rights with WIRED".to_owned(),
            Self::Malformed(family) => format!("Invalid wired {} settings", named(*family)),
            Self::NoSuchBox(id) => {
                format!("Wired effect/extra with item id {id} not found in room")
            }
        })
    }

    /// The most there can be of what there is too much of, if the text says so, and what stands in the text
    /// for it.
    pub(super) const fn bound(&self) -> Option<(&'static str, usize)> {
        Some(match self {
            Self::TooMuchText => ("limit", selector::NAMES_LENGTH),
            Self::Film(FilmFault::TooMuchText) => ("limit", FilmSpeech::LONGEST),
            Self::TooManyCaptions => ("limit", Captions::LONGEST),
            Self::NameTooLong => ("max_username_length", selector::NAME_LENGTH),
            Self::TooManyNames => ("max_usernames", selector::NAMES),
            _ => return None,
        })
    }
}

/// A form that is being read, with its sources filled in and its picks made out.
struct Reading<'a> {
    form: &'a Form,
    arrangement: &'a Arrangement,
    kind: BoxKind,
    picks: Vec<ItemId>,
    second_picks: Vec<ItemId>,
    furni_sources: Vec<i32>,
}

impl Form {
    /// Whether what is typed on it is no longer than it may be on that of some kind of box.
    pub(crate) fn is_short_enough(&self, kind: BoxKind) -> bool {
        let most = if kind.takes_long_text() {
            LONGEST_LONG_TEXT
        } else {
            LONGEST_TEXT
        };
        length(&self.text) <= most
    }

    /// Has an effect wait as long as it can if that is not as long as the form says. Whoever has filled it in did so where it
    /// may have been otherwise.
    pub(crate) fn shorten_delay(&mut self, limits: &FormLimits) {
        let most = limits.delay.min(LONGEST_DELAY);
        self.delay = Delay::nearest(self.delay).within(most).number();
    }

    /// Reads the form for a box that was set to something `before`.
    ///
    /// # Errors
    ///
    /// The [`Fault`] in it, if the box cannot be set that way.
    pub fn read(
        &self,
        before: &Setup,
        arrangement: &Arrangement,
        terms: &Terms<'_>,
    ) -> Result<Setup, Fault> {
        let kind = before.kind();
        let has_long_text = !kind.takes_long_text() && length(&self.text) > LONGEST_TEXT;
        let sources = kind.traits().furni.len().max(MOST_SOURCES);
        if has_long_text || self.furni_sources.len() > sources {
            return Err(Fault::Malformed(kind.family()));
        }
        let limits = terms.limits;
        let most = limits.picks.max(1);
        if self.picks.len() > most || self.second_picks.len() > most {
            return Err(Fault::TooManyPicks);
        }
        let mut picks = self.picks.iter().chain(&self.second_picks);
        if picks.any(|&pick| ItemId::new(pick).is_double()) {
            return Err(Fault::Double);
        }
        let reading = Reading {
            form: self,
            arrangement,
            kind,
            picks: made_out(&self.picks, kind, arrangement),
            second_picks: made_out(&self.second_picks, kind, arrangement),
            furni_sources: self.checked_sources(before, terms)?,
        };
        match kind {
            BoxKind::Trigger(kind) => reading.trigger(kind, terms).map(Setup::Trigger),
            BoxKind::Effect(kind) => {
                // Those about variables take a delay that is none for none at all.
                let is_lenient = matches!(
                    kind,
                    EffectKind::Give | EffectKind::Take | EffectKind::Change
                );
                let delay = Delay::of(self.delay)
                    .filter(|delay| delay.number() <= LONGEST_DELAY)
                    .ok_or(Fault::Delay)?;
                let delay = if is_lenient && delay.number() < 0 {
                    Delay::default()
                } else {
                    delay
                };
                let deed = reading.deed(kind, terms)?.after(before);
                // What the hotel does not let anybody wait for is cut short without a word.
                let delay = delay.within(limits.delay);
                // Those that send something through Links do not wait for less than half a second.
                let is_fine = delay.number() < 0;
                // Who hears a line is said while it is, or not at all.
                let is_at_once = kind == EffectKind::Direct(DirectiveKind::Audience);
                let is_through_links = matches!(kind, EffectKind::Message | EffectKind::Frame);
                let delay = if is_at_once || (is_fine && is_through_links) {
                    Delay::default()
                } else {
                    delay
                };
                Ok(Setup::Effect(Effect { delay, deed }))
            }
            BoxKind::Condition { what, is_negated } => {
                let check = reading.check(what, terms)?.after(before);
                Ok(Setup::Condition(Condition { is_negated, check }))
            }
            BoxKind::Extra(kind) => reading.extra(kind, before, terms).map(Setup::Extra),
            BoxKind::Selector(kind) => reading.selector(kind, terms).map(Setup::Selector),
            BoxKind::Maker(holder) => reading.maker(holder, before, terms).map(Setup::Maker),
            BoxKind::Reference => reading.reference(terms).map(Setup::Reference),
            BoxKind::Echo => reading.echo(terms).map(Setup::Echo),
            BoxKind::Pointer => reading.pointer(terms).map(Setup::Pointer),
            BoxKind::Pursuit(aim) => {
                let fresh = Pursuit::fresh(aim);
                let before = match before {
                    Setup::Pursuit(before) => before,
                    _ => &fresh,
                };
                let target = reading.number(0);
                Ok(Setup::Pursuit(Pursuit::typed(&self.text, target, before)))
            }
        }
    }

    /// The sources of furniture, one for each lot the box is about, if they are all allowed. One that
    /// is not is let through where it is what the box was set to already.
    fn checked_sources(&self, before: &Setup, terms: &Terms<'_>) -> Result<Vec<i32>, Fault> {
        let lots = before.kind().traits().furni;
        let mut sources = self.furni_sources.clone();
        if !lots.is_empty() {
            let usual = lots.iter().skip(sources.len()).map(|lot| lot.usual);
            sources.extend(usual);
            sources.truncate(lots.len());
        }
        let stored = sheet::furni_sources(before);
        for (index, (lot, &source)) in lots.iter().zip(&sources).enumerate() {
            if !lot.allowed.contains(&source) && stored.get(index) != Some(&source) {
                return Err(Fault::FurniSource);
            }
        }

        // Only a trigger on the same square brings along somebody a bot has got to, or somebody who was clicked. A button
        // brings them along itself.
        let has_met = before.kind() == BoxKind::Trigger(TriggerKind::BotMeets) || terms.has_met();
        let has_tapped =
            before.kind() == BoxKind::Extra(ExtraKind::Button) || terms.has_somebody_clicked();
        let people = before.kind().traits().people.len();
        let users = self
            .user_sources
            .iter()
            .take(if people == 0 { usize::MAX } else { people });
        let is_absent = |source: &i32| match UserSource::of(*source) {
            Some(UserSource::Reached) => !has_met,
            Some(UserSource::Clicked) => !has_tapped,
            _ => false,
        };
        if users.into_iter().any(is_absent) {
            return Err(Fault::UserSource);
        }
        Ok(sources)
    }
}

/// The pieces of furniture some numbers stand for, each once.
///
/// What hangs on a wall is only made out where it can be picked, and if it is there. Whatever else is
/// not there is for the box to say something about.
fn made_out(numbers: &[i32], kind: BoxKind, arrangement: &Arrangement) -> Vec<ItemId> {
    let takes_walls = kind.traits().takes_walls();
    let mut items = Vec::with_capacity(numbers.len());
    for &number in numbers {
        let item = if number > 0 {
            Some(ItemId::new(number))
        } else {
            number
                .checked_neg()
                .map(ItemId::new)
                .filter(|&id| takes_walls && arrangement.wall_item(id).is_some())
        };
        items.extend(item.filter(|item| !items.contains(item)));
    }
    items
}

impl Reading<'_> {
    fn number(&self, index: usize) -> Option<i32> {
        self.form.numbers.get(index).copied()
    }

    fn is_ticked(&self, index: usize) -> bool {
        self.number(index) == Some(1)
    }

    fn incomplete(&self) -> Fault {
        Fault::Incomplete(self.kind.family())
    }

    fn quantifier(&self) -> Quantifier {
        if self.form.quantifier == 1 {
            Quantifier::Any
        } else {
            Quantifier::All
        }
    }

    fn item(&self, id: ItemId) -> Option<&Item> {
        let floor = self.arrangement.floor_item(id).map(|item| &item.item);
        floor.or_else(|| self.arrangement.wall_item(id).map(|item| &item.item))
    }

    /// The source of one lot of furniture.
    fn furni_source(&self, lot: usize) -> FurniSource {
        let number = self.furni_sources.get(lot).copied().unwrap_or_default();
        FurniSource::of(number).unwrap_or_default()
    }

    /// Whom the box is about.
    fn users(&self) -> UserSource {
        let usual = self.kind.traits().people.first().map(|people| people.usual);
        let number = self.form.user_sources.first().copied().or(usual);
        number.and_then(UserSource::of).unwrap_or_default()
    }

    /// The people of one lot.
    fn people_in(&self, lot: usize) -> UserSource {
        let usual = self.kind.traits().people.get(lot).map(|lot| lot.usual);
        let number = self.form.user_sources.get(lot).copied().or(usual);
        number.and_then(UserSource::of).unwrap_or_default()
    }

    /// The source of the furniture of a box that is about one lot of it, and knows no second.
    fn only_source(&self) -> FurniSource {
        match self.furni_source(0) {
            FurniSource::SecondPicks => FurniSource::Trigger,
            source => source,
        }
    }

    /// The furniture the box is about, without what is not there.
    fn furni(&self) -> Picks {
        self.furni_from(self.only_source())
    }

    /// The furniture from some source. Whoever picks something means it, though they leave the source
    /// at what set the trigger off.
    fn furni_from(&self, mut source: FurniSource) -> Picks {
        if source == FurniSource::Trigger && !self.picks.is_empty() {
            source = FurniSource::Picked;
        }
        let items = if source == FurniSource::Picked {
            self.present(&self.picks)
        } else {
            Vec::new()
        };
        Picks { source, items }
    }

    /// The furniture an effect is about, all of which has to be there.
    fn furni_present(&self) -> Result<Picks, Fault> {
        // An effect that is said to be about a second lot is about nothing.
        let picks = self.furni_from(self.furni_source(0));
        if picks.source == FurniSource::Picked {
            self.demand_all()?;
        }
        Ok(picks)
    }

    /// The furniture of an effect that remembers what was picked, whatever it is said to be about, and all of
    /// which has to be there.
    fn furni_as_said(&self) -> Result<Picks, Fault> {
        self.demand_all()?;
        Ok(Picks {
            source: self.furni_source(0),
            items: self.picks.clone(),
        })
    }

    fn demand_all(&self) -> Result<(), Fault> {
        let missing = self.picks.iter().find(|&&id| self.item(id).is_none());
        missing.map_or(Ok(()), |&id| Err(Fault::Missing(id)))
    }

    fn present(&self, items: &[ItemId]) -> Vec<ItemId> {
        let items = items.iter().copied();
        items.filter(|&id| self.item(id).is_some()).collect()
    }

    /// Where the furniture a trigger is about comes from. Nothing comes along with a signal to it.
    fn trigger_source(&self) -> FurniSource {
        match self.furni_source(0) {
            source @ (FurniSource::Picked | FurniSource::Selector) => source,
            _ => FurniSource::Trigger,
        }
    }

    fn watch(&self) -> Watch {
        let states = self.picks.iter().filter_map(|&id| {
            let item = self.item(id)?;
            Some((id, item.state.clone()))
        });
        Watch {
            only_saved: self.is_ticked(0),
            source: self.trigger_source(),
            states: states.collect(),
        }
    }

    fn trigger(&self, kind: TriggerKind, terms: &Terms<'_>) -> Result<Trigger, Fault> {
        let time = |beat: Beat| {
            let steps = self.number(0).ok_or_else(|| self.incomplete())?;
            Ok::<_, Fault>(beat.steps(steps))
        };
        Ok(match kind {
            TriggerKind::Says => Trigger::Says(self.keyword()),
            TriggerKind::WalksOn if self.is_ticked(0) => {
                Trigger::StepsOn(self.furni_from(self.trigger_source()))
            }
            TriggerKind::WalksOn => Trigger::WalksOn(self.furni_from(self.trigger_source())),
            TriggerKind::WalksOff => Trigger::WalksOff(self.furni_from(self.trigger_source())),
            TriggerKind::Clicks => Trigger::Clicks(self.furni_from(self.trigger_source())),
            TriggerKind::Toggled => Trigger::Toggled(self.watch()),
            TriggerKind::Changed => Trigger::Changed(self.watch()),
            TriggerKind::Every => Trigger::Every(Beat::Normal, time(Beat::Normal)?),
            TriggerKind::EveryShort => Trigger::Every(Beat::Short, time(Beat::Short)?),
            TriggerKind::EveryLong => Trigger::Every(Beat::Long, time(Beat::Long)?),
            TriggerKind::At => {
                // This one can be right when the clocks are started.
                let is_at_once = self.number(0).is_some_and(|steps| steps < 1);
                let time = time(Beat::Normal)?;
                Trigger::At(Beat::Normal, if is_at_once { 0 } else { time })
            }
            TriggerKind::AtLong => Trigger::At(Beat::Long, time(Beat::Long)?),
            TriggerKind::Enters => Trigger::Enters(self.form.text.clone()),
            TriggerKind::Leaves => Trigger::Leaves(self.form.text.clone()),
            TriggerKind::Collides => Trigger::Collides,
            TriggerKind::BotArrives => Trigger::BotArrives {
                bots: self.awaited_bots(),
                picks: self.furni_from(self.trigger_source()),
            },
            TriggerKind::BotMeets => Trigger::BotMeets(self.awaited_bots()),
            TriggerKind::Signalled => Trigger::Signalled(self.listening()?),
            TriggerKind::Varied => Trigger::Varied(self.varied(terms)?),
            TriggerKind::Message => Trigger::Message(self.links()?),
            TriggerKind::Frame => Trigger::Frame(self.intake(terms)?),
            TriggerKind::Dealt | TriggerKind::Undealt => {
                self.dealt(kind == TriggerKind::Undealt)?
            }
            TriggerKind::Began | TriggerKind::Over => Trigger::Round {
                is_over: kind == TriggerKind::Over,
            },
            TriggerKind::Won | TriggerKind::Lost => Trigger::Result {
                has_won: kind == TriggerKind::Won,
            },
            TriggerKind::Scored => self.scored()?,
            TriggerKind::Ticked => self.ticked()?,
            TriggerKind::Acts => Trigger::Acts(self.action()),
            TriggerKind::Happens(kind) => Trigger::Happens(self.happening(kind, terms)?),
        })
    }

    /// What somebody is to say.
    fn keyword(&self) -> Keyword {
        let matching = match self.number(1) {
            Some(1) => Matching::Whole,
            Some(2) => Matching::Anything,
            _ => Matching::Contains,
        };
        Keyword {
            key: if matching == Matching::Anything {
                String::new()
            } else {
                self.form.keyword.clone()
            },
            matching,
            by_owner: self.is_ticked(0),
            is_hidden: self.is_ticked(2),
        }
    }

    fn is_antenna(&self, id: ItemId) -> bool {
        let item = self.item(id);
        item.is_some_and(|item| item.definition.kind.nature == Nature::Antenna)
    }

    fn listening(&self) -> Result<Listening, Fault> {
        let channel = self.number(0).unwrap_or_default();
        let source = self.form.furni_sources.first().copied();
        if source.and_then(FurniSource::of) == Some(FurniSource::Selector) {
            return Ok(Listening {
                antennas: Picks {
                    source: FurniSource::Selector,
                    items: Vec::new(),
                },
                channel,
            });
        }
        let items = self.present(&self.picks);
        if !items.iter().all(|&id| self.is_antenna(id)) {
            return Err(Fault::NotAntennas);
        }
        Ok(Listening {
            channel: items.first().map_or(channel, |id| id.get()),
            antennas: Picks {
                source: FurniSource::Picked,
                items,
            },
        })
    }

    fn deed(&self, kind: EffectKind, terms: &Terms<'_>) -> Result<Deed, Fault> {
        Ok(match kind {
            EffectKind::Toggle => Deed::Toggle {
                picks: self.furni_kept()?,
                backwards: self.is_ticked(0),
            },
            EffectKind::Shuffle => Deed::Shuffle(self.furni_present()?),
            EffectKind::ResetTimers => Deed::ResetTimers,
            EffectKind::Message => Deed::Message(self.letter()?),
            EffectKind::Frame => Deed::Frame(self.frame()?),
            EffectKind::Dim => Deed::Dim,
            EffectKind::Say | EffectKind::SayOtherwise => Deed::Say {
                message: self.message(),
                is_negative: kind == EffectKind::SayOtherwise,
            },
            EffectKind::Note | EffectKind::NoteOtherwise => {
                Deed::Note(self.note(kind == EffectKind::NoteOtherwise)?)
            }
            EffectKind::Teleport => Deed::Teleport {
                picks: self.furni_present()?,
                users: self.users(),
                is_fast: self.is_ticked(0),
            },
            EffectKind::Kick => Deed::Kick {
                users: self.users(),
                message: self.form.farewell.clone(),
            },
            EffectKind::Call | EffectKind::CallOtherwise => Deed::Call {
                picks: self.furni_present()?,
                is_negative: kind == EffectKind::CallOtherwise,
            },
            EffectKind::Restore => Deed::Restore(self.restored()?),
            EffectKind::Move => {
                let [heading, turn] = self.demand_numbers(kind, 2)?;
                Deed::Move {
                    picks: self.furni_from(self.furni_source(0)),
                    heading: Heading(heading),
                    turn: Turn(turn),
                }
            }
            EffectKind::Chase => Deed::Chase(self.furni_present()?),
            EffectKind::Flee => Deed::Flee(self.furni_present()?),
            EffectKind::Patrol => Deed::Patrol(self.patrol()?),
            EffectKind::Join => self.join()?,
            EffectKind::Shift => self.shift()?,
            EffectKind::Raise => self.raise()?,
            EffectKind::MoveTogether => Deed::MoveTogether(self.flock()),
            EffectKind::StepTogether => {
                let way = self.number(0).ok_or(Fault::TooFewNumbers(kind))?;
                Deed::StepTogether {
                    picks: self.furni_from(self.furni_source(0)),
                    way: Direction::from_rotation(way),
                }
            }
            EffectKind::Signal | EffectKind::SignalOtherwise => Deed::Signal {
                signal: self.signal()?,
                is_negative: kind == EffectKind::SignalOtherwise,
            },
            EffectKind::WalkTo
            | EffectKind::Sit
            | EffectKind::LieDown
            | EffectKind::Hurry
            | EffectKind::Push
            | EffectKind::PushFar
            | EffectKind::Freeze
            | EffectKind::Thaw
            | EffectKind::Bring
            | EffectKind::PutOn
            | EffectKind::Gather => self.deed_to_people(kind)?,
            EffectKind::Give => self.give(terms)?,
            EffectKind::Take => self.take(terms)?,
            EffectKind::Change => self.change(terms)?,
            EffectKind::Tabulate => Deed::Tabulate(Box::new(self.upkeep(terms)?)),
            EffectKind::Cue(kind) => Deed::Cue(Box::new(self.cue(kind, terms)?)),
            EffectKind::Grant(kind) => Deed::Grant(self.gift(kind, terms)?),
            EffectKind::Raffle => Deed::Raffle(Box::new(self.raffle(terms)?)),
            EffectKind::Pay(keeps) => Deed::Pay(Box::new(self.payout(keeps, terms)?)),
            EffectKind::Deal | EffectKind::Rescind => self.deed_of_contract(kind)?,
            EffectKind::Play(kind) => Deed::Play(self.play(kind, terms)?),
            EffectKind::Progress(kind) => Deed::Progress(Box::new(self.progress(kind, terms)?)),
            EffectKind::Enrol(kind) => Deed::Enrol(self.enrolling(kind, terms)?),
            EffectKind::Look(kind) => Deed::Look(Box::new(self.look(kind)?)),
            EffectKind::Tune(kind) => Deed::Tune(self.tuning(kind)),
            EffectKind::Style(kind) => Deed::Style(Box::new(self.style(kind, terms)?)),
            EffectKind::Supply(kind) => Deed::Supply(Box::new(self.supply(kind, terms)?)),
            EffectKind::Media(kind) => Deed::Media(Box::new(self.media(kind, terms)?)),
            EffectKind::Treat(kind) => Deed::Treat(Box::new(self.treat(kind, terms)?)),
            EffectKind::Approach(kind) => Deed::Approach(Box::new(self.approach(kind)?)),
            EffectKind::Direct(kind) => Deed::Direct(Box::new(self.directive(kind)?)),
            EffectKind::Film(kind) => Deed::Film(Box::new(self.film(kind, terms)?)),
            EffectKind::Window { opens } => Deed::Window(self.window_deed(opens)?),
        })
    }

    /// The same for one that has people go somewhere, or stay where they are.
    fn deed_to_people(&self, kind: EffectKind) -> Result<Deed, Fault> {
        Ok(match kind {
            EffectKind::WalkTo => Deed::WalkTo {
                picks: self.furni_present()?,
                users: self.users(),
                is_at_once: self.is_ticked(0),
            },
            EffectKind::Sit => self.bid(Bidding::Sit),
            EffectKind::LieDown => self.bid(Bidding::LieDown),
            EffectKind::Hurry => self.bid(Bidding::Hurry),
            EffectKind::Push => Deed::Push {
                users: self.users(),
                push: self.push(kind)?,
            },
            EffectKind::PushFar => self.push_far()?,
            EffectKind::Freeze => Deed::Freeze {
                users: self.users(),
                freeze: self.freeze()?,
            },
            EffectKind::Thaw => Deed::Thaw(self.users()),
            EffectKind::Bring => Deed::Bring {
                picks: self.furni_present()?,
                users: self.users(),
            },
            EffectKind::PutOn => Deed::PutOn {
                picks: self.furni_present()?,
                users: self.users(),
                resume: self.resume(),
            },
            EffectKind::Gather => self.gather()?,
            _ => return Err(Fault::TooFewNumbers(kind)),
        })
    }

    /// What was picked, all of which has to be there. It is remembered whatever the box is about.
    fn furni_kept(&self) -> Result<Picks, Fault> {
        self.demand_all()?;
        Ok(Picks {
            items: self.picks.clone(),
            ..self.furni_from(self.furni_source(0))
        })
    }

    /// Whether people walk on once they have been moved.
    fn resume(&self) -> Resume {
        self.number(0).map_or(Resume::IfNearer, |number| {
            Resume::of(number).unwrap_or(Resume::Always)
        })
    }

    /// What people are to read.
    fn message(&self) -> Message {
        Message {
            text: self.form.message.clone(),
            users: self.users(),
            to_everybody: self.is_ticked(0),
            bubble: self.form.bubble,
            width: self.number(2).and_then(Message::width_of),
        }
    }

    /// The way the furniture is now, for it to be put back so.
    fn restored(&self) -> Result<Snapshot, Fault> {
        self.demand_numbers(EffectKind::Restore, 4)?;
        self.demand_all()?;
        let mut was = self.snapshot()?;
        for looks in &mut was.looks {
            looks.wall = None;
            let item = self.arrangement.item(looks.id);
            if !item.is_some_and(Item::is_restorable) {
                Looks::NO_STATE.clone_into(&mut looks.state);
            }
        }
        Ok(was)
    }

    fn push(&self, kind: EffectKind) -> Result<Push, Fault> {
        let [way, spin] = self.demand_numbers(kind, 2)?;
        Ok(Push::sent(way, spin))
    }

    fn push_far(&self) -> Result<Deed, Fault> {
        Ok(Deed::PushFar {
            users: self.users(),
            push: self.push(EffectKind::PushFar)?,
            squares: Push::squares(self.number(2).unwrap_or_default()),
        })
    }

    fn freeze(&self) -> Result<Freeze, Fault> {
        let [glow, _] = self.demand_numbers(EffectKind::Freeze, 2)?;
        Ok(Freeze {
            glow: Freeze::chosen(glow).ok_or(Fault::Freeze)?,
            ends_elsewhere: self.is_ticked(1),
        })
    }

    /// Having people do something.
    fn bid(&self, what: Bidding) -> Deed {
        Deed::Bid {
            what,
            users: self.users(),
            message: self.form.farewell.clone(),
        }
    }

    /// Moving the furniture that set the trigger off next to other furniture.
    fn join(&self) -> Result<Deed, Fault> {
        let [side, gap] = self.demand_numbers(EffectKind::Join, 2)?;
        self.demand_all()?;
        Ok(Deed::Join {
            picks: self.furni_from(self.furni_source(0)),
            side,
            gap: Deed::gap(gap),
        })
    }

    /// Moving furniture to other furniture, which is the second lot.
    fn gather(&self) -> Result<Deed, Fault> {
        let picks = self.furni_present()?;
        let onto = match self.furni_source(1) {
            FurniSource::Picked | FurniSource::SecondPicks => Picks {
                source: FurniSource::SecondPicks,
                items: self.along()?,
            },
            source => Picks {
                source,
                items: Vec::new(),
            },
        };
        Ok(Deed::Gather { picks, onto })
    }

    fn shift(&self) -> Result<Deed, Fault> {
        let [columns, rows] = self.demand_numbers(EffectKind::Shift, 2)?;
        Ok(Deed::Shift {
            picks: self.furni_as_said()?,
            columns: Deed::offset(columns),
            rows: Deed::offset(rows),
        })
    }

    /// Raising furniture. Older clients have the height typed, and only the way it is meant as a number.
    fn raise(&self) -> Result<Deed, Fault> {
        let (way, height) = match *self.form.numbers {
            [height, way, ..] => (way, Some(height)),
            [way] => (way, Lift::typed(&self.form.text)),
            [] => (LiftWay::To.number(), Lift::typed(&self.form.text)),
        };
        let picks = self.furni_as_said()?;
        let height = height.ok_or(Fault::Height)?;
        Ok(Deed::Raise {
            picks,
            lift: Lift::new(LiftWay::of(way), height),
        })
    }

    /// A signal, which goes to the antennas that were picked unless it says to go to the one that set the
    /// trigger off.
    fn signal(&self) -> Result<Signal, Fault> {
        self.demand_all()?;
        if !self.picks.iter().all(|&id| self.is_antenna(id)) {
            return Err(Fault::NoReceivers);
        }
        let furni = match self.furni_source(1) {
            FurniSource::SecondPicks => FurniSource::Trigger,
            source => source,
        };
        let along = if furni == FurniSource::Picked {
            self.along()?
        } else {
            Vec::new()
        };
        Ok(Signal {
            antennas: Picks {
                source: match self.furni_source(0) {
                    FurniSource::Trigger => FurniSource::Trigger,
                    _ => FurniSource::Picked,
                },
                items: self.picks.clone(),
            },
            furni: Picks {
                source: furni,
                items: along,
            },
            users: self.users(),
            for_each_piece: self.is_ticked(0),
            for_each_person: self.is_ticked(1),
            channel: self.number(2).unwrap_or_default(),
        })
    }

    /// The furniture that is to go along with a signal, all of which has to be there. An old client has its
    /// numbers typed.
    fn along(&self) -> Result<Vec<ItemId>, Fault> {
        let mut along = self.second_picks.clone();
        if along.is_empty() {
            let typed = self.form.text.split([';', ',', '\t']);
            let typed = typed.filter_map(|number| number.trim().parse().ok());
            for id in typed.filter(|&number: &i32| number > 0).map(ItemId::new) {
                if !along.contains(&id) {
                    along.push(id);
                }
            }
        }
        match along.iter().find(|&&id| self.item(id).is_none()) {
            Some(&id) => Err(Fault::Missing(id)),
            None => Ok(along),
        }
    }

    fn flock(&self) -> Flock {
        let offset = |index: usize| Flock::offset(self.number(index).unwrap_or_default());
        Flock {
            picks: Picks {
                source: self.furni_source(0),
                items: self.present(&self.picks),
            },
            to_people: self.number(0).is_none_or(|to_people| to_people == 1),
            users: self.users(),
            beside: self.furni_source(1),
            columns: offset(1),
            rows: offset(2),
        }
    }

    /// The first two numbers of a form that has to have so many.
    fn demand_numbers(&self, kind: EffectKind, count: usize) -> Result<[i32; 2], Fault> {
        match *self.form.numbers {
            [first, second, ..] if self.form.numbers.len() >= count => Ok([first, second]),
            _ => Err(Fault::TooFewNumbers(kind)),
        }
    }

    fn patrol(&self) -> Result<Patrol, Fault> {
        let [start, detour] = self.demand_numbers(EffectKind::Patrol, 2)?;
        let start = match start {
            0..8 => Direction::from_rotation(start),
            _ => return Err(Fault::StartDirection),
        };
        let detour = Detour::of(detour).ok_or(Fault::Detour)?;
        let Picks { source, items } = self.furni_present()?;
        let course = |id: ItemId| {
            let floor = self.arrangement.floor_item(id);
            Course {
                id,
                way: start,
                facing: floor.map_or(Direction::North, |item| item.rotation),
            }
        };
        Ok(Patrol {
            start,
            detour,
            hits_people: self.is_ticked(2),
            source,
            courses: items.into_iter().map(course).collect(),
        })
    }

    fn check(&self, kind: CheckKind, terms: &Terms<'_>) -> Result<Check, Fault> {
        let for_all = |is_for_all| {
            if is_for_all {
                Quantifier::All
            } else {
                Quantifier::Any
            }
        };
        Ok(match kind {
            CheckKind::Matches => Check::Matches(self.snapshot()?),
            CheckKind::Stands => Check::Stands {
                picks: self.furni(),
                users: self.users(),
                quantifier: self.quantifier(),
            },
            CheckKind::Occupied => Check::Occupied {
                picks: self.furni(),
                quantifier: match self.kind {
                    // The form of the opposite has its choices the other way round.
                    BoxKind::Condition {
                        is_negated: true, ..
                    } => for_all(self.number(0) == Some(0)),
                    _ => for_all(self.is_ticked(0)),
                },
            },
            CheckKind::Covered => {
                self.number(0).ok_or_else(|| self.incomplete())?;
                Check::Covered {
                    picks: self.furni(),
                    quantifier: for_all(self.is_ticked(0)),
                }
            }
            CheckKind::MovesFit => Check::MovesFit,
            CheckKind::Before => Check::Before(self.time()?),
            CheckKind::After => Check::After(self.time()?),
            CheckKind::Crowd => {
                let (Some(one), Some(other)) = (self.number(0), self.number(1)) else {
                    return Err(self.incomplete());
                };
                Check::crowd(one, other, self.users())
            }
            CheckKind::Alike => self.alike(),
            CheckKind::Count => self.count(),
            CheckKind::Has => self.has(terms)?,
            CheckKind::Compares => self.compares(terms)?,
            CheckKind::Survey => {
                let survey = self.survey(terms).ok_or_else(|| self.incomplete())?;
                Check::Survey(Box::new(survey))
            }
            CheckKind::Aged => self.aged()?,
            CheckKind::Badge { is_worn } => self.has_badge(is_worn),
            CheckKind::Fund(of) => self.has_fund(of),
            CheckKind::Stock => self.has_stock(),
            CheckKind::Stored { is_by_sort } => self.stored(is_by_sort, terms)?,
            CheckKind::Game(kind) => Check::Game(self.game_check(kind)?),
            CheckKind::Timing(kind) => Check::Timing(self.timing(kind)),
            CheckKind::Place(kind) => Check::Place(self.place_check(kind)),
            CheckKind::Person(kind) => Check::Person(Box::new(self.person(kind, terms)?)),
            CheckKind::Filmed => Check::Filmed {
                users: self.users(),
                quantifier: self.quantifier(),
            },
            CheckKind::Windows => Check::Windows(self.window_check()?),
            CheckKind::Frozen => self.people(Being::Frozen(self.being()?)),
            CheckKind::Wearing => self.people(Being::Wearing(self.being()?)),
            CheckKind::Holding => self.people(Being::Holding(self.being()?)),
            CheckKind::Facing => self.people(Being::Facing(Being::ways(
                self.number(0).unwrap_or_default(),
            ))),
        })
    }

    /// What people have on them or in their hand, by the number on the form.
    fn being(&self) -> Result<u16, Fault> {
        let number = self.number(0).ok_or_else(|| self.incomplete())?;
        Ok(Being::number(number))
    }

    fn people(&self, are: Being) -> Check {
        Check::People {
            are,
            users: self.users(),
            quantifier: self.quantifier(),
        }
    }

    /// The form counts from one and not from zero.
    fn time(&self) -> Result<u32, Fault> {
        let time = self.number(0).ok_or_else(|| self.incomplete())?;
        let time = time.saturating_sub(1).clamp(0, LONGEST_TIME);
        Ok(time.unsigned_abs())
    }

    fn snapshot(&self) -> Result<Snapshot, Fault> {
        if self.form.numbers.len() < 3 {
            return Err(self.incomplete());
        }
        let looks: Vec<Looks> = self
            .picks
            .iter()
            .filter_map(|&id| Looks::of(id, self.arrangement))
            .collect();
        let mut source = self.furni_source(0);
        if source == FurniSource::Trigger && !looks.is_empty() {
            source = FurniSource::Picked;
        }
        Ok(Snapshot {
            aspects: Aspects {
                state: self.is_ticked(0),
                rotation: self.is_ticked(1),
                position: self.is_ticked(2),
                altitude: self.is_ticked(3),
            },
            source,
            quantifier: self.quantifier(),
            looks,
        })
    }

    fn alike(&self) -> Check {
        let sources = [self.furni_source(0), self.furni_source(1)];
        // Either lot may be compared with itself, so each is kept if either is from it.
        let kept = |lot: FurniSource, picks: &[ItemId]| {
            if sources.contains(&lot) {
                self.present(picks)
            } else {
                Vec::new()
            }
        };
        let [first, second] = sources;
        Check::Alike {
            picks: Picks {
                source: first,
                items: kept(FurniSource::Picked, &self.picks),
            },
            others: Picks {
                source: second,
                items: kept(FurniSource::SecondPicks, &self.second_picks),
            },
            quantifier: self.quantifier(),
        }
    }

    fn extra(&self, kind: ExtraKind, before: &Setup, terms: &Terms<'_>) -> Result<Extra, Fault> {
        let number = |index: usize, otherwise: i32| self.number(index).unwrap_or(otherwise);
        Ok(match kind {
            ExtraKind::Random => Extra::random(number(1, 1), number(0, 0)),
            ExtraKind::Unseen => Extra::Unseen,
            ExtraKind::InOrder => Extra::InOrder,
            ExtraKind::Still => Extra::Still,
            ExtraKind::Pace => {
                let before = match before {
                    Setup::Extra(Extra::Pace(time)) => *time,
                    _ => Extra::USUAL_PACE,
                };
                // Without a number on it, what was typed may be one.
                let typed = || self.form.text.trim().parse().ok();
                let time = self.number(0).or_else(typed);
                Extra::pace(time.unwrap_or_else(|| i32::from(before)))
            }
            ExtraKind::Carry => Extra::Carry {
                by_square: self.is_ticked(0),
                users: Reach::<UserSource>::of(number(1, WHOLE_ROOM)),
            },
            ExtraKind::Physics => Extra::Physics(self.physics()),
            ExtraKind::Curve => Extra::Curve(self.curve()),
            ExtraKind::Throw => Extra::Throw(self.throw()),
            ExtraKind::FilterFurni => Extra::Filter(self.filter(false)?),
            ExtraKind::FilterPeople => Extra::Filter(self.filter(true)?),
            ExtraKind::RankFurni => Extra::Rank(self.ranking(Holder::Furni, terms)?),
            ExtraKind::RankPeople => Extra::Rank(self.ranking(Holder::User, terms)?),
            ExtraKind::InsertPeople | ExtraKind::InsertFurni | ExtraKind::InsertNumber => {
                Extra::Insert(self.insert(kind, terms)?)
            }
            ExtraKind::Speaker => Extra::Speaker(self.speaker()?),
            ExtraKind::Notice => Extra::Notice(self.notice(terms)?),
            ExtraKind::Share => Extra::Share(self.ticks()),
            ExtraKind::Import => Extra::Import(self.ticks()),
            ExtraKind::Gauge(kind) => Extra::Gauge(Box::new(self.gauge(kind, before, terms)?)),
            ExtraKind::Leaderboard => Extra::Leaderboard(Some(Box::new(self.leaderboard(terms)?))),
            ExtraKind::WebApi => Extra::WebApi(Box::new(self.web_keys(before, terms))),
            ExtraKind::Button => Extra::Button(Box::new(self.button(terms)?)),
            ExtraKind::Achievements => Extra::Achievements(self.achievements(terms)?),
            // It is not set by a form, and any that comes changes nothing.
            ExtraKind::Label => match before {
                Setup::Extra(label @ Extra::Label(_)) => label.clone(),
                _ => Extra::Label(Label::default()),
            },
            ExtraKind::Catch => Extra::Catch(self.catcher(terms)?),
            ExtraKind::Bookmark => Extra::Bookmark(Box::new(self.bookmark(terms)?)),
            ExtraKind::Stocktaking => Extra::Stocktaking(Box::new(self.stocktaking(terms)?)),
            ExtraKind::Contract(kind) => Extra::Contract(Box::new(self.contract(kind, before)?)),
            ExtraKind::Captions => Extra::Captions(self.captions(terms)?),
            ExtraKind::Levels => Extra::Levels(self.levels(before)?),
            ExtraKind::Calendar => Extra::Calendar(self.calendar(before)),
            ExtraKind::Limit => {
                let (times, window) = match before {
                    Setup::Extra(Extra::Limit { times, window }) => (*times, *window),
                    _ => (1, 0),
                };
                let window = i32::try_from(window).unwrap_or(i32::MAX);
                let steps = self.number(1).map(|steps| steps.saturating_mul(500));
                Extra::limit(number(0, i32::from(times)), steps.unwrap_or(window))
            }
            ExtraKind::OrEval => {
                let picks = self.condition_picks()?;
                // The client has one choice for the three that go with a number.
                let tally = match number(0, 0) {
                    -1 => 4 + number(1, 1).clamp(0, 2),
                    tally => tally,
                };
                let tally = Tally::of(tally).unwrap_or_default();
                let previous = match before {
                    Setup::Extra(Extra::OrEval { value, .. }) => i32::from(*value),
                    _ => 1,
                };
                Extra::OrEval {
                    tally,
                    value: tally.value(number(2, previous)),
                    picks,
                }
            }
        })
    }

    fn physics(&self) -> Physics {
        let furni = |lot: usize, tick: usize| {
            let source = self.furni_sources.get(lot).copied();
            Rule {
                is_ticked: self.is_ticked(tick),
                reach: Reach::<FurniSource>::of(source.unwrap_or(WHOLE_ROOM)),
            }
        };
        let users = self.form.user_sources.first().copied();
        Physics {
            keeps_height: self.is_ticked(0),
            through_furni: furni(0, 1),
            through_people: Rule {
                is_ticked: self.is_ticked(2),
                reach: Reach::<UserSource>::of(users.unwrap_or(WHOLE_ROOM)),
            },
            stopped_by: furni(1, 3),
        }
    }

    /// One of the variables that were chosen. An old client has typed its name.
    fn variable(&self, index: usize, typed: &str) -> Option<Variable> {
        let sent = &self.form.variables;
        if Variable::are_sent(sent) {
            sent.get(index).and_then(|name| Variable::sent(name))
        } else {
            Variable::stored(typed)
        }
    }

    fn curve(&self) -> Curve {
        let number = |index: usize, otherwise: i32| self.number(index).unwrap_or(otherwise);
        Curve {
            is_variable: self.is_ticked(0),
            variable: self.variable(0, &self.form.text),
            holder: self.number(2).map_or(Holder::User, Holder::sent),
            users: self.users(),
            furni: Picks {
                source: match self.furni_source(0) {
                    FurniSource::Picked => FurniSource::SecondPicks,
                    source => source,
                },
                items: self.present(&self.picks),
            },
            ..Curve::new(
                Shape::of(number(3, Shape::Jump.number())),
                number(4, Curve::USUAL_INTENSITY),
                number(1, Curve::USUAL_STRENGTH),
            )
        }
    }

    fn throw(&self) -> Throw {
        let mut typed = self.form.text.split('\t');
        let mut typed = || typed.next().unwrap_or_default();
        let time = self.variable(0, typed());
        let distance = self.variable(1, typed());
        Throw::new(&self.form.numbers).of(self.present(&self.picks), time, distance)
    }

    /// The conditions an extra is about, and nothing else.
    fn condition_picks(&self) -> Result<Picks, Fault> {
        let source = self.only_source();
        if source != FurniSource::Picked {
            return Ok(Picks {
                source,
                items: Vec::new(),
            });
        }
        let is_condition = |id: &ItemId| {
            self.item(*id)
                .is_some_and(|item| is_condition(item.definition.kind.nature))
        };
        if !self.picks.iter().all(is_condition) {
            return Err(Fault::NotConditions);
        }
        Ok(Picks {
            source,
            items: self.picks.clone(),
        })
    }
}

/// Whether something can be picked for an extra that is about conditions: they, and extras as well.
#[must_use]
pub(super) const fn is_condition(nature: Nature) -> bool {
    match nature {
        Nature::Wired(Some(kind)) => {
            matches!(kind.family(), Family::Condition | Family::Extra)
        }
        _ => false,
    }
}

impl Looks {
    /// How something in a room is now, if it is there.
    #[must_use]
    pub fn of(id: ItemId, arrangement: &Arrangement) -> Option<Self> {
        if let Some(floor) = arrangement.floor_item(id) {
            return Some(Self {
                id,
                state: floor.item.state.clone(),
                rotation: floor.rotation.rotation(),
                square: (floor.position.x, floor.position.y),
                z: floor.z,
                wall: None,
            });
        }
        arrangement.wall_item(id).map(|wall| Self {
            id,
            state: wall.item.state.clone(),
            rotation: 0,
            square: (0, 0),
            z: 0.0,
            wall: Some(wall.place.as_str().to_owned()),
        })
    }
}
