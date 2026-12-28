//! What people are given because a website asks for it, money aside.

use std::sync::Arc;

use polaris_game::Command;
use polaris_game::room::profile::Introduction;

use super::super::entrance::key;
use super::super::finery::dressed;
use super::super::ledger::MOVABLES;
use super::super::wheel::known;
use super::super::{Hotel, Moment};
use super::{ORIGIN, is_somebody};
use crate::account::packet::achievement_score;
use crate::achievement::{Achievement, Due, Step};
use crate::clothing::packet::redeemed;
use crate::club::{Bill, Club, Joined, Joining, Membership};
use crate::earnings::Category;
use crate::finery::packet;
use crate::finery::records::Adornment;
use crate::finery::rules::{Refusal, from_shop};
use crate::habbicon;
use crate::housekeeping::records::{RankChange, RankTerm};
use crate::lending::Allotment;
use crate::purse::Currency;
use crate::rcon::gift::{Gift, Named};
use crate::rcon::{Outcome, Reply, Waiting};
use crate::shop::notice;
use crate::store::{Store, StoreError};
use crate::wheel::day;

/// For how many seconds somebody has a rank at most: a year.
const LONGEST_RANK: i32 = 31_536_000;

/// What the database is asked for a website: something, or what the website is told instead.
pub(super) type Asked<T> = Result<Result<T, Reply>, StoreError>;

/// All there is to somebody getting something: who, which desk it is for, and what is said if it fails.
pub(super) struct Parcel {
    by: Waiting,
    user: i32,
    key: u64,
    failure: &'static str,
}

impl Parcel {
    fn new(by: Waiting, user: i32, failure: &'static str) -> Self {
        Self {
            by,
            user,
            key: key(user),
            failure,
        }
    }

    /// The same of something that can go from hand to hand.
    pub(super) fn of_things(by: Waiting, user: i32, failure: &'static str) -> Self {
        Self {
            key: MOVABLES,
            ..Self::new(by, user, failure)
        }
    }
}

/// How much is missing for a level, 0 being the one after those that are reached.
fn missing(achievement: &Achievement, progress: i32, level: i32) -> Result<i32, Reply> {
    let levels = &achievement.levels;
    let target = if level > 0 {
        let asked = levels.get(&level);
        asked.ok_or_else(|| Reply::refused("level not found"))?
    } else {
        let reached = levels.values().filter(|level| progress >= level.needed);
        let reached = reached.map(|level| level.level).max().unwrap_or(0).max(0);
        let next = levels.get(&reached.saturating_add(1));
        next.ok_or_else(|| Reply::refused("achievement already completed"))?
    };
    let missing = target.needed.saturating_sub(progress);
    if missing > 0 {
        Ok(missing)
    } else {
        Err(Reply::refused("level already reached"))
    }
}

/// Has somebody be in a club for longer, or not if that cannot be. Says how they stand now, and whether they are new.
pub(in crate::hotel) fn join(
    store: &dyn Store,
    joining: &Joining,
    counted: Option<&Achievement>,
) -> Result<Option<(Membership, bool)>, StoreError> {
    let user = joining.user;
    store.settle_in(user)?;
    let Joined::Done {
        membership, is_new, ..
    } = store.join_club(joining)?
    else {
        return Ok(None);
    };
    if let Some(achievement) = counted.filter(|_| is_new) {
        let months = membership.gifts(joining.now);
        let months = i32::try_from(months).unwrap_or(i32::MAX);
        let (progress, _) = store.counted_for(user, achievement)?;
        let step = Step::By(months.saturating_sub(progress));
        store.put_by(user, achievement, step)?;
    }
    Ok(Some((membership, is_new)))
}

