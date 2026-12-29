//! Calendars with a door for each day, for the hotel. See [`calendar`](crate::calendar).

use polaris_net::ConnectionId;

use super::command::Typist;
use super::entrance::key;
use super::ledger::MOVABLES;
use super::{Hotel, Moment};
use crate::calendar::packet::{self, Eyes};
use crate::calendar::records::Opening;
use crate::calendar::{Campaign, FORCES, Opened, Reward, STAFF};
use crate::club::{Bill, Club, Joining};
use crate::command::Typed;
use crate::lending::Allotment;
use crate::purse::{Booking, Currency};
use crate::session::CalendarRequest;
use crate::shop::{Good, Wing};

const SECONDS_IN_A_DAY: i32 = 86_400;

impl Hotel {
    /// A client asks something of it.
    pub(super) fn attend_calendar(
        &mut self,
        id: ConnectionId,
        request: CalendarRequest,
        now: Moment,
    ) {
        match request {
            CalendarRequest::Open {
                campaign,
                day,
                is_forced,
            } => self.open_door_of(id, &campaign, (day, is_forced), now),
            CalendarRequest::OfferOfTheDay => {
                let offer = self.house.calendar.offer(now.seconds());
                if let Some(offer) = offer.and_then(|offer| self.shop.offer(Wing::Normal, offer)) {
                    self.tell(id, packet::of_the_day(self.counter(now), offer));
                }
            }
        }
    }

    /// Shows whoever comes in the calendar of the hotel, if it is on.
    pub(super) fn hang_calendar(&self, id: ConnectionId, now: Moment) {
        let care = &self.house.calendar;
        let campaign = self.campaign(&care.campaign).filter(|_| care.is_on);
        if let Some(campaign) = campaign.filter(|campaign| campaign.is_on(now.seconds())) {
            self.show_calendar(id, campaign, true);
        }
    }

    /// Somebody has typed that they want to see it.
    pub(super) fn call_for_calendar(&self, by: &Typist, typed: &Typed, now: Moment) {
        let care = &self.house.calendar;
        if !care.is_on {
            return;
        }
        let is_staff = self.is_calendar_staff(by.id);
        let name = typed.argument(0).filter(|_| is_staff);
        let name = name.unwrap_or(&care.campaign);
        let Some(campaign) = self.campaign(name) else {
            self.answer(
                by,
                "commands.error.cmd_calendar.not_found",
                "That calendar campaign does not exist.",
            );
            return;
        };
        if !campaign.is_on(now.seconds()) {
            self.answer(
                by,
                "commands.error.cmd_calendar.not_running",
                "That calendar campaign is not running at the moment.",
            );
            return;
        }
        self.show_calendar(by.id, campaign, true);
    }

    fn campaign(&self, name: &str) -> Option<&Campaign> {
        let mut campaigns = self.lobby.campaigns.iter();
        campaigns.find(|campaign| campaign.name == name)
    }

    fn is_calendar_staff(&self, id: ConnectionId) -> bool {
        self.guest(id)
            .is_some_and(|guest| guest.account.rank.holds(STAFF))
    }

