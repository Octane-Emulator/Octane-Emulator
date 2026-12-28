//! Coming in and going out.

use polaris_net::ConnectionId;
use polaris_protocol::{Packet, WriteError};
use polaris_session::{LoginAttempt, Policy, admit};

use super::{Hotel, Message, Moment};
use crate::account::{Account, Ban, packet as account_packet};
use crate::achievement;
use crate::club::Club;
use crate::club::packet::Occasion;
use crate::effect::{Closet, packet as effect};
use crate::friend::Friend;
use crate::guild::invitation::packet as invitation;
use crate::moderation;
use crate::room::estate::packet as estate;
use crate::session::packet::{self, Dismissal};
use crate::session::{Guest, Stage};
use crate::store::{Login, StoreError};
use crate::{habbicon, lending, newcomer};

/// A user, as a key at the desk. What is asked for a connection has keys of its own, and the two may
/// meet: they then only wait for each other.
pub(super) fn key(user: i32) -> u64 {
    u64::from(user.unsigned_abs())
}

/// How somebody who is in no room yet stands with the builders' club.
fn standing_of_builder(account: &Account, now: Moment) -> Result<Packet, WriteError> {
    let club = &account.builders;
    lending::packet::standing(lending::packet::Standing {
        left: club.left(now.seconds()),
        most: account.allotment.most(club.runs(now.seconds())),
        is_watched: false,
        may_place: false,
    })
}

impl Hotel {
    /// Somebody offers a ticket.
    pub(super) fn log_in(&mut self, id: ConnectionId, ticket: &str, now: Moment) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let attempt = LoginAttempt {
            release: &session.release,
            encrypted: false,
            already_authenticated: !matches!(session.stage, Stage::Greeting),
            ticket,
            login_blocked: self.limits.is_login_blocked(session.visitor, now.instant),
        };
        let policy = Policy {
            allowed_releases: &self.house.releases,
            encryption_required: false,
        };
        let ticket = match admit(&attempt, &policy) {
            Ok(ticket) => ticket,
            Err(refusal) => {
                tracing::info!(address = %session.caller.address, %refusal, "login refused");
                self.check_out(id, now);
                if let Some(session) = self.sessions.get_mut(&id) {
                    session.dismiss();
                }
                return;
            }
        };