impl Hotel {
    pub(super) fn give_for(&mut self, by: Waiting, user: i32, gift: Gift, now: Moment) {
        match gift {
            Gift::Badges(codes) => self.pin_badges(by, user, codes),
            Gift::Score(points) => self.raise_score(by, user, points),
            Gift::TrackPoints { track, points } => {
                self.send_along_track(by, user, (&track, points), now);
            }
            Gift::Spins(spins) => self.give_spins(by, user, spins, now),
            Gift::Bubble(bubble) => self.give_bubble(by, user, bubble, now),
            Gift::Effect {
                effect,
                lasts,
                count,
            } => self.give_effects(by, user, (effect, lasts), count),
            Gift::Recipe(recipe) => self.give_away_recipe(by, user, &recipe),
            Gift::Tokens(tokens) => {
                let parcel = Parcel::new(by, user, "failed to give marketplace tokens");
                self.hand_from_site(
                    parcel,
                    move |store| store.give_tokens(user, tokens).map(Ok),
                    |_, (), _| (),
                );
            }
            Gift::Rank { rank, seconds } => self.lend_rank(by, user, (rank, seconds), now),
            Gift::Progress {
                achievement,
                by: so,
            } => self.bring_further(by, user, achievement, so),
            Gift::Level { achievement, level } => {
                self.bring_to_level(by, user, &achievement, level);
            }
            Gift::Habbicon(icon) => self.give_habbicon(by, user, icon),
            Gift::Clothing(cloth) => self.hang_clothing(by, user, cloth),
            Gift::Prefix(offer) => self.send_prefix(by, user, offer),
            Gift::NickIcon(icon) => self.send_nick_icon(by, user, icon),
            Gift::Club {
                club,
                is_less: false,
                seconds,
            } => self.lengthen_club(by, user, (club, seconds), now),
            Gift::Club { club, seconds, .. } => {
                self.shorten_club_for(by, user, (club, seconds), now);
            }
            Gift::Thing(thing) => self.give_thing(by, user, thing, now),
        }
    }

