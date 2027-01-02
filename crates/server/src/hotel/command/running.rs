//! What those who run a room, or the hotel, change about it.

use std::sync::Arc;
use std::time::Duration;

use octane_game::{BotRule, Command, Rights};
use octane_net::ConnectionId;

use super::{Hotel, Moment, Outcome, Typist, key, number};
use crate::account::packet::permissions;
use crate::command::{Closing, Typed, Vocabulary, packet};
use crate::craft::Workshop;
use crate::hotel::Message;
use crate::hotel::money::paydays;
use crate::house::House;
use crate::knowledge::{Lesson, Stock, Subject, Warehouse};
use crate::market;
use crate::permission::records::RankChanges;
use crate::recycler::Prizes;
use crate::session::Session;
use crate::shop::{Shop, packet as shop};
use crate::store::StoreError;
use crate::talent::Talents;
use crate::track::Track;

/// Whoever holds this may close any room.
const CLOSES_ROOMS: &str = "acc_unload_any_room";
/// How long a room stays open at least once it has been closed and opened again.
const BETWEEN_RELOADS: Duration = Duration::from_secs(30);
/// How long the shop stays as it is at least once it has been read again.
const BETWEEN_RESTOCKINGS: Duration = Duration::from_secs(5);
/// How many people can be let into a room.
const MAX_USERS: std::ops::RangeInclusive<i32> = 1..=9998;
/// The speed at which rollers do not go at all.
const STANDSTILL: i32 = -1;
/// The rank of those whose own is no longer there.
const FIRST_RANK: i32 = 1;

/// What is read again when everything is.
const EVERYTHING: [Subject; 14] = [
    Subject::Rules,
    Subject::Achievements,
    Subject::Menu,
    Subject::Furniture,
    Subject::Assortment,
    Subject::GuildParts,
    Subject::Front,
    Subject::Directory,
    Subject::Ranks,
    Subject::Fauna,
    Subject::Polls,
    Subject::Tracks,
    Subject::Texts,
    Subject::Words,
];

/// What is said once the calendars are read again.
const CALENDARS_READ: (&str, &str) = (
    "commands.success.cmd_update_calendar",
    "Calendar updated successfully!",
);

/// What is said when something cannot be read again.
const fn failure(subject: Subject) -> (&'static str, &'static str) {
    match subject {
        Subject::Texts => (
            "commands.error.cmd_update_texts.failed",
            "Failed to update texts!",
        ),
        // As it is with calendars.
        Subject::Calendars => CALENDARS_READ,
        // The emulator says so either way, and goes on with those it has.
        Subject::Polls => super::polls::READ_AGAIN,
        _ => (
            "commands.error.generic",
            "Something went wrong running that command.",
        ),
    }
}

impl Hotel {
    /// Says how many people fit in the room.
    pub(super) fn set_max(&mut self, by: &Typist, typed: &Typed, now: Moment) {
        if typed.arguments() == 0 {
            self.answer(
                by,
                "commands.error.cmd_setmax.forgot_number",
                "No number specified. Dork.",
            );
            return;
        }
        if by.rights != Rights::Owner {
            self.refuse_here(by);
            return;
        }
        let max = number(typed.argument(0)).filter(|max| MAX_USERS.contains(max));
        let Some(max) = max else {
            self.answer(
                by,
                "commands.error.cmd_setmax.invalid_number",
                "Invalid number. Specify a number between 0 and 9999",
            );
            return;
        };
        let room = by.room;
        let before = self.open.get_mut(&room).map_or(max, |open| {
            std::mem::replace(&mut open.record.max_users, max)
        });
        if max > before {
            self.take_turn(room, now);
        }
        self.desk
            .note(key(room), "how many people fit in a room", move |store| {
                store.set_max_users(room, max)
            });
        self.answer_about(
            by,
            "commands.success.cmd_setmax",
            "Success! Maximum users in this room changed to %value%.",
            ("%value%", &max.to_string()),
        );
    }

