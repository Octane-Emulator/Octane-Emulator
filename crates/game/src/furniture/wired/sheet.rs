//! What somebody is shown of a box, and told when they have set it.
//!
//! The layouts are the reference implementation's, checked byte for byte against what it sends.

mod alias;
mod approach;
mod bot;
mod chest;
mod contract;
mod directive;
mod drawn;
mod film;
mod game;
mod gauge;
mod gift;
mod happening;
mod leaderboard;
mod link;
mod look;
mod media;
mod person;
mod place;
mod progress;
mod shared;
mod style;
mod supply;
mod table;
mod treat;
mod web;
mod window;
mod wording;

use std::borrow::Cow;
use std::collections::BTreeSet;

pub(crate) use drawn::form;
pub(crate) use leaderboard::rankable;
pub use leaderboard::{Ranked, RankedHere};
use octane_protocol::{Header, Packet, PacketWriter, WriteError};
pub(crate) use web::new_key;

use super::bot::ActKind;
use super::directive::DirectiveKind;
use super::enrolling::OwnGuild;
use super::film::ShotKind;
use super::form::Fault;
use super::game::Play;
use super::happening::Happening;
use super::kind::Traits;
use super::kind::{BoxKind, CheckKind, EffectKind, Family, PICKS};
use super::leaderboard::Leaderboard;
use super::log::Note;
use super::menu::Button;
use super::person::PersonKind;
use super::push::{Being, Push};
use super::selector::{Filter, Selector, Sought, Surroundings};
use super::setup::{
    Aspects, Beat, Check, Deed, Effect, Extra, Keyword, Matching, Message, Patrol, Physics,
    Quantifier, Setup, Snapshot, Trigger,
};
use super::shared::Neighbour;
use super::signal::Signal;
use super::source::{FurniSource, Picks, Source, UserSource};
use super::style::{StyleKind, Wardrobe};
use super::table::{Survey, TableLimits};
use super::treat::TreatKind;
use super::variable::{
    Age, Described, Holder, Listed, Moments, Naming, Operand, Ranking, Subject, Variable,
    VariableWatch,
};
use super::wording::SAID;
use crate::furniture::{Arrangement, FloorItem, ItemId};

const REFUSED: Header = Header::new(156);
const TRIGGER: Header = Header::new(383);
const CONDITION: Header = Header::new(1108);
const SAVED: Header = Header::new(1155);
const EFFECT: Header = Header::new(1434);
const OPEN: Header = Header::new(1830);
const EXTRA: Header = Header::new(2168);
const SELECTOR: Header = Header::new(2509);
/// What may have a key in it, and so is never written down: the form of the box for programs, and what is told of a new one.
pub const WITH_KEYS: [Header; 2] = [EXTRA, web::NEW_KEY];
const MAKER: Header = Header::new(2955);

/// The number of the part of a form that lists what can be written in a message for something else
/// to be put in its place.
const PLACES: i32 = 7;

/// The number of the part that lists the groups that can be chosen.
const GUILDS: i32 = 9;
/// The number of the part that lists the effects people can be had to wear.
const EFFECTS: i32 = 13;

/// The numbers of the parts that say what the numbers of a variable are: those of everything of one sort that
/// has it, and the one of the room.
const NUMBERS_OF_ALL: i32 = 2;
const NUMBER_OF_THE_ROOM: i32 = 3;
const NUMBERS_OF_FURNI: i32 = 1;

/// What the client is told is the number of a variable that has none.
const NO_NUMBER: i32 = -1;

/// How many effects can send to one trigger.
const MOST_SENDERS: i32 = 0;

/// The width of a speech bubble that is for the client to say.
const ANY_WIDTH: i32 = -1;

/// What a form has on it when it is opened.
#[derive(Debug, Default)]
struct Sheet {
    /// How many pieces can be picked, where that is not always the same for a kind of box.
    most_picks: Option<i32>,
    picks: Vec<ItemId>,
    second_picks: Vec<ItemId>,
    text: String,
    numbers: Vec<i32>,
    furni_sources: Vec<i32>,
    user_sources: Vec<i32>,
    variables: Vec<String>,
    delay: i32,
    quantifier: Quantifier,
}

/// What there is around a box that is said on its form.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Around<'a> {
    /// The places in messages that something is written in there, by name.
    places: BTreeSet<String>,
    /// The places in what people say that are caught there.
    catches: BTreeSet<String>,
    /// What the numbers of the variable it makes are called.
    naming: Naming<'a>,
    /// How many effects send signals to it.
    senders: usize,
    /// What has the variable it makes, by number, and what that is for them. For a variable of the room it is
    /// only the latter.
    holders: Vec<(i32, Option<i32>)>,
    /// How many pieces of furniture can be picked on a form, if the hotel says something else than most do.
    most_picks: Option<usize>,
    /// What the other rooms of the owner offer.
    neighbours: &'a [Neighbour],
    /// The buttons that boxes of the room are, by their numbers.
    buttons: Vec<(ItemId, &'a Button)>,
    /// Whether a trigger there waits for somebody to say something.
    is_spoken_to: bool,
    /// The groups of whoever has the box.
    guilds: &'a [OwnGuild],
    /// The effects the hotel lets boxes have people wear.
    wardrobe: Option<&'a Wardrobe>,
    /// The variables there are in the room, and how much there may be of tables.
    known: Cow<'a, [Described<'a>]>,
    tables: TableLimits,
    /// What a board can rank people by.
    ranked: RankedHere,
    /// Who is shown the form.
    viewer: i32,
}

