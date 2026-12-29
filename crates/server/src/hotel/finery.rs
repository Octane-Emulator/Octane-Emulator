//! What people dress up their names with.

use polaris_game::Command;
use polaris_game::room::profile::Introduction;
use polaris_net::ConnectionId;
use polaris_protocol::{Packet, WriteError};

use super::Hotel;
use super::entrance::key;
use crate::finery::records::{Adornment, Wearing};
use crate::finery::rules::{Buyer, Cost, Refusal, Wish, from_shop, icon_costs, icon_key, made_up};
use crate::finery::{Finery, Offers, Prefix, order, packet};
use crate::navigator::trim;
use crate::purse::packet as money;
use crate::purse::{Booked, Currency};
use crate::session::FineryRequest;
use crate::shop::notice::notice;
use crate::store::{Store, StoreError};

/// What is said when the database does not take something.
const FAILED: &str = "Unable to complete the purchase.";

/// All that somebody has for their name, and all there is.
pub(super) type Dressed = (Finery, Offers);

/// Somebody has bought something, or hears why not.
type Bought = Result<(Prefix, Vec<(Cost, Booked)>, Dressed), Refusal>;

/// Asks the database for that.
pub(super) fn dressed(store: &dyn Store, user: i32) -> Result<Dressed, StoreError> {
    Ok((store.finery(user)?, store.finery_offers()?))
}

pub(super) fn objection(why: &str) -> Result<Packet, WriteError> {
    notice("furni_placement_error", &[("message", why)])
}

/// Has somebody buy a text, and wear it.
fn buy_prefix(
    store: &dyn Store,
    user: i32,
    choose: impl FnOnce(&Dressed) -> Result<(Prefix, Vec<Cost>), Refusal>,
) -> Result<Bought, StoreError> {
    let (mut prefix, costs) = match choose(&dressed(store, user)?) {
        Ok(chosen) => chosen,
        Err(why) => return Ok(Err(why)),
    };
    let is_own = prefix.is_own;
    let Some((id, lines)) = store.buy_finery(user, &Adornment::Prefix(prefix.clone()), &costs)?
    else {
        let what = if is_own { "currency" } else { "points" };
        return Ok(Err(Refusal::Said(format!("Not enough {what}."))));
    };
    store.wear_finery(user, &Wearing::Prefix(id))?;
    (prefix.id, prefix.is_worn) = (id, true);
    let paid = costs.into_iter().zip(lines).collect();
    Ok(Ok((prefix, paid, dressed(store, user)?)))
}

