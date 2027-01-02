//! Doing what people type with a colon in front.
//!
//! Each file has the instructions of one kind: what somebody has themselves or others in their room
//! [do](doing), what they are [told](telling), how [order] is kept, what becomes of [bots] and
//! [pets], and what is [run](running) of the room and the hotel.

pub(in crate::hotel) mod banning;
mod bestowing;
mod bots;
mod bundles;
mod calling;
mod copying;
mod deals;
mod disguising;
mod doing;
mod emptying;
mod enrolling;
mod finery;
mod inquiry;
mod measuring;
mod money;
mod order;
mod permissions;
mod pets;
mod polls;
mod running;
mod telling;
mod trading;

use bestowing::Many;
use money::{Crowd, Kind};
use octane_game::{Command, Order, Rights, VisitId};
use octane_net::ConnectionId;
use octane_protocol::{Packet, WriteError};

use super::entrance::key;
use super::{Hotel, Moment};
use crate::account::Rank;
use crate::command::{self, Instruction, Typed, Verb};
use crate::knowledge::Subject;

/// Whoever holds this has the rights of an owner in a room as far as commands go.
const DECORATES: &str = "acc_placefurni";

/// Somebody who has typed something, as they were then.
#[derive(Debug, Clone)]
pub struct Typist {
    pub(super) id: ConnectionId,
    user: i32,
    name: String,
    rank: i32,
    room: i32,
    visit: VisitId,
    rights: Rights,
}

/// What came of something that was typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// It is done, or they have been told why it is not.
    Done,
    /// It is not for them after all, and so what they have typed is no more than what they say.
    Said,
    /// Nobody can make anything of it.
    Failed,
    /// They may not, or are not where it can be done.
    Withheld,
}

/// Whether somebody of a rank may do something in a room where these are their rights.
pub(super) fn may(rank: &Rank, permission: &str, rights: Rights) -> bool {
    rank.holds_in_room(permission, rights != Rights::None || rank.holds(DECORATES))
}

impl Hotel {
    /// Does what somebody has typed, if they may. Says whether that is the end of it; otherwise it
    /// is a line like any other, and to be said.
    pub(super) fn carry_out(
        &mut self,
        id: ConnectionId,
        instruction: &Instruction,
        typed: &Typed,
        now: Moment,
    ) -> bool {
        self.carry_out_for(id, instruction, typed, false, now)
    }

    /// The same. Somebody who has it done in passing does not hear why it is not.
    pub(super) fn carry_out_for(
        &mut self,
        id: ConnectionId,
        instruction: &Instruction,
        typed: &Typed,
        is_in_passing: bool,
        now: Moment,
    ) -> bool {
        self.do_typed(id, instruction, typed, is_in_passing, now) != Outcome::Said
    }

    /// Does what somebody has typed according to a website, who does not hear why it is not. Says whether it is done.
    pub(super) fn carry_out_for_site(
        &mut self,
        id: ConnectionId,
        instruction: &Instruction,
        typed: &Typed,
        now: Moment,
    ) -> bool {
        self.do_typed(id, instruction, typed, true, now) == Outcome::Done
    }

