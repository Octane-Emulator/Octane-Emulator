//! What the rooms write down.
//!
//! What stands in a room is the room's own. It says what has become of it by its [`Ledger`], which
//! is where the hotel hears of anything that the database is to know.

use std::sync::mpsc::Sender;

use octane_game::room::bot::BotEntry;
use octane_game::room::pet::PetEntry;
use octane_game::{End, Entry, Item, Ledger, Lodged, Provision};

use super::chests::keep_chest;
use super::commons::Written;
use super::entrance::key;
use super::{Hotel, Message, Moment};
use crate::furniture::window;
use crate::store::{ALONE, Change, Desk};
use crate::wired::stored;

/// The key at the desk for everything that goes from hand to hand and from room to room. It is one
/// for all of it: whoever looks something up next has to find it where it was last put. Nothing else waits for it.
pub(super) const MOVABLES: u64 = ALONE;

/// Passes on to the hotel what a room writes down.
///
/// The room has them to its end. So the hotel hears that it is gone when they are dropped, however that comes about.
#[derive(Debug)]
pub(super) struct Books {
    room: i32,
    /// Which opening of any room it is.
    number: u64,
    hotel: Sender<Message>,
}

impl Books {
    pub(super) const fn new((room, number): (i32, u64), hotel: Sender<Message>) -> Self {
        Self {
            room,
            number,
            hotel,
        }
    }
}

impl Drop for Books {
    fn drop(&mut self) {
        let (room, number) = (self.room, self.number);
        // Nobody is left to hear it when the hotel has closed.
        drop(self.hotel.send(Message::RoomGone { room, number }));
    }
}

impl Ledger for Books {
    fn enter(&self, entry: Entry) {
        let room = self.room;
        // The hotel closes after its rooms, and hears them out.
        drop(self.hotel.send(Message::Entered { room, entry }));
    }
}

