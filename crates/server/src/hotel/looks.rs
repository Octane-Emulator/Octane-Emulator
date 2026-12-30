//! What people look like and say of themselves.

use std::sync::Arc;

use octane_game::room::packet::looks;
use octane_game::room::profile::{Gender, GroupRole, Introduction};
use octane_game::{Command, Goal, Step};
use octane_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment};
use crate::account::Account;
use crate::account::packet::looks_like;
use crate::habits::CROCODILE;
use crate::looks::pattern::Wearer;
use crate::looks::{Fancy, Fitting, Look, is_figure, is_kept, not_theirs, packet};
use crate::navigator::trim;
use crate::session::LooksRequest;

/// The longest figure there is room for, with whatever stands around it.
const LONGEST: usize = 256;

impl Hotel {
    /// Somebody wants to be otherwise, or to see how they can be.
    pub(super) fn change_looks(&mut self, id: ConnectionId, request: LooksRequest, now: Moment) {
        match request {
            LooksRequest::Motto(motto) => self.change_motto(id, &motto, now),
            LooksRequest::Wear(gender, figure) => self.change_figure(id, gender, figure, now),
            LooksRequest::Odd(gender) => self.report_forgery(
                id,
                "scripter.warning.look.gender",
                &[("%gender%", &gender)],
                now,
            ),
            LooksRequest::Wardrobe => self.open_wardrobe(id),
            LooksRequest::Keep(Some(look)) if is_kept(look.slot, &look.figure) => {
                self.keep_look(id, look, now);
            }
            LooksRequest::Keep(_) => {}
        }
    }

    fn change_motto(&mut self, id: ConnectionId, motto: &str, now: Moment) {
        let motto = self.reword(id, motto, now);
        let motto = trim(&motto).to_owned();
        if self.house.habits.has_eggs && motto.eq_ignore_ascii_case(CROCODILE) {
            self.spot_crocodile(id, motto.clone());
        }
        if motto.encode_utf16().count() > self.house.looks.longest_motto {
            return;
        }
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        if guest.account.motto == motto {
            return;
        }
        guest.account.motto.clone_from(&motto);
        let user = guest.account.id;
        let kept = motto.clone();
        self.desk.note(
            key(user),
            "what somebody says of themselves",
            move |store| store.set_motto(user, &kept),
        );
        self.strive(user, Goal::ChangeMotto, now);
        let news = Introduction {
            motto: Some(motto),
            ..Introduction::default()
        };
        self.shows_otherwise(id, news);
        self.tell(id, packet::profile_changed(user));
        self.achieve(user, "Motto", Step::By(1));
    }

    /// Whoever is where somebody is sees that they are otherwise now, or they themselves do when they are nowhere.
    pub(super) fn shows_otherwise(&self, id: ConnectionId, news: Introduction) {
        if self.whereabouts(id).is_some() {
            self.act(id, |visit| Command::Introduce(visit, Box::new(news)));
        } else if let Some(guest) = self.guest(id) {
            // To the client they are nobody in particular then.
            self.tell(id, looks(&guest.account.profile(GroupRole::default()), -1));
        }
    }

    fn change_figure(&mut self, id: ConnectionId, gender: Gender, figure: String, now: Moment) {
        if figure.len() > LONGEST || !is_figure(&figure) {
            let length = figure.encode_utf16().count().to_string();
            self.report_forgery(
                id,
                "scripter.warning.look.figure",
                &[("%length%", &length)],
                now,
            );
            self.stays_as_they_are(id);
            return;
        }
        let Some(guest) = self.guest(id) else {
            return;
        };
        let account = &guest.account;
        let user = account.id;
        let care = &self.house.looks;
        if !care.checks_sold && !care.checks_club {
            self.wears(id, gender, figure, now);
            return;
        }
        // What the client gives away and sells is in a file, which the hotel's thread does not wait for.
        let fancy = self.fancy(&figure, Some(account), now);
        self.ask_then(
            key(user),
            move |_| Ok(fancy.is_granted()),
            move |hotel, may_wear, now| {
                if hotel.here(user) != Some(id) {
                    return;
                }
                if may_wear.unwrap_or(false) {
                    hotel.wears(id, gender, figure, now);
                } else {
                    tracing::info!(user, "somebody wants to wear what is not theirs");
                    hotel.stays_as_they_are(id);
                }
            },
        );
    }

