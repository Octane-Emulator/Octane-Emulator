//! Habbicons that people buy, claim, like and use, in the database.

use std::fmt::Write as _;

use polaris_game::ItemId;
use polaris_game::furniture::wired::{Prize, Raffle};
use polaris_persistence::Isolation;
use polaris_server::friend::letter::{Draft, PICTURE};
use polaris_server::habbicon::records::HabbiconRecords as _;
use polaris_server::habbicon::{Album, Deed, Refusal, Standing, packet};
use polaris_server::handout::records::PrizeRecords as _;
use polaris_server::handout::{Draw, Drawn};
use polaris_server::purse::Currency;
use polaris_server::rcon::bounty::BountyRecords as _;
use polaris_server::shop::{Bargain, Good, Order, Outcome, Way};
use polaris_server::store::Store as _;
use polaris_server::voucher::{Redeemed, Redemption};

use crate::fixture::Fixture;

const GOLDEN: &str = include_str!("../golden/habbicons.txt");
const ME: i32 = 2;
const LEFT: &str = "SELECT CONCAT_WS(' ', \
    COALESCE((SELECT GROUP_CONCAT(CONCAT(habbicon_id, ':', state, ':', unseen) ORDER BY habbicon_id) \
        FROM users_habbicons WHERE user_id = 2), '-'), \
    COALESCE((SELECT GROUP_CONCAT(habbicon_id ORDER BY last_used) \
        FROM users_habbicons WHERE user_id = 2 AND last_used > 0), '-'), \
    (SELECT credits FROM users WHERE id = 2), \
    (SELECT COALESCE(MAX(amount), 0) FROM users_currency WHERE user_id = 2 AND type = 5))";

fn hotel() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current)
            VALUES (2, 'Ada', '', 0, '', ''), (3, 'Zoe', '', 0, '', '');",
    );
    Some(hotel)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

/// Puts everything there that a scene of the recording begins with. It says whether there is a lock on their account.
fn set(hotel: &Fixture, scene: &[&str]) -> bool {
    let mut sql = "DELETE FROM users_habbicons;\nDELETE FROM habbicons;\n\
                   DELETE FROM habbicon_collections;\nDELETE FROM users_currency;\n"
        .to_owned();
    let mut is_locked = false;
    for line in scene {
        let mut words = line.split(' ');
        let what = words.next().unwrap();
        let numbers: Vec<&str> = words.collect();
        let written = match (what, &numbers[..]) {
            ("collection", [id, rest @ ..]) => format!(
                "INSERT INTO habbicon_collections VALUES ({id}, 'set {id}', {})",
                rest.join(", ")
            ),
            ("habbicon", [id, collection, rest @ ..]) => format!(
                "INSERT INTO habbicons VALUES ({id}, {collection}, 'icon_{id}', {})",
                rest.join(", ")
            ),
            ("has", all) => format!("INSERT INTO users_habbicons VALUES (2, {})", all.join(", ")),
            ("money", [credits, points, locked]) => {
                is_locked = *locked == "1";
                format!(
                    "UPDATE users SET credits = {credits} WHERE id = 2;\n\
                     INSERT INTO users_currency (user_id, type, amount) VALUES (2, 5, {points})"
                )
            }
            _ => continue,
        };
        writeln!(sql, "{written};").unwrap();
    }
    hotel.run(&sql);
    is_locked
}

fn order(habbicon: i32, credits: i32, points: i32) -> Order {
    Order {
        user: ME,
        offer: 21,
        name: "offer 21".to_owned(),
        amount: 1,
        way: Way::Honours,
        goods: vec![Good::Habbicon {
            id: habbicon,
            is_sold: true,
        }],
        is_single: false,
        credits,
        points,
        currency: Currency::new(5),
        is_spared: (false, false),
        is_free: false,
        edition: None,
        daily: None,
        rented_until: None,
        bubble: 0,
        unlocks: Vec::new(),
        now: 1000,
    }
}