impl Hotel {
    /// Somebody wants something for their name.
    pub(super) fn dress_name(&mut self, id: ConnectionId, request: FineryRequest) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        match request {
            FineryRequest::Prefixes => self.ask_then(
                key(user),
                move |store| store.finery(user),
                move |hotel, finery, _| {
                    if let Ok(finery) = finery {
                        hotel.tell(id, packet::prefixes(&finery.prefixes));
                    }
                },
            ),
            FineryRequest::Everything => self.ask_then(
                key(user),
                move |store| dressed(store, user),
                move |hotel, dressed, _| {
                    if let Ok((finery, offers)) = dressed {
                        hotel.tell(id, packet::everything(&finery, &offers));
                    }
                },
            ),
            FineryRequest::Wear(what) => self.wear_beside_name(user, what),
            FineryRequest::Drop(prefix) => self.ask_then(
                key(user),
                move |store| drop_prefixes(store, user, |own| own.id == prefix),
                move |hotel, dropped, _| {
                    if let Ok((count, was_worn, dressed)) = dropped
                        && count > 0
                    {
                        hotel.prefixes_dropped(user, was_worn, &dressed);
                    }
                },
            ),
            FineryRequest::MakeUp(wish) => self.make_up_prefix(id, wish),
            FineryRequest::BuyPrefix(offer) if offer > 0 => {
                let Some(buyer) = self.buyer(id) else { return };
                self.ask_then(
                    key(user),
                    move |store| {
                        buy_prefix(store, user, |(finery, offers)| {
                            from_shop(offer, (finery, offers), Some(&buyer))
                        })
                    },
                    move |hotel, bought, _| hotel.prefix_bought(user, bought),
                );
            }
            FineryRequest::BuyPrefix(_) => {}
            FineryRequest::BuyIcon(key) => self.buy_nick_icon(id, &key),
        }
    }

    fn buyer(&self, id: ConnectionId) -> Option<Buyer> {
        let account = &self.guest(id)?.account;
        Some(Buyer {
            rank: account.rank.id,
            is_locked: account.is_safety_locked,
            purse: account.purse.clone(),
        })
    }

    fn wear_beside_name(&self, user: i32, what: Wearing) {
        let what = match what {
            Wearing::Order(asked) => Wearing::Order(order(&asked)),
            what => what,
        };
        self.ask_then(
            key(user),
            move |store| {
                let finery = store.finery(user)?;
                let is_theirs = match &what {
                    Wearing::Prefix(id) => {
                        *id == 0 || finery.prefixes.iter().any(|own| own.id == *id)
                    }
                    Wearing::Icon(id) => *id == 0 || finery.icons.iter().any(|own| own.id == *id),
                    Wearing::Order(_) => true,
                };
                if !is_theirs {
                    return Ok(None);
                }
                store.wear_finery(user, &what)?;
                Ok(Some((what, dressed(store, user)?)))
            },
            move |hotel, worn: Result<_, StoreError>, _| match worn {
                Ok(Some((what, dressed))) => {
                    let worn =
                        matches!(what, Wearing::Prefix(_)).then(|| packet::worn(dressed.0.worn()));
                    hotel.name_dressed(user, worn, &dressed, true);
                }
                Ok(None) => {}
                Err(error) => tracing::error!(user, %error, "a name stays as it was"),
            },
        );
    }

    fn make_up_prefix(&self, id: ConnectionId, wish: Wish) {
        let Some(buyer) = self.buyer(id) else { return };
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        let words = self.editor.words().clone();
        self.ask_then(
            key(user),
            move |store| {
                buy_prefix(store, user, |(finery, offers)| {
                    made_up(&wish, (finery, offers), &words, &buyer)
                })
            },
            move |hotel, bought, _| hotel.prefix_bought(user, bought),
        );
    }

    fn prefix_bought(&mut self, user: i32, bought: Result<Bought, StoreError>) {
        let bought = bought.unwrap_or_else(|error| {
            tracing::error!(user, %error, "nobody has bought anything for their name");
            Err(Refusal::Said(FAILED.to_owned()))
        });
        let Some(id) = self.here(user) else { return };
        let why = match bought {
            Ok((prefix, paid, dressed)) => {
                self.paid_for_name(id, &paid);
                let told = [packet::received(&prefix), packet::worn(Some(&prefix))];
                self.name_dressed(user, told, &dressed, true);
                return;
            }
            Err(Refusal::Theirs) => {
                self.dress_name(id, FineryRequest::Everything);
                return;
            }
            Err(Refusal::Unavailable) => "This prefix is no longer available.".to_owned(),
            Err(Refusal::Said(why)) => why,
        };
        self.tell(id, objection(&why));
        // Without this the client waits for an answer.
        self.tell(id, packet::not_bought(&why));
    }

    fn buy_nick_icon(&self, id: ConnectionId, asked: &str) {
        let Some(buyer) = self.buyer(id) else { return };
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        let Some(icon) = icon_key(trim(asked)) else {
            self.tell(id, objection("Invalid nick icon selected."));
            return;
        };
        self.ask_then(
            key(user),
            move |store| {
                let (finery, offers) = dressed(store, user)?;
                let costs = match icon_costs(&icon, (&finery.icons, &offers), &buyer) {
                    Ok(costs) => costs,
                    Err(why) => return Ok(Err(why)),
                };
                let bought = store.buy_finery(user, &Adornment::Icon(icon), &costs)?;
                let Some((_, lines)) = bought else {
                    return Ok(Err("Not enough points."));
                };
                let paid: Vec<_> = costs.into_iter().zip(lines).collect();
                Ok(Ok((paid, dressed(store, user)?)))
            },
            move |hotel, bought: Result<_, StoreError>, _| {
                let bought = bought.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "nobody has bought an icon");
                    Err(FAILED)
                });
                match bought {
                    Ok((paid, (finery, offers))) => {
                        hotel.paid_for_name(id, &paid);
                        hotel.tell(id, packet::everything(&finery, &offers));
                    }
                    Err(why) => hotel.tell(id, objection(why)),
                }
            },
        );
    }

    fn paid_for_name(&mut self, id: ConnectionId, paid: &[(Cost, Booked)]) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        for ((currency, ..), line) in paid {
            guest.account.purse.settle(*currency, line);
        }
        let Some(guest) = self.guest(id) else { return };
        let purse = &guest.account.purse;
        let is_of = |credits: bool| {
            paid.iter()
                .any(|(cost, _)| (cost.0 == Currency::CREDITS) == credits)
        };
        if is_of(true) {
            self.tell(id, money::credits(purse));
        }
        if is_of(false)
            && let Some(all) = money::all(purse, &self.house.money)
        {
            self.tell(id, all);
        }
    }

    /// Somebody's name looks otherwise. Their client is told of these first.
    pub(super) fn name_dressed(
        &mut self,
        user: i32,
        first: impl IntoIterator<Item = Result<Packet, WriteError>>,
        (finery, offers): &Dressed,
        is_seen: bool,
    ) {
        let style = finery.style();
        if let Some(guest) = self.guest_called(user) {
            guest.account.name_style = style.clone();
        }
        let Some(id) = self.here(user) else { return };
        for packet in first {
            self.tell(id, packet);
        }
        self.tell(id, packet::everything(finery, offers));
        if is_seen {
            let news = Introduction {
                name_style: Some(style),
                ..Introduction::default()
            };
            self.act(id, |visit| Command::Introduce(visit, Box::new(news)));
        }
    }

    /// Somebody has fewer texts than before.
    pub(super) fn prefixes_dropped(&mut self, user: i32, was_worn: bool, dressed: &Dressed) {
        let bare = was_worn.then(|| packet::worn(None));
        let left = packet::prefixes(&dressed.0.prefixes);
        self.name_dressed(user, bare.into_iter().chain([left]), dressed, was_worn);
    }
}

/// Takes those of somebody's texts that are these. Says how many that were, whether one of them was worn, and what they
/// have left.
pub(super) fn drop_prefixes(
    store: &dyn Store,
    user: i32,
    is_dropped: impl Fn(&Prefix) -> bool,
) -> Result<(usize, bool, Dressed), StoreError> {
    let finery = store.finery(user)?;
    let (mut count, mut was_worn) = (0_usize, false);
    for prefix in finery.prefixes.iter().filter(|prefix| is_dropped(prefix)) {
        store.drop_prefix(user, prefix.id)?;
        count = count.saturating_add(1);
        was_worn |= prefix.is_worn;
    }
    Ok((count, was_worn, dressed(store, user)?))
}
