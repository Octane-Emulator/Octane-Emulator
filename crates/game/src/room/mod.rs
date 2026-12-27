//! A room with people in it, running.
//!
//! [`Room`] puts the floor, the units and the rules together and is what the runtime cycles. It is
//! driven by [`Command`]s from outside and by its own clock, and answers by sending packets to the
//! [`Client`]s of the people in it. It never waits, locks or reads the time.
//!
//! # One cycle
//!
//! 1. Whoever stepped onto the door in the last cycle leaves. That is the half second the client
//!    needs to draw the step.
//! 2. What [wired](crate::furniture::wired) has waited with happens, and it goes off where it has waited
//!    for a time.
//! 3. Everybody is taken in turn, in the order they came in, and the [bots](bot) and [pets](pet)
//!    after them: they grow idle, which bots and pets do not, and take a step. The others move out of
//!    the way or into it as it happens, so somebody may step where the one before them has just left.
//!    Wired goes off for whoever has walked onto something or off it.
//! 4. Whoever has been idle for too long leaves, and whoever was told to and has not found the door.
//! 5. Everybody hears, in one packet, of all who moved.
//!
//! The order in the third step is where this is stricter than the reference implementation, which
//! goes by a hash map's.
//!
//! # What a room does not decide
//!
//! Who may come in, and what may be said. Passwords, bans, full rooms and doorbells are settled before
//! [`Command::Enter`] is sent, and mutes, floods and the hotel's own filter before [`Command::Say`].

pub mod bot;
pub mod chat;
pub mod idle;
pub mod packet;
pub mod pet;
pub mod profile;

mod bearing;
mod chance;
mod clock;
mod command;
mod furnishing;
mod ground;
mod intent;
mod ledger;
mod order;
mod revision;
mod rights;
mod survey;
mod visitor;
mod wired;

use std::fmt;

use polaris_protocol::{Packet, WriteError};
use polaris_runtime::{Next, RoomId, Tick};
use tracing::error;

pub use chat::{ChatRules, Ears, Emotion, Line, Presence, Voice};
pub use command::{Arrival, Command, Placement};
pub use idle::{IdleChoice, IdleRules};
pub use ledger::{Entry, Ledger};
pub use order::{Force, Order, Shove};
pub use profile::Profile;
pub use revision::Revision;
pub use rights::{Licence, Rights};
pub use survey::{Answer, Question, Survey};
pub use visitor::{Client, Departure, VisitId};
pub use wired::{
    Census, Delivery, Errand, Held, Keeper, LinkRules, LinkStanding, LinkWish, Loan, Needs,
    SharedNews, Shipment, Sway, Told, Understanding, VariableEntry, WiredPass, WiredRules,
};

use crate::floor::{Layout, Position};
use crate::furniture::placing::Limits;
use crate::furniture::wired::Action;
use crate::furniture::{Arrangement, Owner, packet as furniture_packet};
use crate::walking::{Rules, Status, StatusRecord, Unit};
use bearing::Bearing;
use bot::{BotRules, Resident};
use chance::Chance;
use clock::Countdown;
use ground::Ground;
use idle::Idleness;
use intent::Act;
use pet::{Companion, PetRules, WRITE_DOWN_EVERY};
use visitor::{Clicks, Visitor};
use wired::{Cause, Event, Ration, Who, Wired};

/// How many cycles a room stays open with nobody in it: half a minute.
const EMPTY_CYCLES: u32 = 60;

/// How many cycles people hold something, in a hotel that does not say: ten seconds.
const HOLD_FOR: u32 = 20;

