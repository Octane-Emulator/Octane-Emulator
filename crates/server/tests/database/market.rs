//! The marketplace: looking for something, selling, buying, taking back and being paid.

use std::fmt::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

use octane_protocol::Packet;
use octane_server::market::packet;
use octane_server::market::{
    CollectibleCare, CollectibleErrand, CollectibleUpshot, Errand, MarketCare, Offer, Order,
    Posting, Recall, Search, Source, State, Upshot,
};
use octane_server::purse::Currency;
use octane_server::store::Store as _;

use super::fixture::Fixture;

/// What there is, for the emulator as well when it wrote down what it finds.
const WARES: &str = include_str!("market.sql");

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    since.as_secs().try_into().unwrap()
}

fn market() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(WARES);
    Some(hotel)
}

fn care(is_on: bool) -> MarketCare {
    MarketCare {
        is_open: true,
        collectibles: CollectibleCare {
            is_on,
            ..CollectibleCare::default()
        },
        ..MarketCare::default()
    }
}

/// Where an offer has got to: its state, who is paid, and whose the thing is.
fn offer(hotel: &Fixture, id: i32) -> String {
    hotel.ask(&format!(
        "SELECT CONCAT_WS(' ', m.state, m.seller_claimed, m.sold_timestamp > 0, i.user_id) \
         FROM marketplace_items m JOIN items i ON i.id = m.item_id WHERE m.id = {id}"
    ))
}

fn credits(hotel: &Fixture, user: i32) -> String {
    hotel.ask(&format!(
        "SELECT CONCAT(credits) FROM users WHERE id = {user}"
    ))
}

fn emeralds(hotel: &Fixture, user: i32) -> String {
    hotel.ask(&format!(
        "SELECT CONCAT(IFNULL(SUM(amount), 0)) FROM users_currency WHERE user_id = {user} AND type = 1001"
    ))
}

/// Somebody wants an offer, and has 1000 to pay with.
fn errand(offer: i32, buyer: i32) -> Errand {
    Errand {
        offer,
        buyer,
        has: 1000,
        currency: Currency::CREDITS,
        now: now(),
    }
}

fn posting(items: &[i32]) -> Posting {
    Posting {
        seller: 7,
        items: items.to_vec(),
        price: 30,
        recipient: 0,
        takes_token: false,
        collectible: None,
        statues: Vec::new(),
        now: now(),
    }
}