    /// Says how many cycles the rollers of the room rest between two turns.
    pub(super) fn set_speed(&mut self, by: &Typist, typed: &Typed) -> Outcome {
        if by.rights == Rights::None {
            return Outcome::Said;
        }
        let Some(speed) = number(typed.argument(0)) else {
            self.answer(
                by,
                "commands.error.cmd_setspeed.invalid_amount",
                "Please use a valid number.",
            );
            return Outcome::Done;
        };
        if speed < STANDSTILL || speed > self.house.slowest_rollers {
            self.answer(
                by,
                "commands.error.cmd_setspeed.bounds",
                "Please use a number between 0 and 100.",
            );
            return Outcome::Done;
        }
        let room = by.room;
        let before = self.open.get_mut(&room).map_or(speed, |open| {
            std::mem::replace(&mut open.record.roller_speed, speed)
        });
        self.tell_room(room, Command::SetRollerSpeed(speed));
        self.desk
            .note(key(room), "how fast rollers go in a room", move |store| {
                store.set_roller_speed(room, speed)
            });
        let answer = self.texts.say(
            "commands.succes.cmd_setspeed",
            "Succes! Old speed: %oldspeed%. New Speed: %newspeed%.",
        );
        let answer = answer.replace("%oldspeed%", &before.to_string());
        self.notify(by.id, answer.replace("%newspeed%", &speed.to_string()));
        Outcome::Done
    }

    /// Has people walk diagonally in the room, or not any more.
    pub(super) fn toggle_diagonals(&mut self, by: &Typist) -> Outcome {
        if by.rights == Rights::None {
            return Outcome::Said;
        }
        let Some(open) = self.open.get_mut(&by.room) else {
            return Outcome::Done;
        };
        open.allows_diagonals = !open.allows_diagonals;
        let (room, are_allowed) = (by.room, open.allows_diagonals);
        self.tell_room(room, Command::AllowDiagonals(are_allowed));
        self.desk
            .note(key(room), "how people walk in a room", move |store| {
                store.allow_diagonals(room, are_allowed)
            });
        if are_allowed {
            self.answer(
                by,
                "commands.succes.cmd_diagonal.enabled",
                "You can now walk diagonally!",
            );
        } else {
            self.answer(
                by,
                "commands.succes.cmd_diagonal.disabled",
                "You can no longer walk diagonally!",
            );
        }
        Outcome::Done
    }

    /// Closes the room and opens it again, with everybody in it. That is for its owner, and not to
    /// be done over and over.
    pub(super) fn reload_room(&mut self, by: &Typist, now: Moment) {
        let is_recent =
            |at: std::time::Instant| now.instant.saturating_duration_since(at) < BETWEEN_RELOADS;
        self.reloads.retain(|_, at| is_recent(*at));
        if by.rights != Rights::Owner || self.reloads.contains_key(&by.room) {
            self.refuse_here(by);
            return;
        }
        self.reloads.insert(by.room, now.instant);
        self.close_room(by.room, true);
    }

    /// Closes the room, whoever is in it.
    pub(super) fn unload_room(&mut self, by: &Typist) {
        let is_theirs = self
            .open
            .get(&by.room)
            .is_some_and(|open| open.record.owner_id == by.user);
        let closes_any = self
            .guest(by.id)
            .is_some_and(|guest| guest.account.rank.holds(CLOSES_ROOMS));
        if is_theirs || closes_any {
            self.close_room(by.room, false);
        } else {
            self.refuse_here(by);
        }
    }

    /// Has something read again that the hotel goes by. They are told once it has been.
    pub(super) fn learn(&self, by: &Typist, subject: Subject) {
        let id = by.id;
        self.desk.ask(
            key(by.user),
            move |store| subject.learn(store),
            move |lesson| Message::Learnt(id, subject, lesson),
        );
    }

    /// Has everything read again.
    pub(super) fn learn_everything(&self, by: &Typist) {
        let (id, who) = (by.id, (by.user, by.name.clone()));
        self.ask_then(
            key(by.user),
            |store| Ok(EVERYTHING.map(|subject| (subject, subject.learn(store)))),
            move |hotel, lessons, now| {
                for (subject, lesson) in lessons.into_iter().flatten() {
                    match lesson {
                        Ok(lesson) => {
                            hotel.note_ranks(who.clone(), "update_all", &lesson, now);
                            drop(hotel.go_by(lesson, now));
                        }
                        Err(error) => {
                            tracing::error!(?subject, %error, "it could not be read again");
                        }
                    }
                }
                hotel.read_playlists();
                let done = hotel.texts.say(
                    "commands.succes.cmd_update_all",
                    "Successfully updated everything!",
                );
                hotel.notify(id, done);
            },
        );
    }

    /// Has the shop read again, but not over and over.
    pub(super) fn restock(&mut self, by: &Typist, now: Moment) {
        if self.may_restock(by.id, now) {
            self.learn(by, Subject::Assortment);
        }
    }