    /// Has the database give somebody something, if there is such a user. What there is to do for them in the hotel
    /// comes after that.
    pub(super) fn hand_from_site<T: Send + 'static>(
        &self,
        parcel: Parcel,
        work: impl FnOnce(&dyn Store) -> Asked<T> + Send + 'static,
        then: impl FnOnce(&mut Self, T, Moment) + Send + 'static,
    ) {
        let Parcel {
            by,
            user,
            key,
            failure,
        } = parcel;
        let is_here = self.here(user).is_some();
        self.ask_for_site(
            by,
            (key, Reply::new(Outcome::Failed, failure)),
            move |store| {
                if !is_here && !is_somebody(store, user) {
                    return Ok(Err(Reply::nobody()));
                }
                work(store)
            },
            move |hotel, done, now| {
                let is_here = is_here || hotel.here(user).is_some();
                then(hotel, done, now);
                Reply::done_to(is_here)
            },
        );
    }

    fn give_habbicon(&self, by: Waiting, user: i32, icon: i32) {
        let parcel = Parcel::new(by, user, "failed to give habbicon");
        self.hand_from_site(
            parcel,
            move |store| {
                Ok(store.give_icon(user, icon)?.map_err(|refusal| {
                    Reply::refused(if refusal == habbicon::Refusal::Already {
                        "habbicon already owned"
                    } else {
                        "habbicon not found"
                    })
                }))
            },
            move |hotel, change, _| {
                if let Some(id) = hotel.here(user) {
                    hotel.publish_icons(id, change);
                }
            },
        );
    }

    fn pin_badges(&self, by: Waiting, user: i32, codes: Vec<String>) {
        let owned = if self.here(user).is_some() {
            "commands.error.cmd_badge.already_owned"
        } else {
            "commands.error.cmd_badge.already_owns"
        };
        let owned = self.texts.say(owned, "");
        let given = self.texts.say("commands.succes.cmd_badge.given", "");
        self.ask_for_site(
            by,
            (
                key(user),
                Reply::new(Outcome::Failed, "failed to give badge"),
            ),
            move |store| {
                let Some(whom) = store.subject(user)? else {
                    return Ok(Err(Reply::nobody()));
                };
                let badges = store.give_badges(user, &codes)?;
                Ok(Ok((whom.name, codes, badges)))
            },
            move |hotel, (name, codes, badges), _| {
                let has_all = badges.iter().all(Option::is_some);
                let lines = codes.iter().zip(&badges).map(|(code, badge)| {
                    let line = if badge.is_some() { &given } else { &owned };
                    line.replace("%user%", &name).replace("%badge%", code)
                });
                let lines: Vec<String> = lines.collect();
                if let Some(id) = hotel.here(user) {
                    for badge in badges.iter().flatten() {
                        hotel.tell(id, notice::badge(badge));
                    }
                }
                let outcome = if has_all {
                    Outcome::Done
                } else {
                    Outcome::Refused
                };
                Reply::new(outcome, lines.join("\r"))
            },
        );
    }

    fn raise_score(&mut self, by: Waiting, user: i32, points: i32) {
        if let Some(guest) = self.guest_called(user) {
            let score = guest.account.achievement_score.saturating_add(points);
            self.show_score(user, score);
            let what = "achievement points from the website";
            self.desk.note(key(user), what, move |store| {
                store.add_score(user, points).map(drop)
            });
            return by.tell(Reply::done());
        }
        self.hand_from_site(
            Parcel::new(by, user, "failed to give achievement score"),
            move |store| Ok(store.add_score(user, points)?.ok_or_else(Reply::nobody)),
            move |hotel, score, _| hotel.show_score(user, score),
        );
    }

    /// Somebody who is here has this many achievement points now. Others see it once they look at them.
    fn show_score(&mut self, user: i32, score: i32) {
        let Some(id) = self.here(user) else { return };
        let Some(guest) = self.guest_called(user) else {
            return;
        };
        let before = std::mem::replace(&mut guest.account.achievement_score, score);
        let packet = achievement_score(&guest.account);
        self.tell(id, packet);
        self.tell_of_step(user, Category::Achievements, (before, score));
        let news = Introduction {
            achievement_score: Some(score),
            ..Introduction::default()
        };
        self.act(id, |visit| Command::Introduce(visit, Box::new(news)));
    }

    fn send_along_track(
        &mut self,
        by: Waiting,
        user: i32,
        (track, points): (&str, i32),
        now: Moment,
    ) {
        let found = if track.is_empty() {
            let first = self.tracks.running(now.seconds()).next();
            first.ok_or("no active reward track")
        } else {
            let known = self.tracks.get(track).filter(|track| track.is_on);
            known.ok_or("unknown track")
        };
        let track = match found {
            Err(why) => return by.tell(Reply::refused(why)),
            Ok(track) if !track.is_running(now.seconds()) => {
                return by.tell(Reply::refused("track is not active"));
            }
            Ok(track) => track.id.clone(),
        };
        if let Some(id) = self.here(user) {
            if let Some(guest) = self.guest_mut(id) {
                guest.account.journeys.on_mut(&track).add(points);
            }
            self.keep_points(id, &track);
            self.tell_tracks(id, false, now);
            return by.tell(Reply::done());
        }
        let name = track.clone();
        self.hand_from_site(
            Parcel::new(by, user, "failed to give reward track points"),
            move |store| store.add_track_points(user, &name, points).map(Ok),
            move |hotel, all, now| {
                let Some(id) = hotel.here(user) else { return };
                if let Some(guest) = hotel.guest_mut(id) {
                    guest.account.journeys.on_mut(&track).points = all;
                }
                hotel.tell_tracks(id, false, now);
            },
        );
    }

    fn give_spins(&self, by: Waiting, user: i32, spins: i32, now: Moment) {
        let wheel = &self.house.wheel;
        if !wheel.is_on {
            return by.tell(Reply::refused("wheel is disabled"));
        }
        let (day, free) = (day(now.seconds()), wheel.free);
        let is_here = self.here(user).is_some();
        self.hand_from_site(
            Parcel::new(by, user, "failed to give wheel spins"),
            move |store| {
                store.add_spins(user, spins, (day, free))?;
                // To look is to begin the day, which whoever is away does when they come.
                let asked = (user, day, free);
                Ok(Ok(is_here.then(|| known(store, asked))))
            },
            move |hotel, balance, _| {
                if let Some((id, balance)) = hotel.here(user).zip(balance) {
                    hotel.tell_wheel(id, balance);
                }
            },
        );
    }

    fn give_bubble(&self, by: Waiting, user: i32, bubble: i32, now: Moment) {
        if !self.editor.bubbles.is_sold(bubble) {
            return by.tell(Reply::refused("unknown chat style"));
        }
        let at = now.seconds();
        self.hand_from_site(
            Parcel::new(by, user, "failed to give chat style"),
            move |store| {
                let is_new = store.give_bubble(user, bubble, at)?;
                let owned = || Reply::refused("chat style already owned");
                Ok(is_new.then_some(()).ok_or_else(owned))
            },
            move |hotel, (), _| {
                if let Some(guest) = hotel.guest_called(user) {
                    guest.account.chat.owned_bubbles.insert(bubble);
                }
                if let Some(id) = hotel.here(user) {
                    hotel.tell(id, notice::bubble(bubble));
                }
            },
        );
    }

    fn give_effects(&self, by: Waiting, user: i32, effect: (i32, i32), count: i32) {
        let is_here = self.here(user).is_some();
        // Whoever comes in meanwhile is told of them once.
        let times = if is_here { count } else { 1 };
        self.hand_from_site(
            Parcel::of_things(by, user, "failed to give effect"),
            move |store| store.give_effects(user, effect, count, is_here).map(Ok),
            move |hotel, owned, _| {
                let Some(guest) = hotel.guest_called(user) else {
                    return;
                };
                guest.closet.put(owned);
                let lasts = guest.closet.find(owned.effect).map_or(0, |it| it.lasts);
                if let Some(id) = hotel.here(user) {
                    for _ in 0..times {
                        hotel.tell(id, notice::effect(owned.effect, lasts));
                    }
                }
            },
        );
    }

    fn give_away_recipe(&self, by: Waiting, user: i32, recipe: &Named) {
        let found = match recipe {
            Named::Number(number) => self.workshop.numbered(*number),
            Named::Name(name) => self.workshop.called(name),
        };
        let recipe = match found {
            None => return by.tell(Reply::refused("recipe not found")),
            Some(recipe) if !recipe.is_secret => {
                return by.tell(Reply::refused("recipe is not secret"));
            }
            Some(recipe) => recipe.id,
        };
        self.hand_from_site(
            Parcel::new(by, user, "failed to give recipe"),
            move |store| {
                let is_new = store.give_recipe(user, recipe)?;
                let known = || Reply::refused("recipe already unlocked");
                Ok(is_new.then_some(()).ok_or_else(known))
            },
            move |hotel, (), _| {
                if let Some(guest) = hotel.guest_called(user) {
                    guest.account.recipes.push(recipe);
                }
            },
        );
    }

    fn lend_rank(&self, by: Waiting, user: i32, (rank, seconds): (i32, i32), now: Moment) {
        let Some(new) = self.ranks.find(rank) else {
            return by.tell(Reply::refused("invalid rank"));
        };
        if seconds > LONGEST_RANK {
            return by.tell(Reply::refused("duration exceeds rcon grant ceiling"));
        }
        let highest = self.house.rcon.most.temporary_rank;
        let here = self.here(user).and_then(|id| self.guest(id));
        let old = here.map(|guest| &guest.account.rank);
        let badges = old.map(|old| (old.badge.clone(), new.badge.clone()));
        let has = old.map(|old| old.id);
        let at = now.seconds();
        self.hand_from_site(
            Parcel::new(by, user, "failed to give temporary rank"),
            move |store| {
                let before = match has {
                    Some(rank) => rank,
                    None => store.rank_of(user)?.unwrap_or(1),
                };
                let lent = store.lent_rank(user)?;
                // After a second one they still go back to what they had before the first.
                let then = lent.map_or(before, |lent| lent.then);
                if then > highest || before > highest {
                    return Ok(Err(Reply::refused("user rank exceeds rcon ceiling")));
                }
                if then >= rank || before > rank {
                    return Ok(Err(Reply::refused("user already has this rank")));
                }
                let same = lent.filter(|lent| lent.rank == rank);
                let from = same.map_or(at, |lent| lent.until.max(at));
                let until = from.saturating_add(seconds.into());
                let until = until.min(at.saturating_add(LONGEST_RANK.into()));
                let badge = store.set_rank(&RankChange {
                    user,
                    rank,
                    by: (0, ORIGIN.to_owned()),
                    via: ORIGIN.to_owned(),
                    term: Some(RankTerm {
                        until,
                        then,
                        why: ORIGIN.to_owned(),
                    }),
                    badges,
                    at,
                })?;
                Ok(Ok((before, until, badge)))
            },
            move |hotel, (before, until, badge), now| {
                hotel.give_rank(user, rank, badge.as_ref(), now);
                let detail =
                    format!("fromRankId={before} rankId={rank} until={until} via={ORIGIN}");
                hotel.note_rank(user, &detail, now);
            },
        );
    }

    fn bring_further(&mut self, by: Waiting, user: i32, achievement: i32, so_much: i32) {
        let achievement = self.achievements.numbered(achievement).cloned();
        if self.here(user).is_some() {
            return by.tell(match achievement {
                Some(achievement) => {
                    self.achieve(user, &achievement.name, Step::By(so_much));
                    Reply::done()
                }
                None => Reply::refused(""),
            });
        }
        let asked = achievement.clone();
        self.ask_for_site(
            by,
            (
                key(user),
                Reply::new(Outcome::Failed, "failed to progress achievement"),
            ),
            move |store| {
                if !is_somebody(store, user) {
                    return Ok(Err(Reply::new(Outcome::NoUser, "")));
                }
                let Some(achievement) = asked else {
                    return Ok(Err(Reply::refused("")));
                };
                let step = Step::By(so_much);
                store.put_by(user, &achievement, step).map(Ok)
            },
            move |hotel, (), _| {
                let is_here = hotel.here(user).is_some();
                if let Some(achievement) = achievement.filter(|_| is_here) {
                    hotel.count(user, achievement, Due::Waiting);
                }
                Reply::done_to(is_here)
            },
        );
    }

    fn bring_to_level(&mut self, by: Waiting, user: i32, achievement: &Named, level: i32) {
        let found = match achievement {
            Named::Number(number) => self.achievements.numbered(*number),
            Named::Name(name) => self.achievements.named(name),
        };
        let achievement = match found {
            None => return by.tell(Reply::refused("achievement not found")),
            Some(achievement) if !achievement.is_open() => {
                return by.tell(Reply::refused("achievement is disabled"));
            }
            Some(achievement) => Arc::clone(achievement),
        };
        if let Some(guest) = self.guest_called(user) {
            let progress = guest.account.progress.with(&achievement.name);
            return by.tell(match missing(&achievement, progress, level) {
                Ok(missing) => {
                    self.achieve(user, &achievement.name, Step::By(missing));
                    Reply::done()
                }
                Err(reply) => reply,
            });
        }
        let asked = Arc::clone(&achievement);
        self.hand_from_site(
            Parcel::new(by, user, "failed to give achievement"),
            move |store| {
                let (progress, waits) = store.counted_for(user, &asked)?;
                Ok(
                    match missing(&asked, progress.saturating_add(waits), level) {
                        Ok(missing) => {
                            store.put_by(user, &asked, Step::By(missing))?;
                            Ok(())
                        }
                        Err(reply) => Err(reply),
                    },
                )
            },
            move |hotel, (), _| {
                if hotel.here(user).is_some() {
                    hotel.count(user, achievement, Due::Waiting);
                }
            },
        );
    }

    fn send_prefix(&self, by: Waiting, user: i32, offer: i32) {
        self.hand_from_site(
            Parcel::new(by, user, "failed to give prefix"),
            move |store| {
                let (finery, offers) = dressed(store, user)?;
                let mut prefix = match from_shop(offer, (&finery, &offers), None) {
                    Ok((prefix, _)) => prefix,
                    Err(why) => {
                        return Ok(Err(Reply::refused(match why {
                            Refusal::Theirs => "prefix already owned",
                            Refusal::Unavailable => "prefix not available",
                            Refusal::Said(_) => "prefix limit reached",
                        })));
                    }
                };
                let made = store.buy_finery(user, &Adornment::Prefix(prefix.clone()), &[])?;
                prefix.id = made.map_or(0, |(id, _)| id);
                Ok(Ok((prefix, store.finery(user)?.prefixes)))
            },
            move |hotel, (prefix, all), _| {
                if let Some(id) = hotel.here(user) {
                    hotel.tell(id, packet::received(&prefix));
                    hotel.tell(id, packet::prefixes(&all));
                }
            },
        );
    }

    fn send_nick_icon(&self, by: Waiting, user: i32, icon: String) {
        self.hand_from_site(
            Parcel::new(by, user, "failed to give nick icon"),
            move |store| {
                let finery = store.finery(user)?;
                let refusal = match store.icon_for_sale(&icon)? {
                    None => Some("unknown nick icon"),
                    Some(false) => Some("nick icon is disabled"),
                    Some(true) => {
                        let mut icons = finery.icons.iter();
                        let is_theirs = icons.any(|own| own.key.to_lowercase() == icon);
                        is_theirs.then_some("nick icon already owned")
                    }
                };
                if let Some(why) = refusal {
                    return Ok(Err(Reply::refused(why)));
                }
                store.buy_finery(user, &Adornment::Icon(icon), &[])?;
                Ok(Ok(dressed(store, user)?))
            },
            move |hotel, (finery, offers), _| {
                if let Some(id) = hotel.here(user) {
                    hotel.tell(id, packet::everything(&finery, &offers));
                }
            },
        );
    }

    fn hang_clothing(&self, by: Waiting, user: i32, cloth: i32) {
        let is_here = self.here(user).is_some();
        let failure = Reply::new(Outcome::Failed, "failed to grant clothing");
        self.ask_for_site(
            by,
            (MOVABLES, failure),
            move |store| {
                if !is_here && !is_somebody(store, user) {
                    return Ok(Err(Reply::nobody()));
                }
                let unknown = || Reply::refused("clothing not found");
                Ok(store.give_clothing(user, cloth)?.ok_or_else(unknown))
            },
            move |hotel, _, _| {
                if let Some(guest) = hotel.guest_called(user)
                    && !guest.account.clothing.contains(&cloth)
                {
                    guest.account.clothing.push(cloth);
                }
                if let Some(id) = hotel.here(user) {
                    hotel.show_wardrobe(id);
                    hotel.tell(id, redeemed(true));
                }
                Reply::new(Outcome::Done, "granted clothing")
            },
        );
    }

    fn lengthen_club(&self, by: Waiting, user: i32, (club, seconds): (Club, i32), now: Moment) {
        let most = self.house.rcon.most.club;
        let (joining, counted) = self.joining_for(user, (club, seconds), now);
        let failed = || Reply::new(Outcome::Failed, "failed to add subscription");
        self.ask_for_site(
            by,
            (MOVABLES, failed()),
            move |store| {
                let Some(whom) = store.subject(user)? else {
                    return Ok(Err(Reply::new(Outcome::NoUser, "User not found")));
                };
                if !(1..=most).contains(&seconds) {
                    let why = format!("duration must be between 1 and {most} seconds");
                    return Ok(Err(Reply::refused(why)));
                }
                Ok(join(store, &joining, counted.as_deref())?
                    .map(|(membership, is_new)| (whom.name, membership, is_new))
                    .ok_or_else(failed))
            },
            move |hotel, (name, membership, is_new), now| {
                if let Some(id) = hotel.here(user) {
                    hotel.let_in(id, &joining, (membership, is_new), now);
                }
                let club = club.name();
                let told = format!("Successfully added {seconds} seconds to {club} on {name}");
                Reply::new(Outcome::Done, told)
            },
        );
    }

    /// All there is to somebody getting time in a club for nothing, and what they achieve by it if they are away.
    pub(in crate::hotel) fn joining_for(
        &self,
        user: i32,
        (club, seconds): (Club, i32),
        now: Moment,
    ) -> (Joining, Option<Arc<Achievement>>) {
        let joining = Joining {
            user,
            payer: user,
            club,
            bill: Bill {
                days: 0,
                seconds,
                credits: 0,
                points: 0,
                currency: Currency::CREDITS,
            },
            is_spared: (true, true),
            limits: Some(self.limits_in_club(true)),
            allotment: Allotment::default(),
            counts_from: self.house.payday.counts_from(now.seconds()),
            now: now.seconds(),
        };
        // Whoever is here has it counted as any other member has.
        let is_counted = self.here(user).is_none() && club == Club::Habbo;
        let counted = self.achievements.named(&self.house.club_achievement);
        (joining, counted.filter(|_| is_counted).cloned())
    }

    /// Somebody has less time in a club than they had.
    pub(in crate::hotel) fn has_less_of_club(
        &mut self,
        user: i32,
        club: Club,
        membership: Membership,
        now: Moment,
    ) {
        let Some(id) = self.here(user) else {
            return;
        };
        if club == Club::Builders {
            // They hear of it when it is next looked who is out of the club.
            if let Some(guest) = self.guest_mut(id) {
                guest.account.builders = membership;
            }
            return;
        }
        if let Some(guest) = self.guest_mut(id) {
            guest.account.club = membership;
        }
        self.hand_keys(id, now);
        self.tell_changed(id, now);
    }

    fn shorten_club_for(&self, by: Waiting, user: i32, (club, seconds): (Club, i32), now: Moment) {
        let most = self.house.rcon.most.club;
        let at = now.seconds();
        let is_all = seconds == -1;
        self.ask_for_site(
            by,
            (MOVABLES, Reply::new(Outcome::Failed, "Exception occurred")),
            move |store| {
                let Some(whom) = store.subject(user)? else {
                    return Ok(Err(Reply::new(Outcome::NoUser, "User not found")));
                };
                if !is_all && !(1..=most).contains(&seconds) {
                    return Ok(Err(Reply::refused(format!(
                        "duration must be between 1 and {most} seconds, or -1 to remove all time"
                    ))));
                }
                store.settle_in(user)?;
                let by = (!is_all).then_some(seconds);
                let name = whom.name;
                Ok(match store.shorten_club(user, club, by, at)? {
                    Some(membership) => Ok((name, membership)),
                    None => Err(Reply::refused(format!(
                        "{name} does not have the {} subscription",
                        club.name()
                    ))),
                })
            },
            move |hotel, (name, membership), now| {
                hotel.has_less_of_club(user, club, membership, now);
                let club = club.name();
                let told = if is_all {
                    format!("Successfully removed {club} sub from {name}")
                } else {
                    format!("Successfully removed {seconds} seconds from {club} on {name}")
                };
                Reply::new(Outcome::Done, told)
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use crate::achievement::{Achievement, Level};
    use crate::purse::Currency;

    use super::missing;

    #[test]
    fn a_level_is_the_next_one_unless_it_is_named() {
        let level = |level, needed| Level {
            level,
            reward: 0,
            currency: Currency::CREDITS,
            points: 0,
            needed,
        };
        let levels = [level(1, 5), level(2, 20)].map(|level| (level.level, level));
        let achievement = Achievement {
            id: 1,
            name: "Walk".to_owned(),
            category: String::new(),
            subcategory: String::new(),
            state: 1,
            display: 0,
            levels: levels.into(),
        };
        let of = |progress, level| {
            let missing = missing(&achievement, progress, level);
            missing.map_err(|reply| reply.message)
        };
        assert_eq!(of(0, 0), Ok(5));
        assert_eq!(of(5, 0), Ok(15));
        assert_eq!(of(3, 2), Ok(17));
        for (progress, level, why) in [
            (20, 0, "achievement already completed"),
            (0, 3, "level not found"),
            (7, 1, "level already reached"),
        ] {
            assert_eq!(of(progress, level), Err(why.to_owned()));
        }
    }
}