impl Hotel {
    /// A room has written something down.
    #[expect(
        clippy::too_many_lines,
        reason = "it is a list of what a room can enter, with a line or two for each"
    )]
    pub(super) fn entered(&mut self, room: i32, entry: Entry, now: Moment) {
        // Everything in a room that is deleted is about to go back to its owners, or has done so.
        if self.deleted.contains(&room) && !self.is_open(room) {
            return;
        }
        write_down(&self.desk, &mut self.commons.written, room, &entry);
        match entry {
            Entry::Bot(entry) => self.bot_entered(room, entry),
            Entry::Pet(entry) => self.pet_entered(room, entry, now),
            Entry::Met(by, other) => self.met(by, other, now),
            Entry::Awake(number, users) => self.are_awake(number, &users),
            Entry::Boarded(visit, item) => self.boarded(visit, item, now),
            Entry::Hopped(visit, item, kind) => self.hopped(visit, item, kind, now),
            Entry::TouchedPole(visit) => self.explain_pole(visit),
            Entry::Called(visit, text, beasts) => {
                self.name_people(room, visit, &text, &beasts, now);
            }
            Entry::Dressed(visit, outfit) => self.dressed(visit, outfit, now),
            Entry::Tagged(user, tags) => self.tagged(user, tags),
            Entry::Muted(visit, until) => self.muted_by_box(room, visit, until),
            Entry::Commanded { who, by, line } => self.carry_out_for_box(&who, by, &line, now),
            Entry::Feat(feat) => self.did(&feat),
            Entry::Strove(user, goal) => self.strive(user, goal, now),
            Entry::PromiseAsked(visit, item, name, wish) => {
                self.promise_asked(room, (visit, item, name), wish, now);
            }
            Entry::Skated(user, name, seconds) => self.skated_for(user, name, seconds),
            Entry::Rode(visit, is_on) => {
                let id = self.visits.get(&visit).map(|visit| visit.id);
                let stay = id.and_then(|id| self.guest_mut(id)?.stay_mut());
                if let Some(stay) = stay.filter(|stay| stay.visit == visit) {
                    stay.rides = is_on;
                }
            }
            Entry::Kitted(visit, outfit) => self.kitted(visit, outfit, now),
            Entry::CameraOff(_) | Entry::Toned(_) | Entry::RollerSpeed(_) => {
                self.runs_otherwise(room, &entry);
            }
            Entry::KickWars(is_on) => self.kick_wars(room, is_on, now),
            Entry::Objected(visit, why) => self.objected(visit, &why, now),
            Entry::RanOut(item, owner) => self.ran_out(item, owner, now),
            Entry::RentAsked(visit, item, article, is_for_good) => {
                self.rent_asked(visit, room, (item, article), is_for_good, now);
            }
            Entry::AtAltar(visit, altar, craft) => self.at_altar(visit, altar, *craft),
            Entry::SpaceAsked(visit, space) => self.space_asked(visit, space, now),
            Entry::SpaceWanted(visit, space) => self.space_wanted(visit, room, space, now),
            Entry::Vacated(item, tenant) => self.vacated(item, tenant),
            Entry::Unlocked(pair) => self.unlocked(room, pair),
            Entry::WayOut(visit, room) => self.way_out(visit, room, now),
            Entry::Endowed(visit, endowment) => self.endow(visit, endowment, now),
            Entry::Broken(broken) => self.broken(room, broken),
            Entry::UsedUp(_, End::Reward, item) => self.open_reward_box(room, &item),
            Entry::UsedUp(_, End::Plant(_), item) => self.plant(room, &item, now),
            Entry::UsedUp(_, End::Emeralds, item) => self.redeem_emeralds(room, &item),
            Entry::Respects(by, whom) => self.respects(room, by, whom, now),
            Entry::Redrawn(visit, drawn) => self.redrawn(room, visit, drawn),
            Entry::Hindered(visit, why) => self.hindered(visit, why),
            Entry::Sought(visit, item) => self.find_treasure(visit, item, now),
            Entry::LookedInto(findings) => self.describe_furniture(&findings),
            Entry::Identified(visit, unit, user, look) => self.tell_worn(visit, unit, user, look),
            Entry::UsedUp(_, End::Prize, item) => self.open_box(room, &item, now),
            Entry::UsedUp(visit, End::Clothes, item) => self.redeem_clothing(visit, &item),
            Entry::UsedUp(visit, End::Parcel(naming), item) => {
                self.open_parcel(visit, *naming, &item, now);
            }
            Entry::Departed(visit) => self.departed(visit, now),
            Entry::Plays(visit, plays) => {
                if let Some(visit) = self.visits.get_mut(&visit) {
                    visit.plays = plays;
                }
            }
            Entry::Fetched(visit, lodged) => {
                if let Some(visit) = self.visits.get_mut(&visit) {
                    let fetching = match lodged {
                        Lodged::Pet => &mut visit.fetching.pets,
                        Lodged::Bot => &mut visit.fetching.bots,
                    };
                    *fetching = fetching.saturating_sub(1);
                }
            }
            Entry::Gagged(visit, is_gagged) => self.gagged(visit, is_gagged),
            Entry::WiredStopped(minutes) => self.wired_stopped(room, minutes),
            Entry::JukeboxIn(jukebox) => self.find_discs(room, jukebox, now),
            Entry::DiscIn(visit, _, disc) => self.disc_in(room, visit, disc),
            Entry::DiscOut(_, disc) => self.disc_out(room, *disc),
            Entry::Placed(_, record) if record.id.is_on_loan() => {
                self.loan_placed(room, record.owner, now);
            }
            Entry::Refused(_, item) if item.is_on_loan() => self.forget_loan(item.get()),
            Entry::Discarded(item) if item.is_on_loan() => self.loan_over(room, item, now),
            Entry::Placed(visit, record) => {
                let held = self.guest_called(record.owner);
                let held = held.and_then(|guest| guest.furniture.get(record.id));
                let article = held.map(|item| item.definition.id);
                self.furniture_entered(Entry::Placed(visit, record));
                self.disc_moved(room, article);
            }
            Entry::PickedUp(visit, item) => {
                let article = item.definition.id;
                self.furniture_entered(Entry::PickedUp(visit, item));
                self.disc_moved(room, Some(article));
            }
            Entry::Relinked(visit, one, other) => self.relink(visit, one, other),
            Entry::Rights(user, has_rights) => self.rights_entered(room, user, has_rights),
            Entry::Sent(shipment) => self.send_on(room, &shipment),
            Entry::Declared(offer, needs) => self.declared(room, &offer, &needs, now),
            Entry::Shared(news) => self.share(room, news),
            Entry::FacesAsked(users) => self.faces_asked(room, users),
            Entry::Consulted(visit, item, form) => self.consult(room, (visit, item, form), now),
            Entry::Provided(provision) => self.provide(room, provision, now),
            Entry::Granted(visit, boon) => self.endow_from_box(visit, boon),
            Entry::PrizesChanged(item) => self.handouts.void(item),
            Entry::Chest(visit, call) => self.chest_called(room, visit, *call, now),
            Entry::ChestGave(visit, gift) => self.chest_gave(room, visit, *gift, now),
            Entry::Proposed(visit, invitation) => self.proposed(room, visit, invitation, now),
            Entry::ChestsAsked(visit, question, insight) => {
                self.chests_asked(room, visit, question, insight, now);
            }
            Entry::Raffled(visit, item, raffle) => self.raffled(visit, item, *raffle, now),
            Entry::Advanced(_)
            | Entry::Pursued(..)
            | Entry::Enrolled(..)
            | Entry::GuildsAsked(..)
            | Entry::Wished(..)
            | Entry::Withdrawn(..)
            | Entry::DrawnUp(..)
            | Entry::MaterialAsked(..)
            | Entry::Built(..) => self.asked_by_wired(room, entry, now),
            entry => self.furniture_entered(entry),
        }
    }

    /// Something holds for a room from now on that the hotel goes by as well.
    fn runs_otherwise(&mut self, room: i32, entry: &Entry) {
        let Some(open) = self.open.get_mut(&room) else {
            return;
        };
        match *entry {
            Entry::CameraOff(is_off) => open.forbids_photos = is_off,
            Entry::Toned(colour) => open.background = colour,
            Entry::RollerSpeed(speed) => open.record.roller_speed = speed,
            _ => {}
        }
    }
}

