//! Chests, and what is written down of them.
//!
//! In `tests/golden/chest_log.txt` a `row` is one of `wired_chest_transactions`, field by field. A `page` says what it is
//! about, how much there is on it, which it is and of which chest, and then what a client is shown; `details` is
//! everything about one thing that was done, or nothing. They were read when it was `now`.

use polaris_game::ItemId;
use polaris_game::furniture::Limited;
use polaris_game::furniture::chest::Keeps;
use polaris_protocol::Packet;
use polaris_server::chest::ledger::{Deed, Line, Query};
use polaris_server::chest::records::ChestRecords;
use polaris_server::chest::{
    Emptying, Enlarging, Filling, Notice, Page, Part, Payment, Settlement, StoredChest,
    StoredPiece, packet,
};
use polaris_server::earnings::Category;
use polaris_server::furniture::StoredItem;
use polaris_server::purse::{Booking, Currency, Verdict};
use polaris_server::store::Store;

use super::NOW;
use super::fixture::Fixture;

const GOLDEN: &str = include_str!("../golden/chest_log.txt");

const PLACES: &str = "
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits, `rank`)
    VALUES (1, 'Ada', '', 0, '', '', 100, 1), (2, 'Zoe', '', 0, '', '', 5, 1);
INSERT INTO users_settings (user_id) VALUES (1), (2);
INSERT INTO rooms (id, owner_id, name) VALUES (9, 1, 'home');
INSERT INTO items_base (id, item_name) VALUES (3, 'chair'), (4, 'wf_storage_furni1'), (5, 'wf_storage_coins1');
INSERT INTO items (id, user_id, room_id, item_id, extra_data, wired_data, limited_data, guild_id, expires)
    VALUES (50, 1, 9, 4, '0', '', '0:0', 0, -1), (51, 1, 0, 5, '0', '', '0:0', 0, -1),
        (60, 1, 0, 3, '2', 'text', '50:3', 7, -1), (61, 1, 0, 3, '', '', '0:0', 0, -1),
        (62, 1, 9, 3, '0', '', '0:0', 0, -1), (63, 2, 0, 3, '0', '', '0:0', 0, -1),
        (64, 1, 0, 3, '0', '', '0:0', 0, -1);
";

const FURNITURE: ItemId = ItemId::new(50);
const COINS: ItemId = ItemId::new(51);

fn hotel_with_chests() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PLACES);
    Some(hotel)
}

fn page(chest: ItemId, settings: &str) -> Page {
    Page {
        chest,
        keeps: if chest == COINS {
            Keeps::Coins
        } else {
            Keeps::Furniture
        },
        level: 0,
        settings: settings.to_owned(),
    }
}

fn filling(chest: ItemId, items: &[i32], coins: i32) -> Filling {
    Filling {
        page: page(chest, "{}"),
        user: 1,
        items: items.to_vec(),
        coins,
        batch: 77,
    }
}

fn emptying(chest: ItemId, user: i32, items: &[i32], coins: i32) -> Emptying {
    Emptying {
        user,
        parts: vec![Part {
            chest,
            items: items.to_vec(),
            coins,
        }],
        payment: (coins > 0).then(|| {
            let booking = Booking::grant(user, Currency::CREDITS, coins, "a.chest");
            Payment::AtOnce(booking)
        }),
    }
}

