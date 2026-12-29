//! What everybody in the hotel works for together. See [`goal`](crate::goal).

use polaris_net::ConnectionId;

use super::entrance::key;
use super::front::plain;
use super::ledger::MOVABLES;
use super::{Hotel, Moment};
use crate::front::{COMPETITION, packet::best};
use crate::furniture::Make;
use crate::goal::{CROWD, CrowdState, GIVER, Share, Won, packet};
use crate::session::FrontRequest;
use crate::shop::Good;
use crate::store::StoreError;

impl Hotel {
    /// A client asks something about it.
    pub(super) fn attend_goals(&mut self, id: ConnectionId, request: FrontRequest, now: Moment) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        match request {
            FrontRequest::Goal => self.show_goal(id, user),
            FrontRequest::Crowd => self.show_crowd(id, user),
            FrontRequest::CrowdBadge => self.fetch_crowd_badge(id, user, now),
            FrontRequest::Leaders(code) => self.show_leaders(id, user, code),
            FrontRequest::Prizes => self.show_prizes(id, user, now),
            FrontRequest::Fetch(goal) => self.fetch_won(id, user, goal, now),
            FrontRequest::ChooseForGoal(option) => {
                let goal = self.lobby.goal.as_ref();
                let goal = goal
                    .filter(|goal| goal.options.contains(&option) && !goal.is_over(now.seconds()));
                let Some(goal) = goal.map(|goal| goal.id) else {
                    return self.tell(id, packet::chosen(false));
                };
                let at = now.seconds();
                self.ask_then(
                    key(user),
                    move |store| store.choose_for_goal(goal, (user, option), at),
                    move |hotel, counts, _| {
                        let counts = counts.unwrap_or_else(|error| {
                            tracing::error!(user, %error, "what somebody chooses is not kept");
                            false
                        });
                        hotel.tell(id, packet::chosen(counts));
                    },
                );
            }
            _ => {}
        }
    }

    fn show_goal(&self, id: ConnectionId, user: i32) {
        let goal = self.lobby.goal.as_ref().map(|goal| goal.id);
        self.ask_then(
            key(user),
            move |store| goal.map_or(Ok(Share::default()), |goal| store.goal_share(goal, user)),
            move |hotel, share, now| {
                let share = share.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "nobody knows what somebody has done");
                    Share::default()
                });
                let goal = hotel.lobby.goal.as_ref();
                hotel.tell(id, packet::progress(goal, share, now.seconds()));
            },
        );
    }

    /// Whether enough people are in, or `None` when it does not matter.
    fn is_crowded(&self) -> Option<bool> {
        let crowd = usize::try_from(self.house.front.goals.crowd).ok()?;
        (crowd > 0).then_some(self.connections.len() >= crowd)
    }

    fn show_crowd(&self, id: ConnectionId, user: i32) {
        self.ask_then(
            key(user),
            move |store| store.has_fetched(CROWD, user),
            move |hotel, has_had, _| {
                let has_had = has_had.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "nobody knows whether somebody had a badge");
                    false
                });
                let state = match hotel.is_crowded() {
                    None => CrowdState::Off,
                    Some(false) => CrowdState::Waiting,
                    Some(true) if has_had => CrowdState::Rewarded,
                    Some(true) => CrowdState::There,
                };
                let people = hotel.connections.len();
                hotel.tell(
                    id,
                    packet::crowd(state, people, hotel.house.front.goals.crowd),
                );
            },
        );
    }

    fn fetch_crowd_badge(&self, id: ConnectionId, user: i32, now: Moment) {
        if self.is_crowded() != Some(true) {
            return self.show_crowd(id, user);
        }
        let badge = &self.house.front.goals.badge;
        let badge = (!badge.trim().is_empty()).then(|| Good::Badge(badge.clone()));
        let goods: Vec<Good> = badge.into_iter().collect();
        self.fetch(id, user, (CROWD.to_owned(), goods), now, move |hotel| {
            hotel.show_crowd(id, user);
        });
    }

    /// Gives somebody what there is by this name, once, and goes on.
    fn fetch(
        &self,
        id: ConnectionId,
        user: i32,
        (name, goods): (String, Vec<Good>),
        now: Moment,
        then: impl FnOnce(&Self) + Send + 'static,
    ) {
        let (fauna, at) = (self.fauna.clone(), now.seconds());
        self.ask_then(
            MOVABLES,
            move |store| store.fetch_prize(&name, user, &goods, &fauna, at),
            move |hotel, receipt, now| {
                match receipt {
                    Ok(Some(receipt)) => hotel.hand_thanks(id, receipt, GIVER, now),
                    Ok(None) => {}
                    Err(error) => tracing::error!(user, %error, "a prize is not given"),
                }
                then(hotel);
            },
        );
    }

    fn show_leaders(&self, id: ConnectionId, user: i32, code: String) {
        if code == COMPETITION {
            return self.tell(id, best(COMPETITION, self.winners()));
        }
        let code = if code.trim().is_empty() {
            let goal = self.lobby.goal.as_ref();
            goal.map(|goal| goal.code.clone()).unwrap_or_default()
        } else {
            code
        };
        let (asked, most) = (code.clone(), self.house.front.goals.leaders);
        self.ask_then(
            key(user),
            move |store| store.goal_leaders(&asked, most),
            move |hotel, leaders, _| {
                let leaders = leaders.unwrap_or_else(|error| {
                    tracing::error!(%error, "nobody knows who has done most");
                    Vec::new()
                });
                hotel.tell(id, best(&code, &leaders));
            },
        );
    }

    /// What somebody has won, once it is known.
    fn look_up_prizes(
        &self,
        user: i32,
        now: Moment,
        then: impl FnOnce(&Self, Vec<Won>, Moment) + Send + 'static,
    ) {
        let at = now.seconds();
        self.ask_then(
            key(user),
            move |store| store.goal_prizes(user, at),
            move |hotel, prizes: Result<Vec<Won>, StoreError>, now| {
                let prizes = prizes.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "nobody knows what somebody has won");
                    Vec::new()
                });
                then(hotel, prizes, now);
            },
        );
    }

    fn show_prizes(&self, id: ConnectionId, user: i32, now: Moment) {
        self.look_up_prizes(user, now, move |hotel, prizes, _| {
            hotel.tell(id, packet::won(&prizes));
        });
    }

    fn fetch_won(&self, id: ConnectionId, user: i32, goal: i32, now: Moment) {
        self.look_up_prizes(user, now, move |hotel, prizes, now| {
            let prize = prizes.iter().find(|prize| prize.goal == goal && goal > 0);
            let made = prize.and_then(|prize| Some((prize, hotel.made_of(id, prize, now)?)));
            match made {
                Some((prize, good)) => {
                    let prize = (prize.code.clone(), vec![good]);
                    hotel.fetch(id, user, prize, now, move |hotel| {
                        hotel.show_prizes(id, user, Moment::now());
                    });
                }
                None => hotel.tell(id, packet::won(&prizes)),
            }
        });
    }

    /// What somebody gets for what they have won, if there is such a thing.
    fn made_of(&self, id: ConnectionId, prize: &Won, now: Moment) -> Option<Good> {
        if prize.is_badge {
            return Some(Good::Badge(prize.reward.clone()));
        }
        let Some(piece) = self.catalogue.called(&prize.reward) else {
            tracing::warn!(
                goal = prize.code,
                reward = prize.reward,
                "there is no such prize"
            );
            return None;
        };
        let state = if piece.make == Make::Engraved {
            let name = &self.guest(id)?.account.name;
            self.engraving(name, &prize.engraving(), now)
        } else {
            String::new()
        };
        Some(plain(piece.definition.id, state))
    }
}