/// Has the database take down what a room has written.
#[expect(
    clippy::too_many_lines,
    reason = "it is a list of what a room writes down, with what is done for each"
)]
pub(super) fn write_down(desk: &Desk, written: &mut Written, room: i32, entry: &Entry) {
    match entry {
        Entry::Placed(_, record) | Entry::Changed(record) => {
            let change = Change::Furniture(room, record.clone());
            desk.note_change(MOVABLES, "where furniture is", change);
        }
        Entry::PickedUp(_, item) | Entry::Provided(Provision::Return(item)) => {
            put_away(desk, vec![Item::clone(item)]);
        }
        Entry::Cleared(items) => put_away(desk, items.clone()),
        &Entry::Exchanged(item, article) => {
            desk.note(MOVABLES, "what furniture is", move |store| {
                store.change_colour(room, item, article)
            });
        }
        &Entry::Discarded(item) => {
            desk.note(MOVABLES, "what is torn off a wall", move |store| {
                store.discard(item)
            });
        }
        Entry::Wired(item, setup) => {
            let (item, setup) = (*item, stored::write(setup));
            desk.note(MOVABLES, "what a box is set to", move |store| {
                store.wire(item, &setup)
            });
        }
        Entry::WindowSet(item, window) => {
            let (item, window) = (*item, window::write(window));
            desk.note(MOVABLES, "what is in a window", move |store| {
                store.wire(item, &window)
            });
        }
        Entry::Variable(entry) => {
            let change = Change::Variable(room, entry.clone());
            desk.note_change(MOVABLES, "what a variable is", change);
        }
        Entry::Shared(news) => {
            if let Some(entry) = written.entry(news) {
                let change = Change::Variable(news.of.room, entry);
                desk.note_change(MOVABLES, "what a variable is", change);
            }
        }
        Entry::Scored(results) => {
            let results = results.clone();
            desk.note(MOVABLES, "what people have scored", move |store| {
                store.keep_scores(room, &results)
            });
        }
        Entry::Tagged(user, tags) => {
            let (user, tags) = (*user, tags.clone());
            desk.note(key(user), "what tags they have", move |store| {
                store.keep_tags(user, &tags)
            });
        }
        Entry::HighScores(board, marking) => {
            let (board, marking) = (*board, marking.clone());
            desk.note(MOVABLES, "what is on a board", move |store| {
                store.mark_scores(board, &marking)
            });
        }
        // The command for it writes it down by the same key.
        &Entry::RollerSpeed(speed) => {
            desk.note(key(room), "how fast rollers go in a room", move |store| {
                store.set_roller_speed(room, speed)
            });
        }
        &Entry::Grown(plant, is) => {
            desk.note(MOVABLES, "how far a plant is", move |store| {
                store.keep_plant(plant, is)
            });
        }
        Entry::DiscIn(..) | Entry::DiscOut(..) | Entry::JukeboxOut | Entry::Played(_) => {
            write_down_music(desk, room, entry);
        }
        Entry::Lit(lights) => {
            let lights = lights.clone();
            desk.note(MOVABLES, "how a room is lit", move |store| {
                store.light(room, &lights)
            });
        }
        &Entry::PrizesChanged(item) => {
            desk.note(MOVABLES, "who has won what", move |store| {
                store.forget_prizes(item)
            });
        }
        Entry::ChestSet(chest) => keep_chest(desk, chest),
        Entry::Bot(entry) => write_down_bot(desk, room, entry),
        Entry::Pet(entry) => write_down_pet(desk, room, entry),
        // Who may do what in a room is for the hotel to see to, and where something goes.
        Entry::Rights(..)
        | Entry::Muted(..)
        | Entry::Gagged(..)
        | Entry::Commanded { .. }
        | Entry::Sent(_)
        | Entry::Wished(..)
        | Entry::Declared(..)
        | Entry::Consulted(..)
        | Entry::DrawnUp(..)
        | Entry::MaterialAsked(..)
        | Entry::Built(..)
        | Entry::FacesAsked(_)
        | Entry::Provided(_)
        | Entry::Granted(..)
        | Entry::Proposed(..)
        | Entry::Withdrawn(..)
        | Entry::Raffled(..)
        | Entry::Advanced(_)
        | Entry::Pursued(..)
        | Entry::Enrolled(..)
        | Entry::GuildsAsked(..)
        | Entry::Chest(..)
        | Entry::ChestGave(..)
        | Entry::ChestsAsked(..)
        // Whoever has given something up is paid for it at the same time as it is taken from them,
        // and what is in a gift goes to somebody when its box goes.
        | Entry::Refused(..)
        | Entry::GivenUp(..)
        | Entry::RentAsked(..)
        | Entry::RanOut(..)
        | Entry::Dressed(..)
        | Entry::Kitted(..)
        | Entry::Objected(..)
        | Entry::KickWars(_)
        | Entry::CameraOff(_)
        | Entry::Toned(_)
        | Entry::Feat(_)
        | Entry::Strove(..)
        | Entry::PromiseAsked(..)
        | Entry::Skated(..)
        | Entry::Rode(..)
        | Entry::Unwrapped(..)
        | Entry::Broken(_)
        | Entry::Endowed(..)
        | Entry::WayOut(..)
        | Entry::Unlocked(..)
        | Entry::AtAltar(..)
        | Entry::SpaceAsked(..)
        | Entry::SpaceWanted(..)
        | Entry::Vacated(..)
        | Entry::JukeboxIn(_)
        | Entry::UsedUp(..)
        | Entry::Awake(..)
        | Entry::Identified(..)
        | Entry::LookedInto(_)
        | Entry::Sought(..)
        | Entry::Respects(..)
        | Entry::Redrawn(..)
        | Entry::Hindered(..)
        // It is answered once it is written down.
        | Entry::Boarded(..)
        | Entry::Hopped(..)
        | Entry::TouchedPole(_)
        | Entry::Called(..)
        | Entry::Departed(_)
        | Entry::Plays(..)
        | Entry::Fetched(..)
        | Entry::WiredStopped(_)
        | Entry::Relinked(..)
        | Entry::Met(..) => {}
    }
}