#[test]
fn furniture_goes_into_a_chest_and_comes_out_as_it_was() {
    let Some(hotel) = hotel_with_chests() else {
        return;
    };
    let store = &hotel.store;
    // What stands in a room or is somebody else's stays where it is.
    let filled = store.fill_chest(&filling(FURNITURE, &[60, 62, 63, 61], 0));
    let mut filled = filled.unwrap();
    filled.sort_unstable();
    assert_eq!(filled, [60, 61]);
    let left = "SELECT GROUP_CONCAT(id ORDER BY id) FROM items WHERE id >= 60";
    assert_eq!(hotel.ask(left), "62,63,64");
    let stored = |id: i32| {
        let mut room = store.furniture_in(9).unwrap();
        room.retain(|item| item.id == id);
        room.remove(0).chest
    };
    let piece = |id, state: &str, limited| StoredPiece {
        id,
        batch: 77,
        article: 3,
        state: state.to_owned(),
        limited,
    };
    let edition = Some(Limited { number: 3, of: 50 });
    let chest = StoredChest {
        settings: "{}".to_owned(),
        furniture: vec![piece(60, "2", edition), piece(61, "", None)],
        ..StoredChest::default()
    };
    assert_eq!(stored(50), Some(chest));
    assert_eq!(stored(62), None);

    // All that somebody wants comes out, or nothing does.
    let gone = store.empty_chests(&emptying(FURNITURE, 2, &[60, 99], 0));
    assert_eq!(gone.unwrap(), None);
    let count = "SELECT CONCAT(COUNT(*)) FROM wired_chest_items";
    assert_eq!(hotel.ask(count), "2");
    // Something else has one of the numbers by now.
    hotel.run("INSERT INTO items (id, user_id, item_id, extra_data) VALUES (61, 1, 3, '');\n");
    let out = store.empty_chests(&emptying(FURNITURE, 2, &[61, 60], 0));
    let out = out.unwrap().unwrap();
    assert_eq!(out.line, None);
    let [first, second] = &*out.items else {
        panic!("two came out: {out:?}");
    };
    assert_eq!(
        (first.id, first.owner),
        (60, 2),
        "those that keep their number are first"
    );
    assert_eq!((first.limited, &*first.state), (edition, "2"));
    assert!(second.id > 64 && second.owner == 2);
    assert_eq!(hotel.ask(count), "0");
    let kept = "SELECT CONCAT(wired_data, guild_id, limited_data) FROM items WHERE id = 60";
    assert_eq!(hotel.ask(kept), "text750:3");
}

#[test]
fn teleporters_lead_to_each_other_after_a_time_in_a_chest() {
    let Some(hotel) = hotel_with_chests() else {
        return;
    };
    hotel.run("INSERT INTO items_teleports (teleport_one_id, teleport_two_id) VALUES (60, 62);\n");
    let store = &hotel.store;
    let filled = store.fill_chest(&filling(FURNITURE, &[60], 0));
    assert_eq!(filled.unwrap(), [60]);
    let leads = |items: &[StoredItem], id| {
        let item = items.iter().find(|item| item.id == id);
        item.and_then(|item| item.leads_to)
    };
    // The other knows where it will lead to again.
    assert_eq!(leads(&store.furniture_in(9).unwrap(), 62), Some(60));
    let out = store.empty_chests(&emptying(FURNITURE, 1, &[60], 0));
    assert_eq!(leads(&out.unwrap().unwrap().items, 60), Some(62));
}

#[test]
fn coins_go_in_and_out_whole() {
    let Some(hotel) = hotel_with_chests() else {
        return;
    };
    let store = &hotel.store;
    // One of them is not there, so nothing goes in.
    let filled = store.fill_chest(&filling(COINS, &[60, 63], 40));
    assert_eq!(filled.unwrap(), [0; 0]);
    let filled = store.fill_chest(&filling(COINS, &[60, 64], 40));
    assert_eq!(filled.unwrap().len(), 2);
    let coins =
        "SELECT CONCAT(coins, ':', kind, ':', owner_id) FROM wired_chests WHERE item_id = 51";
    assert_eq!(hotel.ask(coins), "40:0:1");
    assert_eq!(
        hotel.ask("SELECT CONCAT(COUNT(*)) FROM items WHERE id IN (60, 64)"),
        "0"
    );

    let out = store.empty_chests(&emptying(COINS, 2, &[], 41));
    assert_eq!(out.unwrap(), None);
    let out = store.empty_chests(&emptying(COINS, 2, &[], 15)).unwrap();
    assert_eq!(out.unwrap().line.unwrap().after, 20);
    assert_eq!(hotel.ask(coins), "25:0:1");
    let paid = "SELECT CONCAT(credits) FROM users WHERE id = 2";
    assert_eq!(hotel.ask(paid), "20");
}

#[test]
fn a_chest_is_set_and_made_larger() {
    let Some(hotel) = hotel_with_chests() else {
        return;
    };
    let store = &hotel.store;
    let chest =
        "SELECT CONCAT(capacity_level, settings, owner_id) FROM wired_chests WHERE item_id = 51";
    store
        .keep_chest(&page(COINS, "{\"name\":\"oro\"}"))
        .unwrap();
    assert_eq!(hotel.ask(chest), "0{\"name\":\"oro\"}1");
    hotel.run("UPDATE items SET user_id = 2 WHERE id = 51;\n");
    store.keep_chest(&page(COINS, "{}")).unwrap();
    assert_eq!(hotel.ask(chest), "0{}2");

    let enlarging = |before, level, credits: i32| Enlarging {
        page: Page {
            level,
            ..page(COINS, "{}")
        },
        before,
        bookings: vec![Booking::grant(1, Currency::CREDITS, -credits, "a.chest")],
    };
    let verdict = store.enlarge_chest(&enlarging(0, 2, 20)).unwrap();
    assert!(matches!(verdict, Verdict::Done(lines) if lines[0].after == 80));
    // It is larger already than somebody thinks, or they cannot pay.
    for (before, credits) in [(0, 20), (2, 81)] {
        let verdict = store.enlarge_chest(&enlarging(before, before + 1, credits));
        let refused = usize::from(before == 0);
        assert!(matches!(verdict.unwrap(), Verdict::Refused(which) if which == refused));
    }
    assert_eq!(hotel.ask(chest), "2{}2");
    assert_eq!(
        hotel.ask("SELECT CONCAT(credits) FROM users WHERE id = 1"),
        "80"
    );
}