impl<'a> Around<'a> {
    /// What there is around a box, `beside` being what the boxes on its square are set to, from the floor up,
    /// and `all` what those in the room are.
    pub fn of(
        setup: &Setup,
        beside: impl IntoIterator<Item = &'a Setup>,
        all: impl IntoIterator<Item = &'a Setup>,
    ) -> Self {
        let mut places = BTreeSet::new();
        let mut catches = BTreeSet::new();
        let mut captions = Vec::new();
        let mut is_spoken_to = false;
        for beside in beside {
            match beside {
                Setup::Trigger(Trigger::Says(_) | Trigger::Happens(Happening::SaysOwnName(_))) => {
                    is_spoken_to = true;
                    places.insert(SAID.to_owned());
                }
                Setup::Trigger(Trigger::Message(_)) => {
                    places.insert(SAID.to_owned());
                }
                Setup::Trigger(Trigger::Frame(intake)) => {
                    places.extend(intake.places().map(ToOwned::to_owned));
                }
                Setup::Extra(Extra::Insert(insert)) if !insert.name.is_empty() => {
                    places.insert(insert.name.clone());
                }
                Setup::Extra(Extra::Catch(place)) if !place.name.is_empty() => {
                    catches.insert(place.name.clone());
                }
                Setup::Extra(Extra::Captions(own)) => captions.push(own),
                _ => {}
            }
        }
        let senders = match setup {
            Setup::Trigger(Trigger::Signalled(listening)) => {
                let is_heard = |setup: &&Setup| match setup {
                    Setup::Effect(effect) => {
                        matches!(&effect.deed, Deed::Signal { signal, .. } if listening.hears(signal))
                    }
                    _ => false,
                };
                all.into_iter().filter(is_heard).count()
            }
            _ => 0,
        };
        Self {
            places,
            catches,
            naming: Naming::of(captions),
            senders,
            holders: Vec::new(),
            most_picks: None,
            neighbours: &[],
            buttons: Vec::new(),
            is_spoken_to,
            guilds: &[],
            wardrobe: None,
            known: Cow::default(),
            tables: TableLimits::default(),
            ranked: RankedHere::default(),
            viewer: 0,
        }
    }

    /// The same for this user.
    #[must_use]
    pub fn shown_to(self, viewer: i32) -> Self {
        Self { viewer, ..self }
    }

    /// The same where a board can rank people by this.
    #[must_use]
    pub fn ranking(self, ranked: RankedHere) -> Self {
        Self { ranked, ..self }
    }

    /// The same with the variables there are in the room, and how much there may be of tables.
    #[must_use]
    pub fn knowing(self, known: impl Into<Cow<'a, [Described<'a>]>>, tables: TableLimits) -> Self {
        Self {
            known: known.into(),
            tables,
            ..self
        }
    }

    /// The same with what has the variable it makes, by number, and what that is for them.
    #[must_use]
    pub fn had_by(self, holders: Vec<(i32, Option<i32>)>) -> Self {
        Self { holders, ..self }
    }

    /// The same where other rooms of the owner offer this.
    #[must_use]
    pub fn among(self, neighbours: &'a [Neighbour]) -> Self {
        Self { neighbours, ..self }
    }

    /// The same with the buttons that boxes of the room are, by the numbers of those.
    #[must_use]
    pub fn showing(self, buttons: Vec<(ItemId, &'a Button)>) -> Self {
        Self { buttons, ..self }
    }

    /// The same where whoever has the box has these groups.
    #[must_use]
    pub fn with_guilds(self, guilds: &'a [OwnGuild]) -> Self {
        Self { guilds, ..self }
    }

    /// The same where the hotel lets boxes have people wear these effects.
    #[must_use]
    pub fn offering(self, wardrobe: &'a Wardrobe) -> Self {
        Self {
            wardrobe: Some(wardrobe),
            ..self
        }
    }

    /// The same where so many pieces of furniture can be picked.
    #[must_use]
    pub fn with_picks(self, most: usize) -> Self {
        let most_picks = Some(most);
        Self { most_picks, ..self }
    }
}

/// The form of a box, filled in with what it is set to.
///
/// One that nobody has set yet starts with what is usual on such a form, which is not always what the
/// box does until somebody has.
///
/// # Errors
///
/// [`WriteError`] when a text on it is too long to send.
pub fn sheet(
    shown: &FloorItem,
    setup: &Setup,
    is_fresh: bool,
    around: &Around<'_>,
    arrangement: &Arrangement,
) -> Result<Packet, WriteError> {
    let kind = setup.kind();
    let traits = kind.traits();
    let sheet = filled(shown, setup, is_fresh, around, arrangement);

    let header = match kind.family() {
        Family::Trigger => TRIGGER,
        Family::Effect => EFFECT,
        Family::Condition => CONDITION,
        Family::Extra => EXTRA,
        Family::Selector => SELECTOR,
        Family::Maker => MAKER,
    };
    let mut packet = PacketWriter::with_capacity(header, 160 + sheet.text.len());
    let on_the_wire = |id: &ItemId| {
        if traits.takes_walls() && arrangement.wall_item(*id).is_some() {
            arrangement.known(*id).shown().wrapping_neg()
        } else {
            arrangement.known(*id).shown()
        }
    };
    // The usual number is the hotel's to say, and others are not.
    let most = match (sheet.most_picks, traits.picks) {
        (Some(most), _) => most,
        (None, PICKS) => around
            .most_picks
            .map_or(PICKS, |most| i32::try_from(most).unwrap_or(i32::MAX)),
        (None, other) => other,
    };
    packet.write_i32(most);
    for picks in [&sheet.picks, &sheet.second_picks] {
        let ids: Vec<i32> = picks.iter().map(on_the_wire).collect();
        numbers(&mut packet, &ids);
    }
    packet.write_i32(shown.item.definition.sprite);
    packet.write_i32(shown.item.id.shown());
    packet.write_string(&sheet.text)?;
    numbers(&mut packet, &sheet.numbers);
    packet.write_i32(length(sheet.variables.len()));
    for variable in &sheet.variables {
        packet.write_string(variable)?;
    }
    numbers(&mut packet, &sheet.furni_sources);
    numbers(&mut packet, &sheet.user_sources);
    packet.write_i32(traits.code);
    match setup {
        Setup::Effect(_) => packet.write_i32(sheet.delay),
        Setup::Condition(_) => packet.write_i32(quantifier(sheet.quantifier)),
        Setup::Selector(selector) => {
            packet.write_bool(selector.narrows);
            packet.write_bool(selector.inverts);
        }
        Setup::Trigger(_)
        | Setup::Extra(_)
        | Setup::Maker(_)
        | Setup::Reference(_)
        | Setup::Echo(_)
        | Setup::Pointer(_)
        | Setup::Pursuit(_) => {}
    }
    // Whether the form shows everything there is from the start.
    packet.write_bool(false);
    choices(&mut packet, kind);
    if let BoxKind::Condition { is_negated, what } = kind {
        packet.write_u8(traits.quantifier);
        packet.write_bool(is_negated && traits.quantifier != 0 && what.says_opposite());
    }
    appendix(&mut packet, shown, setup, around, arrangement)?;
    numbers(&mut packet, traits.numbers);
    Packet::seal(packet)
}