/// How a room is set up.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// What the room is called.
    pub name: String,
    /// Whose it is.
    pub owner: Owner,
    /// The number of the group it belongs to, or zero.
    pub group: i32,
    /// How its people may walk. The room fills in where the door is.
    pub walking: Rules,
    /// Whether stepping onto the door leaves the room.
    pub leave_by_door: bool,
    /// How long people may do nothing, or `None` to let them.
    pub idling: Option<IdleRules>,
    /// For how many cycles people hold what they were given, or `None` for as long as they stay.
    pub hold_for: Option<u32>,
    /// Whether it is one of the hotel's own rooms. Whoever is told to leave one is gone at once.
    pub is_public: bool,
    /// How high the walls are, or `-1` for as high as the floor makes them.
    pub wall_height: i32,
    /// How much furniture it holds.
    pub furniture: Limits,
    /// What holds for its chat.
    pub chat: ChatRules,
    /// What holds for its bots.
    pub bots: BotRules,
    /// What holds for its pets.
    pub pets: PetRules,
    /// What holds for its wired.
    pub wired: WiredRules,
    /// What chance starts from in this room. Two rooms with the same have their bots and pets do the same.
    pub seed: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            name: String::new(),
            owner: Owner {
                id: 0,
                name: "".into(),
            },
            group: 0,
            walking: Rules::default(),
            leave_by_door: true,
            idling: Some(IdleRules::default()),
            hold_for: Some(HOLD_FOR),
            is_public: false,
            wall_height: -1,
            furniture: Limits::default(),
            chat: ChatRules::default(),
            bots: BotRules::default(),
            pets: PetRules::default(),
            wired: WiredRules::default(),
            seed: 0,
        }
    }
}

/// A room with people in it.
pub struct Room<C> {
    id: RoomId,
    settings: Settings,
    ground: Ground,
    /// In the order they came in.
    visitors: Vec<Visitor<C>>,
    /// The bots, in the order they came in.
    residents: Vec<Resident>,
    /// The pets, in the order they came in.
    companions: Vec<Companion>,
    wired: Wired,
    /// How long until the pets are written down again.
    pets_due: Countdown,
    /// The number the next unit gets. Never given out twice while the room is open, so that a client
    /// cannot take somebody new for somebody who has left.
    next_unit: i32,
    empty_cycles: u32,
    ledger: Box<dyn Ledger>,
    chance: Chance,
}

impl<C> fmt::Debug for Room<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Room")
            .field("id", &self.id)
            .field("visitors", &self.visitors.len())
            .field("residents", &self.residents.len())
            .field("companions", &self.companions.len())
            .finish_non_exhaustive()
    }
}

impl<C: Client> Room<C> {
    /// A room with nobody in it yet. What happens to its furniture, its bots and its pets is entered in the
    /// ledger.
    #[must_use]
    pub fn new(
        id: RoomId,
        layout: Layout,
        settings: Settings,
        arrangement: Arrangement,
        ledger: impl Ledger,
    ) -> Self {
        Self {
            id,
            ledger: Box::new(ledger),
            ground: Ground::new(layout, arrangement, settings.walking),
            chance: Chance::from_seed(settings.seed),
            settings,
            visitors: Vec::new(),
            residents: Vec::new(),
            companions: Vec::new(),
            wired: Wired::none(),
            pets_due: Countdown::of(WRITE_DOWN_EVERY),
            next_unit: 0,
            empty_cycles: 0,
        }
    }

