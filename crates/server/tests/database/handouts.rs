//! Badges, and what people win out of boxes.

use octane_game::ItemId;
use octane_game::furniture::wired::{Prize, Raffle};
use octane_server::badge::records::BadgeRecords;
use octane_server::handout::records::PrizeRecords;
use octane_server::handout::{BadLuck, Draw, Drawn, Winnings};
use octane_server::insignia::records::InsigniaRecords;
use octane_server::pet::Fauna;
use octane_server::purse::Currency;
use octane_server::rcon::bounty::BountyRecords as _;
use octane_server::shop::{Order, Way};
use octane_server::store::{Caller, Login, Store};

use super::NOW;
use super::fixture::Fixture;

const PEOPLE: &str = "
INSERT INTO permission_ranks (id, rank_name, badge) VALUES (1, 'User', ''), (6, 'Staff', 'ADM'), (7, 'Boss', 'ADM');
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits, `rank`)
    VALUES (1, 'Ada', '', 0, '', '', 100, 1), (2, 'Zoe', '', 0, '', '', 5, 6);
INSERT INTO users_settings (user_id) VALUES (1), (2);
INSERT INTO items_base (id, item_name) VALUES (3, 'chair');
INSERT INTO users_badges (id, user_id, slot_id, badge_code)
    VALUES (1, 1, 0, 'ADM'), (2, 1, 2, 'ACH_1'), (3, 1, 1, 'VIP'), (4, 2, 0, 'ADM');
";

fn hotel_with_people() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    Some(hotel)
}

#[test]
fn badges_are_kept_worn_and_taken() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    // They come in with them, whatever their rank is by then.
    let has = |user, rank| {
        hotel.run(&format!(
            "UPDATE users SET auth_ticket = 'a-ticket', `rank` = {rank} WHERE id = {user};\n"
        ));
        let ticket = octane_session::ticket::validate("a-ticket").unwrap();
        let caller = Caller {
            address: "127.0.0.1".parse().unwrap(),
            machine: String::new(),
        };
        let Login::Known(account) = store.redeem(&ticket, &caller, NOW).unwrap() else {
            panic!("they are not let in");
        };
        let badges = account.badges.into_iter();
        badges
            .map(|badge| (badge.id, badge.code, badge.slot))
            .collect::<Vec<_>>()
    };
    let of = |id, code: &str, slot| (id, code.to_owned(), slot);
    let left = [of(2, "ACH_1", 2), of(3, "VIP", 1)];
    assert_eq!(has(1, 1), left, "the badge of the staff is not for them");
    assert_eq!(has(2, 7), [of(4, "ADM", 0)]);
    assert_eq!(
        hotel.ask("SELECT CONCAT(COUNT(*)) FROM users_badges WHERE id = 1"),
        "0"
    );

    let worn = store.insignia_worn(1).unwrap();
    let worn: Vec<_> = worn.iter().map(|badge| badge.code.as_str()).collect();
    assert_eq!(worn, ["VIP", "ACH_1"]);
    let choice = [(2, "ach_1".to_owned()), (5, "ADM".to_owned())];
    store.wear_insignia(1, &choice).unwrap();
    assert_eq!(has(1, 1), [of(2, "ACH_1", 2), of(3, "VIP", 0)]);
    assert_eq!(has(2, 6), [of(4, "ADM", 0)], "it is not theirs to wear");

    let new = store.award_badge(2, "VIP").unwrap().unwrap();
    assert_eq!((new.code.as_str(), new.owners), ("VIP", 2));
    assert_eq!(store.award_badge(2, "vip").unwrap(), None);
    assert_eq!(store.award_badge(2, "").unwrap(), None);
    assert_eq!(store.award_badge(2, &"x".repeat(33)).unwrap(), None);
    assert_eq!(store.insignia_of(1, "VIP").unwrap().1, 2);
    store.take_badge(2, "vip").unwrap();
    assert_eq!(store.insignia_of(1, "VIP").unwrap().1, 1);
}

fn draw(user: i32, limit: i32, prizes: &[&str]) -> Draw {
    let prizes = (1..).zip(prizes).map(|(number, what)| Prize {
        number,
        is_badge: !what.contains('#'),
        what: (*what).to_owned(),
        odds: 0,
    });
    Draw {
        user,
        item: ItemId::new(9),
        raffle: Raffle {
            prizes: prizes.collect(),
            spacing: 9,
            is_each_once: true,
            limit,
            ..Raffle::default()
        },
        luck: 0,
        now: NOW,
        order: None,
    }
}