    /// What there is to find out before somebody wears something, as far as the hotel looks at that. Whoever is not in
    /// yet has nothing.
    pub(super) fn fancy(&self, figure: &str, account: Option<&Account>, now: Moment) -> Fancy {
        let care = &self.house.looks;
        let is_in_club = account.is_some_and(|account| account.is_in_club(now.seconds()));
        let without_club = (care.checks_club && !is_in_club).then(|| figure.to_owned());
        let sets = if care.checks_sold {
            self.lacking(figure, account)
        } else {
            Vec::new()
        };
        Fancy {
            figures: Arc::clone(&self.figures),
            sets,
            without_club,
        }
    }

    /// The sets of a figure that somebody does not have, each with whether some furniture holds it.
    pub(super) fn lacking(&self, figure: &str, account: Option<&Account>) -> Vec<(i32, bool)> {
        let theirs = account.map_or_else(Vec::new, |account| self.sets_of(account));
        let is_held = |set| self.clothing.iter().any(|cloth| cloth.sets.contains(&set));
        let sets = not_theirs(figure, |_| true, &theirs).into_iter();
        sets.map(|set| (set, is_held(set))).collect()
    }

    /// The sets that are sold and that somebody has.
    fn sets_of(&self, account: &Account) -> Vec<i32> {
        let own = account
            .clothing
            .iter()
            .filter_map(|&cloth| self.clothing.get(cloth));
        let mut theirs: Vec<i32> = own.flat_map(|cloth| &cloth.sets).copied().collect();
        if self.house.collectibles.is_on {
            theirs.extend(&account.collected_parts);
        }
        theirs
    }

    /// What a figure is once everything in it is for somebody, if the hotel sees to that then.
    pub(super) fn made_over(
        &self,
        account: &Account,
        (figure, gender): (String, Gender),
        when: Fitting,
        now: Moment,
    ) -> String {
        let tailor = self.house.looks.tailor.as_ref();
        let Some(tailor) = tailor.filter(|tailor| tailor.when.contains(&when)) else {
            return figure;
        };
        let wearer = Wearer {
            gender: gender.letter(),
            is_in_club: account.is_in_club(now.seconds()),
            owns: &self.sets_of(account),
        };
        tailor.pattern.make_over(&figure, wearer)
    }

    /// Makes over what somebody wears whose time in the club is over.
    pub(super) fn undress_of_club(&mut self, id: ConnectionId, now: Moment) {
        if !self.house.looks.fits(Fitting::ClubOver) {
            return;
        }
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let worn = (account.figure.clone(), account.gender);
        let figure = self.made_over(account, worn, Fitting::ClubOver, now);
        self.come_to_look_like(id, figure, None);
    }

    /// Shows a client again what its user looks like, since it already shows what they wanted.
    fn stays_as_they_are(&self, id: ConnectionId) {
        if let Some(guest) = self.guest(id) {
            self.tell(id, looks_like(&guest.account.figure, guest.account.gender));
        }
    }

    fn wears(&mut self, id: ConnectionId, gender: Gender, figure: String, now: Moment) {
        let Some(guest) = self.guest(id) else { return };
        let figure = self.made_over(&guest.account, (figure, gender), Fitting::Change, now);
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let account = &mut guest.account;
        let is_new = account.figure != figure || account.gender != gender;
        account.figure.clone_from(&figure);
        account.gender = gender;
        let user = account.id;
        let kept = figure.clone();
        self.desk
            .note(key(user), "what somebody wears", move |store| {
                store.wear_look(user, &kept, gender)
            });
        if is_new {
            self.strive(user, Goal::ChangeFigure, now);
        }
        self.tell(id, looks_like(&figure, gender));
        let news = Introduction {
            figure: Some(figure),
            gender: Some(gender),
            ..Introduction::default()
        };
        self.act(id, |visit| Command::Introduce(visit, Box::new(news)));
        self.tell_friends(id);
        if is_new {
            self.achieve(user, "AvatarLooks", Step::By(1));
        }
    }

    fn open_wardrobe(&self, id: ConnectionId) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        self.ask_then(
            key(user),
            move |store| store.looks_kept(user),
            move |hotel, looks, _| match looks {
                Ok(looks) => hotel.tell(id, packet::wardrobe(&looks)),
                Err(error) => {
                    tracing::error!(%error, "a wardrobe cannot be read");
                }
            },
        );
    }

    fn keep_look(&self, id: ConnectionId, mut look: Look, now: Moment) {
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        if self.house.looks.checks_club && !account.is_in_club(now.seconds()) {
            self.open_wardrobe(id);
            return;
        }
        let user = account.id;
        look.figure = self.made_over(account, (look.figure, look.gender), Fitting::Change, now);
        self.desk
            .note(key(user), "a look in a wardrobe", move |store| {
                store.keep_look(user, &look)
            });
    }
}
