//! What people promise to achieve, on statues of theirs. See [`promise`](crate::promise).

use polaris_game::furniture::{Engraving, Item, Nature};
use polaris_game::{Adorning, Command, ItemId, PromiseWish, VisitId};
use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment, achievements};
use crate::promise::{Candidate, Kept, Look, Promise, Seen, candidates, packet};
use crate::store::StoreError;

/// A statue in a room that somebody wants something with.
#[derive(Debug)]
pub struct Statue {
    visit: VisitId,
    room: i32,
    item: ItemId,
    /// What it is called.
    name: String,
}

/// The database is done with a promise.
#[derive(Debug)]
pub enum News {
    /// This is on a statue that somebody looks at.
    Seen(Statue, Result<Seen, StoreError>),
    /// Whether there was a promise to take back.
    TakenBack(Statue, Result<bool, StoreError>),
    /// These promises somebody has kept.
    Kept(i32, Result<Vec<Kept>, StoreError>),
}

/// What is on this statue that somebody else has from now on, if that is not what was.
pub(super) fn handed_on(item: &Item) -> Option<String> {
    let is_kept = Engraving::read(&item.state).outcome == Engraving::KEPT;
    (!is_kept).then(|| Engraving::default().state())
}

impl Hotel {
    /// Somebody wants something with the promise on something in their room.
    pub(super) fn want_promise(&self, id: ConnectionId, item: ItemId, wish: PromiseWish) {
        self.act(id, |visit| {
            Command::Adorn(visit, item, Adorning::Promise(wish))
        });
    }

    /// The room says that it is theirs.
    pub(super) fn promise_asked(
        &self,
        room: i32,
        (visit, item, name): (VisitId, ItemId, String),
        wish: PromiseWish,
        now: Moment,
    ) {
        let Some(guest) = self.visits.get(&visit).and_then(|at| self.guest(at.id)) else {
            return;
        };
        let statue = Statue {
            visit,
            room,
            item,
            name,
        };
        let id = item.get();
        let PromiseWish::See(achievement) = wish else {
            self.desk.ask(
                MOVABLES,
                move |store| store.take_back_promise(id),
                move |gone| moved(News::TakenBack(statue, gone)),
            );
            return;
        };
        let (user, now) = (guest.account.id, now.seconds());
        let begun = candidates(&self.achievements, &guest.account.progress, &[]);
        let picked = begun
            .iter()
            .find(|one| one.achievement.id == achievement && one.obstacle == 0);
        let look = Look {
            item: id,
            user,
            levels: begun
                .iter()
                .map(|one| (one.achievement.id, one.at))
                .collect(),
            promise: picked.map(|picked| Promise {
                item: id,
                user,
                achievement,
                level: picked.to,
                badge: picked.achievement.badge(picked.to),
                since: now,
                until: now.saturating_add(i64::from(self.house.promises_last)),
                kept_at: 0,
            }),
            now,
        };
        self.desk.ask(
            MOVABLES,
            move |store| store.see_promise(&look),
            move |seen| moved(News::Seen(statue, seen)),
        );
    }

    /// Somebody has got to a level of an achievement, which they may have promised.
    pub(super) fn may_have_promised(&self, user: i32, reached: (i32, i32), now: Moment) {
        let (now, (achievement, level)) = (now.seconds(), reached);
        self.desk.ask(
            MOVABLES,
            move |store| store.keep_promises((user, achievement, level), now),
            move |kept| moved(News::Kept(user, kept)),
        );
    }

    /// The database is done with a promise.
    pub(super) fn promises_moved(&mut self, news: News, now: Moment) {
        match news {
            News::Seen(statue, Ok(seen)) => self.show_seen(&statue, &seen, now),
            News::TakenBack(statue, Ok(true)) => {
                self.engrave_on(statue.room, statue.item, Engraving::default());
            }
            News::TakenBack(_, Ok(false)) => {}
            News::Kept(user, Ok(kept)) => {
                for kept in &kept {
                    self.promise_kept(user, kept, now);
                }
            }
            News::Seen(_, Err(error))
            | News::TakenBack(_, Err(error))
            | News::Kept(_, Err(error)) => {
                tracing::error!(%error, "nothing comes of a promise");
            }
        }
    }

    fn engrave_on(&self, room: i32, item: ItemId, engraving: Engraving) {
        self.tell_room(room, Command::Promise(item, Box::new(engraving)));
    }

    fn show_seen(&self, statue: &Statue, seen: &Seen, now: Moment) {
        let Some(id) = self.visits.get(&statue.visit).map(|visit| visit.id) else {
            return;
        };
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let now = now.seconds();
        let packet = match seen {
            Seen::Nothing(taken) => {
                self.engrave_on(statue.room, statue.item, Engraving::default());
                let all: Vec<Candidate> = candidates(&self.achievements, &account.progress, taken);
                packet::pick(statue.item.get(), &all, self.house.promises_last)
            }
            Seen::Promise(promise) => {
                let engraving = promise.engraving(&account.name, now, &self.house.timezone);
                self.engrave_on(statue.room, statue.item, engraving);
                if promise.is_kept() {
                    packet::kept(&statue.name, &promise.badge)
                } else {
                    let achievement = self.achievements.numbered(promise.achievement);
                    let far = achievement.map_or((0, 0), |achievement| {
                        let far = account.progress.with(&achievement.name);
                        let level = achievement.level_after(promise.level.saturating_sub(1));
                        (far, level.map_or(far, |level| level.needed))
                    });
                    packet::standing(promise, far, now)
                }
            }
        };
        self.tell(id, packet);
    }

    /// A promise is kept, and its statue shows it wherever it is.
    fn promise_kept(&mut self, user: i32, kept: &Kept, now: Moment) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let Some(guest) = self.guest(id) else {
            return;
        };
        let promise = &kept.promise;
        let name = &guest.account.name;
        let engraving = promise.engraving(name, now.seconds(), &self.house.timezone);
        let is_near = guest.stay().is_some_and(|stay| stay.room == kept.room);
        let article = self.catalogue.article(kept.article);
        let statue = article.filter(|statue| statue.definition.kind.nature == Nature::Promise);
        let Some(statue) = statue else {
            return;
        };
        if is_near || kept.room == 0 {
            self.tell(id, packet::kept(&statue.definition.name, &promise.badge));
        }
        let item = ItemId::new(promise.item);
        if self.open.contains_key(&kept.room) {
            self.engrave_on(kept.room, item, engraving);
            return;
        }
        let written = engraving.state();
        if let Some(guest) = self.guest_mut(id)
            && let Some(statue) = guest.furniture.find(item)
        {
            statue.state.clone_from(&written);
        }
        self.desk
            .note(MOVABLES, "what is on a statue", move |store| {
                store.engrave(item.get(), &written)
            });
    }
}

fn moved(news: News) -> Message {
    Message::Achieved(Box::new(achievements::News::Promise(news)))
}