/// Does what a line says. Gives back how they stand with habbicons then if they are told that, and why not if nothing came of
/// it.
fn act(hotel: &Fixture, line: &str, is_locked: bool) -> (Option<Album>, Option<i32>) {
    let store = &hotel.store;
    let words: Vec<&str> = line.split(' ').collect();
    let number = |at: usize| words[at].parse::<i32>().unwrap();
    let deed = |deed: Deed| {
        if deed.is_locked_away() && is_locked {
            return (None, Some(Refusal::Failed as i32));
        }
        match store.collect_icon(ME, deed, number(1)).unwrap() {
            Ok(change) => (Some(change.album), None),
            Err(why) => (None, deed.is_getting().then_some(why as i32)),
        }
    };
    match words[0] {
        "login" | "9460" => (Some(store.album(ME).unwrap()), None),
        "9462" => deed(Deed::Buy),
        "9463" => deed(Deed::BuyCollection),
        "9464" => deed(Deed::Claim),
        "9465" => deed(Deed::Like),
        "9466" => deed(Deed::Unlike),
        "3493" => {
            if number(1) == 8 {
                store.have_seen_icons(ME, &[]).unwrap();
            }
            (None, None)
        }
        "2343" => {
            let which: Vec<i32> = (3..words.len()).map(number).collect();
            let is_whole = usize::try_from(number(2)).unwrap() == which.len();
            // Nothing is asked of the database when none is named, for that means all of them there.
            if number(1) == 8 && is_whole && !which.is_empty() {
                store.have_seen_icons(ME, &which).unwrap();
            }
            (None, None)
        }
        "offer" if number(4) > 1 => (None, None),
        "offer" => {
            let order = order(number(1), number(2), number(3));
            let fauna = store.fauna().unwrap();
            match store.buy(&order, &fauna).unwrap() {
                Outcome::Done(receipt) => (receipt.icons.map(|change| change.album), None),
                Outcome::Refused(_) => (None, None),
            }
        }
        "prize" => {
            let good = |id| Good::Habbicon { id, is_sold: false };
            let goods = words.last().unwrap().parse().map(good);
            let fauna = store.fauna().unwrap();
            let given = goods.map(|good| store.hand_goods(ME, &[good], &fauna, 1000).unwrap());
            let receipt = given.ok().flatten().and_then(|receipt| receipt.icons);
            (receipt.map(|change| change.album), None)
        }
        "give" if number(1) != ME || number(2) == 0 => (None, None),
        "give" => {
            let given = store.give_icon(ME, number(2)).unwrap();
            assert_eq!(given.is_ok(), number(3) == 0);
            (given.ok().map(|change| change.album), None)
        }
        "send" if number(1) == 3 => {
            let draft = Draft {
                from: ME,
                kind: PICTURE,
                text: words[2].to_owned(),
                extra: Some(words[3].trim_start_matches('-').to_owned()),
            };
            let sent = draft.send_to(3, store, 1000).unwrap();
            let Ok(sent) = sent else {
                return (None, None);
            };
            assert_eq!(sent.letter.kind, PICTURE);
            let icon = sent.picture.unwrap().id;
            (store.use_icon(ME, icon, 1000).unwrap(), None)
        }
        "use" => (store.use_icon(ME, number(1), 1000).unwrap(), None),
        // Nothing comes of these.
        "9461" | "send" => (None, None),
        _ => panic!("nothing one can do: {line}"),
    }
}

