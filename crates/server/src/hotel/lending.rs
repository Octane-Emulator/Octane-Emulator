//! The builders' club: putting down what it lends, and seeing to who is in it.

use polaris_game::furniture::packet as room_packet;
use polaris_game::furniture::placing::Refusal;
use polaris_game::furniture::{Mount, WallPlace};
use polaris_game::{Command, Direction, ItemId, Placement, Position, VisitId};
use polaris_net::ConnectionId;

use super::finery::objection;
use super::ledger::MOVABLES;
use super::{Hotel, Moment};
use crate::club::Membership;
use crate::furniture::packet::out_of_date;
use crate::furniture::{Make, StoredItem, coloured};
use crate::lending::packet::{self, Aim, Standing};
use crate::lending::{Builder, Front, Loan, Looked, Turn};
use crate::room::estate::packet::notice;
use crate::room::{Access, GroupRank, RoomRecord};
use crate::session::{LendingRequest, LoanWish};
use crate::shop::notice::{self as till, notice as notice_with};
use crate::shop::{Offer, Wing};
use crate::store::{Store, StoreError};

/// How long before somebody's time in the club is over they hear of it, in seconds.
const ENDS_SOON: i64 = 72 * 3600;
/// The box that whoever owns it lets others in with, which is not lent.
const SPEAKS_FOR_ITS_OWNER: &str = "wf_xtra_var_web_api";

/// Where somebody is who may want something on loan.
#[derive(Debug, Clone, Copy)]
struct Site {
    user: i32,
    room: i32,
    visit: VisitId,
    /// Whether the room is theirs.
    is_owner: bool,
    /// The group whose head they may borrow for here, if that one is in the club.
    guild: Option<i32>,
    /// Whether there is somebody else.
    is_watched: bool,
}

/// What the database knows of who wants something on loan.
#[derive(Debug, Clone, Copy)]
struct Known {
    /// On whose account they may have something here, if they may, and how that one stands with the club.
    account: Option<(i32, Builder)>,
    /// How they themselves do.
    own: Builder,
    /// Whether the owner of the room is in the club.
    owner_is_member: bool,
}

/// On whose account somebody has something on loan where they are, or nobody's if they may not have it there.
fn borrower(store: &dyn Store, site: &Site, now: i64) -> Result<Option<i32>, StoreError> {
    if site.is_owner {
        return Ok(Some(site.user));
    }
    let Some(guild) = site.guild else {
        return Ok(None);
    };
    let Some(head) = store.head_of_guild(guild)?.filter(|&head| head > 0) else {
        return Ok(None);
    };
    Ok(store.builder(head, now)?.is_member.then_some(head))
}

/// Whether a floor has this square, even if nobody can stand on it.
fn has_square(squares: &str, x: i32, y: i32) -> bool {
    let mut rows = squares.split(['\r', '\n']).filter(|row| !row.is_empty());
    let width = rows.next().map_or(0, str::len);
    let height = rows.count().saturating_add(1);
    let is_within = |at: i32, most: usize| usize::try_from(at).is_ok_and(|at| at < most);
    is_within(x, width) && is_within(y, height)
}

/// Whether somebody's room is hidden once there is something on loan in it.
fn would_hide(room: &RoomRecord, owner_is_member: bool) -> bool {
    !room.is_locked_for_loans && room.access != Access::Invisible && !owner_is_member
}

/// Where a client wants something, if that is anywhere.
fn aimed(aim: &Aim) -> Option<Placement> {
    match aim {
        &Aim::Floor(x, y, rotation) => {
            let position = Position::new(u16::try_from(x).ok()?, u16::try_from(y).ok()?);
            Some(Placement::Floor(
                position,
                Direction::from_rotation(rotation),
            ))
        }
        Aim::Wall(place) => WallPlace::parse(place).map(Placement::Wall),
    }
}

impl Hotel {
    /// A client asks something of the club.
    pub(super) fn attend_lending(
        &mut self,
        id: ConnectionId,
        request: LendingRequest,
        now: Moment,
    ) {
        match request {
            LendingRequest::Count => self.tell_builder(id, now),
            LendingRequest::Place(wish) => self.wish_for_loan(id, wish, now),
        }
    }

