//! People who take another name.

use octane_game::Command;
use octane_game::room::packet::renamed as seen_as;
use octane_game::room::profile::Introduction;
use octane_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment};
use crate::naming::{Sale, Verdict, is_written_well, measure, packet};
use crate::prize::luck;
use crate::purse::Currency;
use crate::purse::packet::credits;
use crate::session::NamingRequest;

/// How many other names are thought of for one that is taken.
const INSTEAD: usize = 4;

impl Hotel {
    /// Somebody asks something about another name.
    pub(super) fn name_anew(&mut self, id: ConnectionId, request: NamingRequest, now: Moment) {
        let Some(guest) = self.guest(id) else { return };
        let is_allowed = guest.account.may_change_name;
        match request {
            NamingRequest::Check(name) if is_allowed => self.check_name(id, name),
            NamingRequest::Take(name) if is_allowed => self.take_name(id, name, now),
            NamingRequest::Check(_) | NamingRequest::Take(_) => {}
            NamingRequest::Offer => self.offer_naming(id),
            NamingRequest::Buy => self.sell_naming(id, now),
            NamingRequest::Kept => self.show_kept_names(id, None),
            NamingRequest::LetGo(kept) => self.show_kept_names(id, Some(kept)),
        }
    }

    fn check_name(&self, id: ConnectionId, name: String) {
        let measured = measure(&name);
        if measured != Verdict::Free {
            self.tell(id, packet::checked(measured, &name, &[]));
            return;
        }
        let Some(guest) = self.guest(id) else { return };
        let user = guest.account.id;
        let is_own = is_same(&guest.account.name, &name);
        let asked = name.clone();
        self.ask_then(
            key(user),
            move |store| Ok(is_own || store.is_called(&asked, user)?),
            move |hotel, is_taken, now| match is_taken {
                Ok(true) => {
                    let mut luck = luck();
                    let instead = [(); INSTEAD].map(|()| format!("{name}{}", luck(9_999)));
                    hotel.tell(id, packet::checked(Verdict::Taken, &name, &instead));
                }
                Ok(false) => {
                    let is_clean = is_same(&hotel.reword(id, &name, now), &name);
                    let fits = is_clean && is_written_well(&name);
                    let verdict = if fits { Verdict::Free } else { Verdict::Unfit };
                    hotel.tell(id, packet::checked(verdict, &name, &[]));
                    if let Some(guest) = hotel.guest_mut(id).filter(|_| fits) {
                        guest.wanted_name = Some(name);
                    }
                }
                Err(error) => tracing::error!(user, %error, "nobody can say who has a name"),
            },
        );
    }