    fn do_typed(
        &mut self,
        id: ConnectionId,
        instruction: &Instruction,
        typed: &Typed,
        is_in_passing: bool,
        now: Moment,
    ) -> Outcome {
        let guest = self.guest(id);
        let Some((guest, stay)) = guest.and_then(|guest| Some((guest, guest.stay()?))) else {
            return Outcome::Withheld;
        };
        let account = &guest.account;
        let by = Typist {
            id,
            user: account.id,
            name: account.name.clone(),
            rank: account.rank.id,
            room: stay.room,
            visit: stay.visit,
            rights: stay.rights,
        };
        let logs = account.rank.logs_commands;
        let is_allowed = instruction
            .permission
            .is_none_or(|permission| may(&account.rank, permission, by.rights));
        if !is_allowed {
            if !is_in_passing {
                self.answer(
                    &by,
                    "commands.error.no_permission",
                    "You do not have permission to use this command.",
                );
            }
            return Outcome::Withheld;
        }

        if is_in_passing {
            // Nobody who is asleep wakes up by that, for `:afk` minds whether they are.
            self.act(id, |visit| Command::Type(visit, false));
        }
        let outcome = self.do_as_typed(&by, instruction.verb, typed, now);
        if logs {
            let entry = command::Entry {
                user: by.user,
                command: instruction.logged_as,
                line: typed.line.clone(),
                is_done: outcome == Outcome::Done,
                at: now.seconds(),
            };
            self.desk
                .note(key(by.user), "what was typed", move |store| {
                    store.log_command(&entry)
                });
        }
        if outcome == Outcome::Failed && !is_in_passing {
            self.answer(
                &by,
                "commands.error.generic",
                "Something went wrong running that command.",
            );
        }
        outcome
    }