/// Something out of the shop for nothing, with nothing in it.
fn free(offer: i32) -> Order {
    Order {
        user: 1,
        offer,
        name: String::new(),
        amount: 1,
        way: Way::Mixed,
        goods: Vec::new(),
        is_single: false,
        credits: 0,
        points: 0,
        currency: Currency::DIAMONDS,
        is_spared: (false, false),
        is_free: true,
        unlocks: Vec::new(),
        edition: None,
        daily: None,
        rented_until: None,
        bubble: 0,
        now: NOW,
    }
}

#[test]
fn whoever_wins_something_has_it_and_that_is_remembered() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let prizes = [
        "credits#50",
        "points103#4",
        "furni#3",
        "respect#2",
        "cata#8",
        "VIP",
    ];
    let one = draw(1, 0, &prizes);
    let win = || hotel.store.draw_prize(&one, &Fauna::default()).unwrap();
    let Drawn::Won(Winnings::Money(currency, 50, line)) = win() else {
        panic!("they win no credits");
    };
    assert_eq!((currency.get(), line.after), (-1, 150));
    assert!(matches!(win(), Drawn::Won(Winnings::Money(_, 4, _))));
    let Drawn::Won(Winnings::Goods(goods)) = win() else {
        panic!("they win no furniture");
    };
    assert_eq!(goods.furniture[0].article, 3);
    assert_eq!(win(), Drawn::Won(Winnings::Respect(2)));
    // Nobody has made out what is in the offer, so nothing is remembered.
    assert_eq!(win(), Drawn::Offer(8));
    assert_eq!(win(), Drawn::Offer(8));

    let claims = || {
        hotel.ask(
            "SELECT GROUP_CONCAT(reward_id ORDER BY reward_id) FROM wired_rewards_given \
             WHERE wired_item = 9 AND user_id = 1",
        )
    };
    assert_eq!(claims(), "1,2,3,4");
    let has = "SELECT CONCAT_WS(' ', u.credits, s.respects_received, c.amount, \
                   (SELECT COUNT(*) FROM items WHERE user_id = 1)) \
               FROM users u JOIN users_settings s ON s.user_id = u.id \
               JOIN users_currency c ON c.user_id = u.id AND c.type = 103 WHERE u.id = 1";
    assert_eq!(hotel.ask(has), "150 2 4 1");

    let badge = draw(1, 0, &["VIP"]);
    let badge = Draw {
        item: ItemId::new(10),
        ..badge
    };
    let had = hotel.store.draw_prize(&badge, &Fauna::default()).unwrap();
    assert_eq!(had, Drawn::Unlucky(BadLuck::HadBefore));
    // The order is for something that the box has not got any more.
    let other = Draw {
        item: ItemId::new(12),
        order: Some(free(8)),
        ..draw(1, 0, &["credits#5", "cata#8"])
    };
    let void = hotel.store.draw_prize(&other, &Fauna::default()).unwrap();
    assert_eq!(void, Drawn::Void);

    let gone = draw(1, 0, &["furni#999"]);
    let gone = Draw {
        item: ItemId::new(11),
        ..gone
    };
    let void = hotel.store.draw_prize(&gone, &Fauna::default()).unwrap();
    assert_eq!(void, Drawn::Void);
}

#[test]
fn what_has_been_won_counts_for_everybody_until_it_is_forgotten() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let win = |user| {
        let draw = draw(user, 1, &["credits#1"]);
        hotel.store.draw_prize(&draw, &Fauna::default()).unwrap()
    };
    assert!(matches!(win(1), Drawn::Won(_)));
    assert_eq!(win(2), Drawn::Unlucky(BadLuck::NoneLeft));
    hotel.store.forget_prizes(ItemId::new(9)).unwrap();
    assert!(matches!(win(2), Drawn::Won(_)));

    hotel.store.add_respect(1, 7).unwrap();
    hotel.store.add_fame(1, 5).unwrap();
    hotel.store.add_fame(1, i32::MAX).unwrap();
    hotel.store.add_score(1, i32::MAX).unwrap();
    hotel.store.add_score(1, 5).unwrap();
    let praise = "SELECT CONCAT_WS(' ', respects_received, achievement_score, hof_points) \
                  FROM users_settings WHERE user_id = 1";
    assert_eq!(hotel.ask(praise), "7 2147483647 2147483647");
}

#[test]
fn it_is_known_which_room_a_box_is_in() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    hotel.run(
        "INSERT INTO items (id, user_id, room_id, item_id, wall_pos, extra_data) \
             VALUES (70, 1, 5, 3, '', ''), (71, 1, 0, 3, '', '')",
    );
    let rooms = [70, 71, 72].map(|item| hotel.store.room_with(ItemId::new(item)).unwrap());
    assert_eq!(rooms, [Some(5), Some(0), None]);
}