#[test]
fn habbicons_are_kept_the_way_the_emulator_keeps_them() {
    let Some(hotel) = hotel() else { return };
    let lines: Vec<&str> = GOLDEN.lines().filter(|l| !l.starts_with('#')).collect();
    let mut steps = 0;
    for scene in lines.chunk_by(|_, next| !next.starts_with("scene ")) {
        let begin = scene.iter().position(|line| line.starts_with('>')).unwrap();
        let is_locked = set(&hotel, &scene[..begin]);
        for step in scene[begin..].chunk_by(|_, next| !next.starts_with('>')) {
            let at = format!("{} {}", scene[0], step[0]);
            let (album, why) = act(&hotel, &step[0][2..], is_locked);
            let told = |header: &str| {
                let mut told = step.iter().filter_map(|line| line.strip_prefix(header));
                told.next().map(ToOwned::to_owned)
            };
            let body = |packet: polaris_protocol::Packet| hex(&packet.frame()[6..]);
            let owned = album
                .as_ref()
                .map(|album| body(packet::own(album).unwrap()));
            assert_eq!(owned, told("< 9465 "), "{at}");
            // Of what is new they are not told when they only use one.
            let is_used = ["> use ", "> send "]
                .iter()
                .any(|used| step[0].starts_with(used));
            if !is_used {
                let unseen = album.as_ref().and_then(packet::unseen);
                let unseen = unseen.map(|packet| body(packet.unwrap()));
                assert_eq!(unseen, told("< 2103 "), "{at}");
            }
            if let Some(why) = why {
                assert_eq!(Some(format!("{why:08x}")), told("< 1404 "), "{at}");
            }
            if let Some(left) = told("= ") {
                assert_eq!(hotel.ask(LEFT), left, "{at}");
            }
            steps += 1;
        }
    }
    assert!(steps > 500, "only {steps} steps");
}

/// Two habbicons for five credits and two diamonds each, and one for whoever has both.
const COLLECTION: &str = "
INSERT INTO habbicon_collections VALUES (6, 'toast', 63, 7, 0, 0);
INSERT INTO habbicons VALUES
    (61, 6, 'one', 5, 2, 5, 1, 0), (62, 6, 'two', 5, 2, 5, 1, 0), (63, 6, 'all', 0, 0, 0, 1, 0);
UPDATE users SET credits = 20 WHERE id = 2;
INSERT INTO users_currency (user_id, type, amount) VALUES (2, 5, 3);
";

const RANK: &str = "
INSERT INTO permission_ranks (id, rank_name, level, badge, prefix, prefix_color, log_commands,
        max_rooms, max_favourite_rooms)
    VALUES (1, 'User', 1, '', '', '', '0', 60, 40);
";

#[test]
fn what_is_paid_for_a_habbicon_is_in_the_books() {
    let Some(hotel) = hotel() else { return };
    hotel.run(COLLECTION);
    let store = &hotel.store;
    let bought = store.collect_icon(ME, Deed::Buy, 61).unwrap().unwrap();
    assert_eq!(bought.changed, [(61, Standing::Owned)]);
    let left: Vec<i32> = bought.paid.iter().map(|(.., line)| line.after).collect();
    assert_eq!(left, [15, 1]);
    let books = "SELECT GROUP_CONCAT(operation, ' ', reason, ' ', amount, ' ', \
         SUBSTRING_INDEX(operation_id, ':', 2), ' ', SUBSTRING_INDEX(operation_id, ':', -1), ' ', \
         operation_id = CONCAT(context, ':', currency_type) ORDER BY id) FROM logs_economy";
    let two = "habbicon_purchase habbicon.purchase -5 habbicon:2 -1 1,\
               habbicon_purchase habbicon.purchase -2 habbicon:2 5 1";
    assert_eq!(hotel.ask(books), two);

    // They have the credits and not the diamonds, and keep both.
    let refused = store.collect_icon(ME, Deed::Buy, 62).unwrap();
    assert_eq!(refused, Err(Refusal::TooFewPoints));
    assert_eq!(hotel.ask(books), two);
    assert_eq!(hotel.ask(LEFT), "61:2:1 - 15 1");
    let nobody = store.collect_icon(77, Deed::Claim, 61).unwrap();
    assert_eq!(nobody, Err(Refusal::Impossible));
}