/// The square of a box, as numbers.
fn square_of(shown: &FloorItem) -> (i32, i32) {
    (shown.position.x.into(), shown.position.y.into())
}

/// What stands on a form, with all that is not the box's to say.
fn filled(
    shown: &FloorItem,
    setup: &Setup,
    is_fresh: bool,
    around: &Around<'_>,
    arrangement: &Arrangement,
) -> Sheet {
    let mut sheet = Sheet::of(setup);
    if let Setup::Extra(Extra::Notice(notice)) = setup {
        sheet = Sheet::of_notice(notice, around.neighbours);
    }
    match setup {
        Setup::Extra(Extra::Leaderboard(Some(board))) => sheet = Sheet::of_leaderboard(board),
        Setup::Extra(Extra::Leaderboard(None)) => {
            sheet.numbers = Leaderboard::usual_numbers(square_of(shown));
        }
        Setup::Extra(Extra::WebApi(keys)) => {
            sheet = Sheet::of_web_keys(keys, around.viewer == shown.item.owner.id);
        }
        _ => {}
    }
    if let Some(text) = table::text(setup, around) {
        sheet.text = text;
    }
    if is_fresh {
        sheet.begin_as(&setup.kind().traits());
    }
    sheet.look_around(setup, around, arrangement);
    sheet
}

/// What the form of a box has at its end: what there is to choose from, or what the box makes.
fn appendix(
    packet: &mut PacketWriter,
    shown: &FloorItem,
    setup: &Setup,
    around: &Around<'_>,
    arrangement: &Arrangement,
) -> Result<(), WriteError> {
    let kind = setup.kind();
    match setup {
        Setup::Maker(maker) if maker.is_named() => {
            let made = Described::made(shown.item.id, maker, around.naming.clone());
            has_made(packet, &Listed::made(made), &around.holders)?;
        }
        Setup::Reference(reference) => {
            shared::choices(packet, reference, around.neighbours)?;
        }
        Setup::Extra(Extra::Leaderboard(_)) => {
            leaderboard::ranked(packet, &around.ranked, square_of(shown))?;
        }
        Setup::Trigger(Trigger::Happens(Happening::ChoosesButton(_))) => {
            happening::buttons(packet, &around.buttons)?;
        }
        Setup::Trigger(Trigger::Happens(Happening::AnswersWindow(answers))) => {
            window::inputs(packet, answers, arrangement)?;
        }
        _ if kind == BoxKind::Effect(EffectKind::Direct(DirectiveKind::Audience)) => {
            directive::speech(packet, around.is_spoken_to);
        }
        Setup::Effect(Effect {
            deed: Deed::Enrol(_),
            ..
        }) => list_guilds(packet, around.guilds)?,
        _ if names_effects(kind) => {
            let nothing = Wardrobe::default();
            let wardrobe = around.wardrobe.unwrap_or(&nothing);
            packet.write_i32(1);
            packet.write_i32(EFFECTS);
            numbers(packet, &wardrobe.in_room(arrangement));
        }
        _ => places(packet, kind, around)?,
    }
    Ok(())
}

/// A box has been set as somebody asked.
///
/// # Errors
///
/// None that can happen: the packet has no body.
pub fn saved() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(SAVED, 0))
}

/// Whoever has put a box down is to ask what it is set to: they are about to set it.
///
/// # Errors
///
/// Never, in practice: it is one number.
pub fn open(id: ItemId) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(OPEN, 4);
    packet.write_i32(id.shown());
    Packet::seal(packet)
}

/// A box has not been set, and why, or nothing if that is not told.
#[must_use]
pub fn refused(why: &Fault) -> Option<Result<Packet, WriteError>> {
    let text = why.text()?;
    let mut packet = PacketWriter::with_capacity(REFUSED, text.len() + 6);
    let written = packet.write_string(&text).and_then(|()| {
        // What is to be put in its place in the text.
        let bound = why.bound();
        packet.write_i32(i32::from(bound.is_some()));
        if let Some((name, most)) = bound {
            packet.write_string(name)?;
            packet.write_string(&most.to_string())?;
        }
        Packet::seal(packet)
    });
    Some(written)
}

/// The sources a box has its furniture from, by the client's numbers.
pub(super) fn furni_sources(setup: &Setup) -> Vec<i32> {
    Sheet::of(setup).furni_sources
}

/// The sources somebody can choose from on the form.
fn choices(packet: &mut PacketWriter, kind: BoxKind) {
    let traits = kind.traits();
    packet.write_i32(length(traits.furni.len()));
    for lot in traits.furni {
        numbers(packet, lot.allowed);
    }
    packet.write_i32(length(traits.people.len()));
    for lot in traits.people {
        numbers(packet, lot.allowed);
    }
    for lots in [traits.furni, traits.people] {
        let usual: Vec<i32> = lots.iter().map(|lot| lot.usual).collect();
        numbers(packet, &usual);
    }
    packet.write_bool(traits.offers_walls);
}

/// Whether the form of a box has the effects on it that people can be had to wear.
const fn names_effects(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Effect(EffectKind::Style(StyleKind::Outfit))
            | BoxKind::Condition {
                what: CheckKind::Person(PersonKind::Dressed),
                ..
            }
    )
}

/// What can be written in a message for something else to be put in its place.
fn places(packet: &mut PacketWriter, kind: BoxKind, around: &Around<'_>) -> Result<(), WriteError> {
    let is_message = matches!(
        kind,
        BoxKind::Effect(
            EffectKind::Say
                | EffectKind::SayOtherwise
                | EffectKind::Message
                | EffectKind::Cue(ActKind::Speak | ActKind::Address)
                | EffectKind::Direct(DirectiveKind::Alert)
                | EffectKind::Treat(TreatKind::Hold)
                | EffectKind::Film(ShotKind::Speak)
                // Nothing is written in this one, but it was made out of the one for messages.
                | EffectKind::Style(StyleKind::Effect)
        )
    );
    if !is_message {
        packet.write_i32(0);
        return Ok(());
    }
    packet.write_i32(1);
    packet.write_i32(PLACES);
    for names in [&around.places, &around.catches] {
        packet.write_i32(length(names.len()));
        for name in names {
            packet.write_string(name)?;
        }
    }
    Ok(())
}

