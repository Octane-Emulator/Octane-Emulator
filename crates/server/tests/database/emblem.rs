//! Badges that people have drawn, and who has the most of all, in the database.

use polaris_server::emblem::records::{Drawn, EmblemRecords as _};
use polaris_server::emblem::{Emblem, Terms};
use polaris_server::purse::{Booking, Currency};
use polaris_server::standing::records::StandingRecords as _;

use super::Fixture;

const PEOPLE: &str = "INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits) VALUES
    (1, 'one', '', 0, '', '', 15), (2, 'two', '', 0, '', '', 0);
INSERT INTO users_settings (user_id) VALUES (1), (2);
";

fn emblem(code: &str) -> Emblem {
    Emblem {
        id: 0,
        user: 1,
        code: code.to_owned(),
        name: "Één 😀".to_owned(),
        text: "Mine".to_owned(),
        made: 100,
        changed: 100,
    }
}

#[test]
fn a_drawn_badge_is_paid_for_and_had_or_neither() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(PEOPLE);
    let store = &hotel.store;
    hotel.run("DELETE FROM users_custom_badge_settings;");
    assert_eq!(store.emblem_terms().unwrap(), None);
    hotel.run(
        "INSERT INTO users_custom_badge_settings (badge_path, badge_url, price_badge, currency_type) \
         VALUES ('/tmp/x', '/x/', 10, 5);",
    );
    let terms = Terms {
        folder: "/tmp/x".to_owned(),
        address: "/x/".to_owned(),
        price: 10,
        currency: 5,
    };
    assert_eq!(store.emblem_terms().unwrap(), Some(terms));

    let price = Booking::grant(1, Currency::CREDITS, -10, "economy.api.credits");
    let done = store
        .draw_emblem(&emblem("CUSTAAAAA-1"), Some(&price))
        .unwrap();
    assert!(
        matches!(done, Drawn::Done(Some(line)) if line.after == 5),
        "{done:?}"
    );
    let poor = store
        .draw_emblem(&emblem("CUSTAAAAA-2"), Some(&price))
        .unwrap();
    assert_eq!(poor, Drawn::TooPoor);
    let free = store.draw_emblem(&emblem("CUSTAAAAA-3"), None).unwrap();
    assert_eq!(free, Drawn::Done(None));

    let own = store.emblems(1).unwrap();
    let codes: Vec<&str> = own.iter().map(|one| one.code.as_str()).collect();
    assert_eq!(codes, ["CUSTAAAAA-1", "CUSTAAAAA-3"]);
    let badges = "SELECT GROUP_CONCAT(badge_code ORDER BY id) FROM users_badges WHERE user_id = 1";
    assert_eq!(hotel.ask(badges), "CUSTAAAAA-1,CUSTAAAAA-3");

    let anew = Emblem {
        code: "CUSTBBBBB-4".to_owned(),
        changed: 200,
        ..own[0].clone()
    };
    store.redraw_emblem(&anew, "CUSTAAAAA-1").unwrap();
    assert_eq!(store.emblem("CUSTAAAAA-1").unwrap(), None);
    assert_eq!(store.emblem("CUSTBBBBB-4").unwrap(), Some(anew));
    store.drop_emblem(&own[1]).unwrap();
    assert_eq!(hotel.ask(badges), "CUSTBBBBB-4");
    assert_eq!(store.emblem_texts().unwrap().len(), 1);
}

#[test]
fn people_are_counted_by_the_badges_they_have() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(PEOPLE);
    hotel.run(
        "INSERT INTO users_badges (user_id, slot_id, badge_code) VALUES \
             (1, 0, 'A'), (1, 0, 'B'), (2, 0, 'B');\n \
         UPDATE users_settings SET achievement_score = 0;\n \
         UPDATE users_settings SET achievement_score = 40 WHERE user_id = 2;",
    );
    let owners = hotel.store.owners_of_badges().unwrap();
    assert_eq!(owners, [("A".to_owned(), 1), ("B".to_owned(), 2)]);
    let mut all = hotel.store.collectors().unwrap();
    all.sort_by_key(|one| one.person.user);
    let all: Vec<_> = all
        .iter()
        .map(|one| (one.person.user, one.badges, one.by_rarity))
        .collect();
    assert_eq!(
        all,
        [(1, 2, [0, 0, 0, 0, 1, 1]), (2, 1, [0, 0, 0, 0, 1, 0])]
    );
    let worthy = hotel.store.achievers().unwrap();
    let worthy: Vec<_> = worthy
        .iter()
        .map(|one| (one.person.user, one.score))
        .collect();
    assert_eq!(worthy, [(2, 40)]);
    assert_eq!(hotel.store.person(1).unwrap().map(|one| one.user), Some(1));
    assert_eq!(hotel.store.person(999).unwrap(), None);
}
