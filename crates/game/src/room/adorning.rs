//! Furniture that shows something people put there: clothes, a colour, settings, or that two of them belong together.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::Room;
use super::goal::Goal;
use super::ledger::{Entry, Outfit};
use super::packet as room_packet;
use super::profile::{Gender, Introduction};
use super::promising::PromiseWish;
use super::visitor::{Client, VisitId};
use crate::floor::Position;
use crate::furniture::details::{
    self, Details, Kits, Mannequin, Toner, Values, Votes, clothes_of, dressed,
};
use crate::furniture::{Definition, Item, ItemId, Shown};

/// What somebody does with such a piece other than using it.
#[derive(Debug, Clone, PartialEq)]
pub enum Adorning {
    /// They pick a colour for behind the room: its hue, saturation and brightness.
    Tint([i32; 3]),
    /// They have a mannequin wear what they do.
    Dress,
    /// They pick what the gate of a team has men wear, or women.
    Kit {
        /// Whether it is for women.
        for_women: bool,
        /// What they wear.
        figure: String,
    },
    /// They give what a mannequin wears a name.
    Name(String),
    /// They say whether they want to lock something with somebody else. The date is what it will say.
    Vow {
        /// Whether they do.
        accepts: bool,
        /// Today, as it is written on it.
        date: String,
    },
    /// They want something with what they have promised on it.
    Promise(PromiseWish),
    /// They change its settings, each by its name.
    Set {
        /// What they are to be.
        values: Vec<(String, String)>,
        /// Whether they may put up pictures.
        may_advertise: bool,
        /// Whether they may say which room something leads to.
        may_link: bool,
        /// The hosts pictures may come from, with a comma between each and the next. Nothing is any.
        hosts: String,
        /// What marks for a moment how far an area reaches.
        sign: Option<Arc<Definition>>,
    },
}

/// Why something was not done with such a piece. It is for the hotel to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Objection {
    /// No key here fits a box, or none of theirs if the box is somebody else's.
    NoKeyFits {
        /// Whether the box is theirs.
        is_theirs: bool,
    },
    /// Whoever has to open a box with them is not here.
    OtherIsMissing,
    /// No box waits for their key.
    NoBoxWaits,
    /// They have no rights to change the colour behind the room, which their client knows.
    NotTheirToner,
    /// What they want to put back is no dice, but is called this, which their client knows.
    IsNoDice(ItemId, Box<str>),
    /// There is no such square to put this on, which their client knows.
    NoSuchSquare(ItemId, Position),
    /// Neither of the two owns what they want to lock.
    OwnerIsMissing,
    /// They may not put up pictures.
    MayNotAdvertise,
    /// The picture cannot be from there, or a number is none.
    IsNoAdvert,
    /// They have no rights in the room, which they need to have what is theirs in their wardrobe.
    MayNotRedeem,
    /// It gives no collectible, or is not theirs.
    GivesNothing,
    /// It stands for no emeralds, or, if this is so, does and is somebody else's.
    NoEmeralds(ItemId, bool),
    /// As many pets as may play football do so already.
    PetsPlayAlready,
    /// The box is not theirs for good, so what is in it is not theirs.
    BoxIsRented,
    /// They cannot wear the effect in a box now.
    EffectNotNow,
}

/// Two people about to lock something together, by their numbers.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Vows {
    one: Option<i32>,
    other: Option<i32>,
    one_agrees: bool,
    other_agrees: bool,
    /// Whether the first has agreed before there was anybody else.
    was_early: bool,
}

/// What two people are about to lock, for as long as the room is open.
pub(super) type Locks = BTreeMap<ItemId, Vows>;

pub(super) fn details_of(item: &Item) -> Option<Details> {
    match item.definition.kind.shown {
        Shown::Details(details) => Some(details),
        _ => None,
    }
}

/// The state something comes to be in that wired switches, if it shows more than that.
pub(super) fn switched(item: &Item) -> Option<String> {
    match details_of(item)? {
        Details::Toner => Some(Toner::read(&item.state).switched().state()),
        Details::Votes => Some(Votes::read(&item.state).switched().state()),
        Details::Values(values @ (Values::MuteArea | Values::HiddenArea)) => {
            Some(values.read(&item.state).switched())
        }
        _ => None,
    }
}

