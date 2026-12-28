//! What is told of the marketplace, and what it reckons, held to what the emulator's own classes answered. What they
//! found in a database is looked up in one as well, by the database tests.

use polaris_protocol::Packet;
use polaris_server::market::packet::{self, Bought, MaySell, Offered, Posted};
use polaris_server::market::{
    CollectibleCare, CollectibleUpshot, MarketCare, is_price, with_commission,
};
use polaris_server::purse::Currency;

use super::hex;

const EMERALDS: Currency = Currency::new(1001);

fn number(text: &str) -> i32 {
    text.parse().unwrap()
}

fn settings(which: &str) -> Packet {
    let care = |is_on, prices, minutes, most, fee| MarketCare {
        collectibles: CollectibleCare::new(is_on, prices, minutes, most, fee, EMERALDS),
        is_open: true,
        ..MarketCare::default()
    };
    packet::settings(&match which {
        "without" => care(false, (1, 1), 1, 1, (0, 0)),
        "with" => care(true, (1, 100_000), 10_080, 25, (5, 0)),
        "other" => care(true, (3, 77), 5, 6, (7, 8)),
        _ => panic!("{which}"),
    })
    .unwrap()
}

fn posted(code: &str) -> Posted {
    match code {
        "1" => Posted::Done,
        "2" => Posted::Failed,
        "3" => Posted::Closed,
        _ => panic!("{code}"),
    }
}

fn may_sell(code: &str) -> Packet {
    let may = match code {
        "1" => MaySell::Yes,
        "2" => MaySell::No,
        "4" => MaySell::WithoutTokens,
        "6" => MaySell::TradeLocked,
        _ => panic!("{code}"),
    };
    packet::may_sell(may, number(code) * 3).unwrap()
}

fn offered(code: &str) -> Offered {
    match code {
        "0" => Offered::Done,
        "1" => Offered::Off,
        "2" => Offered::Nobody,
        "3" => Offered::NotToThem,
        "4" => Offered::NotSellable,
        "5" => Offered::BadPrice,
        "6" => Offered::Failed,
        _ => panic!("{code}"),
    }
}

fn collectible(word: &str) -> CollectibleUpshot {
    match word {
        "NOT_ENOUGH_EMERALDS" => CollectibleUpshot::TooPoor(12, 34),
        "PRICE_CHANGED" => CollectibleUpshot::Dearer(12, 34),
        "SOLD_OUT" => CollectibleUpshot::SoldOut,
        "OWN_OFFER" => CollectibleUpshot::Own,
        "DISABLED" => CollectibleUpshot::Off,
        "FAILED" => CollectibleUpshot::Failed,
        _ => panic!("{word}"),
    }
}

fn answer(what: &str) -> String {
    let words: Vec<&str> = what.split(' ').collect();
    let packet = match *words {
        ["price", price] => {
            let price = number(price);
            return format!("{} {}", with_commission(price), is_price(price));
        }
        ["payout", fee, half_at, price] => {
            let fees = (number(fee), number(half_at));
            let care = CollectibleCare::new(true, (1, 9), 1, 1, fees, EMERALDS);
            return care.payout(number(price)).to_string();
        }
        ["config", which] => settings(which),
        ["bought", how] => {
            let what = match how {
                "again" => Bought::LookAgain(55),
                "out" => Bought::SoldOut,
                "instead" => Bought::Instead(45, 56),
                "dear" => Bought::TooDear(57),
                _ => panic!("{how}"),
            };
            packet::bought(44, what).unwrap()
        }
        ["may", code] => may_sell(code),
        ["posted", code] => packet::posted(posted(code)).unwrap(),
        ["collectible", code] => packet::collectible_posted(posted(code)).unwrap(),
        ["private", code] => packet::privately_offered(offered(code)).unwrap(),
        ["back"] => packet::all_taken_back(&[4, 9], true).unwrap(),
        ["back", "none"] => packet::all_taken_back(&[], false).unwrap(),
        ["cleared"] => packet::cleared(true).unwrap(),
        ["not", "cleared"] => packet::cleared(false).unwrap(),
        ["nft", word] => packet::collectible_bought(&collectible(word)).unwrap(),
        ["emeralds"] => packet::emeralds(77).unwrap(),
        _ => panic!("{what}"),
    };
    hex(&packet)
}

#[test]
#[ignore = "market.txt is made, and is still to be put into tests/golden by hand"]
fn the_marketplace_says_and_reckons_what_the_emulator_does() {
    let path = std::env::var("POLARIS_MARKET_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/market.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    let is_ours = |line: &&str| !line.starts_with('#') && !line.starts_with("kept ");
    for line in golden.lines().filter(is_ours) {
        let (what, right) = line.split_once('\t').unwrap();
        assert_eq!(answer(what), right, "{what}");
        count += 1;
    }
    assert_eq!(count, 124);
}