    #[expect(clippy::too_many_lines, reason = "there is a line for each command")]
    fn do_as_typed(&mut self, by: &Typist, verb: Verb, typed: &Typed, now: Moment) -> Outcome {
        match verb {
            Verb::Sit => self.order(by, Order::Sit),
            Verb::Stand => self.order(by, Order::Stand),
            Verb::Lie => self.order(by, Order::LieDown),
            Verb::Afk => self.go_away(by),
            Verb::Dance => self.dance(by, typed),
            Verb::Enable => self.put_on(by, typed),
            Verb::HandItem => self.take_in_hand(by, typed),
            Verb::Moonwalk => return self.moonwalk(by, now),
            Verb::FastWalk => self.hurry(by, typed),
            Verb::Teleport => self.leap(by),
            Verb::Freeze => self.freeze(by, typed),
            Verb::Push => self.push(by, typed, now),
            Verb::Pull | Verb::SuperPull => self.pull(by, typed, verb == Verb::SuperPull, now),
            Verb::Say => self.put_words_in(by, typed, &doing::SAY, now),
            Verb::Shout => self.put_words_in(by, typed, &doing::SHOUT, now),
            Verb::SayAll => self.have_all_say(by, typed, &doing::SAY, now),
            Verb::ShoutAll => self.have_all_say(by, typed, &doing::SHOUT, now),
            Verb::SitDown => self.order_all(by, &Order::SitDown),
            Verb::RoomDance => self.have_all_dance(by, typed),
            Verb::RoomEffect => self.have_all_wear(by, typed),
            Verb::RoomItem => self.have_all_hold(by, typed),

            Verb::About => self.tell_about(by, now),
            Verb::Commands => self.tell_commands(by),
            Verb::Coordinates => return self.tell_where(by, typed),
            Verb::Ping => self.tell_latency(by),
            Verb::StaffOnline => self.tell_staff(by, typed),
            Verb::AllowTrading => self.allow_trading(by, typed),
            Verb::BlockAlerts => self.block_alerts(by),
            Verb::DisableMentions => self.shun_mentions(by, true),
            Verb::DisableMassMentions => self.shun_mentions(by, false),
            Verb::ChatColour => self.colour_chat(by, typed, now),
            Verb::Alert => self.alert(by, typed),
            Verb::RoomAlert => self.alert_room(by, typed),
            Verb::HotelAlert => self.alert_hotel(by, typed),
            Verb::HotelAlertLink => self.alert_hotel_with_link(by, typed),
            Verb::StaffAlert => self.alert_staff(by, typed),

            Verb::Ban => self.ban_for(by, typed),
            Verb::BanAddress => self.ban_for_good(by, typed, &banning::ADDRESS),
            Verb::BanMachine => self.ban_for_good(by, typed, &banning::MACHINE),
            Verb::BanEverywhere => self.ban_for_good(by, typed, &banning::EVERYWHERE),
            Verb::Unban => self.lift_ban(by, typed, now),
            Verb::UserInfo => self.ask_about(by, typed, now),
            Verb::Mute => self.mute_for(by, typed, now),
            Verb::Unmute => self.unmute(by, typed, now),
            Verb::RoomMute => self.mute_room(by),
            Verb::Disconnect => self.disconnect(by, typed, now),
            Verb::RoomKick => self.empty_room(by, typed),
            Verb::SoftKick => self.show_out(by, typed),
            Verb::Stalk => self.follow(by, typed, now),
            Verb::Summon => self.summon(by, typed, now),
            Verb::SummonRank => self.summon_rank(by, typed, now),

            Verb::Bots => return self.tell_bots(by),
            Verb::FreezeBots => self.freeze_bots(by),
            Verb::MuteBots => self.mute_bots(by),
            Verb::EmptyBots => return self.empty_bots(by, typed),

            Verb::PetInfo => self.tell_pet(by, typed, now),
            Verb::MutePets => self.mute_pets(by),
            Verb::EmptyPets => return self.empty_pets(by, typed),
            Verb::Empty => return self.empty_furniture(by, typed),

            Verb::Credits => self.give_credits(by, typed),
            Verb::Duckets => self.give_to_one(by, Kind::Duckets, typed),
            Verb::Points => self.give_to_one(by, Kind::Points, typed),
            Verb::RoomCredits => self.give_to_all(by, Kind::Credits, Crowd::Room, typed),
            Verb::RoomDuckets => self.give_to_all(by, Kind::Duckets, Crowd::Room, typed),
            Verb::RoomPoints => self.give_to_all(by, Kind::Points, Crowd::Room, typed),
            Verb::MassCredits => self.give_to_all(by, Kind::Credits, Crowd::Hotel, typed),
            Verb::MassDuckets => self.give_to_all(by, Kind::Duckets, Crowd::Hotel, typed),
            Verb::MassPoints => self.give_to_all(by, Kind::Points, Crowd::Hotel, typed),
            Verb::GiveCollectible => self.give_collectible(by, typed),
            Verb::TrackPoints => self.give_track_points(by, typed, now),
            Verb::Pay => self.pay_somebody(by, typed),
            Verb::Redeem => self.exchange_all(by.id),

            Verb::PromoteDeal => self.promote_deal(by, typed),
            Verb::SellRoom => self.put_up_room(by, typed),
            Verb::SetMax => self.set_max(by, typed, now),
            Verb::SetSpeed => return self.set_speed(by, typed),
            Verb::Diagonal => return self.toggle_diagonals(by),
            Verb::Multi => self.tell(by.id, octane_game::room::packet::leave_a_note(None)),
            Verb::PickAll => self.tell_room(by.room, Command::PickAll(by.visit)),
            Verb::PickAllLent => self.tell_room(by.room, Command::ReturnLoans(by.visit)),
            Verb::EjectAll => self.tell_room(by.room, Command::EjectAll(by.visit)),
            Verb::ReloadRoom => self.reload_room(by, now),
            Verb::Wired => self.open_creator_tools(by.id),
            Verb::UnloadRoom => self.unload_room(by),
            Verb::UpdatePlaylists => self.update_playlists(by),
            Verb::UpdateSoundboard => self.gather_sounds(by),
            Verb::AddPlaylist => self.want_playlist(by, typed),
            Verb::UpdateAchievements => self.learn(by, Subject::Achievements),
            Verb::UpdateBots => self.learn(by, Subject::Menu),
            Verb::UpdateBubbles => self.learn(by, Subject::Bubbles),
            Verb::UpdateCatalogue => self.restock(by, now),
            Verb::UpdateConfig => self.learn(by, Subject::Rules),
            Verb::UpdateFurniture => self.learn(by, Subject::Furniture),
            Verb::UpdateGuildParts => self.learn(by, Subject::GuildParts),
            Verb::UpdateAll => self.learn_everything(by),
            Verb::Calendar => self.call_for_calendar(by, typed, now),
            Verb::UpdateCalendar => self.learn(by, Subject::Calendars),
            Verb::UpdateFront => self.learn(by, Subject::Front),
            Verb::UpdateNavigator => self.learn(by, Subject::Directory),
            Verb::UpdatePermissions => self.learn(by, Subject::Ranks),
            Verb::UpdatePetData => self.learn(by, Subject::Fauna),
            Verb::GivePrefix | Verb::ListPrefixes | Verb::RemovePrefix => {
                self.run_prefixes(by, verb, typed);
            }
            Verb::SetPoll | Verb::UpdatePolls | Verb::WordQuiz => self.run_polls(by, verb, typed),
            Verb::UpdateTracks => self.learn(by, Subject::Campaigns),
            Verb::UpdateTexts => self.learn(by, Subject::Texts),
            Verb::UpdateWordFilter => self.learn(by, Subject::Words),
            Verb::GiveBadge => self.give_badge(by, typed),
            Verb::ProfilePicture => self.see_to_pictures(by, typed),
            Verb::TakeBadge => self.take_badge(by, typed),
            Verb::MassBadge => self.give_badge_to_many(by, typed, Many::Hotel),
            Verb::RoomBadge => self.give_badge_to_many(by, typed, Many::Room),
            Verb::GiveRank => return self.give_rank_to(by, typed),
            Verb::GiveGift => self.send_gift(by, typed),
            Verb::MassGift => self.send_gift_to_many(by, typed, Many::Hotel),
            Verb::RoomGift => self.send_gift_to_many(by, typed, Many::Room),
            Verb::Subscription => self.change_club_of(by, typed),

            Verb::Perm => self.see_to_permissions(by, typed, now),
            Verb::Mimic => self.mimic(by, typed),
            Verb::Faceless => return self.lose_face(by),
            Verb::Habnam => return self.dance_habnam(by, now),
            Verb::Invisible => self.go_unseen(by),
            Verb::Control => self.take_control(by, typed),
            Verb::Transform => self.transform(by, typed),
            Verb::FurniData => self.look_into_furniture(by),
            Verb::CopyRoom => self.copy_this_room(by),
            Verb::SetRoomTemplate => self.keep_as_template(by, typed),
            Verb::HideWired => self.hide_wired_here(by),

            Verb::Test => return self.send_as_written(by, typed),
            Verb::DebugLoad => self.bring_crowd(by, typed),
            Verb::Errors => self.list_problems(by),

            Verb::Event => self.call_event(by, typed, now),
            Verb::EpicPopup => self.show_large(by, typed),
            Verb::HappyHour => self.call_happy_hour(),
            Verb::RoomSpecialEffect => self.shake_room(by, typed),
            Verb::FilterWord => self.filter_word(by, typed),
            Verb::PoweredBy => self.tell_powered_by(by),
            Verb::Stats => self.tell_where_figures_are(by),
            Verb::Plugins => self.list_plugins(by),
            Verb::UpdatePlugins => self.reload_plugins(by),
            Verb::Maintenance => self.type_maintenance(by.id, typed, now),
            Verb::Shutdown => self.announce_closing(by, typed, now),
        }
        Outcome::Done
    }