impl<C: Client> Room<C> {
    /// Puts something in a state that everybody is to see.
    pub(super) fn adorn_with(&mut self, id: ItemId, state: String) {
        self.ground.arrangement.set_state(id, state);
        self.show_anew(id);
        self.save(id);
        if let Some(item) = self.ground.arrangement.item(id).cloned() {
            self.heed(&item);
        }
    }

    /// Somebody says how far an area reaches, and who may build there.
    fn set_area(
        &mut self,
        visit: VisitId,
        id: ItemId,
        state: Option<String>,
        sign: Option<&Arc<Definition>>,
    ) {
        let was = self.ground.arrangement.floor_item(id).cloned();
        let Some((was, state)) = was.zip(state) else {
            return;
        };
        self.adorn_with(id, state);
        self.close_area(&was);
        if let Some(sign) = sign {
            self.mark_area(visit, id, sign);
        }
    }

    /// Somebody uses something. Whether it is such a piece.
    pub(super) fn use_adorned(&mut self, visit: VisitId, id: ItemId) -> bool {
        let Some(item) = self.ground.arrangement.item(id) else {
            return false;
        };
        let Some(details) = details_of(item) else {
            return false;
        };
        if details == Details::Colour {
            // It is used as anything plain is.
            return false;
        }
        let has_rights = self.check_rights(visit).is_ok();
        let has_states = item.definition.states > 1;
        match details {
            Details::Toner if !has_rights => {
                self.object(visit, Objection::NotTheirToner);
            }
            Details::Toner if self.is_enchanted(visit) => self.run_through_colours(id),
            Details::Toner => {
                let state = Toner::read(&item.state).switched().state();
                self.adorn_with(id, state);
                if has_states {
                    self.notice_change(visit, id);
                }
            }
            Details::Votes if has_rights => {
                let state = Votes::read(&item.state).switched().state();
                self.voters.remove(&id);
                self.adorn_with(id, state);
            }
            Details::Values(values @ (Values::MuteArea | Values::HiddenArea))
                if has_rights
                    || (values == Values::HiddenArea && self.is_in_space_of(visit, id)) =>
            {
                let state = values.read(&item.state).switched();
                self.adorn_with(id, state);
                if has_states && values == Values::MuteArea {
                    self.notice_change(visit, id);
                }
            }
            Details::Video => {
                if has_states {
                    self.notice_change(visit, id);
                }
                self.look_at_screen(visit, id);
            }
            Details::Plant => self.water(visit, id),
            Details::Tenant => self.ask_space(visit, id),
            Details::Mannequin => self.put_on(visit, id),
            Details::Lock => self.propose(visit, id),
            Details::Promise if has_rights && has_states => self.notice_change(visit, id),
            Details::Values(Values::Terminal) => self.notice_use(visit, id),
            _ => {}
        }
        true
    }

    pub(super) fn object(&self, visit: VisitId, why: Objection) {
        self.ledger.enter(Entry::Objected(visit, why));
    }

    /// Somebody does something with such a piece.
    pub(super) fn adorn(&mut self, visit: VisitId, id: ItemId, adorning: Adorning) {
        if let Adorning::Promise(wish) = adorning {
            return self.ask_promise(visit, id, wish);
        }
        let Some(item) = self.ground.arrangement.item(id) else {
            return;
        };
        let Some(details) = details_of(item) else {
            return;
        };
        if let Adorning::Vow { accepts, date } = adorning {
            if details == Details::Lock {
                self.vow(visit, id, accepts, &date);
            }
            return;
        }
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        if self.check_rights(visit).is_err() {
            return;
        }
        let state = match (details, adorning) {
            (Details::Toner, Adorning::Tint(colour)) => {
                Toner::read(&item.state).tinted(colour).state()
            }
            (Details::Mannequin, Adorning::Dress) => {
                let gender = visitor.profile.gender.letter().to_lowercase();
                let own = format!("{}'s look.", visitor.profile.name);
                let name = Mannequin::read(&item.state).name;
                let worn = Mannequin {
                    gender: &gender,
                    figure: &clothes_of(&visitor.profile.figure),
                    name: name.or(Some(&own)),
                };
                worn.state()
            }
            (Details::Kits, Adorning::Kit { for_women, figure }) => {
                let mut kits = Kits::read(&item.state);
                *(if for_women {
                    &mut kits.women
                } else {
                    &mut kits.men
                }) = &figure;
                kits.state()
            }
            (Details::Mannequin, Adorning::Name(name)) => {
                let clothes = clothes_of(&visitor.profile.figure);
                let mut worn = Mannequin::read(&item.state);
                if worn.name.is_none() {
                    worn.gender = visitor.profile.gender.letter();
                    worn.figure = &clothes;
                }
                worn.name = Some(&name);
                worn.state()
            }
            (
                Details::Values(values),
                Adorning::Set {
                    values: said,
                    may_advertise,
                    may_link,
                    hosts,
                    sign,
                },
            ) => match values {
                Values::Advert if !may_advertise => {
                    return self.object(visit, Objection::MayNotAdvertise);
                }
                Values::Link if !may_link => return,
                Values::MuteArea | Values::BuildArea => {
                    let state = values.changed(&item.state, &said, &hosts);
                    let state = state.filter(|_| !said.is_empty());
                    return self.set_area(visit, id, state, sign.as_ref());
                }
                _ if said.is_empty() => return,
                _ => match values.changed(&item.state, &said, &hosts) {
                    Some(state) => state,
                    None => return self.object(visit, Objection::IsNoAdvert),
                },
            },
            _ => return,
        };
        self.adorn_with(id, state);
    }