    fn enter(&mut self, arrival: Arrival<C>) {
        // Nobody is in a room twice.
        let user = arrival.profile.id;
        self.show_out(Departure::Replaced, |visitor| visitor.profile.id == user);

        let door = self.ground.layout.door();
        let height = self
            .ground
            .layout
            .tile(door)
            .map(|tile| tile.stack_height());
        let mut unit = Unit::new(
            self.next_unit,
            door,
            height.unwrap_or_default(),
            self.ground.layout.door_direction(),
        )
        .with_status(Status::FlatControl, arrival.rights.level().to_string());
        unit.set_pace(arrival.pace);
        let mut visitor = Visitor {
            visit: arrival.visit,
            profile: arrival.profile,
            rights: arrival.rights,
            presence: arrival.presence,
            ears: arrival.ears,
            client: arrival.client,
            unit,
            bearing: Bearing::wearing(arrival.effect),
            idleness: Idleness::default(),
            clicks: Clicks::default(),
            words: arrival.words,
            intent: None,
            glance: None,
            wired: arrival.wired,
            lately: None,
            understands: arrival.understands,
            ration: Ration::default(),
            leaps: false,
            muted_until: arrival.muted_until,
            cycles_to_go: None,
            is_leaving: false,
        };

        // Put together before they are in: were they in a room that cannot describe them, nobody who
        // came in after them could be told who is there.
        let introduction = packet::users([(&visitor.profile, &visitor.unit)]);
        let Some(introduction) = self.sound(introduction) else {
            visitor.client.left(Departure::Unpresentable);
            return;
        };
        let status = self.sound(packet::user_status(&[visitor.unit.announce()]));

        self.broadcast(&introduction);
        if let Some(status) = status {
            self.broadcast(&status);
        }
        for packet in visitor.bearing.describe(visitor.unit.id()) {
            self.tell(packet);
        }

        self.next_unit = self.next_unit.wrapping_add(1);
        self.ground.occupied.insert(door);
        self.visitors.push(visitor);
        self.empty_cycles = 0;
        self.describe_to_newcomer(&arrival.welcome);
        self.meet_owner(arrival.visit);
        self.greet(user);
        self.happen(Event::new(
            Cause::Entered,
            Some(Who::Visitor(arrival.visit)),
        ));
    }

    /// Tells the last to come in what the room looks like and who is in it, themselves included, and
    /// then whatever else was meant for them.
    fn describe_to_newcomer(&mut self, welcome: &[Packet]) {
        let layout = &self.ground.layout;
        let mut packets = vec![
            packet::height_map(layout),
            packet::floor_model(layout, self.settings.wall_height),
        ];
        if !self.residents.is_empty() {
            packets.push(packet::bots(
                self.residents.iter().map(|r| (&r.bot, &r.unit)),
            ));
        }
        if !self.companions.is_empty() {
            packets.push(pet::packet::pets(
                self.companions.iter().map(|c| (&c.pet, &c.unit)),
            ));
        }
        packets.push(packet::users(
            self.visitors.iter().map(|v| (&v.profile, &v.unit)),
        ));

        // Between cycles nobody is on their way from one square to the next, so telling one client
        // about a unit takes nothing away from what the others hear of it at the next cycle.
        let now = self.wired.seen();
        let bots = self.residents.iter_mut().map(|resident| &mut resident.unit);
        let pets = self
            .companions
            .iter_mut()
            .map(|companion| &mut companion.unit);
        let people = self.visitors.iter_mut().map(|visitor| &mut visitor.unit);
        let units = bots.chain(pets).chain(people);
        let records: Vec<StatusRecord> = units.filter_map(|unit| unit.report(now)).collect();
        packets.push(packet::user_status(&records));
        packets.extend(
            self.residents
                .iter()
                .flat_map(|resident| resident.bearing.describe(resident.unit.id())),
        );
        packets.extend(self.visitors.iter().flat_map(|visitor| {
            let unit = visitor.unit.id();
            let is_asleep = visitor.idleness.is_asleep();
            visitor
                .bearing
                .describe(unit)
                .chain(is_asleep.then(|| packet::user_idle(unit, true)))
        }));

        let Some(newcomer) = self.visitors.last() else {
            return;
        };
        for packet in packets {
            if let Some(packet) = self.sound(packet) {
                newcomer.client.send(&packet);
            }
        }
        self.tell_who_ignores_whom();
        for packet in welcome {
            newcomer.client.send(packet);
        }

        // The walls before the floor: the client puts up the floor's furniture as it comes in.
        let arrangement = &self.ground.arrangement;
        if let Some(walls) = self.sound(furniture_packet::wall_items(arrangement.wall_items())) {
            newcomer.client.send(&walls);
        }
        let floor = self.sound(furniture_packet::floor_items(arrangement.floor_items()));
        for packet in floor.into_iter().flatten() {
            newcomer.client.send(&packet);
        }
        self.warn_of_repeats(newcomer.visit);
    }

