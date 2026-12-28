//! What people do for reward tracks and take from them, and staff who change those. See [`track`](crate::track).

use std::collections::BTreeMap;
use std::sync::Arc;

use polaris_game::Goal;
use polaris_net::ConnectionId;

use super::command::Typist;
use super::entrance::key;
use super::{Hotel, Message, Moment, achievements};
use crate::command::Typed;
use crate::prize;
use crate::purse::Currency;
use crate::session::TrackRequest;
use crate::shop::Receipt;
use crate::store::StoreError;
use crate::track::edit::{Edit, Outcome};
use crate::track::{Claim, Journeys, Paid, Track, Upgrade, name_of_prize, packet};

/// Who may change tracks.
const EDITS: &str = "acc_rewardtrack";

/// How many points staff give or take at most.
const MOST_POINTS: i32 = 1_000_000;

/// Something is known of what somebody takes from a track or changes about one.
#[derive(Debug)]
pub enum News {
    /// Somebody was to have a prize.
    Claimed {
        /// Who.
        user: i32,
        /// Of which track, and which prize.
        prize: (String, String),
        /// What they have got.
        came_to: Result<Option<Receipt>, StoreError>,
    },
    /// Somebody was to have more of a track.
    Upgraded {
        /// Who.
        user: i32,
        /// Of which.
        track: Arc<Track>,
        /// What they have paid.
        came_to: Result<Paid, StoreError>,
    },
    /// Somebody was to change something.
    Edited {
        /// Who wanted that.
        by: ConnectionId,
        /// What.
        edit: Edit,
        /// What there is from now on.
        came_to: Result<Edited, StoreError>,
    },
    /// Somebody who changes tracks wants to see them all.
    Records(ConnectionId, Result<Records, StoreError>),
}

/// All tracks, and how many people have taken each prize.
type Records = (Vec<Track>, BTreeMap<(String, String), i32>);

/// What there is after a change.
#[derive(Debug)]
pub struct Edited {
    /// Whether a task is another one from now on.
    is_another: bool,
    /// All tracks, unless they cannot be read.
    records: Result<Records, StoreError>,
}

impl Hotel {
    /// A client asks something about tracks.
    pub(super) fn see_to_tracks(&mut self, id: ConnectionId, asked: TrackRequest, now: Moment) {
        match asked {
            TrackRequest::List => self.tell_tracks(id, false, now),
            TrackRequest::Claim(track, prize) => self.claim_prize(id, track, prize, now),
            TrackRequest::Upgrade(track) => self.upgrade_track(id, &track, now),
            TrackRequest::Records | TrackRequest::Edit(_) | TrackRequest::Find(_)
                if !self.may_edit_tracks(id) =>
            {
                let problem = Some("No permission".to_owned());
                let outcome = Outcome {
                    problem,
                    ..Outcome::default()
                };
                self.tell(id, packet::edited(&outcome));
            }
            TrackRequest::Records => self.desk.ask(
                id.get(),
                |store| Ok((store.tracks()?, store.prizes_taken()?)),
                move |records| of_tracks(News::Records(id, records)),
            ),
            TrackRequest::Edit(edit) => self.edit_track(id, edit, now),
            TrackRequest::Find(asked) => {
                let pieces = self.catalogue.with_in_name(&asked);
                self.tell(id, packet::furniture(&asked, &pieces));
            }
        }
    }

    fn may_edit_tracks(&self, id: ConnectionId) -> bool {
        self.guest(id)
            .is_some_and(|guest| guest.account.rank.holds(EDITS))
    }

    /// Shows somebody all tracks, and says whether that is because something of them has changed.
    pub(super) fn tell_tracks(&self, id: ConnectionId, has_changed: bool, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let when = (now.seconds(), self.house.tracks_grace);
        self.tell(id, packet::texts(&self.tracks, when.0, when.1));
        let (journeys, catalogue) = (&guest.account.journeys, &self.catalogue);
        self.tell(
            id,
            packet::list(&self.tracks, journeys, catalogue, when, has_changed),
        );
    }

    /// There are other tracks from now on. Everybody is shown them.
    pub(super) fn learn_tracks(&mut self, tracks: Vec<Track>, now: Moment) {
        self.tracks = tracks.into_iter().collect();
        for id in self.everybody() {
            self.tell_tracks(id, true, now);
        }
    }