    /// Whether the shop may be read again. Whoever wants that is told if it was just now, and otherwise
    /// it is from now on.
    pub(in crate::hotel) fn may_restock(&mut self, id: ConnectionId, now: Moment) -> bool {
        let may = self.restocks(now);
        if !may {
            self.notify(
                id,
                "The catalog was just updated, please wait a few seconds before running this again."
                    .to_owned(),
            );
        }
        may
    }

    /// Whether the shop was not read just now. If so, it is from now on.
    pub(in crate::hotel) fn restocks(&mut self, now: Moment) -> bool {
        let is_recent = self
            .restocked_at
            .is_some_and(|at| now.instant.saturating_duration_since(at) < BETWEEN_RESTOCKINGS);
        if !is_recent {
            self.restocked_at = Some(now.instant);
        }
        !is_recent
    }

    /// Tells everybody what is taken off when somebody buys many of a thing.
    pub(in crate::hotel) fn announce_discount(&self) {
        self.tell_each(self.everybody(), &shop::discount(&self.house.shop));
    }

    /// Tells everybody that the shop is not what it was.
    fn announce_shop(&self) {
        let care = &self.house.shop;
        for packet in [
            shop::renewed(),
            shop::discount(care),
            market::packet::settings(&self.house.market),
            shop::gifts(&self.shop, care),
            self.recycler_prizes(),
        ] {
            self.tell_each(self.everybody(), &packet);
        }
    }

    /// The shop has something else from now on, and other things can be made.
    fn stock_with(&mut self, stock: Stock) {
        self.clothing = stock.clothing;
        self.shop = Shop::new(stock.assortment, &self.catalogue, &self.house.shop);
        self.workshop = Workshop::new(stock.recipes, &self.catalogue);
        self.prizes = Prizes::new(stock.prizes, &self.catalogue);
        self.mix_colours();
    }

    /// Something has been read again, as somebody wanted.
    pub(in crate::hotel) fn learnt(
        &mut self,
        id: ConnectionId,
        subject: Subject,
        lesson: Result<Lesson, StoreError>,
        now: Moment,
    ) {
        let lesson = match lesson {
            Ok(lesson) => lesson,
            Err(error) => {
                tracing::error!(?subject, %error, "it could not be read again");
                let (text, otherwise) = failure(subject);
                self.notify(id, self.texts.say(text, otherwise));
                return;
            }
        };
        if let Some(by) = self.guest(id).map(|guest| &guest.account) {
            let by = (by.id, by.name.clone());
            self.note_ranks(by, "update_permissions", &lesson, now);
        }
        if let Some(answer) = self.go_by(lesson, now) {
            self.notify(id, answer);
        }
    }

    /// Writes down what ranks may do from now on that they could not or the other way round, if that is what was read.
    pub(in crate::hotel) fn note_ranks(
        &self,
        by: (i32, String),
        via: &'static str,
        lesson: &Lesson,
        now: Moment,
    ) {
        let Lesson::Ranks(ranks) = lesson else { return };
        let changes = RankChanges {
            changes: ranks.changes_since(&self.ranks),
            by,
            via,
            at: now.seconds(),
        };
        if !changes.changes.is_empty() {
            self.desk
                .note(key(changes.by.0), "what ranks may do", move |store| {
                    store.note_rank_changes(&changes)
                });
        }
    }

    /// There are other tracks from now on. Gives back what is said of that.
    fn tracks_read(&mut self, tracks: Vec<Track>, now: Moment) -> String {
        self.learn_tracks(tracks, now);
        let count = self.tracks.running(now.seconds()).count();
        self.texts
            .say(
                "commands.succes.cmd_update_reward_tracks",
                "Reward tracks reloaded (%count% active).",
            )
            .replace("%count%", &count.to_string())
    }