    /// Somebody puts on what a mannequin wears, if it is for them.
    fn put_on(&mut self, visit: VisitId, id: ItemId) {
        /// How long a figure may be.
        const LONGEST: usize = 512;
        let item = self.ground.arrangement.item(id);
        let Some((item, visitor)) = item.zip(self.visitor(visit)) else {
            return;
        };
        let worn = Mannequin::read(&item.state);
        let is_theirs = worn
            .gender
            .eq_ignore_ascii_case(visitor.profile.gender.letter());
        let figure = dressed(&visitor.profile.figure, worn.figure);
        let Some(figure) = figure.filter(|figure| is_theirs && figure.len() <= LONGEST) else {
            return;
        };
        let outfit = Outfit {
            figure,
            is_own: true,
            is_worn: !self.settings.fitted.mannequins,
        };
        self.try_on(visit, &outfit);
        self.forget_own_look(visit);
        self.ledger.enter(Entry::Dressed(visit, outfit));
    }

    /// Somebody looks like this in the room, unless the hotel has to see it first.
    pub(super) fn try_on(&mut self, visit: VisitId, outfit: &Outfit) {
        let wearer = self.visitors.iter_mut().find(|v| v.visit == visit);
        let Some(visitor) = wearer.filter(|_| outfit.is_worn) else {
            return;
        };
        visitor.profile.figure.clone_from(&outfit.figure);
        let looks = room_packet::looks(&visitor.profile, visitor.unit.id());
        self.tell(looks);
    }