    /// Somebody has done something that a track may ask for.
    pub(super) fn go_on_tracks(&mut self, user: i32, goal: Goal, now: Moment) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let running = self.tracks.running(now.seconds());
        let asks = |track: &&Arc<Track>| track.tasks.iter().any(|t| t.goal == Some(goal));
        let tracks: Vec<_> = running.filter(asks).cloned().collect();
        for track in tracks {
            let Some(guest) = self.guest_mut(id) else {
                return;
            };
            let journey = guest.account.journeys.on_mut(&track.id);
            let before = journey.points;
            let moved = journey.stride(&track, goal);
            if journey.points != before {
                self.keep_points(id, &track.id);
            }
            for (task, times, points) in moved {
                self.tell(id, packet::moved(&track.id, &task, times.now, points));
                let track = track.id.clone();
                self.desk
                    .note(key(user), "how far somebody is on a track", move |store| {
                        store.keep_times(user, (&track, &task), times)
                    });
            }
        }
    }

    /// Writes down how many points somebody has on a track.
    pub(super) fn keep_points(&self, id: ConnectionId, track: &str) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let Some(journey) = guest.account.journeys.on(track) else {
            return;
        };
        let (user, points, has_paid) = (guest.account.id, journey.points, journey.has_paid);
        let track = track.to_owned();
        self.desk
            .note(key(user), "how many points somebody has", move |store| {
                store.keep_points(user, &track, points, has_paid)
            });
    }

    /// Somebody wants a prize.
    fn claim_prize(&mut self, id: ConnectionId, track: String, prize: String, now: Moment) {
        let Some(user) = self.user_on(id) else {
            return;
        };
        let present = match self.present_of(id, &track, &prize, now) {
            Ok(present) => present,
            Err(refusal) => {
                self.tell(id, packet::claimed(&track, &prize, refusal));
                return;
            }
        };
        if let Some(guest) = self.guest_mut(id) {
            let journey = guest.account.journeys.on_mut(&track);
            journey.taken.insert(prize.clone());
        }
        let (fauna, now) = (self.fauna.clone(), now.seconds());
        let which = (track.clone(), prize.clone());
        self.desk.ask(
            key(user),
            move |store| store.claim_prize(&present, (&track, &prize), &fauna, now),
            move |came_to| {
                of_tracks(News::Claimed {
                    user,
                    prize: which,
                    came_to,
                })
            },
        );
    }

    /// What somebody gets who takes a prize, or why they do not.
    fn present_of(
        &self,
        id: ConnectionId,
        track: &str,
        prize: &str,
        now: Moment,
    ) -> Result<prize::Present, Claim> {
        let (seconds, grace) = (now.seconds(), self.house.tracks_grace);
        let track = self.tracks.get(track);
        let track = track.filter(|track| track.is_open(seconds, grace));
        let track = track.ok_or(Claim::NoTrack)?;
        let prize = track.prizes.iter().find(|known| known.id == prize);
        let prize = prize.ok_or(Claim::NoPrize)?;
        let guest = self.guest(id).ok_or(Claim::Failed)?;
        let nowhere = crate::track::Journey::default();
        let journey = guest.account.journeys.on(&track.id).unwrap_or(&nowhere);
        if journey.taken.contains(&prize.id) {
            return Err(Claim::Taken);
        }
        if prize.is_premium && !journey.has_paid {
            return Err(Claim::NotPaid);
        }
        if !journey.is_within_reach(prize) {
            return Err(Claim::TooFar);
        }
        let user = guest.account.id;
        let name = name_of_prize(user, &track.id, &prize.id, seconds);
        let known = (&*self.catalogue, &self.fauna);
        prize.reward.present(user, name, known).ok_or_else(|| {
            tracing::warn!(track = track.id, prize = prize.id, "nobody can be given it");
            Claim::Failed
        })
    }

    /// Somebody wants to pay for more of a track.
    fn upgrade_track(&self, id: ConnectionId, name: &str, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let user = guest.account.id;
        let track = self.tracks.get(name);
        let track = track.filter(|track| track.is_running(now.seconds()));
        let nowhere = crate::track::Journey::default();
        let (refusal, points) = match track {
            None => (Upgrade::NoTrack, 0),
            Some(track) if !track.has_premium => (Upgrade::NotForSale, 0),
            Some(track) => {
                let journey = guest.account.journeys.on(name).unwrap_or(&nowhere);
                let refusal = if journey.has_paid {
                    Upgrade::Had
                } else if let Some(missing) = self.missing(id, track) {
                    missing
                } else if guest.account.is_safety_locked {
                    Upgrade::Failed
                } else {
                    let (track, price) = (Arc::clone(track), track.price(user));
                    let extra = track.makes_up_for(journey);
                    let name = track.id.clone();
                    self.desk.ask(
                        key(user),
                        move |store| store.upgrade_track(user, &name, &price, extra),
                        move |came_to| {
                            of_tracks(News::Upgraded {
                                user,
                                track,
                                came_to,
                            })
                        },
                    );
                    return;
                };
                (refusal, journey.points)
            }
        };
        self.tell(id, packet::upgraded(name, refusal, points));
    }

    /// What somebody has too little of for more of a track.
    fn missing(&self, id: ConnectionId, track: &Track) -> Option<Upgrade> {
        let purse = &self.guest(id)?.account.purse;
        if purse.amount(Currency::CREDITS) < track.premium.credits {
            Some(Upgrade::NoCredits)
        } else if purse.amount(Currency::DIAMONDS) < track.premium.diamonds {
            Some(Upgrade::NoDiamonds)
        } else {
            None
        }
    }

    /// Changes something about a track, if that can be.
    fn edit_track(&self, id: ConnectionId, edit: Edit, now: Moment) {
        let problem = edit.problem().or_else(|| {
            let Edit::Prize(_, prize) = &edit else {
                return None;
            };
            let prize::Prize::Furniture(name) = prize.reward.prize() else {
                return None;
            };
            let is_there = self.catalogue.called(&name).is_some();
            (!is_there).then(|| format!("No furni is named {name} (items_base.item_name)"))
        });
        if problem.is_some() {
            self.tell(id, packet::edited(&edit.came_to(problem)));
            return;
        }
        let made_at = now.seconds().saturating_mul(1000);
        let asked = edit.clone();
        self.desk.ask(
            id.get(),
            move |store| {
                let is_another = store.edit_track(&asked, made_at)?;
                let records = || Ok((store.tracks()?, store.prizes_taken()?));
                Ok(Edited {
                    is_another,
                    records: records(),
                })
            },
            move |came_to| {
                of_tracks(News::Edited {
                    by: id,
                    edit,
                    came_to,
                })
            },
        );
    }

    /// The database has done something about a track, or could not.
    pub(super) fn tracks_moved(&mut self, news: News, now: Moment) {
        match news {
            News::Claimed {
                user,
                prize,
                came_to,
            } => self.prize_claimed(user, &prize, came_to, now),
            News::Upgraded {
                user,
                track,
                came_to,
            } => self.track_upgraded(user, &track, came_to, now),
            News::Records(id, records) => match records {
                Ok((tracks, taken)) => self.tell(id, packet::records(&tracks, &taken)),
                Err(error) => tracing::error!(%error, "the tracks cannot be read"),
            },
            News::Edited { by, edit, came_to } => self.track_edited(by, &edit, came_to, now),
        }
    }

    fn prize_claimed(
        &mut self,
        user: i32,
        (track, prize): &(String, String),
        came_to: Result<Option<Receipt>, StoreError>,
        now: Moment,
    ) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let claim = match came_to {
            Ok(Some(receipt)) => {
                self.hand_present(id, receipt, now);
                Claim::Done
            }
            refused => {
                tracing::error!(user, track, prize, ?refused, "a prize is not given");
                if let Some(guest) = self.guest_mut(id) {
                    guest.account.journeys.on_mut(track).taken.remove(prize);
                }
                Claim::Failed
            }
        };
        self.tell(id, packet::claimed(track, prize, claim));
    }

    fn track_upgraded(
        &mut self,
        user: i32,
        track: &Track,
        came_to: Result<Paid, StoreError>,
        now: Moment,
    ) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let upgrade = match came_to {
            Ok(Paid::Done(paid)) => {
                if let Some(guest) = self.guest_mut(id) {
                    for (currency, _, line) in &paid {
                        guest.account.purse.settle(*currency, line);
                    }
                    let journey = guest.account.journeys.on_mut(&track.id);
                    journey.has_paid = true;
                    let extra = track.makes_up_for(journey);
                    journey.add(extra);
                }
                // They may have got further while the database was at it.
                self.keep_points(id, &track.id);
                for (currency, amount, _) in paid {
                    self.tell_price(id, currency, amount);
                }
                Upgrade::Done
            }
            Ok(Paid::Had) => Upgrade::Had,
            Ok(Paid::TooPoor) => self.missing(id, track).unwrap_or(Upgrade::Failed),
            Err(error) => {
                tracing::error!(user, track = track.id, %error, "more of a track is not paid");
                Upgrade::Failed
            }
        };
        let journeys = self.guest(id).map(|guest| &guest.account.journeys);
        let journey = journeys.and_then(|journeys| journeys.on(&track.id));
        let points = journey.map_or(0, |journey| journey.points);
        self.tell(id, packet::upgraded(&track.id, upgrade, points));
        if upgrade == Upgrade::Done {
            self.tell_tracks(id, false, now);
        }
    }

    fn track_edited(
        &mut self,
        by: ConnectionId,
        edit: &Edit,
        came_to: Result<Edited, StoreError>,
        now: Moment,
    ) {
        let edited = match came_to {
            Ok(edited) => edited,
            Err(error) => {
                tracing::error!(%error, ?edit, "a track is not changed");
                let problem = "The change could not be saved, see the emulator log".to_owned();
                self.tell(by, packet::edited(&edit.came_to(Some(problem))));
                return;
            }
        };
        for id in self.everybody() {
            if let Some(guest) = self.guest_mut(id) {
                forget(&mut guest.account.journeys, edit, edited.is_another);
            }
        }
        match edited.records {
            Ok((tracks, taken)) => {
                self.learn_tracks(tracks.clone(), now);
                self.tell(by, packet::records(&tracks, &taken));
            }
            Err(error) => tracing::error!(%error, "the tracks cannot be read again"),
        }
        self.tell(by, packet::edited(&edit.came_to(None)));
    }

    /// Staff give somebody points on a track, or take them.
    pub(super) fn give_track_points(&mut self, by: &Typist, typed: &Typed, now: Moment) {
        let points = typed.argument(1).and_then(|points| points.parse().ok());
        let points = points.filter(|&points: &i32| {
            points != 0 && points.unsigned_abs() <= MOST_POINTS.unsigned_abs()
        });
        let (Some(name), Some(points)) = (typed.argument(0), points) else {
            self.answer(
                by,
                "commands.error.cmd_reward_points",
                "Usage: :rewardpoints <user> <points> [track]",
            );
            return;
        };
        let Some(them) = self.person(name) else {
            let text = self.texts.say(
                "commands.error.cmd_reward_points.offline",
                "%user% is not online.",
            );
            self.notify(by.id, text.replace("%user%", name));
            return;
        };
        let track = if let Some(track) = typed.argument(2) {
            self.tracks.get(track)
        } else {
            self.tracks.running(now.seconds()).next()
        };
        let Some(track) = track.map(|track| track.id.clone()) else {
            self.answer(
                by,
                "commands.error.cmd_reward_points.track",
                "No such reward track.",
            );
            return;
        };
        let Some(guest) = self.guest_mut(them) else {
            return;
        };
        let journey = guest.account.journeys.on_mut(&track);
        journey.add(points);
        let (all, name) = (journey.points, guest.account.name.clone());
        self.keep_points(them, &track);
        self.tell_tracks(them, false, now);
        let text = self.texts.say(
            "commands.succes.cmd_reward_points",
            "%user% now has %points% points on %track% (%delta%).",
        );
        let text = text
            .replace("%user%", &name)
            .replace("%points%", &all.to_string())
            .replace("%track%", &track)
            .replace("%delta%", &format!("{points:+}"));
        self.notify(by.id, text);
    }
}

fn of_tracks(news: News) -> Message {
    Message::Achieved(Box::new(achievements::News::Track(news)))
}

/// Takes from somebody what they had of something that is not there any more.
fn forget(journeys: &mut Journeys, edit: &Edit, is_another: bool) {
    let is = |what: &str, other: &str| what == other;
    match edit {
        Edit::Delete { what, track, .. } if is(what, "track") => {
            journeys.0.remove(track);
        }
        Edit::Delete { what, track, id } => {
            if let Some(journey) = journeys.0.get_mut(track) {
                if is(what, "task") {
                    journey.times.remove(id);
                } else {
                    journey.taken.remove(id);
                }
            }
        }
        Edit::Task(track, task) if is_another => {
            if let Some(journey) = journeys.0.get_mut(track) {
                journey.times.remove(&task.id);
            }
        }
        _ => {}
    }
}