#[test]
fn what_is_in_a_chest_that_is_gone_goes_back() {
    let Some(hotel) = hotel_with_chests() else {
        return;
    };
    let store = &hotel.store;
    store.fill_chest(&filling(FURNITURE, &[60, 61], 0)).unwrap();
    store.fill_chest(&filling(COINS, &[64], 30)).unwrap();
    // One was rented, and has run out.
    hotel.run("UPDATE items SET expires = 100 WHERE id = 50;\n");
    let (owner, emptied) = store.discard_run_out(FURNITURE, 100).unwrap().unwrap();
    assert_eq!((owner, emptied.items.len(), emptied.line), (1, 2, None));
    assert_eq!(store.discard_run_out(FURNITURE, 100).unwrap(), None);
    // The other was deleted by something that knows nothing of chests.
    hotel.run("DELETE FROM items WHERE id = 51;\n");
    store.clear_lost_chests().unwrap();
    assert_eq!(
        hotel.ask("SELECT CONCAT(credits) FROM users WHERE id = 1"),
        "130"
    );
    assert_eq!(hotel.ask("SELECT CONCAT(COUNT(*)) FROM wired_chests"), "0");
    let back = "SELECT GROUP_CONCAT(id ORDER BY id) FROM items WHERE user_id = 1";
    assert_eq!(hotel.ask(back), "60,61,62");

    let by = "SELECT CONCAT(operation, COALESCE(actor_id, ' by nobody')) FROM logs_economy";
    assert_eq!(hotel.ask(by), "wired_chest_release by nobody");

    // Nothing goes into one that is gone.
    hotel.run("INSERT INTO items (id, user_id, item_id, extra_data) VALUES (80, 1, 3, '');\n");
    let filled = store.fill_chest(&filling(COINS, &[80], 5)).unwrap();
    assert_eq!(filled, [0; 0]);

    // Nobody has the last, who could get it.
    hotel.run(
        "INSERT INTO wired_chests (item_id, owner_id, coins, settings) VALUES (70, 99, 5, '');\n",
    );
    store.clear_lost_chests().unwrap();
    assert_eq!(hotel.ask("SELECT CONCAT(COUNT(*)) FROM wired_chests"), "1");
}

#[test]
fn an_owner_is_told_the_last_five_things_once() {
    let Some(hotel) = hotel_with_chests() else {
        return;
    };
    let store = &hotel.store;
    let notice = |amount, room| Notice {
        chest: COINS,
        reason: 1,
        name: "x".repeat(70),
        by: "Zoe".to_owned(),
        amount,
        room,
    };
    for amount in 1..=7 {
        let room = if amount == 7 { 8 } else { 9 };
        store.leave_notice(1, &notice(amount, room), NOW).unwrap();
    }
    store.leave_notice(2, &notice(40, 9), NOW).unwrap();
    let told = store.take_notices(1).unwrap();
    let is_old = std::env::var("POLARIS_TEST_DB_SCHEMA").is_ok_and(|schema| schema == "old");
    if is_old {
        // That hotel has no table for it yet, and does without.
        assert_eq!(told, []);
        return;
    }
    let amounts: Vec<(i32, i32)> = told.iter().map(|told| (told.amount, told.room)).collect();
    assert_eq!(amounts, [(3, 9), (4, 9), (5, 9), (6, 9), (7, 0)]);
    assert_eq!(told[0].name.len(), 64);
    assert_eq!(store.take_notices(1).unwrap(), []);
    assert_eq!(store.take_notices(2).unwrap().len(), 1);
}

