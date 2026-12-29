//! Badges, and what people win out of boxes, held to the emulator's own classes.
//!
//! In `prizes.txt` a line of these says:
//!
//! - `badge`: how many have a badge and where it is worn, and then what a client is told when somebody gets it, of all
//!   they have, and of all they wear;
//! - `box`: what a box is set to;
//! - `lots`: which of its prizes each lot is for;
//! - `had`: what somebody has won out of it before, and how many seconds ago. They have the badge `HAS_IT` as well;
//! - `won`: whether they win something, which prize that is, how many have won something then, and how much more they have:
//!   credits, duckets, diamonds, currency 103, respect, furniture and badges; and then what they are told.

use polaris_game::ItemId;
use polaris_game::furniture::wired::{BoxKind, Deed, Effect, Raffle, Setup};
use polaris_protocol::Packet;
use polaris_server::achievement::Worn;
use polaris_server::achievement::packet::worn;
use polaris_server::badge::{is_same, packet as badges};
use polaris_server::handout::{BadLuck, Claim, Draw, Stake, Winnings, packet};
use polaris_server::insignia::{self, Insignia};
use polaris_server::shop::NewBadge;
use polaris_server::wired::stored;

use super::hex;

const PRIZES: &str = include_str!("../golden/prizes.txt");

/// Everything somebody has won, as it is counted there.
#[derive(Debug, Default, PartialEq, Eq)]
struct Gains([i32; 7]);

fn raffle(text: &str) -> Raffle {
    let kind = BoxKind::named("wf_act_give_reward").unwrap();
    let setup = stored::read(kind, text, &super::wired::arrangement(&[])).unwrap();
    let Setup::Effect(Effect {
        deed: Deed::Raffle(raffle),
        ..
    }) = setup
    else {
        panic!("{setup:?} has no prizes");
    };
    *raffle
}

/// What somebody wins who has that badge, and what they are told of it.
fn outcome(draw: &Draw, before: &[Claim]) -> (i32, Gains, Option<i32>) {
    let prizes = draw.raffle.prizes.len();
    let before = before.get(..prizes).unwrap_or(before);
    let mut gains = Gains::default();
    let told = |why| Some(code(&packet::unlucky(why).unwrap()));
    let prize = match draw.outcome(before, 0) {
        Ok(prize) => prize,
        Err(why) => return (0, gains, told(why)),
    };
    let badge = NewBadge {
        id: 0,
        code: String::new(),
        owners: 1,
    };
    let mut winnings = Winnings::Respect(0);
    match Stake::of(prize) {
        Some(Stake::Badge(code)) if is_same(&code, "HAS_IT") => {
            return (0, gains, told(BadLuck::HadBefore));
        }
        Some(Stake::Badge(_)) => {
            gains.0[6] = 1;
            winnings = Winnings::Badge(badge);
        }
        Some(Stake::Money(currency, amount)) => {
            let place = [-1, 0, 5, 103].iter().position(|&of| of == currency.get());
            gains.0[place.unwrap()] = amount;
        }
        Some(Stake::Respect(amount)) => gains.0[4] = amount,
        Some(Stake::Furniture(1)) => gains.0[5] = 1,
        None | Some(Stake::Furniture(_) | Stake::Offer(_)) => return (0, gains, None),
    }
    let told = code(&packet::won(&winnings).unwrap());
    (prize.number, gains, Some(told))
}

/// What is in a packet, after how long it is and its header.
fn body(packet: &Packet) -> String {
    hex(packet)[12..].to_owned()
}

/// What a client is told of somebody's luck, by its number.
fn code(packet: &Packet) -> i32 {
    i32::from_str_radix(&body(packet), 16).unwrap()
}

fn compare_badge(line: &str) {
    let mut parts = line.split('\t');
    let (owners, slot) = parts.next().unwrap().split_once(' ').unwrap();
    let owners: i32 = owners.parse().unwrap();
    let new = NewBadge {
        id: 77,
        code: "ACH_1".to_owned(),
        owners,
    };
    let (id, code, slot) = (new.id, new.code.clone(), slot.parse().unwrap());
    let on = Worn {
        slot,
        code: code.clone(),
        owners,
    };
    let theirs = Insignia {
        id,
        code,
        slot,
        owners,
    };
    let ours = [
        badges::new(&new),
        insignia::packet::all(std::slice::from_ref(&theirs)),
        worn(9, std::slice::from_ref(&on)),
    ];
    for ours in ours {
        assert_eq!(body(&ours.unwrap()), parts.next().unwrap(), "{line}");
    }
}

fn draw(raffle: &Raffle, luck: i32) -> Draw {
    Draw {
        user: 2,
        item: ItemId::new(700),
        raffle: raffle.clone(),
        luck,
        now: 1_800_000_000,
        order: None,
    }
}

fn compare_lots(raffle: &Raffle, lots: &str) {
    let raffle = Raffle {
        is_each_once: false,
        limit: 0,
        ..raffle.clone()
    };
    for lot in lots.split(' ') {
        let (luck, theirs) = lot.split_once('=').unwrap();
        let draw = draw(&raffle, luck.parse().unwrap());
        let ours = draw.outcome(&[], 0).ok();
        let ours = ours.map(|prize| {
            let mut prizes = draw.raffle.prizes.iter();
            prizes.position(|other| std::ptr::eq(other, prize)).unwrap()
        });
        assert_eq!(ours, theirs.parse().ok(), "{lot} of {raffle:?}");
    }
}

#[test]
fn badges_are_told_of_and_prizes_are_won_as_they_are_there() {
    let mut of = Raffle::default();
    let mut before = Vec::new();
    let mut count = [0; 2];
    for line in PRIZES.lines() {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        match word {
            "#" => {}
            "badge" => compare_badge(rest),
            "box" => of = raffle(rest),
            "lots" => compare_lots(&of, rest),
            "had" => {
                before.clear();
                for claim in rest.split(' ').filter(|claim| !claim.is_empty()) {
                    let (prize, ago) = claim.split_once('@').unwrap();
                    before.push(Claim {
                        prize: prize.parse().unwrap(),
                        at: 1_800_000_000 - ago.parse::<i64>().unwrap(),
                    });
                }
                before.sort_by_key(|claim| -claim.at);
            }
            "won" => {
                let parts: Vec<&str> = rest.split(' ').collect();
                let gains = parts[3].split(',').map(|much| much.parse().unwrap());
                let gains = Gains(gains.collect::<Vec<_>>().try_into().unwrap());
                let told = parts.get(4).map(|told| told.parse().unwrap());
                let theirs = (parts[1].parse().unwrap(), gains, told);
                // The lot of whoever draws is not written down. It makes no difference: one of the prizes always comes.
                let ours = outcome(&draw(&of, 0), &before);
                assert_eq!(ours, theirs, "{of:?} after {before:?}");
                count[usize::from(theirs.0 > 0)] += 1;
            }
            _ => panic!("what is this: {line}"),
        }
    }
    assert!(count[0] > 200 && count[1] > 40, "{count:?}");
}