#[test]
fn an_offer_with_a_habbicon_is_bought_or_nothing_is_paid() {
    let Some(hotel) = hotel() else { return };
    hotel.run(COLLECTION);
    let (store, fauna) = (&hotel.store, hotel.store.fauna().unwrap());
    let buy = |habbicon| store.buy(&order(habbicon, 3, 1), &fauna).unwrap();
    let Outcome::Done(receipt) = buy(61) else {
        panic!("not sold");
    };
    assert_eq!(receipt.icons.unwrap().changed, [(61, Standing::Owned)]);
    let refused = |refusal| Outcome::Refused(refusal);
    assert_eq!(buy(61), refused(polaris_server::shop::Refusal::HasHabbicon));
    assert_eq!(buy(63), refused(polaris_server::shop::Refusal::Impossible));
    assert_eq!(buy(77), refused(polaris_server::shop::Refusal::Impossible));
    assert_eq!(hotel.ask(LEFT), "61:2:1 - 17 2");
    let logged = "SELECT GROUP_CONCAT(catalog_item_id, ' ', item_ids, '|', cost_credits, ' ', \
         cost_points, ' ', amount) FROM logs_shop_purchases";
    assert_eq!(hotel.ask(logged), "21 |3 1 1");
}

#[test]
fn a_deal_with_a_habbicon_is_had_and_paid_for_once() {
    let Some(hotel) = hotel() else { return };
    hotel.run(COLLECTION);
    let store = &hotel.store;
    let fauna = store.fauna().unwrap();
    let free = Order {
        is_free: true,
        ..order(61, 0, 0)
    };
    let bargain = Bargain {
        deal: 1,
        times: 3,
        most: 3,
        credits: 5,
        points: 1,
        currency: Currency::new(5),
    };
    store.dealings(ME, 1).unwrap();
    let had = store.strike(&free, &bargain, &fauna).unwrap();
    let refusal = polaris_server::shop::Refusal::HasHabbicon;
    assert_eq!((had.receipts.len(), had.refusal), (1, Some(refusal)));
    assert_eq!(hotel.ask(LEFT), "61:2:1 - 15 2");
    let again = store.strike(&free, &bargain, &fauna).unwrap();
    assert_eq!((again.receipts.len(), again.refusal), (0, Some(refusal)));
    assert_eq!(hotel.ask(LEFT), "61:2:1 - 15 2");
}