    /// Where somebody is, as far as the club goes.
    fn site(&self, id: ConnectionId, now: Moment) -> Option<Site> {
        let guest = self.guest(id)?;
        let stay = guest.stay()?;
        let user = guest.account.id;
        let record = &self.open.get(&stay.room)?.record;
        let is_member = guest.account.builders.runs(now.seconds());
        let leads = matches!(
            stay.standing.group,
            Some(GroupRank::Owner | GroupRank::Admin)
        );
        let guild = record.group.as_ref().filter(|_| leads && is_member);
        Some(Site {
            user,
            room: stay.room,
            visit: stay.visit,
            is_owner: record.owner_id == user,
            guild: guild.map(|guild| guild.id),
            is_watched: self.is_watched(stay.room, user),
        })
    }

    /// Whether there is anybody else in a room, of those who may not go everywhere.
    fn is_watched(&self, room: i32, user: i32) -> bool {
        self.people_in(room).into_iter().any(|other| {
            self.guest(other).is_some_and(|other| {
                let rank = &other.account.rank;
                let goes_anywhere =
                    rank.holds("acc_enteranyroom") || rank.holds("acc_anyroomowner");
                other.account.id != user && !goes_anywhere
            })
        })
    }

    /// Tells somebody how they stand with the club.
    fn tell_standing_of_builder(
        &self,
        id: ConnectionId,
        site: Option<Site>,
        may_place: bool,
        now: Moment,
    ) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let builders = &guest.account.builders;
        let is_member = builders.runs(now.seconds());
        let standing = Standing {
            left: builders.left(now.seconds()),
            most: guest.account.allotment.most(is_member),
            is_watched: !is_member && site.is_some_and(|site| site.is_owner && site.is_watched),
            may_place,
        };
        self.tell(id, packet::standing(standing));
    }

    /// Tells the owner of a room, if they are in it, that somebody has come or gone.
    pub(super) fn tell_owner_of_visitors(&self, room: i32, now: Moment) {
        let owner = self.open.get(&room).map(|open| open.record.owner_id);
        let Some(id) = owner.and_then(|owner| self.here(owner)) else {
            return;
        };
        let site = self.site(id, now).filter(|site| site.room == room);
        if site.is_some() {
            self.tell_standing_of_builder(id, site, true, now);
        }
    }

    /// Tells somebody how much they have on loan and may have, and does something after that.
    fn tell_builder_and(
        &self,
        id: ConnectionId,
        now: Moment,
        then: impl FnOnce(&mut Self) + Send + 'static,
    ) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        let (site, at) = (self.site(id, now), now.seconds());
        self.ask_then(
            MOVABLES,
            move |store| {
                let borrower = site.map(|site| borrower(store, &site, at)).transpose()?;
                Ok((store.builder(user, at)?, borrower.flatten()))
            },
            move |hotel, known, now| {
                match known {
                    Ok((builder, borrower)) => {
                        hotel.tell(id, packet::placed(builder.placed));
                        hotel.tell_standing_of_builder(id, site, borrower.is_some(), now);
                    }
                    Err(error) => tracing::error!(user, %error, "what they borrow is not known"),
                }
                then(hotel);
            },
        );
    }

    /// Tells somebody how much they have on loan and may have.
    pub(super) fn tell_builder(&self, id: ConnectionId, now: Moment) {
        self.tell_builder_and(id, now, |_| ());
    }

    /// Tells everybody in a room who borrows on the account of somebody, and that one wherever they are.
    fn tell_borrowers(&self, room: i32, account: i32, now: Moment) {
        let sites = self.people_in(room).into_iter();
        let sites: Vec<_> = sites
            .filter_map(|id| Some((id, self.site(id, now)?)))
            .filter(|(_, site)| site.user == account || !site.is_owner && site.guild.is_some())
            .collect();
        let at = now.seconds();
        self.ask_then(
            MOVABLES,
            move |store| {
                let mut told = Vec::new();
                for (id, site) in sites {
                    let whose = borrower(store, &site, at)?.unwrap_or(site.user);
                    if whose == account {
                        told.push((id, site.user));
                    }
                }
                Ok(told)
            },
            move |hotel, told, now| {
                let told = told
                    .inspect_err(|error| tracing::error!(room, %error, "who borrows is not known"))
                    .unwrap_or_default();
                for &(id, _) in &told {
                    hotel.tell_builder(id, now);
                }
                if let Some(id) = hotel.here(account)
                    && !told.iter().any(|&(_, user)| user == account)
                {
                    hotel.tell_builder(id, now);
                }
            },
        );
    }

    /// Somebody would like to put something down.
    fn wish_for_loan(&self, id: ConnectionId, wish: LoanWish, now: Moment) {
        let is_anywhere = match &wish.aim {
            Aim::Floor(_, _, rotation) => (0..8).contains(rotation),
            Aim::Wall(place) => WallPlace::parse(place).is_some(),
        };
        if !is_anywhere {
            return self.tell(id, room_packet::refusal(Refusal::NoSpace));
        }
        let Some(site) = self.site(id, now) else {
            return self.tell(id, room_packet::refusal(Refusal::NoRights));
        };
        if self
            .guest(id)
            .is_some_and(|guest| guest.account.builds_nothing())
        {
            return self.tell(id, room_packet::refusal(Refusal::NoRights));
        }
        let owner = self.open.get(&site.room).map(|open| open.record.owner_id);
        let (owner, at) = (owner.unwrap_or_default(), now.seconds());
        self.ask_then(
            MOVABLES,
            move |store| {
                let account = borrower(store, &site, at)?;
                Ok(Known {
                    account: account
                        .map(|user| Ok::<_, StoreError>((user, store.builder(user, at)?)))
                        .transpose()?,
                    own: store.builder(site.user, at)?,
                    owner_is_member: store.builder(owner, at)?.is_member,
                })
            },
            move |hotel, known, now| match known {
                Ok(known) => hotel.weigh_loan(id, site, &wish, known, now),
                Err(error) => {
                    tracing::error!(user = site.user, %error, "nothing is lent");
                    hotel.tell(id, room_packet::refusal(Refusal::NoSpace));
                }
            },
        );
    }

    /// It is known on whose account somebody borrows: they have it, or hear why not.
    fn weigh_loan(&self, id: ConnectionId, site: Site, wish: &LoanWish, known: Known, now: Moment) {
        if self.whereabouts(id) != Some((site.room, site.visit)) {
            return self.tell(id, room_packet::refusal(Refusal::NoRights));
        }
        let Some((borrower, builder)) = known.account else {
            self.tell(
                id,
                objection("builder.placement_widget.error.not_group_admin"),
            );
            return self.tell_builder(id, now);
        };
        if builder.is_full() {
            self.tell(id, objection("room.error.max_furniture"));
            return self.tell_builder(id, now);
        }
        if !known.own.is_member && self.is_watched(site.room, site.user) {
            return self.tell(id, objection("builder.placement_widget.error.visitors"));
        }
        let loan = self.loan_of(site.room, borrower, wish);
        let at = aimed(&wish.aim);
        let (Some(loan), Some(at)) = (loan, at) else {
            return self.tell(id, room_packet::refusal(Refusal::NoSpace));
        };
        let record = self.open.get(&site.room).map(|open| &open.record);
        if !wish.is_sure && record.is_some_and(|room| would_hide(room, known.owner_is_member)) {
            let which = (wish.page, wish.offer);
            return self.tell(id, packet::warning(which, &wish.details, &wish.aim));
        }
        self.ask_then(
            MOVABLES,
            move |store| store.lend(&loan),
            move |hotel, lent, now| match lent {
                Ok(Some(item)) => hotel.put_loan_down(id, site, item, at, now),
                Ok(None) => hotel.tell(id, room_packet::refusal(Refusal::NoSpace)),
                Err(error) => {
                    tracing::error!(user = site.user, %error, "nothing is lent");
                    hotel.tell(id, room_packet::refusal(Refusal::NoSpace));
                }
            },
        );
    }

    /// What somebody is to have on loan, if the club lends it and it can be where they want it.
    fn loan_of(&self, room: i32, borrower: i32, wish: &LoanWish) -> Option<Loan> {
        let offer: &Offer = self.shop.offer(Wing::Builders, wish.offer)?;
        let &[article] = offer.articles.as_slice() else {
            return None;
        };
        if offer.record.amount != 1 {
            return None;
        }
        let piece = self.catalogue.article(article)?;
        let definition = &piece.definition;
        let fits = match &wish.aim {
            &Aim::Floor(x, y, _) => {
                let squares = &self.open.get(&room)?.record.model.squares;
                definition.mount == Mount::Floor && has_square(squares, x, y)
            }
            Aim::Wall(_) => definition.mount == Mount::Wall,
        };
        if !fits || definition.name.eq_ignore_ascii_case(SPEAKS_FOR_ITS_OWNER) {
            return None;
        }
        let state = if piece.make == Make::Coloured {
            coloured(&definition.name, &wish.details)
        } else if wish.details.is_empty() {
            offer.record.details.clone()
        } else {
            wish.details.clone()
        };
        Some(Loan {
            borrower,
            room,
            article,
            state,
        })
    }

    /// Something is lent, and is to be put down.
    fn put_loan_down(
        &mut self,
        id: ConnectionId,
        site: Site,
        stored: StoredItem,
        at: Placement,
        now: Moment,
    ) {
        let number = stored.id;
        let is_there = self.whereabouts(id) == Some((site.room, site.visit));
        let open = self.open.get_mut(&site.room).filter(|_| is_there);
        let item = open.and_then(|open| {
            let place = open.next_loan;
            open.next_loan = place.wrapping_add(1);
            self.catalogue.lent(stored, place, now.seconds())
        });
        let Some(item) = item else {
            return self.forget_loan(number);
        };
        self.studio.show([&item.definition]);
        self.tell_room(site.room, Command::Place(site.visit, Box::new(item), at));
    }

    /// Something that was lent has not been put down after all.
    pub(super) fn forget_loan(&self, item: i32) {
        self.desk
            .note(MOVABLES, "what was not lent after all", move |store| {
                store.end_loan(item).map(|_| ())
            });
    }

    /// Something on loan stands in a room.
    pub(super) fn loan_placed(&self, room: i32, borrower: i32, now: Moment) {
        self.look_over(
            room,
            move |hotel, now| hotel.tell_borrowers(room, borrower, now),
            now,
        );
    }

    /// Something on loan is out of a room, and is nobody's.
    pub(super) fn loan_over(&self, room: i32, item: ItemId, now: Moment) {
        let (item, at) = (item.get(), now.seconds());
        self.ask_then(
            MOVABLES,
            move |store| Ok((store.end_loan(item)?, store.look_over(room, at)?)),
            move |hotel, over, now| match over {
                Ok((borrower, looked)) => {
                    hotel.room_looked_over(looked);
                    if let Some(borrower) = borrower {
                        hotel.tell_borrowers(room, borrower, now);
                    }
                }
                Err(error) => tracing::error!(item, %error, "is still lent"),
            },
        );
    }

    /// Has a room be hidden for what is in it, or shown again, and does something after that.
    fn look_over(
        &self,
        room: i32,
        then: impl FnOnce(&mut Self, Moment) + Send + 'static,
        now: Moment,
    ) {
        let at = now.seconds();
        self.ask_then(
            MOVABLES,
            move |store| store.look_over(room, at),
            move |hotel, looked, now| {
                match looked {
                    Ok(looked) => hotel.room_looked_over(looked),
                    Err(error) => tracing::error!(room, %error, "is as open as it was"),
                }
                then(hotel, now);
            },
        );
    }

    /// A room is hidden or not from now on, which its owner hears of.
    fn room_looked_over(&mut self, looked: Option<Looked>) {
        let Some(Looked {
            room,
            owner,
            front,
            turn,
        }) = looked
        else {
            return;
        };
        self.turn_front(room, front);
        let text = match turn {
            Turn::None => return,
            Turn::Hidden => "builders_club.room_locked",
            Turn::Shown => "builders_club.room_unlocked",
        };
        if let Some(id) = self.here(owner) {
            self.tell(id, notice(text));
        }
    }

    /// Notes how open a room is, if it is one that people are in.
    fn turn_front(&mut self, room: i32, front: Front) {
        if let Some(open) = self.open.get_mut(&room) {
            open.record.access = front.access;
            open.record.is_locked_for_loans = front.is_hidden;
        }
    }

    /// The same for all the rooms of somebody. Says how many are not as they were.
    fn rooms_looked_over(&mut self, looked: &[Looked]) -> usize {
        for one in looked {
            self.turn_front(one.room, one.front);
        }
        let turned = looked.iter().filter(|one| one.turn != Turn::None);
        turned.count()
    }

    /// Whether somebody is kept out of a room that is hidden for what is in it. They hear so, and so does its owner.
    pub(super) fn is_kept_from_loans(&self, id: ConnectionId, room: &RoomRecord) -> bool {
        let Some(guest) = self.guest(id).filter(|_| room.is_locked_for_loans) else {
            return false;
        };
        let account = &guest.account;
        let rank = &account.rank;
        if account.id == room.owner_id
            || rank.holds("acc_anyroomowner")
            || rank.holds("acc_enteranyroom")
        {
            return false;
        }
        if let Some(owner) = self.here(room.owner_id) {
            let who = [("USERNAME", account.name.as_str())];
            let text = "builders_club.visit_denied_for_owner";
            self.tell(owner, notice_with(text, &who));
        }
        let text = "notification.builders_club.visit_denied_for_visitor.message";
        self.tell(id, packet::alert(text));
        true
    }

    /// Somebody has come in: their rooms are looked over, and they hear if their time in the club is over or nearly so.
    pub(super) fn greet_builder(&self, id: ConnectionId, now: Moment) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        let at = now.seconds();
        self.ask_then(
            MOVABLES,
            move |store| {
                Ok((
                    store.look_over_rooms_of(user, at)?,
                    store.has_loans_in_rooms_of(user)?,
                ))
            },
            move |hotel, looked, now| {
                let Ok((looked, has_loans)) = looked.inspect_err(
                    |error| tracing::error!(user, %error, "their rooms are as open as they were"),
                ) else {
                    return;
                };
                hotel.rooms_looked_over(&looked);
                let builders = hotel.guest(id).map(|guest| guest.account.builders);
                match builders {
                    Some(club) if club.runs(now.seconds()) => {
                        if club.left(now.seconds()) <= ENDS_SOON {
                            let text = "expiring.bc.membership.description";
                            hotel.tell(id, packet::alert(text));
                        }
                    }
                    Some(club) if club.first.is_some() => hotel.tell_is_over(id, has_loans),
                    _ => {}
                }
            },
        );
    }

    /// Tells somebody that their time in the club is over.
    fn tell_is_over(&self, id: ConnectionId, has_loans: bool) {
        let text = if has_loans {
            "notification.builders_club.membership_expired.message"
        } else {
            "notification.builders_club.membership_expired.message_no_rooms"
        };
        self.tell(id, packet::alert(text));
    }

    /// Somebody is in the club from now on, or for longer. When they have paid for it they hear that they have it, after
    /// all the rest.
    pub(super) fn let_in_builder(
        &mut self,
        id: ConnectionId,
        (membership, is_new): (Membership, bool),
        is_bought: bool,
        now: Moment,
    ) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        guest.account.builders = membership;
        let (user, at) = (guest.account.id, now.seconds());
        self.ask_then(
            MOVABLES,
            move |store| store.look_over_rooms_of(user, at),
            move |hotel, looked, now| {
                let looked = looked
                    .inspect_err(
                        |error| tracing::error!(user, %error, "their rooms are as open as they were"),
                    )
                    .unwrap_or_default();
                if hotel.rooms_looked_over(&looked) > 0 {
                    hotel.tell(id, notice("builders_club.room_unlocked"));
                }
                let most = hotel.guest(id).map(|guest| {
                    let account = &guest.account;
                    account
                        .allotment
                        .most(account.builders.runs(now.seconds()))
                });
                let text = if is_new {
                    "builders_club.membership_made"
                } else {
                    "builders_club.membership_extended"
                };
                let most = most.unwrap_or_default().to_string();
                hotel.tell(id, notice_with(text, &[("FURNI_LIMIT", most.as_str())]));
                hotel.tell_builder_and(id, now, move |hotel| {
                    if is_bought {
                        hotel.tell(id, till::done());
                        hotel.tell(id, out_of_date());
                    }
                });
            },
        );
    }

    /// Somebody has bought room for more.
    pub(super) fn widened(&self, id: ConnectionId, now: Moment) {
        self.tell_builder_and(id, now, move |hotel| {
            hotel.tell(id, till::done());
            hotel.tell(id, out_of_date());
        });
    }

    /// Sees to those whose time in the club is over.
    pub(super) fn close_builders_club(&mut self, now: Moment) {
        let at = now.seconds();
        let out = self.connections.values().copied().filter(|&id| {
            self.guest(id).is_some_and(|guest| {
                let club = &guest.account.builders;
                club.is_open && club.until < at
            })
        });
        for id in out.collect::<Vec<_>>() {
            let Some(guest) = self.guest_mut(id) else {
                continue;
            };
            guest.account.builders.is_open = false;
            let user = guest.account.id;
            self.ask_then(
                MOVABLES,
                move |store| {
                    store.leave_builders(user, at)?;
                    let looked = store.look_over_rooms_of(user, at)?;
                    Ok((looked, store.has_loans_in_rooms_of(user)?))
                },
                move |hotel, over, now| match over {
                    Ok((looked, has_loans)) => {
                        hotel.rooms_looked_over(&looked);
                        hotel.tell_is_over(id, has_loans);
                        hotel.tell_builder(id, now);
                    }
                    Err(error) => tracing::error!(user, %error, "is still a builder"),
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::has_square;

    #[test]
    fn a_floor_has_the_squares_that_nobody_can_stand_on_as_well() {
        let squares = "xxx\r\nx00\r\n";
        assert!(has_square(squares, 0, 0) && has_square(squares, 2, 1));
        assert!(!has_square(squares, 3, 0) && !has_square(squares, 0, 2));
        assert!(!has_square(squares, -1, 0) && !has_square("", 0, 0));
    }
}