fn hex(packet: &Packet) -> String {
    packet.frame().iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

fn number(text: &str) -> i32 {
    text.parse().unwrap()
}

fn search(words: &[&str], text: &str) -> Search {
    Search {
        least: number(words[0]),
        most: number(words[1]),
        text: text.to_owned(),
        order: match words[2] {
            "2" => Order::Cheapest,
            "3" => Order::MostSold,
            "4" => Order::LeastSold,
            "5" => Order::MostOffered,
            "6" => Order::FewestOffered,
            _ => Order::Dearest,
        },
        combines: words[3] == "1",
        source: match words[4] {
            "0" => Source::All,
            "1" => Source::Collectibles,
            _ => Source::Furniture,
        },
    }
}

/// What somebody is told who asks for this.
fn told(hotel: &Fixture, what: &str) -> Packet {
    let words: Vec<&str> = what.split(' ').collect();
    let (store, now) = (&hotel.store, now());
    match words[1] {
        "search" => {
            let text = what.splitn(9, ' ').nth(8).unwrap();
            let search = search(&words[3..8], text);
            let found = store.search_market(&search, &care(words[2] == "1"), now);
            packet::offers(&found.unwrap())
        }
        "stats" => {
            let (sort, sprite) = (number(words[2]), number(words[3]));
            let stats = store.market_stats(sprite, words[4], now).unwrap();
            packet::stats(&stats, (sort, sprite))
        }
        "collectible" => {
            let window = care(true).collectibles.window();
            let stats = store.collectible_stats(words[2], window, now);
            packet::collectible_stats(&stats.unwrap())
        }
        "own" => {
            let mut offers = store.offers_of(number(words[2])).unwrap();
            offers.sort_by_key(|offer| offer.id);
            for offer in &mut offers {
                if offer.state == State::Open && offer.seconds_left(&care(true), now) <= 0 {
                    offer.state = State::Closed;
                }
            }
            let offers: Vec<&Offer> = offers.iter().collect();
            packet::own_offers(&offers, &care(true), now)
        }
        "private" => packet::private_offers(&store.private_offers(number(words[2]), now).unwrap()),
        _ => panic!("{what}"),
    }
    .unwrap()
}

#[test]
fn what_is_found_is_what_the_emulator_finds() {
    let Some(hotel) = market() else { return };
    let path = std::env::var("OCTANE_MARKET_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/market.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for line in golden.lines().filter(|line| line.starts_with("kept ")) {
        let (what, right) = line.split_once('\t').unwrap();
        // How many days ago something was sold and what is left of an offer are counted from now, there as here.
        assert_eq!(hex(&told(&hotel, what)), right, "{what}");
        count += 1;
    }
    assert_eq!(count, 607);
}

#[test]
fn everything_is_found_by_the_cheapest_of_its_sort() {
    let Some(hotel) = market() else { return };
    let found = |text: &str, combines, source| -> Vec<(i32, i32)> {
        let search = Search {
            least: -1,
            most: -1,
            text: text.to_owned(),
            order: Order::Cheapest,
            combines,
            source,
        };
        let lots = hotel.store.search_market(&search, &care(true), now());
        let lots = lots.unwrap().into_iter();
        lots.map(|lot| (lot.offer, lot.count)).collect()
    };
    // What is offered to one person alone, what is over and what costs too much is not among it. Each poster is a sort.
    let all = [(6, 2), (7, 1), (14, 1), (2, 3), (10, 3)];
    assert_eq!(found("", true, Source::Furniture), all);
    let apart = [(6, 2), (7, 1), (14, 1), (2, 3), (10, 1), (9, 1), (8, 1)];
    assert_eq!(found("", false, Source::Furniture), apart);
    // A collectible is one still after ordinary furniture is over.
    assert_eq!(found("", true, Source::Collectibles), [(11, 2), (13, 1)]);
    assert_eq!(found("%", true, Source::All), [(10, 3)]);
}

#[test]
fn something_is_bought_and_paid_for_later() {
    let Some(hotel) = market() else { return };
    let Upshot::Sold(sale) = hotel.store.buy_offer(&errand(1, 8)).unwrap() else {
        panic!("it is theirs");
    };
    assert_eq!((sale.seller, sale.price, sale.item.id), (7, 152, 1));
    assert_eq!((sale.paid.after, sale.earned), (848, None));
    assert_eq!(credits(&hotel, 8), "848");
    assert_eq!(offer(&hotel, 1), "2 0 1 8");
    assert_eq!(
        hotel.store.buy_offer(&errand(1, 9)).unwrap(),
        Upshot::Instead {
            offer: 2,
            price: 100
        }
    );

    let theirs = hotel.store.offers_of(7).unwrap();
    let sold = theirs.iter().filter(|offer| offer.state == State::Sold);
    let sold: Vec<i32> = sold.map(|offer| offer.id).collect();
    assert_eq!(sold, [1, 30]);
    let pay = |offers: &[i32]| {
        let earned = (Currency::CREDITS, 210);
        hotel.store.collect_sales(7, offers, earned).unwrap()
    };
    // One of them is not sold, so none is paid for.
    assert_eq!(pay(&[1, 2]), None);
    assert_eq!(pay(&[1, 30]).unwrap().after, 1210);
    assert_eq!(credits(&hotel, 7), "1210");
    assert_eq!(pay(&[1, 30]), None);
    assert_eq!(pay(&[]), None);
}

#[test]
fn a_seller_is_paid_for_what_is_no_longer_there() {
    let Some(hotel) = market() else { return };
    assert!(matches!(
        hotel.store.buy_offer(&errand(1, 8)).unwrap(),
        Upshot::Sold(_)
    ));
    // The buyer has used it up. What is not sold is nothing without its furniture, and a collectible is paid at once.
    hotel.run(
        "DELETE FROM items WHERE id IN (1, 2, 25); \
         UPDATE marketplace_items SET seller_claimed = 0, user_id = 7 WHERE id = 25",
    );
    let theirs = hotel.store.offers_of(7).unwrap();
    let find = |id| theirs.iter().find(|offer| offer.id == id);
    let sold = find(1).expect("they are owed for it");
    assert_eq!((sold.state, sold.price), (State::Sold, 150));
    assert!(sold.ware.is_gone());
    assert!(find(2).is_none() && find(25).is_none());
    assert!(!find(30).unwrap().ware.is_gone());

    let told = |offers: &[&Offer]| packet::own_offers(offers, &care(true), now()).unwrap();
    // It is on no list, for nobody can say what it was, and what it brought is counted all the same.
    assert_eq!(told(&[sold]).frame()[6..], [0, 0, 0, 150, 0, 0, 0, 0]);
    let pay = || {
        let earned = (Currency::CREDITS, 150);
        hotel.store.collect_sales(7, &[1], earned).unwrap()
    };
    assert_eq!(pay().unwrap().after, 1150);
    assert_eq!(pay(), None);
    let theirs = hotel.store.offers_of(7).unwrap();
    assert!(theirs.iter().all(|offer| offer.id != 1));
}

#[test]
fn what_somebody_cannot_have_is_offered_to_them_elsewhere() {
    let Some(hotel) = market() else { return };
    let buy = |offer, buyer| hotel.store.buy_offer(&errand(offer, buyer)).unwrap();
    // Their own, one that is over, a poster, a collectible, one for somebody else, and none.
    let instead = |offer, price| Upshot::Instead { offer, price };
    assert_eq!(buy(1, 7), instead(3, 100));
    assert_eq!(buy(4, 9), instead(2, 100));
    assert_eq!(buy(5, 7), instead(6, 31));
    assert_eq!(buy(12, 8), instead(14, 71));
    assert_eq!(buy(15, 9), Upshot::SoldOut);
    assert_eq!(buy(16, 8), Upshot::SoldOut);
    assert_eq!(buy(99, 8), Upshot::SoldOut);
    assert_eq!(buy(8, 8), Upshot::TooDear(5050));
    assert!(matches!(buy(15, 8), Upshot::Sold(_)));
    // They say they have more than they have.
    let rich = Errand {
        has: 9000,
        ..errand(10, 8)
    };
    let upshot = hotel.store.buy_offer(&rich).unwrap();
    assert_eq!(upshot, instead(9, 4040));
    assert_eq!(offer(&hotel, 10), "1 0 0 -1");
    assert_eq!(credits(&hotel, 8), "989");
}

#[test]
fn things_are_put_up_for_sale_each_on_its_own() {
    let Some(hotel) = market() else { return };
    // The second is somebody else's.
    let posted = hotel.store.post_offers(&posting(&[40, 42, 41])).unwrap();
    let [(40, first), (41, _)] = *posted else {
        panic!("{posted:?}");
    };
    assert_eq!(offer(&hotel, first), "1 0 0 -1");
    let owner = hotel.ask("SELECT CONCAT(user_id) FROM items WHERE id = 42");
    assert_eq!(owner, "8");
    let count = "SELECT CONCAT(COUNT(*)) FROM marketplace_items WHERE item_id = 42";
    assert_eq!(hotel.ask(count), "0");
}

#[test]
fn a_token_is_only_spent_on_what_is_for_sale() {
    let Some(hotel) = market() else { return };
    let store = &hotel.store;
    assert_eq!(store.market_tokens(7).unwrap(), 0);
    let with_tokens = |items: &[i32]| Posting {
        takes_token: true,
        ..posting(items)
    };
    assert_eq!(store.post_offers(&with_tokens(&[40])).unwrap(), []);
    let (tokens, line) = store.buy_market_tokens(7, 25, 1).unwrap().unwrap();
    assert_eq!((tokens, line.unwrap().after), (1, 975));
    let posted = store.post_offers(&with_tokens(&[42, 40, 41])).unwrap();
    assert_eq!(posted.len(), 1);
    assert_eq!(posted[0].0, 40);
    assert_eq!(store.market_tokens(7).unwrap(), 0);
    assert_eq!(store.buy_market_tokens(7, 976, 5).unwrap(), None);
    assert_eq!(store.buy_market_tokens(7, 0, 5).unwrap(), Some((5, None)));
    let most = store.buy_market_tokens(7, 0, i32::MAX).unwrap();
    assert_eq!(most, Some((i32::MAX, None)));
    assert_eq!(credits(&hotel, 7), "975");
}

#[test]
fn a_promise_is_over_as_soon_as_its_statue_is_for_sale() {
    let Some(hotel) = market() else { return };
    hotel.run(
        "INSERT INTO achievement_resolutions (item_id, user_id, achievement_id, target_level, badge_code, started_at, \
             ends_at) VALUES (40, 7, 1, 1, 'A', 1, 2), (41, 7, 2, 1, 'A', 1, 2), (42, 8, 3, 1, 'A', 1, 2);",
    );
    let statues = [
        (40, Some("anew".to_owned())),
        (41, None),
        (42, Some("anew".to_owned())),
    ];
    let posting = Posting {
        statues: statues.into(),
        ..posting(&[40, 41, 42])
    };
    assert_eq!(hotel.store.post_offers(&posting).unwrap().len(), 2);
    // The last is not theirs to sell, so nothing becomes of it.
    let promises = "SELECT CONCAT(GROUP_CONCAT(item_id)) FROM achievement_resolutions";
    assert_eq!(hotel.ask(promises), "42");
    let engraved =
        "SELECT GROUP_CONCAT(id, '=', extra_data ORDER BY id) FROM items WHERE id IN (40, 41, 42)";
    assert_eq!(hotel.ask(engraved), "40=anew,41=,42=");
}

#[test]
fn what_is_not_sold_is_taken_back() {
    let Some(hotel) = market() else { return };
    let recalled = hotel.store.take_back(7, &[4, 3, 30, 99]).unwrap();
    let [(4, Recall::Back(item)), rest @ ..] = &*recalled else {
        panic!("{recalled:?}");
    };
    assert_eq!((item.id, item.owner), (4, 7));
    let theirs = [
        (3, Recall::NotTheirs),
        (30, Recall::Stays),
        (99, Recall::NotTheirs),
    ];
    assert_eq!(rest, theirs);
    let gone = "SELECT CONCAT(COUNT(*)) FROM marketplace_items WHERE id = 4";
    assert_eq!(hotel.ask(gone), "0");
    assert_eq!(offer(&hotel, 30), "2 0 1 8");
}

#[test]
fn a_collectible_is_bought_and_its_seller_paid_at_once() {
    let Some(hotel) = market() else { return };
    hotel.run("INSERT INTO users_currency (user_id, type, amount) VALUES (8, 1001, 50);\n");
    let buy = |buyer, name: &str, price, has| {
        let errand = CollectibleErrand {
            name: name.to_owned(),
            price,
            buyer,
            has,
            care: care(true).collectibles,
            now: now(),
        };
        hotel.store.buy_collectible(&errand).unwrap()
    };
    assert_eq!(buy(8, "nft_cup", 19, 50), CollectibleUpshot::Dearer(11, 20));
    assert_eq!(
        buy(8, "nft_cup", 20, 19),
        CollectibleUpshot::TooPoor(11, 20)
    );
    assert_eq!(buy(7, "nft_flag", 60, 90), CollectibleUpshot::Own);
    assert_eq!(buy(8, "chair", 60, 90), CollectibleUpshot::SoldOut);
    let CollectibleUpshot::Sold(sale) = buy(8, "nft_cup", 25, 50) else {
        panic!("it is theirs");
    };
    assert_eq!((sale.offer, sale.price, sale.paid.after), (11, 20, 30));
    let (earned, line) = sale.earned.unwrap();
    assert_eq!((earned, line.after), (19, 19));
    assert_eq!(
        (emeralds(&hotel, 7), emeralds(&hotel, 8)),
        ("19".into(), "30".into())
    );
    assert_eq!(offer(&hotel, 11), "2 1 1 8");
    // They only say that they can pay for the next.
    assert_eq!(buy(8, "nft_flag", 60, 60), CollectibleUpshot::Failed);
    assert_eq!(offer(&hotel, 13), "1 0 0 -1");
}

#[test]
fn somebody_has_only_so_many_collectibles_for_sale() {
    let Some(hotel) = market() else { return };
    let window = care(true).collectibles.window();
    let post = |most| {
        let posting = Posting {
            collectible: Some((most, window)),
            ..posting(&[41])
        };
        hotel.store.post_offers(&posting).unwrap().len()
    };
    // They have two already.
    assert_eq!((post(2), post(3)), (0, 1));
    let is_one = "SELECT CONCAT(nft) FROM marketplace_items WHERE item_id = 41";
    assert_eq!(hotel.ask(is_one), "1");
}

#[test]
fn what_is_offered_to_somebody_alone_is_theirs_to_see() {
    let Some(hotel) = market() else { return };
    let offers = hotel.store.private_offers(8, now()).unwrap();
    let offers: Vec<_> = offers.iter().map(|offer| (offer.id, offer.price)).collect();
    assert_eq!(offers, [(15, 11), (17, 12)]);
    assert_eq!(hotel.store.private_offers(7, now()).unwrap(), []);
    let alone = Posting {
        recipient: 9,
        ..posting(&[40])
    };
    hotel.store.post_offers(&alone).unwrap();
    let theirs = hotel.store.private_offers(9, now()).unwrap();
    assert_eq!(
        (theirs[0].seller.as_str(), theirs[0].minutes),
        ("ada", 2880)
    );
}