/// Waits until so many of a hotel's transactions wait for a row that another one holds.
fn until_waiting(hotel: &Fixture, many: usize) {
    let waiting = "SELECT CAST(COUNT(*) AS CHAR) FROM information_schema.innodb_trx t \
         JOIN information_schema.processlist p ON p.id = t.trx_mysql_thread_id \
         WHERE p.db = DATABASE() AND t.trx_state = 'LOCK WAIT'";
    for _ in 0..100 {
        if hotel.ask(waiting) == many.to_string() {
            return;
        }
        // The database looks no more often than ten times a second itself.
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    panic!("they do not wait");
}

/// Has somebody buy habbicon 61 in the window for them, and `other` come right after that, before the purchase is through.
fn as_they_buy_one<T: Send>(hotel: &Fixture, other: impl FnOnce() -> T + Send) -> T {
    hotel.run("START TRANSACTION;\nSELECT id FROM users WHERE id = 2 FOR UPDATE;\n");
    std::thread::scope(|scope| {
        let window = scope.spawn(|| hotel.store.collect_icon(ME, Deed::Buy, 61));
        until_waiting(hotel, 1);
        let other = scope.spawn(other);
        until_waiting(hotel, 2);
        hotel.run("COMMIT;\n");
        let bought = window.join().unwrap().unwrap().unwrap();
        assert_eq!(bought.changed, [(61, Standing::Owned)]);
        other.join().unwrap()
    })
}

#[test]
fn a_code_is_not_used_up_for_a_habbicon_they_are_just_buying() {
    let Some(hotel) = hotel() else { return };
    hotel.run(COLLECTION);
    hotel.run("INSERT INTO vouchers (id, code, catalog_item_id, amount, `limit`) VALUES (1, 'ICON', 21, 5, 1);");
    // Its transactions see all tables as they were at the first look, which the lock has to come before.
    let store = &hotel.store_that_sees(Isolation::Repeatable);
    let fauna = store.fauna().unwrap();
    let (voucher, _) = store.voucher("ICON", ME).unwrap().unwrap();
    let redemption = Redemption {
        voucher,
        user: ME,
        order: Some(Order {
            is_free: true,
            ..order(61, 0, 0)
        }),
        now: 1000,
    };
    let redeemed = as_they_buy_one(&hotel, || store.take_voucher(&redemption, &fauna).unwrap());
    let refusal = polaris_server::shop::Refusal::HasHabbicon;
    assert_eq!(redeemed, Redeemed::Refused(refusal));
    let used = "SELECT CAST(COUNT(*) AS CHAR) FROM voucher_history";
    assert_eq!(hotel.ask(used), "0", "it is still good");
    assert_eq!(hotel.ask(LEFT), "61:2:1 - 15 1");
}

#[test]
fn nobody_wins_a_habbicon_they_are_just_buying() {
    let Some(hotel) = hotel() else { return };
    hotel.run(COLLECTION);
    // Its transactions see all tables as they were at the first look, which the lock has to come before.
    let store = &hotel.store_that_sees(Isolation::Repeatable);
    let fauna = store.fauna().unwrap();
    let draw = Draw {
        user: ME,
        item: ItemId::new(9),
        raffle: Raffle {
            prizes: vec![Prize {
                number: 1,
                is_badge: false,
                what: "cata#21".to_owned(),
                odds: 0,
            }],
            spacing: 9,
            is_each_once: true,
            ..Raffle::default()
        },
        luck: 0,
        now: 1000,
        order: Some(Order {
            is_free: true,
            ..order(61, 0, 0)
        }),
    };
    let drawn = as_they_buy_one(&hotel, || store.draw_prize(&draw, &fauna).unwrap());
    let refusal = polaris_server::shop::Refusal::HasHabbicon;
    assert_eq!(drawn, Drawn::Refused(refusal));
    let won = "SELECT CAST(COUNT(*) AS CHAR) FROM wired_rewards_given";
    assert_eq!(hotel.ask(won), "0", "they can still win it");
    assert_eq!(hotel.ask(LEFT), "61:2:1 - 15 1");
}

#[test]
fn the_last_ten_that_were_used_are_kept_in_mind() {
    let Some(hotel) = hotel() else { return };
    let ids = 1..=12;
    let icons = ids
        .clone()
        .map(|id| format!("({id}, 1, 'i', 0, 0, 0, 1, 1)"));
    let icons: Vec<String> = icons.collect();
    hotel.run(&format!(
        "INSERT INTO habbicon_collections VALUES (1, 'c', 0, 0, 0, 0);\n\
         INSERT INTO habbicons VALUES {};\n",
        icons.join(", ")
    ));
    let mut recent = Vec::new();
    // They come faster than the clock goes, which has even been put back once.
    for (id, now) in ids.chain([3]).zip([5, 5, 5, 4, 5, 5, 5, 5, 5, 5, 5, 5, 5]) {
        let album = hotel.store.use_icon(ME, id, now).unwrap().unwrap();
        recent = album.recent;
    }
    assert_eq!(recent, [3, 12, 11, 10, 9, 8, 7, 6, 5, 4]);
    assert_eq!(hotel.store.use_icon(ME, 99, 5).unwrap(), None);
    assert_eq!(hotel.store.use_icon(77, 1, 5).unwrap(), None);
}

#[test]
fn an_account_is_found_with_its_habbicons_or_without_any_table_of_them() {
    let Some(hotel) = hotel() else { return };
    hotel.run(COLLECTION);
    hotel.run(RANK);
    hotel.run("UPDATE users SET auth_ticket = 'a' WHERE id = 2;");
    let caller = polaris_server::store::Caller {
        address: [127, 0, 0, 1].into(),
        machine: String::new(),
    };
    let find = |ticket: &str| {
        let ticket = polaris_session::ticket::validate(ticket).unwrap();
        match hotel.store.redeem(&ticket, &caller, 1000).unwrap() {
            polaris_server::store::Login::Known(account) => account.icons,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(find("a").unwrap().icons.len(), 3);
    hotel.run("DROP TABLE users_habbicons;\nUPDATE users SET auth_ticket = 'b' WHERE id = 2;");
    assert_eq!(find("b"), None, "they come in all the same");
}