fn hex(packet: &Packet) -> String {
    use std::fmt::Write;
    let frame = packet.frame().iter().skip(4);
    frame.fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

fn golden(kind: &'static str) -> impl Iterator<Item = &'static str> {
    GOLDEN.lines().filter_map(move |line| {
        let (word, rest) = line.split_once(' ')?;
        (word == kind).then_some(rest)
    })
}

/// The room that the file asks about.
const ROOM: i32 = 990_077;

#[test]
fn what_was_done_is_read_the_same_page_by_page() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    let now: i64 = golden("now").next().unwrap().parse().unwrap();
    for row in golden("row") {
        let fields: Vec<String> = row
            .split('\t')
            .enumerate()
            .map(|(index, field)| match (index, field) {
                (10, "-") => "NULL".to_owned(),
                (7 | 10 | 14, text) => format!("'{text}'"),
                (_, number) => number.to_owned(),
            })
            .collect();
        hotel.run(&format!(
            "INSERT INTO wired_chest_transactions (id, room_id, chest_id, chest_kind, \
                 transaction_type, source, user_id, user_name, withdrawn, deposited, details, \
                 timestamp, transaction_key, method, definition_info) VALUES ({});\n",
            fields.join(", ")
        ));
    }
    for line in golden("page") {
        let words: Vec<&str> = line.split(' ').collect();
        let [about, size, number, chest] = std::array::from_fn(|at| words[at].parse().unwrap());
        let query = Query::of(ROOM, (size, number, about), ItemId::new(chest), now);
        let page = hotel.store.chest_log(&query).unwrap();
        let ours = packet::log(ROOM, query.chest, &page, "UTC").unwrap();
        assert_eq!(hex(&ours), words[4], "{line}");
    }
    for line in golden("details") {
        let (id, theirs) = line.split_once(' ').unwrap();
        let details = hotel.store.chest_details(ROOM, id.parse().unwrap());
        let ours = details.unwrap().map(|details| {
            let ours = packet::details(&details, "UTC").unwrap();
            hex(&ours)
        });
        assert_eq!(ours.as_deref().unwrap_or("-"), theirs, "{line}");
    }
}

#[test]
fn what_is_done_is_written_down() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    let line = |chest, amount, part_of| Line {
        room: 9,
        chest,
        keeps: Keeps::Furniture,
        user: 1,
        name: "Ada".to_owned(),
        amount,
        is_by_wired: true,
        goods: "88:2".to_owned(),
        at: NOW,
        part_of,
    };
    let deed = Some(Deed {
        key: 5,
        method: 1,
        about: "500, all".to_owned(),
    });
    let lines = [
        line(FURNITURE, -2, deed.clone()),
        line(COINS, -2, deed),
        line(COINS, 2, None),
    ];
    hotel.store.log_chests(&lines).unwrap();
    let query = Query::of(9, (10, 1, 0), ItemId::new(0), NOW);
    let page = hotel.store.chest_log(&query).unwrap();
    assert_eq!(page.total, 2);
    let summary = &page.deeds[1];
    assert_eq!((summary.chests, summary.furniture), (2, (4, 0)));
    assert_eq!((summary.method, &*summary.about), (1, "500, all"));
    let details = hotel.store.chest_details(9, summary.id).unwrap().unwrap();
    assert_eq!(details.out[0].count, 4);
    assert_eq!(hotel.store.chest_details(8, summary.id).unwrap(), None);
}

#[test]
fn everything_changes_hands_at_once_or_nothing_does() {
    let Some(hotel) = hotel_with_chests() else {
        return;
    };
    let store = &hotel.store;
    // User 1 gives two chairs and something that is worth 50 coins, of which 20 go to user 2, as one of the chairs does.
    let settlement = |coins_out: i32| Settlement {
        fillings: vec![
            filling(FURNITURE, &[60, 61], 0),
            filling(COINS, &[64], 45),
            filling(COINS, &[], 5),
        ],
        emptyings: vec![
            emptying(COINS, 1, &[], coins_out),
            emptying(FURNITURE, 2, &[61], 0),
            emptying(COINS, 2, &[], 20),
        ],
    };
    let state = || {
        let left = "SELECT CONCAT_WS(':', \
            (SELECT GROUP_CONCAT(id, '=', user_id ORDER BY id) FROM items WHERE id >= 60), \
            (SELECT GROUP_CONCAT(id) FROM wired_chest_items), \
            (SELECT SUM(coins) FROM wired_chests), \
            (SELECT GROUP_CONCAT(credits ORDER BY id) FROM users))";
        hotel.ask(left)
    };
    let before = state();
    let settled = store.settle_deal(&settlement(31)).unwrap();
    assert_eq!(settled, None, "there are 50 coins and no more");
    let mut settlement = settlement(30);
    settlement.fillings[0].items.push(63);
    let settled = store.settle_deal(&settlement).unwrap();
    assert_eq!(settled, None, "one of them is somebody else's");
    assert_eq!(state(), before);

    settlement.fillings[0].items.pop();
    let settled = store.settle_deal(&settlement).unwrap().unwrap();
    let balances = settled.iter().map(|got| got.line.map(|line| line.after));
    assert_eq!(balances.collect::<Vec<_>>(), [Some(130), None, Some(25)]);
    let items = settled.iter().flat_map(|got| &got.items);
    let items: Vec<(i32, i32)> = items.map(|item| (item.id, item.owner)).collect();
    assert_eq!(items, [(61, 2)]);
    assert_eq!(state(), "61=2,62=1,63=2:60:0:130,25");
}