    /// Somebody looks like something else from now on, and everybody sees it.
    pub(super) fn appear(&mut self, visit: VisitId, figure: String, gender: Gender) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        visitor.profile.figure = figure;
        visitor.profile.gender = gender;
        let looks = room_packet::looks(&visitor.profile, visitor.unit.id());
        self.tell(looks);
        self.forget_own_look(visit);
    }

    /// Something about somebody is different from now on, and everybody sees it.
    pub(super) fn introduce(&mut self, visit: VisitId, news: Introduction) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let profile = &mut visitor.profile;
        let mut renamed = None;
        if let Some(name) = news.name {
            renamed = Some(room_packet::renamed(profile.id, visitor.unit.id(), &name));
            profile.name = name;
        }
        profile.achievement_score = news.achievement_score.unwrap_or(profile.achievement_score);
        profile.gender = news.gender.unwrap_or(profile.gender);
        let is_seen = news.motto.is_some()
            || news.figure.is_some()
            || news.name_style.is_some()
            || news.picture.is_some();
        if let Some(picture) = news.picture {
            (profile.backdrop, profile.pose) = picture;
        }
        if let Some(style) = news.name_style {
            profile.name_style = style;
        }
        let is_dressed_anew = news.figure.is_some() && !news.is_costume;
        for (known, new) in [
            (&mut profile.motto, news.motto),
            (&mut profile.figure, news.figure),
        ] {
            if let Some(new) = new {
                *known = new;
            }
        }
        let looks = is_seen.then(|| room_packet::looks(&visitor.profile, visitor.unit.id()));
        for packet in [renamed, looks].into_iter().flatten() {
            self.tell(packet);
        }
        if is_dressed_anew {
            self.forget_own_look(visit);
        }
    }

    /// The visit of whoever has this number in the hotel, if they are here.
    pub(super) fn visit_by(&self, user: i32) -> Option<VisitId> {
        let found = self.visitors.iter().find(|v| v.profile.id == user);
        found.map(|visitor| visitor.visit)
    }

    /// Somebody clicks what two people can lock together.
    fn propose(&mut self, visit: VisitId, id: ItemId) {
        let item = self.ground.arrangement.item(id);
        let Some((item, visitor)) = item.zip(self.visitor(visit)) else {
            return;
        };
        if details::is_locked(&item.state) || !self.is_near(visit, id) {
            return;
        }
        let (user, owner) = (visitor.profile.id, item.owner.id);
        let mut vows = self.locks.get(&id).copied().unwrap_or_default();
        if vows.one.is_some_and(|one| self.visit_by(one).is_none()) {
            vows = Vows::default();
        } else if vows
            .other
            .is_some_and(|other| self.visit_by(other).is_none())
        {
            (vows.other, vows.one_agrees, vows.other_agrees) = (None, false, false);
        }
        match (vows.one, vows.other) {
            (None, _) => {
                vows.one = Some(user);
                self.tell_one(visit, room_packet::lock_begins(id, true));
            }
            (one, other) if one == Some(user) || other == Some(user) => {
                let is_first = one == Some(user);
                let (agrees, other_agrees) = if is_first {
                    (vows.one_agrees, vows.other_agrees)
                } else {
                    (vows.other_agrees, vows.one_agrees)
                };
                if !agrees {
                    vows.was_early = false;
                    self.tell_one(visit, room_packet::lock_begins(id, is_first));
                    if other_agrees {
                        self.tell_one(visit, room_packet::lock_is_agreed(id));
                    }
                }
            }
            (Some(one), None) => {
                if self.settings.furniture.locks_need_owner && owner != one && owner != user {
                    self.object(visit, Objection::OwnerIsMissing);
                } else {
                    (vows.other, vows.one_agrees) = (Some(user), false);
                    self.tell_one(visit, room_packet::lock_begins(id, false));
                    if vows.was_early
                        && let Some(first) = self.visit_by(one)
                    {
                        self.tell_one(first, room_packet::lock_begins(id, true));
                    }
                    vows.was_early = false;
                }
            }
            _ => {}
        }
        self.locks.insert(id, vows);
    }

    /// Somebody says whether they want to lock something with somebody else.
    fn vow(&mut self, visit: VisitId, id: ItemId, accepts: bool, date: &str) {
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        let mut vows = self.locks.get(&id).copied().unwrap_or_default();
        let partner = if vows.one == Some(user) {
            vows.other
        } else if vows.other == Some(user) {
            vows.one
        } else {
            None
        };
        let partner_here = partner.and_then(|partner| self.visit_by(partner));
        if !accepts {
            // Whoever says no ends it, be it between two others.
            self.locks.remove(&id);
            if let Some(partner) = partner_here {
                self.tell_one(partner, room_packet::lock_is_done(id));
            }
            return;
        }
        if vows.one != Some(user) && vows.other != Some(user) {
            return;
        }
        if partner.is_none() {
            vows.was_early = true;
            self.locks.insert(id, vows);
            return;
        }
        if vows.one == Some(user) {
            vows.one_agrees = true;
        } else {
            vows.other_agrees = true;
        }
        self.locks.insert(id, vows);
        let Some(partner) = partner_here else {
            return;
        };
        if !(vows.one_agrees && vows.other_agrees) {
            self.tell_one(partner, room_packet::lock_is_agreed(id));
            return;
        }
        self.locks.remove(&id);
        let pair = if vows.one == Some(user) {
            [visit, partner]
        } else {
            [partner, visit]
        };
        self.lock(id, pair, date);
    }

    /// Two people have locked something together, if both are beside it.
    fn lock(&mut self, id: ItemId, pair: [VisitId; 2], date: &str) {
        let [one, other] = pair.map(|visit| {
            let visitor = self.visitor(visit).filter(|_| self.is_near(visit, id));
            visitor.map(|visitor| &visitor.profile)
        });
        let Some((one, other)) = one.zip(other) else {
            return;
        };
        let state = [
            "1",
            &one.name,
            &other.name,
            &one.figure,
            &other.figure,
            date,
        ];
        self.adorn_with(id, state.join("\t"));
        for visit in pair {
            self.tell_one(visit, room_packet::lock_is_done(id));
        }
        for visit in pair {
            self.strive(visit, Goal::CloseLoveLock);
        }
    }
}