    /// Goes by something that has been read again from now on, and gives back what is said of that, if anything is.
    #[expect(
        clippy::too_many_lines,
        reason = "each subject has a few lines of its own"
    )]
    pub(in crate::hotel) fn go_by(&mut self, lesson: Lesson, now: Moment) -> Option<String> {
        Some(match lesson {
            Lesson::Words(words) => {
                self.editor.learn_words(words);
                self.texts.say(
                    "commands.succes.cmd_update_wordfilter",
                    "Wordfilter reloaded!",
                )
            }
            Lesson::Bubbles(bubbles) => {
                self.editor.learn_bubbles(bubbles);
                self.equip_rooms();
                self.texts.say(
                    "commands.success.cmd_update_chat_bubbles",
                    "Successfully updated chat bubbles",
                )
            }
            Lesson::Texts(texts) => {
                self.vocabulary = Vocabulary::new(&texts);
                self.texts = texts;
                self.equip_rooms();
                self.texts
                    .say("commands.succes.cmd_update_texts", "Updated texts!")
            }
            Lesson::Menu(menu, manners) => {
                for &room in self.open.keys() {
                    self.tell_room(
                        room,
                        Command::RuleBots(BotRule::Serve(menu.clone(), manners.clone())),
                    );
                }
                self.menu = menu;
                self.manners = manners;
                self.texts
                    .say("commands.succes.cmd_update_bots", "Updated bots!")
            }
            Lesson::Fauna(fauna) => {
                for &room in self.open.keys() {
                    self.tell_room(room, Command::KnowSpecies(fauna.all()));
                }
                self.fauna = fauna;
                self.texts.say(
                    "commands.succes.cmd_update_pet_data",
                    "Petdata have been refreshed!",
                )
            }
            Lesson::Achievements(achievements, talents) => {
                self.talents = Talents::new(&talents, &achievements, &self.catalogue);
                self.achievements = achievements;
                self.texts
                    .say("commands.succes.cmd_update_achievements.updated", "")
            }
            Lesson::Tracks(tracks) => self.tracks_read(tracks, now),
            Lesson::Campaigns(quests, tracks) => {
                self.quests = Arc::new(quests);
                self.teach_wired();
                self.tracks_read(tracks, now)
            }
            Lesson::Polls(polls) => self.learn_polls(polls),
            Lesson::GuildParts(parts) => {
                self.darkroom.learn(parts.clone());
                self.painter.learn(parts.clone());
                self.guild_parts = parts;
                self.fill_in_badges();
                // Whoever has typed it is told nothing.
                return None;
            }
            Lesson::Directory(directory) => {
                let heading = self.house.navigator.staff_picks;
                self.directory = Arc::new(directory.with_picks_under(heading));
                self.texts.say(
                    "commands.succes.cmd_update_navigator",
                    "Navigator succesfully reloaded!",
                )
            }
            Lesson::Assortment(read) => {
                self.stock_with(*read);
                self.announce_shop();
                self.texts.say(
                    "commands.succes.cmd_update_catalog",
                    "Catalogue has been refreshed!",
                )
            }
            Lesson::Ranks(ranks) => {
                let changes = ranks.changes_since(&self.ranks).len();
                self.ranks = ranks;
                self.equip_rooms();
                let refreshed = self.hand_out_ranks(now);
                let done = self.texts.say(
                    "commands.succes.cmd_update_permissions",
                    "Permissions have been refreshed!",
                );
                format!("{done} ({refreshed} online refreshed, {changes} permission changes)")
            }

            Lesson::Quests(quests) => {
                self.quests = Arc::new(quests);
                self.teach_wired();
                return None;
            }
            Lesson::Tasks(tasks) => {
                self.tasks = tasks;
                self.teach_wired();
                return None;
            }
            Lesson::Wheel(wheel, care) => {
                self.wheel = wheel;
                self.house.wheel = care;
                return None;
            }
            Lesson::Pads(sounds, ranks) => {
                self.ranks = ranks;
                self.equip_rooms();
                self.hand_out_ranks(now);
                self.know_pads(Some(sounds));
                return None;
            }
            Lesson::Furniture(warehouse) => {
                self.refurnish(*warehouse);
                self.texts.say(
                    "commands.succes.cmd_update_items",
                    "Items have been refreshed!",
                )
            }
            Lesson::Front(front, choices) => {
                self.learn_front(*front, &choices);
                self.texts.say(
                    "commands.succes.cmd_update_hotel_view",
                    "Hotelview reloaded!",
                )
            }
            Lesson::Calendars(campaigns) => {
                self.lobby.campaigns = campaigns;
                self.texts.say(CALENDARS_READ.0, CALENDARS_READ.1)
            }
            Lesson::Rules(house) => {
                self.be_run_as(*house, now);
                self.texts.say(
                    "commands.succes.cmd_update_config",
                    "Configuration reloaded!",
                )
            }
        })
    }

    /// There is other furniture from now on. What stands in open rooms or lies with people is what it has become.
    fn refurnish(&mut self, warehouse: Warehouse) {
        let mut catalogue = warehouse.catalogue;
        let changed = Arc::new(catalogue.succeed(&self.catalogue));
        self.catalogue = Arc::new(catalogue);
        self.songs = Arc::new(warehouse.songs);
        self.talents = Talents::new(&warehouse.talents, &self.achievements, &self.catalogue);
        self.stock_with(warehouse.stock);
        for guest in self.sessions.values_mut().filter_map(Session::guest) {
            for item in guest.furniture.all_mut() {
                if let Some(to) = changed.get(&item.definition.id) {
                    item.redefine(to);
                }
            }
        }
        for &room in self.open.keys() {
            self.tell_room(room, Command::Redefine(Arc::clone(&changed)));
        }
    }

    /// The hotel is set differently from now on. Rooms that are open go by what held when they were opened, but for
    /// what wired can get people further with, and what
    /// is only settled when the hotel opens stays as it is.
    fn be_run_as(&mut self, house: House, now: Moment) {
        let before = std::mem::replace(&mut self.house, house);
        if before.reports != self.house.reports {
            self.house.reports.take_hold();
        }
        let payday = &mut self.house.payday;
        payday.next = payday.next_as_set(before.payday.next, now.seconds());
        self.editor.follow(&self.house.chat);
        if before.money.payouts != self.house.money.payouts {
            self.paydays = paydays(&self.house.money.payouts, now.instant);
        }
        if before.club.looks_every != self.house.club.looks_every {
            self.clubs_at = self.looks_at_clubs(now.instant);
        }
        if before.respect.every != self.house.respect.every && self.day_ends_at.is_some() {
            self.day_ends_at = Some(now.instant);
        }
        self.equip_rooms();
        self.teach_wired();
    }

    /// Tells the open rooms what is settled about single sorts of furniture, as some of it is no longer what it was.
    fn equip_rooms(&self) {
        let gear = self.gear();
        for &room in self.open.keys() {
            self.tell_room(room, Command::Equip(gear.clone()));
        }
    }

    /// Has everybody in the hotel hold what their rank does now, and gives back how many they are.
    fn hand_out_ranks(&mut self, now: Moment) -> usize {
        let people = self.everybody();
        for id in &people {
            let Some(session) = self.sessions.get_mut(id) else {
                continue;
            };
            let Some(guest) = session.guest() else {
                continue;
            };
            let rank = self
                .ranks
                .find(guest.account.rank.id)
                .or_else(|| self.ranks.find(FIRST_RANK));
            if let Some(rank) = rank {
                guest.hold(rank);
            }
            let packet = permissions(&guest.account, now.seconds());
            session.send(packet);
        }
        for &id in &people {
            self.refresh_rights(id, now);
        }
        people.len()
    }

    /// Has the hotel close at a time everybody is told of, or stay open after all.
    pub(super) fn announce_closing(&mut self, by: &Typist, typed: &Typed, now: Moment) {
        let (minutes, reason) = match Closing::read(typed) {
            Closing::In { minutes, reason } => (minutes, reason),
            Closing::Cancel => {
                match self.closes_at.take() {
                    Some(_) => self.answer(
                        by,
                        "commands.succes.cmd_shutdown.cancelled",
                        "The pending shutdown has been cancelled.",
                    ),
                    None => self.answer(
                        by,
                        "commands.error.cmd_shutdown.none_pending",
                        "There is no pending shutdown to cancel.",
                    ),
                }
                return;
            }
            Closing::Unclear => {
                self.answer(
                    by,
                    "commands.error.cmd_shutdown.usage",
                    "Usage: :shutdown <minutes 1-1440> [reason], :shutdown now [reason] or \
                     :shutdown cancel",
                );
                return;
            }
        };
        let announcement = match reason {
            None => packet::closing(minutes),
            Some(reason) => packet::alert(&format!(
                "<b>{}</b> \r\n{}\r\n{}: <b>{reason}</b>\r\r- {}",
                self.texts.say("generic.warning", "WARNING!"),
                self.say_about(
                    "generic.shutdown",
                    "The server is shutting down. All changes made from now on may not get saved!",
                    ("%minutes%", &minutes.to_string()),
                ),
                self.texts
                    .say("generic.reason.specified", "Reason specified"),
                by.name,
            )),
        };
        tracing::info!(user = by.user, minutes, "the hotel is told to close");
        self.tell_each(self.everybody(), &announcement);
        let wait = Duration::from_secs(u64::from(minutes).saturating_mul(60));
        self.closes_at = now.instant.checked_add(wait);
    }
}