#[test]
fn coins_from_wired_wait_in_a_row_of_the_window() {
    let Some(hotel) = hotel_with_chests() else {
        return;
    };
    let store = &hotel.store;
    store.fill_chest(&filling(COINS, &[60], 50)).unwrap();
    for coins in [20, 30] {
        let emptying = Emptying {
            payment: Some(Payment::InWindow(Category::Agency, coins)),
            ..emptying(COINS, 2, &[], coins)
        };
        let emptied = store.empty_chests(&emptying).unwrap().unwrap();
        assert_eq!(
            (emptied.waits, emptied.line),
            (Some(Category::Agency), None)
        );
    }
    let waits = "SELECT CONCAT(user_id, ':', category, ':', credits) FROM users_wired_earnings";
    assert_eq!(hotel.ask(waits), "2:agency:50");
}

#[test]
fn whoever_uses_up_a_chest_has_what_was_in_it() {
    let Some(hotel) = hotel_with_chests() else {
        return;
    };
    let store = &hotel.store;
    store.fill_chest(&filling(FURNITURE, &[60, 61], 0)).unwrap();
    hotel.run(&format!(
        "DELETE FROM items WHERE id = {};\n",
        FURNITURE.get()
    ));
    let released = store.release_chests(2, &[FURNITURE]).unwrap();
    let released: Vec<_> = released
        .iter()
        .map(|(user, got)| (*user, got.items.len()))
        .collect();
    assert_eq!(released, [(2, 2)]);
    let theirs = "SELECT GROUP_CONCAT(user_id ORDER BY id) FROM items WHERE id IN (60, 61)";
    assert_eq!(hotel.ask(theirs), "2,2");
    assert_eq!(store.release_chests(2, &[FURNITURE]).unwrap(), []);
}

#[test]
fn a_piece_gets_another_colour_only_where_it_is() {
    let Some(hotel) = hotel_with_chests() else {
        return;
    };
    hotel.run("UPDATE items SET room_id = 7 WHERE id = 60;\n");
    let article = "SELECT item_id FROM items WHERE id = 60";
    let was = hotel.ask(article);
    let item = ItemId::new(60);
    hotel.store.change_colour(8, item, 4321).unwrap();
    assert_eq!(hotel.ask(article), was);
    hotel.store.change_colour(7, item, 4321).unwrap();
    assert_eq!(hotel.ask(article), "4321");
}

#[test]
fn some_are_kept_from_trading() {
    let Some(hotel) = hotel_with_chests() else {
        return;
    };
    let store = &hotel.store;
    let may = |users: &[i32], is_earned| store.may_all_trade(users, is_earned, NOW).unwrap();
    hotel.run("UPDATE users_settings SET can_trade = '1', perk_trade = '0';\n");
    assert!(may(&[], true));
    assert!(may(&[1, 2, 99], false));
    assert!(!may(&[1, 2], true), "nobody has earned it");
    hotel.run("UPDATE users_settings SET perk_trade = '1' WHERE user_id = 2;\n");
    assert!(may(&[2], true) && !may(&[2, 1], true));
    hotel.run("UPDATE users_settings SET can_trade = '0' WHERE user_id = 1;\n");
    assert!(!may(&[2, 1], false));
    // For how long somebody may not says more than whether they may.
    let lock = |user: i32, until: i64| {
        hotel.run(&format!(
            "INSERT INTO sanctions (habbo_id, trade_locked_until) VALUES ({user}, {until});\n"
        ));
    };
    lock(1, NOW - 1);
    assert!(may(&[2, 1], false));
    lock(2, NOW + 5);
    assert!(!may(&[2], false));
}