        session.stage = Stage::Checking;
        session.ticket = Some(ticket.clone());
        let caller = session.caller.clone();
        self.desk.ask(
            id.get(),
            move |store| store.redeem(&ticket, &caller, now.seconds()),
            move |login| Message::TicketChecked { id, login },
        );
    }

    /// The ticket has been looked up.
    pub(super) fn ticket_checked(
        &mut self,
        id: ConnectionId,
        login: Result<Login, StoreError>,
        now: Moment,
    ) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        if !matches!(session.stage, Stage::Checking) {
            return;
        }
        let address = session.caller.address;
        match login {
            Err(error) => {
                tracing::error!(%error, "a login could not be looked up");
                session.drop_line();
            }
            Ok(Login::UnknownTicket) => {
                tracing::info!(%address, "login refused: nobody has this ticket");
                self.limits
                    .record_failed_login(session.visitor, now.instant);
                session.dismiss();
            }
            Ok(Login::Banned(ban)) => {
                tracing::info!(%address, user = ?ban.user, "login refused: banned");
                if let Some(user) = ban.user {
                    session.send(packet::banned(user, &ban, now.seconds()));
                }
                session.dismiss();
            }
            Ok(Login::Known(account)) => {
                let maintenance = &self.office.maintenance;
                if !maintenance.lets_in(account.rank.id) {
                    tracing::info!(user = account.id, "login refused: closed for maintenance");
                    session.send(maintenance.refused(now.seconds(), &self.house.timezone));
                    session.dismiss();
                    return;
                }
                self.check_in(id, *account, now);
            }
        }
    }

    /// Somebody is let in. Were they in already, somewhere else, they are not any more.
    fn check_in(&mut self, id: ConnectionId, mut account: Account, now: Moment) {
        let user = account.id;
        let name = account.name.to_lowercase();
        if let Some(&earlier) = self.connections.get(&user) {
            self.check_out(earlier, now);
            if let Some(session) = self.sessions.get_mut(&earlier) {
                session.send(packet::dismissed(Dismissal::LoggedInElsewhere));
                session.dismiss();
            }
        }

        let wardrobe = self.wardrobe_of(&account);
        let offered = crate::command::packet::offered(&self.offered_commands(account.rank.id));
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let mut closet = Closet::new(account.effects.clone(), account.rank.effect);
        let over = closet.end(now.seconds());
        let icons = account.icons.take();
        let icons = icons.as_deref().map(|album| {
            let new = habbicon::packet::unseen(album);
            [Some(habbicon::packet::own(album)), new]
        });
        for packet in [
            packet::logged_in(),
            account_packet::home_room(&account, &self.house),
            effect::all(&closet, now.seconds()),
            wardrobe,
        ]
        .into_iter()
        .chain(icons.into_iter().flatten().flatten())
        .chain([
            effect::wears(closet.wears()),
            newcomer::packet::novelty(self.house.newcomers.novelty(
                account.joined,
                now.seconds(),
                account.tour.is_through(),
            )),
            account_packet::permissions(&account, now.seconds()),
            offered,
            packet::availability(),
            packet::ping(),
            packet::notices(self.house.notices),
            packet::customs(&self.house.customs, &self.house.mentions.words),
            account_packet::achievement_score(&account),
            packet::first_of_the_day(account.last_here, now.seconds()),
            crate::furniture::packet::mystery_colours(self.house.mystery_colours),
            standing_of_builder(&account, now),
            moderation::packet::topics(&self.watch.book),
            estate::favourites(
                &account.favourites,
                self.house.estate.favourites_for(&account.rank),
            ),
            crate::arcade::packet::games(),
            crate::arcade::packet::plays_left(3, 100),
        ]) {
            session.send(packet);
        }
        tracing::info!(user, name = account.name, "in");
        let own = account.own.clone();
        let mut guest = Guest::new(account);
        guest.closet = closet;
        guest.club_told_at = now.seconds();
        guest.came_at = now.seconds();
        session.stage = Stage::In(Box::new(guest));
        self.connections.insert(user, id);
        self.census.count_people(self.connections.len());
        self.names.insert(name, id);

        let caller = session.caller.clone();
        self.write_down_ends(user, over);
        self.await_effects(now);
        self.await_ends(&own, now);
        self.desk.note(key(user), "who came in", move |store| {
            store.came_in(user, &caller, now.seconds())
        });
        self.strip_of_ranks(id);
        self.tell_standing(id, Club::Habbo.name(), Occasion::Arrival, now);
        if self.office.maintenance.is_on {
            self.tell(id, self.closed_notice(false, now));
        }
        self.hand_out_tools(id, now);
        self.greet_member(id, now);
        self.greet_builder(id, now);
        self.tell_friends(id);
        self.read_belongings(id, user, now);
        self.hold_out_deal(id, now);
        self.tell(id, achievement::packet::levels(&self.achievements));
        self.tell_talents(id);
        self.tell_safety(id);
        self.tell_tracks(id, false, now);
        self.tell_tasks_at_the_door(id, now);
        self.tell_tracked_quest(id, now);
        if let Some(guest) = self.guest(id) {
            self.tell(id, invitation::count(guest.account.invitations));
        }
        self.receive_newcomer(id);
        self.pick_up_where_left(id, now);
        self.count_arrival(id, now);
        self.hang_calendar(id, now);
    }

    /// Whoever is on a connection is no longer in the hotel. The connection is left as it is.
    pub(super) fn check_out(&mut self, id: ConnectionId, now: Moment) {
        self.step_out(id);
        self.leave_duty(id, now);
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some(guest) = session.guest() else {
            return;
        };
        let user = guest.account.id;
        let seconds = now.seconds().saturating_sub(guest.came_at);
        if let Some(room) = guest.waits_at {
            self.leave_bell(id, room);
        }
        // Those behind them are told once somebody goes in.
        self.lines.leave_all(user, 0);
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some(guest) = session.guest() else {
            return;
        };
        self.names.remove(&guest.account.name.to_lowercase());
        let who = Friend::new(&guest.account);
        let friends: Vec<i32> = guest.account.friends.friends.keys().copied().collect();
        session.stage = Stage::Over;
        self.connections.remove(&user);
        self.tell_these_friends(&friends, &who);
        self.census.count_people(self.connections.len());
        tracing::info!(user, "out");
        self.desk.note(key(user), "who went out", move |store| {
            store.went_out(user, seconds, now.seconds())
        });
    }

    /// Tells a client who it is.
    pub(super) fn introduce(&mut self, id: ConnectionId) {
        let Some(session) = self.sessions.get(&id) else {
            return;
        };
        let Stage::In(guest) = &session.stage else {
            return;
        };
        let account = &guest.account;
        session.send(account_packet::user_data(account, &self.house));
        session.send(account_packet::perks(account, &self.house));
        session.send(account_packet::preferences(account));
    }

    /// A client says which machine it is on. Most do so before logging in.
    pub(super) fn machine(&mut self, id: ConnectionId, machine: String, now: Moment) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        if session.caller.machine == machine {
            return;
        }
        session.caller.machine = machine;
        let caller = session.caller.clone();
        let user = match &session.stage {
            Stage::In(guest) => guest.account.id,
            Stage::Greeting | Stage::Checking | Stage::Over => return,
        };

        self.desk.ask(
            key(user),
            move |store| {
                store.is_on_machine(user, &caller.machine)?;
                store.ban(user, &caller, now.seconds())
            },
            move |ban| Message::MachineChecked { id, ban },
        );
    }

    /// The bans have been looked up for the machine somebody turned out to be on.
    pub(super) fn machine_checked(
        &mut self,
        id: ConnectionId,
        ban: Result<Option<Ban>, StoreError>,
        now: Moment,
    ) {
        match ban {
            Ok(None) => {}
            Ok(Some(ban)) => {
                tracing::info!(connection = id.get(), user = ?ban.user, "shown out: banned");
                self.check_out(id, now);
                if let Some(session) = self.sessions.get_mut(&id) {
                    session.dismiss();
                }
            }
            Err(error) => tracing::error!(%error, "a machine could not be looked up"),
        }
    }
}