/// The groups that can be chosen for a box.
fn list_guilds(packet: &mut PacketWriter, guilds: &[OwnGuild]) -> Result<(), WriteError> {
    packet.write_i32(1);
    packet.write_i32(GUILDS);
    packet.write_i32(length(guilds.len()));
    for guild in guilds {
        packet.write_i32(guild.id);
        packet.write_string(&guild.name)?;
    }
    Ok(())
}

/// The variable a box makes, and what has it.
fn has_made(
    packet: &mut PacketWriter,
    listed: &Listed<'_>,
    holders: &[(i32, Option<i32>)],
) -> Result<(), WriteError> {
    let part = match listed.holder() {
        Holder::Context => {
            packet.write_i32(0);
            return Ok(());
        }
        Holder::User => NUMBERS_OF_ALL,
        Holder::Furni => NUMBERS_OF_FURNI,
        Holder::Room => NUMBER_OF_THE_ROOM,
    };
    packet.write_i32(1);
    packet.write_i32(part);
    listed.write(packet)?;
    if part == NUMBER_OF_THE_ROOM {
        let number = holders.first().and_then(|&(_, number)| number);
        packet.write_i32(number.unwrap_or_default());
        return Ok(());
    }
    packet.write_i32(length(holders.len()));
    for &(holder, number) in holders {
        packet.write_i32(holder);
        packet.write_i32(number.unwrap_or(NO_NUMBER));
    }
    Ok(())
}

impl Sheet {
    fn of(setup: &Setup) -> Self {
        match setup {
            Setup::Trigger(trigger) => Self::of_trigger(trigger),
            Setup::Effect(effect) => {
                let delay = effect.delay.number();
                let sheet = Self::of_deed(&effect.deed);
                Self {
                    delay,
                    // These say it twice.
                    numbers: match effect.deed {
                        Deed::Dim | Deed::Play(Play::WipeHighScores) => vec![delay],
                        _ => sheet.numbers,
                    },
                    ..sheet
                }
            }
            Setup::Condition(condition) => Self::of_check(&condition.check, condition.is_negated),
            Setup::Extra(extra) => Self::of_extra(extra),
            Setup::Selector(selector) => Self::of_selector(selector),
            Setup::Reference(reference) => Self::of_reference(reference),
            Setup::Echo(echo) => Self::of_echo(echo),
            Setup::Pointer(pointer) => Self::of_pointer(pointer),
            Setup::Pursuit(pursuit) => Self::of_pursuit(pursuit),
            Setup::Maker(maker) => {
                let has_value = i32::from(maker.is_in_numbers());
                let lasts = maker.availability();
                let numbers: &[i32] = match maker.of {
                    Holder::User => &[lasts, has_value],
                    Holder::Furni => &[has_value, lasts],
                    Holder::Room => &[lasts],
                    Holder::Context => &[has_value],
                };
                Self::written(&maker.name).and(numbers)
            }
        }
    }

    fn with(picks: &Picks) -> Self {
        Self {
            picks: picks.items.clone(),
            furni_sources: vec![picks.source.number()],
            ..Self::default()
        }
    }

    /// Of a box that has furniture picked for it, and does not say so by a source.
    fn picking(items: &[ItemId]) -> Self {
        Self {
            picks: items.to_vec(),
            ..Self::default()
        }
    }

    fn and(self, numbers: &[i32]) -> Self {
        Self {
            numbers: numbers.to_vec(),
            ..self
        }
    }

    fn for_all(self, quantifier: Quantifier) -> Self {
        Self { quantifier, ..self }
    }

    fn about(self, users: UserSource) -> Self {
        Self {
            user_sources: vec![users.number()],
            ..self
        }
    }