    fn walk(&mut self, visit: VisitId, to: Position) {
        if self.is_frozen(visit) {
            return;
        }
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        if !visitor.clicks.admit(to) {
            return;
        }
        if visitor.unit.may_walk() && self.wired.swallows_click(visit) {
            return;
        }
        let walked = visitor.walk(&mut self.ground, to);
        let unit = visitor.unit.id();
        // A step the clients have not heard the end of is told before the next one begins.
        let is_behind =
            visitor.unit.is_ahead_of_clients() || visitor.unit.is_still(self.wired.seen());
        let resync = (walked.set_off && is_behind).then(|| visitor.unit.catch_up());
        if walked.woke {
            self.tell_idle(unit, false);
        }
        if let Some(leap) = walked.leapt {
            self.tell(packet::leapt(unit, leap.from, leap.to));
        }
        if let Some(record) = resync {
            self.tell(packet::user_status(&[record]));
        }
    }

    fn look(&mut self, visit: VisitId, at: Position) {
        if self.ground.layout.holds(at)
            && let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit)
        {
            visitor.look(at);
        }
    }

    /// Everybody's turn: they grow idle, then take a step. Gives back of whom the clients have
    /// to hear.
    fn take_turns(&mut self, cycles: u32) -> Vec<Who> {
        self.carry_out_intents();
        let mut news = Vec::new();
        let mut moved = Vec::new();

        for visitor in &mut self.visitors {
            let unit = visitor.unit.id();
            if let Some(rules) = self.settings.idling
                && visitor
                    .idleness
                    .pass(cycles, rules, visitor.bearing.is_dancing())
            {
                news.push(packet::user_idle(unit, true));
            }
            news.extend(visitor.bearing.pass(unit, cycles, self.settings.hold_for));
            if let Some(to) = visitor.clicks.renew() {
                let walked = visitor.walk(&mut self.ground, to);
                news.extend(walked.woke.then(|| packet::user_idle(unit, false)));
                let leap = walked.leapt;
                news.extend(leap.map(|leap| packet::leapt(unit, leap.from, leap.to)));
            }

            visitor.hurry(cycles);
            visitor.pass_glance(cycles);

            let from = visitor.unit.position();
            let was_seated = visitor.is_seated();
            let was_down = was_seated || visitor.is_lying();
            if self.ground.step(&mut visitor.unit) {
                moved.push(Who::Visitor(visitor.visit));
            }
            if visitor.is_seated() && !was_seated {
                news.extend(visitor.bearing.stop_dancing(unit));
                visitor.lately = Some((Action::Sit, self.wired.now()));
            }
            let now_at = visitor.unit.position();
            if now_at != from {
                if was_down {
                    visitor.lately = Some((Action::Stand, self.wired.now()));
                }
                if visitor.idleness.stir() {
                    news.push(packet::user_idle(unit, false));
                }
                visitor.is_leaving |=
                    self.settings.leave_by_door && now_at == self.ground.layout.door();
            }
        }

        for packet in news {
            self.tell(packet);
        }
        self.run_bots(cycles, &mut moved);
        // Where bots stay where they are, time stands still for pets.
        if self.settings.bots.may_walk {
            self.run_pets(cycles, &mut moved);
        }
        if self.pets_due.pass(cycles) {
            self.pets_due = Countdown::of(WRITE_DOWN_EVERY);
            self.write_down_pets();
        }
        self.wired.have_stepped();
        moved
    }

    /// Tells everybody where some people are now. Wired may have moved them since they took a step, and then
    /// clients do not hear of that. What follows them goes along.
    fn tell_of_steps(&mut self, moved: &[Who]) {
        // They take them when the cycle begins, whatever wired has done in it since.
        let began = self.wired.cycle_began();
        let mut records = Vec::with_capacity(moved.len());
        for &who in moved {
            let unit = self.unit_of_mut(who);
            records.extend(unit.and_then(|unit| unit.report(began)));
        }
        let steps = (!records.is_empty()).then(|| packet::user_status(&records));
        self.have_all_follow(moved, steps);
    }

    /// Ends the visits of everybody `whom` is true of.
    fn show_out(&mut self, why: Departure, whom: impl Fn(&Visitor<C>) -> bool) {
        while let Some(index) = self.visitors.iter().position(&whom) {
            let Some(who) = self.visitors.get(index).map(|visitor| visitor.visit) else {
                return;
            };
            self.happen(Event::new(Cause::Left, Some(Who::Visitor(who))));
            let Some(index) = self.visitors.iter().position(|v| v.visit == who) else {
                continue;
            };
            let keeper = self.keeper_of(Who::Visitor(who));
            let visitor = self.visitors.remove(index);
            self.wired.part_with(who);
            self.leave_variables(keeper);
            self.ground.occupied.remove(visitor.unit.position());
            if let Some(packet) = self.sound(packet::user_removed(visitor.unit.id())) {
                self.broadcast(&packet);
            }
            if why.shows_hotel_view()
                && let Some(packet) = self.sound(packet::hotel_view())
            {
                visitor.client.send(&packet);
            }
            visitor.client.left(why);
            self.follow_home(visitor.profile.id);
        }
    }

    fn visitor(&self, visit: VisitId) -> Option<&Visitor<C>> {
        self.visitors.iter().find(|visitor| visitor.visit == visit)
    }

    fn tell_idle(&self, unit: i32, asleep: bool) {
        if let Some(packet) = self.sound(packet::user_idle(unit, asleep)) {
            self.broadcast(&packet);
        }
    }

    /// Tells everybody.
    fn tell(&self, packet: Result<Packet, WriteError>) {
        if let Some(packet) = self.sound(packet) {
            self.broadcast(&packet);
        }
    }

    /// Tells one person.
    fn tell_one(&self, visit: VisitId, packet: Result<Packet, WriteError>) {
        if let Some(packet) = self.sound(packet)
            && let Some(visitor) = self.visitor(visit)
        {
            visitor.client.send(&packet);
        }
    }

    fn broadcast(&self, packet: &Packet) {
        for visitor in &self.visitors {
            visitor.client.send(packet);
        }
    }

    /// A packet, if it could be put together. One that could not is a fault of ours, and is
    /// reported; the room goes on without it.
    fn sound<T>(&self, packet: Result<T, WriteError>) -> Option<T> {
        packet
            .inspect_err(|error| error!(room = %self.id, %error, "a packet could not be written"))
            .ok()
    }
}