    /// Whoever in the hotel is called this, however it is written.
    pub(in crate::hotel) fn person(&self, name: &str) -> Option<ConnectionId> {
        self.names.get(&name.to_lowercase()).copied()
    }

    /// Whoever in a room is called this.
    pub(super) fn person_in(&self, room: i32, name: &str) -> Option<ConnectionId> {
        let id = self.person(name)?;
        let (whereabouts, _) = self.whereabouts(id)?;
        (whereabouts == room).then_some(id)
    }

    /// Everybody in the hotel, in the order they have first come to it, ever.
    pub(in crate::hotel) fn everybody(&self) -> Vec<ConnectionId> {
        let mut people: Vec<(i32, ConnectionId)> = self
            .connections
            .iter()
            .map(|(&user, &id)| (user, id))
            .collect();
        people.sort_unstable_by_key(|&(user, _)| user);
        people.into_iter().map(|(_, id)| id).collect()
    }

    /// Everybody in a room, in the same order.
    pub(super) fn people_in(&self, room: i32) -> Vec<ConnectionId> {
        let mut people = self.everybody();
        people.retain(|&id| self.whereabouts(id).is_some_and(|(there, _)| there == room));
        people
    }

    /// Whether whoever has typed something may do something to somebody. To themselves they may not.
    fn may_act_on(&self, by: &Typist, other: ConnectionId) -> bool {
        self.guest(other).is_some_and(|guest| {
            guest.account.id != by.user && self.ranks.may_act_on(by.rank, guest.account.rank.id)
        })
    }