    fn take_name(&mut self, id: ConnectionId, name: String, now: Moment) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let old = guest.account.name.clone();
        if is_same(&old, &name) {
            // They keep theirs, and it is as if they had changed it.
            guest.account.may_change_name = false;
            self.desk
                .note(key(user), "that somebody keeps their name", move |store| {
                    store.allow_naming(user, false).map(|_| ())
                });
            self.tell(id, packet::renamed(&old));
            self.is_seen_as(id, user, &old);
            self.show_themselves(user);
            return;
        }
        if guest.wanted_name.as_ref() != Some(&name) {
            return;
        }
        let (was, wanted) = (old.clone(), name.clone());
        let at = now.seconds();
        let keeps = self.house.naming.kept > 0;
        self.ask_then(
            key(user),
            move |store| {
                Ok(!store.is_called(&wanted, user)?
                    && store.take_name(user, &was, &wanted, at, keeps)?)
            },
            move |hotel, is_theirs, _| {
                let is_theirs = is_theirs.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "somebody could not be given another name");
                    false
                });
                if is_theirs {
                    hotel.is_called(user, &old, &name);
                } else {
                    hotel.tell(id, packet::checked(Verdict::Taken, &name, &[]));
                }
            },
        );
    }

    /// Somebody is called something else from now on.
    fn is_called(&mut self, user: i32, old: &str, name: &str) {
        for open in self.open.values_mut() {
            if open.record.owner_id == user {
                name.clone_into(&mut open.record.owner_name);
            }
        }
        let Some(id) = self.here(user) else { return };
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        name.clone_into(&mut guest.account.name);
        guest.account.may_change_name = false;
        self.names.remove(&old.to_lowercase());
        self.names.insert(name.to_lowercase(), id);
        self.tell(id, packet::renamed(name));
        self.is_seen_as(id, user, name);
        self.tell_friends(id);
        self.show_themselves(user);
    }

    /// Whoever is where somebody is hears what they are called, or they themselves do when they are nowhere.
    fn is_seen_as(&self, id: ConnectionId, user: i32, name: &str) {
        if self.whereabouts(id).is_none() {
            self.tell(id, seen_as(user, 0, name));
            return;
        }
        let news = Introduction {
            name: Some(name.to_owned()),
            ..Introduction::default()
        };
        self.act(id, |visit| Command::Introduce(visit, Box::new(news)));
    }

    fn offer_naming(&self, id: ConnectionId) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        self.ask_then(
            key(user),
            move |store| store.last_naming(user),
            move |hotel, last, now| {
                let care = hotel.house.naming;
                let days = care.days_left(last.unwrap_or(0), now.seconds());
                let is_allowed = hotel
                    .guest(id)
                    .is_some_and(|guest| guest.account.may_change_name);
                hotel.tell(id, packet::offer(care.price, days, is_allowed));
            },
        );
    }

    /// Shows somebody the names that are kept for them, once one of them is let go if they want that.
    fn show_kept_names(&self, id: ConnectionId, let_go: Option<i32>) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        self.ask_then(
            key(user),
            move |store| {
                if let Some(kept) = let_go {
                    store.let_go_of_name(user, kept)?;
                }
                store.kept_names(user)
            },
            move |hotel, names, _| match names {
                Ok(names) => hotel.tell(id, packet::kept(hotel.house.naming.kept, &names)),
                Err(error) => tracing::error!(user, %error, "nobody can say which names are kept"),
            },
        );
    }

    fn sell_naming(&self, id: ConnectionId, now: Moment) {
        let Some(guest) = self.guest(id) else { return };
        let account = &guest.account;
        let user = account.id;
        let care = self.house.naming;
        let (Some(price), None) = (care.price, care.refuses(account.may_change_name, 0)) else {
            let why = care.refuses(account.may_change_name, 0);
            self.tell(id, packet::sold(why.unwrap_or(Sale::NotSold)));
            return;
        };
        let is_locked = account.is_safety_locked && price > 0;
        self.ask_then(
            key(user),
            move |store| {
                let days = care.days_left(store.last_naming(user)?, now.seconds());
                if let Some(why) = care.refuses(false, days) {
                    return Ok(Err(why));
                }
                if is_locked {
                    return Ok(Err(Sale::TooPoor));
                }
                if care.kept > 0 && has_all_kept(store.kept_names(user)?.len(), care.kept) {
                    return Ok(Err(Sale::Full));
                }
                Ok(store.buy_naming(user, price)?.ok_or(Sale::TooPoor))
            },
            move |hotel, sold, _| {
                let sold = sold.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "nobody has paid for another name");
                    Err(Sale::Failed)
                });
                match sold {
                    Ok(line) => {
                        if let Some(guest) = hotel.here(user).and_then(|id| hotel.guest_mut(id)) {
                            guest.account.may_change_name = true;
                            if let Some(line) = line {
                                guest.account.purse.settle(Currency::CREDITS, &line);
                                let told = credits(&guest.account.purse);
                                hotel.tell(id, told);
                            }
                        }
                        hotel.show_themselves(user);
                        hotel.tell(id, packet::sold(Sale::Done));
                    }
                    Err(why) => hotel.tell(id, packet::sold(why)),
                }
            },
        );
    }
}

/// Whether no more names can be kept for somebody than these.
pub(crate) fn has_all_kept(count: usize, most: i32) -> bool {
    i32::try_from(count).unwrap_or(i32::MAX) >= most
}

/// Whether two names are the same, however large their letters are.
fn is_same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}