    fn written(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            ..Self::default()
        }
    }

    fn of_trigger(trigger: &Trigger) -> Self {
        match trigger {
            Trigger::Says(keyword) => Self::of_keyword(keyword),
            Trigger::WalksOn(picks) | Trigger::WalksOff(picks) | Trigger::Clicks(picks) => {
                Self::with(picks)
            }
            // The emulator sends no number at all where this is not ticked, and the client takes that for no.
            Trigger::StepsOn(picks) => Self::with(picks).and(&[1]),
            Trigger::Toggled(watch) | Trigger::Changed(watch) => Self {
                picks: watch.states.iter().map(|&(id, _)| id).collect(),
                furni_sources: vec![watch.source.number()],
                ..Self::default()
            }
            .and(&[watch.only_saved.into()]),
            Trigger::Every(beat, time) | Trigger::At(beat, time) => {
                Self::default().and(&[steps(*beat, *time)])
            }
            Trigger::Enters(name) | Trigger::Leaves(name) => Self::written(name),
            Trigger::Collides | Trigger::Round { .. } | Trigger::Result { .. } => Self::default(),
            Trigger::BotArrives { bots, picks } => Self::of_awaited_bots(bots, Some(picks)),
            Trigger::BotMeets(bots) => Self::of_awaited_bots(bots, None),
            // How many send to it is not for the box to say.
            Trigger::Signalled(listening) => {
                Self::with(&listening.antennas).and(&[listening.channel, 0, MOST_SENDERS])
            }
            Trigger::Varied(watch) => Self::of_varied(watch),
            Trigger::Message(links) => Self::of_links(links),
            Trigger::Frame(intake) => Self::of_intake(intake),
            Trigger::Dealt { by, .. } => Self {
                furni_sources: vec![FurniSource::Picked.number()],
                ..Self::picking(by)
            },
            Trigger::Scored { score, side } => Self::default().and(&[*score, side.number()]),
            Trigger::Ticked { picks, time } => Self::with(picks).and(&time.numbers()),
            Trigger::Acts(action) => Self::of_action(*action),
            Trigger::Happens(happening) => Self::of_happening(happening),
        }
    }

    fn of_keyword(keyword: &Keyword) -> Self {
        let matching = match keyword.matching {
            Matching::Contains => 0,
            Matching::Whole => 1,
            Matching::Anything => 2,
        };
        let ticks = [keyword.by_owner.into(), matching, keyword.is_hidden.into()];
        Self::written(&keyword.key).and(&ticks)
    }

    fn of_note(note: &Note) -> Self {
        Self::written(&note.text)
            .about(note.users)
            .and(&[note.level.number().into()])
    }

    fn of_deed(deed: &Deed) -> Self {
        match deed {
            Deed::Toggle { picks, backwards } => Self::with(picks).and(&[(*backwards).into()]),
            Deed::Shuffle(picks)
            | Deed::Call { picks, .. }
            | Deed::Chase(picks)
            | Deed::Flee(picks) => Self::with(picks),
            Deed::ResetTimers | Deed::Dim => Self::default(),
            Deed::Message(letter) => Self::of_letter(letter),
            Deed::Frame(frame) => Self::of_frame(frame),
            Deed::Cue(cue) => Self::of_cue(cue),
            Deed::Grant(gift) => Self::of_gift(gift),
            Deed::Raffle(raffle) => Self::of_raffle(raffle),
            Deed::Pay(payout) => Self::of_payout(payout),
            Deed::Deal(dealing) => Self::of_dealing(dealing),
            Deed::Rescind(rescission) => {
                Self::with(&rescission.contracts).and(&[rescission.is_any.into()])
            }
            Deed::Play(play) => Self::of_play(play),
            Deed::Supply(supply) => Self::of_supply(supply),
            Deed::Media(media) => Self::of_media(media),
            Deed::Treat(treat) => Self::of_treat(treat),
            Deed::Approach(approach) => Self::of_approach(approach),
            Deed::Progress(progress) => Self::of_progress(progress),
            Deed::Enrol(enrolling) => Self::of_enrolling(enrolling),
            Deed::Look(look) => Self::of_look(look),
            Deed::Tune(tuning) => Self::of_tuning(tuning),
            Deed::Style(style) => Self::of_style(style),
            Deed::Direct(directive) => Self::of_directive(directive),
            Deed::Film(film) => Self::of_film(film),
            Deed::Window(deed) => Self::with(&deed.picks)
                .about(deed.users)
                .and(&[deed.reaches_group.into()]),
            Deed::Say { message, .. } => Self::of_message(message),
            Deed::Note(note) => Self::of_note(note),
            Deed::Teleport {
                picks,
                users,
                is_fast,
            } => Self::with(picks).about(*users).and(&[(*is_fast).into()]),
            Deed::Kick { users, message } | Deed::Bid { users, message, .. } => {
                Self::written(message).about(*users)
            }
            Deed::Restore(snapshot) => Self::of_snapshot(snapshot),
            Deed::Move { .. }
            | Deed::Patrol(_)
            | Deed::Join { .. }
            | Deed::Shift { .. }
            | Deed::Raise { .. }
            | Deed::MoveTogether(_)
            | Deed::StepTogether { .. }
            | Deed::Bring { .. }
            | Deed::PutOn { .. }
            | Deed::Gather { .. } => Self::of_deed_that_moves(deed),
            Deed::Signal { signal, .. } => Self::of_signal(signal),
            Deed::WalkTo {
                picks,
                users,
                is_at_once,
            } => Self::with(picks).about(*users).and(&[(*is_at_once).into()]),
            Deed::Push { users, push } => Self::of_push(*users, *push, &[]),
            Deed::PushFar {
                users,
                push,
                squares,
            } => Self::of_push(*users, *push, &[(*squares).into()]),
            Deed::Freeze { users, freeze } => Self::default()
                .about(*users)
                .and(&[freeze.place(), freeze.ends_elsewhere.into()]),
            Deed::Thaw(users) => Self::default().about(*users),
            Deed::Give { .. } | Deed::Take(_) | Deed::Change { .. } | Deed::Tabulate(_) => {
                Self::of_deed_with_a_variable(deed)
            }
        }
    }

    /// The same of one that has furniture, or people, be somewhere else.
    fn of_deed_that_moves(deed: &Deed) -> Self {
        match deed {
            Deed::Move {
                picks,
                heading,
                turn,
            } => Self::with(picks).and(&[heading.0, turn.0]),
            Deed::Patrol(patrol) => Self::of_patrol(patrol),
            Deed::Join { picks, side, gap } => Self::with(picks).and(&[*side, (*gap).into()]),
            Deed::Shift {
                picks,
                columns,
                rows,
            } => Self::with(picks).and(&[(*columns).into(), (*rows).into()]),
            Deed::Raise { picks, lift } => {
                Self::with(picks).and(&[lift.hundredths.into(), lift.way.number()])
            }
            Deed::MoveTogether(flock) => {
                let picks = &flock.picks;
                Self {
                    furni_sources: vec![picks.source.number(), flock.beside.number()],
                    ..Self::with(picks)
                }
                .about(flock.users)
                .and(&[
                    flock.to_people.into(),
                    flock.columns.into(),
                    flock.rows.into(),
                ])
            }
            Deed::StepTogether { picks, way } => Self::with(picks).and(&[way.rotation().into()]),
            Deed::Bring { picks, users } => Self::with(picks).about(*users),
            Deed::PutOn {
                picks,
                users,
                resume,
            } => Self::with(picks).about(*users).and(&[resume.number()]),
            Deed::Gather { picks, onto } => {
                // The client knows either lot as what was picked for it.
                let onto_source = match onto.source {
                    FurniSource::SecondPicks => FurniSource::Picked,
                    source => source,
                };
                Self {
                    second_picks: onto.items.clone(),
                    furni_sources: vec![picks.source.number(), onto_source.number()],
                    ..Self::with(picks)
                }
            }
            _ => Self::default(),
        }
    }

    fn of_message(message: &Message) -> Self {
        Self::written(&message.text).about(message.users).and(&[
            message.to_everybody.into(),
            message.bubble,
            message.width.map_or(ANY_WIDTH, i32::from),
        ])
    }

    fn of_patrol(patrol: &Patrol) -> Self {
        Self {
            picks: patrol.courses.iter().map(|course| course.id).collect(),
            furni_sources: vec![patrol.source.number()],
            ..Self::default()
        }
        .and(&[
            patrol.start.rotation().into(),
            patrol.detour.number(),
            patrol.hits_people.into(),
        ])
    }

    fn of_push(users: UserSource, push: Push, further: &[i32]) -> Self {
        let way = [push.way(), push.spin_on_the_form()];
        Self::default().about(users).and(&[&way, further].concat())
    }

    fn of_deed_with_a_variable(deed: &Deed) -> Self {
        match deed {
            Deed::Give {
                what,
                number,
                replaces,
            } => {
                let [high, low] = halves(number.number);
                Self {
                    second_picks: Vec::new(),
                    ..Self::of_subjects(what, number, false)
                }
                .and(&[
                    what.holder.on_the_wire(),
                    high,
                    low,
                    (*replaces).into(),
                    number.is_variable.into(),
                    number.what.holder.on_the_wire(),
                    number.is_own.into(),
                ])
            }
            Deed::Take(what) => Self::of_subject(what).and(&[what.holder.on_the_wire()]),
            Deed::Change {
                what,
                operation,
                by,
            } => {
                let [high, low] = halves(by.number);
                Self::of_subjects(what, by, true).and(&[
                    what.holder.on_the_wire(),
                    operation.number(),
                    by.is_variable.into(),
                    high,
                    low,
                    by.what.holder.on_the_wire(),
                    by.is_own.into(),
                ])
            }
            Deed::Tabulate(upkeep) => Self::picking(&upkeep.items).and(&[
                upkeep.table.of.number_on_a_table(),
                upkeep.handling.number(),
                upkeep.table.source,
            ]),
            _ => Self::default(),
        }
    }

    /// A variable, and what has it. What was picked is only shown where that matters.
    fn of_subject(what: &Subject) -> Self {
        Self {
            picks: what.picked().to_vec(),
            furni_sources: vec![what.furni.source.number()],
            user_sources: vec![what.users.number()],
            variables: Variable::list(&[what.named()]),
            ..Self::default()
        }
    }

    /// The same with the variable a number is taken from, which has sources of its own on some forms.
    fn of_subjects(what: &Subject, operand: &Operand, has_sources: bool) -> Self {
        let mut sheet = Self::of_subject(what);
        let other = &operand.what;
        let both = [Some(what), operand.is_variable.then_some(other)];
        sheet.variables = Variable::list(&both.map(|what| what.and_then(Subject::named)));
        if has_sources {
            sheet.furni_sources.push(other.furni.source.number());
            sheet.user_sources.push(other.users.number());
            if operand.is_variable {
                sheet.second_picks = other.picked().to_vec();
            }
        }
        sheet
    }

    fn of_varied(watch: &VariableWatch) -> Self {
        let has = |moment: Moments| i32::from(watch.moments.has(moment));
        let kinds = [Moments::RAISED, Moments::LOWERED, Moments::SAME].map(has);
        let [raised, lowered, same] = kinds;
        let named = watch.variable.as_ref().filter(|_| !watch.is_by_picks);
        Self {
            picks: watch.items.clone(),
            variables: Variable::list(&[named.map(|name| (watch.holder, name))]),
            ..Self::default()
        }
        .and(&[
            has(Moments::GOT),
            has(Moments::SET),
            has(Moments::LOST),
            raised + 2 * lowered + 4 * same,
            watch.origins.on_the_wire(),
            watch.is_by_picks.into(),
        ])
    }

    fn of_age(age: &Age) -> Self {
        let [high, low] = halves(age.time.number);
        Self::of_subjects(&age.what, &age.time, false)
            .for_all(age.quantifier)
            .and(&[
                age.what.holder.on_the_wire(),
                if age.is_older { 2 } else { 0 },
                age.is_since_change.into(),
                high,
                low,
                age.unit.number(),
                age.time.is_variable.into(),
                age.time.what.holder.on_the_wire(),
            ])
    }

    fn of_signal(signal: &Signal) -> Self {
        let Signal {
            antennas,
            furni,
            users,
            for_each_piece,
            for_each_person,
            channel,
        } = signal;
        Self {
            second_picks: furni.items.clone(),
            furni_sources: vec![antennas.source.number(), furni.source.number()],
            ..Self::with(antennas)
        }
        .about(*users)
        .and(&[
            (*for_each_piece).into(),
            (*for_each_person).into(),
            *channel,
        ])
    }

    fn of_snapshot(snapshot: &Snapshot) -> Self {
        let Aspects {
            state,
            rotation,
            position,
            altitude,
        } = snapshot.aspects;
        Self {
            picks: snapshot.looks.iter().map(|looks| looks.id).collect(),
            furni_sources: vec![snapshot.source.number()],
            ..Self::default()
        }
        .and(&[state, rotation, position, altitude].map(i32::from))
    }

    /// Puts what is usual on a form nobody has filled in yet.
    fn begin_as(&mut self, usual: &Traits) {
        if !usual.numbers.is_empty() {
            self.numbers = usual.numbers.to_vec();
        }
        if !usual.furni.is_empty() {
            self.furni_sources = usual.furni.iter().map(|lot| lot.usual).collect();
        }
        if !usual.people.is_empty() {
            self.user_sources = usual.people.iter().map(|lot| lot.usual).collect();
        }
    }

    fn of_check(check: &Check, is_negated: bool) -> Self {
        match check {
            Check::Survey(survey) => Self::of_survey(survey),
            Check::Wealth {
                has,
                users,
                quantifier,
            } => Self::of_wealth(has, *users).for_all(*quantifier),
            Check::Stock(stock) => Self::of_stock(stock),
            Check::Game(check) => Self::of_game_check(check),
            Check::Timing(timing) => Self::of_timing(timing),
            Check::Place(check) => Self::of_place(check),
            Check::Person(check) => Self::of_person(check),
            Check::Filmed { users, quantifier } => {
                Self::default().about(*users).for_all(*quantifier)
            }
            Check::Windows(check) => Self::with(&check.picks)
                .about(check.users)
                .for_all(check.quantifier)
                .and(&[check.by_group.into()]),
            Check::Stored(stored) => Self::of_stored(stored),
            Check::Has {
                what, quantifier, ..
            } => Self::of_subject(what)
                .for_all(*quantifier)
                .and(&[what.holder.on_the_wire()]),
            Check::Compares {
                what,
                order,
                with,
                quantifier,
            } => {
                let [high, low] = halves(with.number);
                Self::of_subjects(what, with, true)
                    .for_all(*quantifier)
                    .and(&[
                        what.holder.on_the_wire(),
                        order.on_the_wire(),
                        with.is_variable.into(),
                        high,
                        low,
                        with.what.holder.on_the_wire(),
                        with.is_own.into(),
                    ])
            }
            Check::Aged(age) => Self::of_age(age),
            Check::Matches(snapshot) => Self::of_snapshot(snapshot).for_all(snapshot.quantifier),
            Check::Stands {
                picks,
                users,
                quantifier,
            } => Self::with(picks).about(*users).for_all(*quantifier),
            Check::Occupied { picks, quantifier } => {
                let is_ticked = (*quantifier == Quantifier::All) != is_negated;
                Self::with(picks).and(&[is_ticked.into()])
            }
            Check::Covered { picks, quantifier } => {
                Self::with(picks).and(&[(*quantifier == Quantifier::All).into()])
            }
            Check::MovesFit => Self::default(),
            Check::Before(time) | Check::After(time) => {
                let time = i32::try_from(*time).unwrap_or(i32::MAX);
                Self::default().and(&[time.saturating_add(1)])
            }
            Check::Crowd { least, most, users } => Self::default()
                .about(*users)
                .and(&[(*least).into(), (*most).into()]),
            Check::Alike {
                picks,
                others,
                quantifier,
            } => Self {
                second_picks: others.items.clone(),
                furni_sources: vec![picks.source.number(), others.source.number()],
                ..Self::with(picks)
            }
            .for_all(*quantifier),
            Check::Count {
                comparison,
                quantity,
                of,
                items,
            } => {
                let counted = match of {
                    Source::People(users) => Self::default().about(*users),
                    Source::Furni(source) => {
                        let is_shown = *source == FurniSource::Picked;
                        Self::with(&Picks {
                            source: *source,
                            items: items.iter().copied().filter(|_| is_shown).collect(),
                        })
                    }
                };
                counted.and(&[0, i32::from(*quantity), comparison.number()])
            }
            Check::People {
                are,
                users,
                quantifier,
            } => Self::of_being(*are).about(*users).for_all(*quantifier),
        }
    }

    /// Of a box that asks what people are.
    fn of_being(are: Being) -> Self {
        let number = match are {
            Being::Frozen(number) | Being::Wearing(number) | Being::Holding(number) => {
                number.into()
            }
            Being::Facing(ways) => ways.into(),
        };
        Self::default().and(&[number])
    }

    fn of_survey(survey: &Survey) -> Self {
        /// What there once was a choice of, and is no more.
        const UNUSED: i32 = 2;
        Self::picking(&survey.items)
            .for_all(survey.quantifier)
            .and(&[
                survey.table.of.number_on_a_table(),
                survey.table.source,
                survey.is_about_state.into(),
                survey.is_about_one.into(),
                survey.is_any_enough.into(),
                survey.share.number(),
                UNUSED,
                survey.state.number(),
                survey.order.number(),
            ])
    }

    fn of_selector(selector: &Selector) -> Self {
        let raw = |items: &[ItemId]| {
            Self::with(&Picks {
                source: FurniSource::Picked,
                items: items.to_vec(),
            })
        };
        match &selector.seeks {
            Sought::FurniIn(area) | Sought::PeopleIn(area) => {
                Self::default().and(&[area.x, area.y, area.width, area.height])
            }
            Sought::FurniNear(near) | Sought::PeopleNear(near) => Self::of_surroundings(near),
            Sought::Alike { picks, same_state } => Self::with(picks).and(&[i32::from(*same_state)]),
            Sought::High {
                comparison,
                hundredths,
            } => Self::default().and(&[i32::from(*hundredths), comparison.number()]),
            Sought::OnFurni { relation, picks } => Self::with(picks).and(&[relation.number()]),
            Sought::PeopleOnFurni(picks) => Self::with(picks),
            Sought::These(items) => raw(items),
            Sought::FurniSignalled | Sought::PeopleSignalled => Self::default(),
            Sought::Sorts(sorts) => Self::default().and(&[sorts.number()]),
            Sought::Players(team) => Self::default().and(&[team.map_or(0, i32::from)]),
            Sought::Doing(action) => Self::of_action(*action),
            Sought::Named(names) => Self::written(names),
            Sought::Holding(thing) => Self::default().and(&[*thing]),
            Sought::Members { is_other, group } => {
                let group = Some(group).filter(|&&group| *is_other && group > 0);
                Self::written(&group.map(ToString::to_string).unwrap_or_default())
            }
            Sought::Elsewhere {
                by_all,
                count,
                items,
            } => raw(items).and(&[i32::from(*by_all), i32::from(*count)]),
            Sought::Having(having) => {
                let with = &having.with;
                let mode = match (having.by_number, with.is_variable) {
                    (false, _) => 0,
                    (true, false) => 1,
                    (true, true) => 2,
                };
                let [high, low] = halves(with.number);
                Self::of_choice((having.of, having.variable.as_ref()), with, mode == 2).and(&[
                    having.order.on_the_wire(),
                    mode,
                    high,
                    low,
                    with.what.holder.on_the_wire(),
                    with.is_own.into(),
                ])
            }
        }
    }

    /// Of a box that chooses among what has a variable, which goes by what another is if that `is_used`.
    fn of_choice((of, variable): (Holder, Option<&Variable>), by: &Operand, is_used: bool) -> Self {
        let other = by.what.named().filter(|_| is_used);
        let is_picked =
            by.what.holder == Holder::Furni && by.what.furni.source == FurniSource::SecondPicks;
        Self {
            picks: if is_used && is_picked {
                by.what.furni.items.clone()
            } else {
                Vec::new()
            },
            furni_sources: vec![by.what.furni.source.number()],
            variables: Variable::list(&[variable.map(|variable| (of, variable)), other]),
            ..Self::default()
        }
        .about(by.what.users)
    }

    fn of_surroundings(near: &Surroundings) -> Self {
        let mut numbers = vec![0, near.root.0, near.root.1];
        numbers.extend(near.drawing());
        let (furni, users) = match near.around {
            Source::People(users) => {
                numbers.splice(..1, [1]);
                (FurniSource::Trigger, users)
            }
            Source::Furni(source) => (source, UserSource::Trigger),
        };
        let is_picked = furni == FurniSource::Picked;
        Self {
            most_picks: is_picked.then_some(PICKS),
            numbers,
            ..Self::with(&Picks {
                source: furni,
                items: near.items.iter().copied().filter(|_| is_picked).collect(),
            })
        }
        .about(users)
    }

    fn of_physics(physics: Physics) -> Self {
        let Physics {
            keeps_height,
            through_furni,
            through_people,
            stopped_by,
        } = physics;
        Self {
            furni_sources: vec![through_furni.reach.number(), stopped_by.reach.number()],
            user_sources: vec![through_people.reach.number()],
            ..Self::default()
        }
        .and(&[
            keeps_height.into(),
            through_furni.is_ticked.into(),
            through_people.is_ticked.into(),
            stopped_by.is_ticked.into(),
        ])
    }

    /// The numbers for how many conditions have to be met. The client has one choice for the three that go with a number.
    fn of_tally(tally: super::setup::Tally, value: u16) -> [i32; 3] {
        let (choice, of_three) = match tally.number() {
            number @ 0..4 => (number, 0),
            number => (-1, number - 4),
        };
        [choice, of_three, i32::from(value)]
    }

    /// Puts in what the box does not know by itself.
    fn look_around(&mut self, setup: &Setup, around: &Around<'_>, arrangement: &Arrangement) {
        match setup {
            // It remembers what is gone.
            Setup::Trigger(Trigger::Dealt { .. }) => {
                self.picks.retain(|id| arrangement.item(*id).is_some());
            }
            Setup::Trigger(Trigger::Signalled(_)) => {
                if let Some(number) = self.numbers.get_mut(1) {
                    *number = length(around.senders);
                }
            }
            _ => {}
        }
    }

    fn of_ranking(ranking: &Ranking) -> Self {
        let amount = &ranking.amount;
        let variable = ranking.variable.as_ref();
        Self::of_choice((ranking.of, variable), amount, amount.is_variable).and(&[
            amount.number,
            ranking.rank.number(),
            amount.is_variable.into(),
            amount.what.holder.on_the_wire(),
        ])
    }

    fn of_extra(extra: &Extra) -> Self {
        match extra {
            Extra::Random { pick, skip } => {
                Self::default().and(&[i32::from(*skip), i32::from(*pick)])
            }
            // Clients do not know that a label is a box.
            Extra::Unseen | Extra::InOrder | Extra::Still | Extra::Label(_) => Self::default(),
            Extra::Pace(time) => Self::default().and(&[i32::from(*time)]),
            Extra::Carry { by_square, users } => {
                let users = users.number();
                Self {
                    user_sources: vec![users],
                    ..Self::default()
                }
                .and(&[(*by_square).into(), users])
            }
            Extra::Physics(physics) => Self::of_physics(*physics),
            Extra::Curve(curve) => {
                let variable = curve.variable.as_ref().filter(|_| curve.is_variable);
                Self {
                    variables: Variable::list(&[variable.map(|named| (curve.holder, named))]),
                    ..Self::with(&curve.furni)
                }
                .about(curve.users)
                .and(&[
                    curve.is_variable.into(),
                    curve.strength.into(),
                    curve.holder.on_the_wire(),
                    curve.shape.number(),
                    curve.intensity.into(),
                ])
            }
            Extra::Throw(throw) => Self {
                picks: throw.items.clone(),
                variables: Variable::list(&throw.variables()),
                ..Self::default()
            }
            .and(throw.numbers()),
            Extra::Filter(filter) => {
                let Filter {
                    amount,
                    variable,
                    holder,
                    is_random,
                    ..
                } = *filter;
                let named = variable.map(Variable::Made);
                Self {
                    variables: Variable::list(&[named.as_ref().map(|named| (holder, named))]),
                    ..Self::default()
                }
                .and(&[
                    amount.into(),
                    variable.is_some().into(),
                    holder.on_the_wire(),
                    is_random.into(),
                ])
            }
            Extra::Rank(ranking) => Self::of_ranking(ranking),
            Extra::Insert(insert) => Self::of_insert(insert),
            Extra::Stocktaking(stocktaking) => Self::of_stocktaking(stocktaking),
            Extra::Contract(contract) => Self::of_contract(contract),
            Extra::Catch(catcher) => Self::of_catcher(catcher),
            Extra::Bookmark(mark) => Self::picking(&mark.items).and(&[
                mark.table.of.number_on_a_table(),
                mark.table.source,
                mark.is_search.into(),
                mark.which.number(),
                mark.is_any_enough.into(),
            ]),
            Extra::OrEval {
                tally,
                value,
                picks,
            } => Self::with(picks).and(&Self::of_tally(*tally, *value)),
            Extra::Limit { times, window } => {
                let steps = i32::try_from(window.div_euclid(500)).unwrap_or(i32::MAX);
                Self::default().and(&[i32::from(*times), steps])
            }
            other => Self::of_trimming(other),
        }
    }

    /// The same of those that lie with variables and Links, and of those that say nothing on their forms.
    fn of_trimming(extra: &Extra) -> Self {
        match extra {
            Extra::Speaker(speaker) => Self::of_speaker(speaker),
            // What there is to choose from is not the box's to say.
            Extra::Notice(notice) => Self::of_notice(notice, &[]),
            Extra::Share(ticks) | Extra::Import(ticks) => Self::of_ticks(*ticks),
            Extra::Gauge(gauge) => Self::of_gauge(gauge),
            Extra::Button(button) => Self::of_button(button),
            Extra::Achievements(names) => Self::written(&names.join("\n")),
            Extra::Captions(captions) => Self::of_captions(captions),
            Extra::Levels(levels) => Self::of_levels(levels),
            Extra::Calendar(calendar) => Self::of_calendar(*calendar),
            _ => Self::default(),
        }
    }
}

/// A time in the steps it is set in.
fn steps(beat: Beat, time: u32) -> i32 {
    i32::try_from(time.div_euclid(beat.step())).unwrap_or(i32::MAX)
}

/// A number in two halves, as the client has it where it could be a longer one.
const fn halves(number: i32) -> [i32; 2] {
    [if number < 0 { -1 } else { 0 }, number]
}

const fn quantifier(quantifier: Quantifier) -> i32 {
    match quantifier {
        Quantifier::All => 0,
        Quantifier::Any => 1,
    }
}

fn numbers(packet: &mut PacketWriter, numbers: &[i32]) {
    packet.write_i32(length(numbers.len()));
    for &number in numbers {
        packet.write_i32(number);
    }
}

fn length(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