impl<C: Client> polaris_runtime::Room for Room<C> {
    type Command = Command<C>;

    fn id(&self) -> RoomId {
        self.id
    }

    fn apply(&mut self, command: Self::Command) {
        self.wired.interrupt();
        match command {
            Command::Enter(arrival) => self.enter(*arrival),
            Command::Leave(visit) => {
                self.show_out(Departure::Asked, |visitor| visitor.visit == visit);
            }
            Command::Mute(visit, until) => self.mute(visit, until),
            Command::Walk(visit, to) => self.walk(visit, to),
            Command::Understand(visit, what) => {
                if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
                    visitor.understands = what;
                }
            }
            Command::Look(visit, at) => self.look(visit, at),
            Command::Say(visit, line) => self.say(visit, *line),
            Command::SayNothing(visit) => self.say_nothing(visit),
            Command::Type(visit, is_typing) => self.type_away(visit, is_typing),
            Command::Hear(visit, ears) => self.hear(visit, *ears),
            Command::Notify(visit, text) => self.notify(visit, text),
            Command::Place(visit, item, at) => self.place(visit, &item, at),
            Command::Move(visit, item, to, rotation) => self.move_item(visit, item, to, rotation),
            Command::MoveOnWall(visit, item, place) => self.move_wall_item(visit, item, place),
            Command::PickUp(visit, item) => self.pick_up(visit, item),
            Command::Use(visit, item) => self.use_item(visit, item),
            Command::Click(visit, item) => self.click(visit, item),
            Command::OpenBox(visit, item) => self.open_box(visit, item),
            Command::SetBox(visit, item, family, form) => {
                self.set_box(visit, item, family, form);
            }
            Command::Consult(visit, item, form, neighbours) => {
                self.consult(visit, item, form, &neighbours);
            }
            Command::Borrow(loan) => self.borrow(*loan),
            Command::NoteOffer(offer) => self.note_offer(offer),
            Command::HearOf(news, is_own) => self.hear_of(news, is_own),
            Command::SumUpVariables(visit) => self.sum_up_variables(visit),
            Command::CompareVariables(visit, known) => self.compare_variables(visit, &known),
            Command::WishForLink(visit, link, wish) => self.wish_for_link(visit, link, wish),
            Command::ConnectLinks(owner, links) => self.connect_links(owner, links),
            Command::Deliver(delivery) => self.receive(&delivery),
            Command::PickAll(visit) => self.pick_all(visit),
            Command::EjectAll(visit) => self.eject_all(visit),
            Command::ReturnTo(user) => self.return_to(user),
            Command::Entitle(visit, rights, wired) => self.entitle(visit, rights, wired),
            Command::Order(visit, order) => self.order(visit, order),
            Command::Shove(by, whom, shove) => self.shove(by, whom, *shove),
            Command::Survey(visit, question) => self.survey(visit, question),
            Command::AllowDiagonals(allowed) => self.ground.allow_diagonals(allowed),
            Command::Revise(revision) => self.revise(*revision),
            Command::PlaceBot(visit, bot, at, licence) => self.place_bot(visit, *bot, at, licence),
            Command::MoveBot(visit, bot, to, facing) => self.move_bot(visit, bot, to, facing),
            Command::TakeBot(visit, bot, licence) => self.take_bot(visit, bot, licence),
            Command::AskBot(visit, bot, skill) => self.show_bot_setting(visit, bot, skill),
            Command::Teach(visit, bot, lesson) => self.teach(visit, bot, *lesson),
            Command::Brief(briefing) => self.brief(*briefing),
            Command::AllowBotsToWalk(allowed) => self.settings.bots.may_walk = allowed,
            Command::ServeFrom(menu) => self.settings.bots.serving.menu = menu,
            Command::PlacePet(visit, pet, at, licence) => self.place_pet(visit, *pet, at, licence),
            Command::MovePet(visit, pet, to, facing) => self.move_pet(visit, pet, to, facing),
            Command::TakePet(visit, pet, licence) => self.take_pet(visit, pet, licence),
            Command::ScratchPet(visit, pet) => self.approach_pet(visit, pet, Act::Scratch(pet)),
            Command::PetScratched(pet) => self.scratch_pet(pet),
            Command::GivePet(visit, pet) => self.approach_pet(visit, pet, Act::HandOver(pet)),
            Command::InspectPet(visit, pet, now) => self.inspect_pet(visit, pet, now),
            Command::AskPet(visit, pet) => self.show_tricks(visit, pet),
            Command::RenamePet(visit, pet, name) => self.rename_pet(visit, pet, name),
            Command::NameTricks(visit, words) => {
                if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
                    visitor.words = words;
                }
            }
            Command::KnowSpecies(species) => self.learn_species(&species),
        }
        self.declare();
    }

    fn tick(&mut self, tick: Tick) -> Next {
        // Dropped cycles took no steps, but the time they stood for went by.
        let cycles = tick.skipped.saturating_add(1);

        self.show_out(Departure::Door, |visitor| visitor.is_leaving);

        self.run_wired(cycles);
        self.tell_flashes();
        let before = self.whereabouts_now();
        let moved = self.take_turns(cycles);
        self.notice_steps(&before);
        if let Some(rules) = self.settings.idling {
            self.show_out(Departure::Idle, |visitor| {
                visitor.rights != Rights::Owner && visitor.idleness.has_outstayed(rules)
            });
        }
        self.show_out(Departure::Kicked, |visitor| {
            visitor.cycles_to_go == Some(0) && !visitor.is_leaving
        });
        self.tell_of_steps(&moved);
        self.declare();

        if !self.visitors.is_empty() {
            return Next::Run;
        }
        self.empty_cycles = self.empty_cycles.saturating_add(cycles);
        if self.empty_cycles > EMPTY_CYCLES {
            self.write_down_pets();
            Next::Close
        } else {
            Next::Run
        }
    }
}