    /// Tells them that they may not do something to somebody.
    fn refuse(&self, by: &Typist) {
        self.answer(
            by,
            "commands.error.cmd_ban.target_rank_higher",
            "The Habbo you want to ban has a higher rank than you.",
        );
    }

    /// Tells them that they may not do something where they are.
    fn refuse_here(&self, by: &Typist) {
        self.answer(by, "generic.cannot_do_that", "You cannot do that!");
    }

    /// Tells whoever has typed something a text of the hotel, in a bubble only they see.
    pub(in crate::hotel) fn answer(&self, by: &Typist, text: &str, otherwise: &str) {
        self.notify(by.id, self.texts.say(text, otherwise));
    }

    /// The same, about somebody or something.
    fn answer_about(&self, by: &Typist, text: &str, otherwise: &str, what: (&str, &str)) {
        self.notify(by.id, self.say_about(text, otherwise, what));
    }

    /// A text of the hotel, with something in it filled in.
    fn say_about(&self, text: &str, otherwise: &str, (sign, value): (&str, &str)) -> String {
        self.texts.say(text, otherwise).replace(sign, value)
    }

    pub(in crate::hotel) fn notify(&self, id: ConnectionId, text: String) {
        self.act(id, |visit| Command::Notify(visit, text));
    }

    /// Everybody whose rank holds a permission.
    pub(super) fn holders(&self, permission: &str) -> Vec<ConnectionId> {
        let mut people = self.everybody();
        people.retain(|&id| {
            self.guest(id)
                .is_some_and(|guest| guest.account.rank.holds(permission))
        });
        people
    }

    /// Sends the same to each of them.
    pub(in crate::hotel) fn tell_holders(
        &self,
        permission: &str,
        packet: &Result<Packet, WriteError>,
    ) {
        self.tell_each(self.holders(permission), packet);
    }

    /// Sends the same to each of these.
    pub(in crate::hotel) fn tell_each(
        &self,
        people: impl IntoIterator<Item = ConnectionId>,
        packet: &Result<Packet, WriteError>,
    ) {
        for id in people {
            if let Some(session) = self.sessions.get(&id) {
                session.send(packet.clone());
            }
        }
    }

    fn order(&self, by: &Typist, order: Order) {
        self.have(by.id, order);
    }

    /// Has somebody do something, wherever they are.
    pub(in crate::hotel) fn have(&self, id: ConnectionId, order: Order) {
        self.act(id, |visit| Command::Order(visit, order));
    }

    /// Has everybody in the room do something.
    fn order_all(&self, by: &Typist, order: &Order) {
        for id in self.people_in(by.room) {
            self.have(id, order.clone());
        }
    }
}

/// A number somebody has typed.
fn number(typed: Option<&str>) -> Option<i32> {
    typed?.parse().ok()
}

/// Somebody who is to be let trade, or not any more.
#[derive(Debug, Clone)]
pub struct Trader {
    /// Who says so.
    by: Typist,
    /// What was typed for a name.
    name: String,
    /// Whether they may.
    is_allowed: bool,
}