/// Has it taken down that things are with whom they belong to.
pub(super) fn put_away(desk: &Desk, items: Vec<Item>) {
    desk.note(MOVABLES, "whose furniture is", move |store| {
        store.put_all_away(items).1
    });
}

/// The same for a bot.
fn write_down_bot(desk: &Desk, room: i32, entry: &BotEntry) {
    match entry {
        BotEntry::MovedIn(_, lodger) | BotEntry::Changed(lodger) => {
            let lodger = lodger.clone();
            desk.note(MOVABLES, "where a bot is", move |store| {
                store.put_bot(room, &lodger)
            });
        }
        BotEntry::MovedOut(bot) => {
            let bot = bot.clone();
            desk.note(MOVABLES, "whose a bot is", move |store| {
                store.put_bot_away(&bot)
            });
        }
        BotEntry::Refused(..) | BotEntry::Kept(_) | BotEntry::OwnerIsHere(_) => {}
    }
}

/// The same for a pet.
fn write_down_pet(desk: &Desk, room: i32, entry: &PetEntry) {
    match entry {
        PetEntry::MovedIn(_, lodging) | PetEntry::Changed(lodging) | PetEntry::Grew(lodging) => {
            let lodging = lodging.clone();
            desk.note(MOVABLES, "where a pet is", move |store| {
                store.put_pet(room, &lodging)
            });
        }
        PetEntry::MovedOut(pet) => {
            let pet = pet.clone();
            desk.note(MOVABLES, "whose a pet is", move |store| {
                store.put_pet_away(&pet)
            });
        }
        PetEntry::Refused(..)
        | PetEntry::Kept(_)
        | PetEntry::Reached(..)
        | PetEntry::WornOut(..)
        | PetEntry::SaddleOff(..)
        | PetEntry::Planted(..)
        | PetEntry::Composted(..)
        | PetEntry::Sown(_)
        | PetEntry::Bred(_) => {}
    }
}

/// The same for its jukebox.
fn write_down_music(desk: &Desk, room: i32, entry: &Entry) {
    match entry {
        &Entry::DiscIn(_, jukebox, disc) => {
            desk.note(MOVABLES, "a disc in a jukebox", move |store| {
                store.put_disc(jukebox, disc)
            });
        }
        Entry::DiscOut(jukebox, disc) => {
            let (jukebox, disc) = (*jukebox, disc.id);
            desk.note(MOVABLES, "a disc out of a jukebox", move |store| {
                store.take_disc(jukebox, disc)
            });
        }
        Entry::JukeboxOut => {
            desk.note(MOVABLES, "that a room has no jukebox", move |store| {
                store.set_jukebox(room, None)
            });
        }
        &Entry::Played(playing) => {
            desk.note(MOVABLES, "what a jukebox plays", move |store| {
                store.keep_song(room, playing)
            });
        }
        _ => {}
    }
}