    /// How somebody looks at what is behind the doors.
    fn eyes(&self, id: ConnectionId, now: Moment) -> Eyes<'_> {
        let is_in_club = self
            .guest(id)
            .is_some_and(|guest| guest.account.is_in_club(now.seconds()));
        Eyes {
            catalogue: &self.catalogue,
            times: if is_in_club {
                self.house.calendar.in_club
            } else {
                1.0
            },
        }
    }

    /// Shows somebody a calendar, with the doors they have opened. `is_to_open` has their client open it.
    fn show_calendar(&self, id: ConnectionId, campaign: &Campaign, is_to_open: bool) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        let (campaign, number) = (campaign.clone(), campaign.id);
        self.ask_then(
            key(user),
            move |store| store.opened_doors(user, number),
            move |hotel, opened, now| match opened {
                Ok(opened) => {
                    let eyes = hotel.eyes(id, now);
                    let calendar = packet::calendar(&campaign, &opened, eyes, now.seconds());
                    hotel.tell(id, calendar);
                    if is_to_open {
                        hotel.tell(id, packet::open());
                    }
                }
                Err(error) => {
                    tracing::error!(user, %error, "nobody knows what doors somebody has opened");
                }
            },
        );
    }

    fn open_door_of(
        &self,
        id: ConnectionId,
        name: &str,
        (day, is_forced): (i32, bool),
        now: Moment,
    ) {
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let is_staff = account.rank.holds(STAFF);
        let campaign = self
            .campaign(name)
            .filter(|campaign| self.house.calendar.opens(&campaign.name, is_staff));
        let Some(campaign) = campaign else {
            return self.tell(id, packet::door(None, self.eyes(id, now)));
        };
        let is_forced = is_forced && account.rank.holds(FORCES);
        let mut luck = crate::prize::luck();
        let mut chance = |many| usize::try_from(luck(i32::try_from(many).unwrap_or(i32::MAX)));
        let reward = campaign.behind(day, now.seconds(), is_forced, |many| {
            chance(many).unwrap_or(0)
        });
        let Some(reward) = reward.cloned() else {
            return self.keep_shut(id, campaign, now);
        };
        let user = account.id;
        let opening = self.opening(id, user, campaign.id, (day, &reward), now);
        let (campaign, fauna) = (campaign.clone(), self.fauna.clone());
        let joining = opening.club;
        self.ask_then(
            MOVABLES,
            move |store| store.open_door(&opening, &fauna),
            move |hotel, found, now| {
                let (receipt, club) = match found {
                    Ok(Some(found)) => found,
                    Ok(None) => return hotel.keep_shut(id, &campaign, now),
                    Err(error) => {
                        tracing::error!(user, day, %error, "a door stays closed");
                        return hotel.keep_shut(id, &campaign, now);
                    }
                };
                hotel.tell(id, packet::door(Some(&reward), hotel.eyes(id, now)));
                hotel.hand_thanks(id, receipt, "", now);
                if let Some((joining, club)) = joining.zip(club) {
                    hotel.let_in(id, &joining, club, now);
                }
                // Whoever is in the club only now reads of as many duckets as others in it get.
                match packet::bubbles(&reward, hotel.eyes(id, now)) {
                    Ok(bubbles) => {
                        for bubble in bubbles {
                            hotel.tell(id, Ok(bubble));
                        }
                    }
                    Err(error) => tracing::error!(user, %error, "a reward cannot be told of"),
                }
            },
        );
    }

    /// A door stays closed. The client is shown what the calendar looks like now, so that it does not go on waiting.
    fn keep_shut(&self, id: ConnectionId, campaign: &Campaign, now: Moment) {
        self.tell(id, packet::door(None, self.eyes(id, now)));
        if campaign.is_on(now.seconds()) {
            self.show_calendar(id, campaign, false);
        }
    }

    /// What somebody gets who opens a door with this behind it.
    fn opening(
        &self,
        id: ConnectionId,
        user: i32,
        campaign: i32,
        (day, reward): (i32, &Reward),
        now: Moment,
    ) -> Opening {
        let duckets = reward.duckets_for(self.eyes(id, now).times);
        let pay = [
            (Currency::CREDITS, reward.credits, "economy.api.credits"),
            (Currency::new(0), duckets, "economy.api.pixels"),
            (
                Currency::new(reward.currency),
                reward.points,
                "economy.api.currency",
            ),
        ];
        let badge = Some(&reward.badge).filter(|badge| !badge.is_empty());
        let piece = Some(reward.item).filter(|&item| item > 0);
        let piece = piece.and_then(|item| self.catalogue.article(item));
        let goods = badge.map(|badge| Good::Badge(badge.clone()));
        let goods = goods.into_iter().chain(piece.map(|piece| {
            // Whatever a new piece of its kind begins with.
            Good::piece(piece.definition.id, String::new())
        }));
        let club = match reward.club.as_deref() {
            Some("HABBO_CLUB") => Some(Club::Habbo),
            Some("BUILDERS_CLUB") => Some(Club::Builders),
            _ => None,
        };
        let days = reward.club_days;
        Opening {
            user,
            campaign,
            door: Opened {
                day,
                reward: reward.id,
            },
            goods: goods.collect(),
            pay: pay
                .into_iter()
                .filter(|&(_, amount, _)| amount > 0)
                .map(|(currency, amount, reason)| Booking::grant(user, currency, amount, reason))
                .collect(),
            club: club.filter(|_| days > 0).map(|club| Joining {
                user,
                payer: user,
                club,
                bill: Bill {
                    days,
                    seconds: days.saturating_mul(SECONDS_IN_A_DAY),
                    credits: 0,
                    points: 0,
                    currency: Currency::CREDITS,
                },
                is_spared: (true, true),
                limits: Some(self.limits_in_club(true)),
                allotment: Allotment::default(),
                counts_from: self.house.payday.counts_from(now.seconds()),
                now: now.seconds(),
            }),
            now: now.seconds(),
        }
    }
}
