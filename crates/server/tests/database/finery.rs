//! What names are dressed up with, in the database.

use polaris_server::finery::records::{Adornment, FineryRecords as _, Wearing};
use polaris_server::finery::{Prefix, USUAL_ORDER};
use polaris_server::insignia::records::InsigniaRecords as _;
use polaris_server::purse::Currency;

use crate::fixture::Fixture;

#[test]
fn what_is_bought_for_a_name_is_paid_and_worn() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current) \
             VALUES (1, 'Ada', '', 0, '', '');\n \
         UPDATE users SET credits = 20 WHERE id = 1;\n \
         DELETE FROM users_currency WHERE user_id = 1;\n \
         INSERT INTO users_currency (user_id, type, amount) VALUES (1, 5, 9);\n \
         DELETE FROM custom_prefixes_catalog; DELETE FROM custom_nick_icons_catalog;\n \
         DELETE FROM custom_prefix_settings; DELETE FROM custom_prefix_blacklist;\n \
         INSERT INTO custom_prefixes_catalog (id, display_name, text, points, points_type, enabled, sort_order) \
             VALUES (7, 'Very', 'VIP', 3, 5, 1, 2), (8, '', 'One', 0, 0, 1, 1), (9, '', 'Two', 0, 0, 0, 0);\n \
         INSERT INTO custom_nick_icons_catalog (icon_key, display_name, points, points_type, enabled) \
             VALUES ('star', 'Star', 4, 5, 1), ('moon', 'Moon', 0, 0, 0);\n \
         INSERT INTO custom_prefix_settings (key_name, value) VALUES ('max_length', '9'), ('points_type', 'x');\n \
         INSERT INTO custom_prefix_blacklist (word) VALUES ('staff');",
    );
    let store = &hotel.store;
    let offers = store.finery_offers().unwrap();
    let sold: Vec<_> = offers
        .prefixes
        .iter()
        .map(|p| (p.offer, p.colour.as_str()))
        .collect();
    assert_eq!(sold, [(8, "#FFFFFF"), (7, "#FFFFFF")]);
    assert_eq!(
        offers.settings.into_iter().collect::<Vec<_>>(),
        [("max_length".to_owned(), 9)]
    );
    assert_eq!(offers.reserved, ["staff"]);
    assert_eq!(offers.icons.len(), 1);
    assert_eq!(store.icon_for_sale("STAR").unwrap(), Some(true));
    assert_eq!(store.icon_for_sale("moon").unwrap(), Some(false));
    assert_eq!(store.icon_for_sale("sun").unwrap(), None);
    assert_eq!(store.finery(1).unwrap().order, USUAL_ORDER);

    let own = Prefix {
        text: "é😀".to_owned(),
        colour: "#ff0000".to_owned(),
        name: "é😀".to_owned(),
        is_own: true,
        ..Prefix::default()
    };
    let costs = [
        (Currency::CREDITS, 15, ":credits"),
        (Currency::DIAMONDS, 2, ":points"),
    ];
    let first = Adornment::Prefix(own.clone());
    let (made, lines) = store.buy_finery(1, &first, &costs).unwrap().unwrap();
    assert_eq!(
        lines.iter().map(|line| line.after).collect::<Vec<_>>(),
        [5, 7]
    );
    // Nobody has what they cannot pay.
    assert_eq!(store.buy_finery(1, &first, &costs).unwrap(), None);
    let vip = Adornment::Prefix(offers.prefixes[1].clone());
    let costs = [(Currency::DIAMONDS, 3, "")];
    let (bought, _) = store.buy_finery(1, &vip, &costs).unwrap().unwrap();
    let star = Adornment::Icon("star".to_owned());
    let costs = [(Currency::DIAMONDS, 4, "")];
    let (icon, _) = store.buy_finery(1, &star, &costs).unwrap().unwrap();
    let books = "SELECT GROUP_CONCAT(CONCAT_WS('|', LEFT(operation_id, 17), operation, reason, currency_type, amount) \
                 ORDER BY id SEPARATOR ';') FROM logs_economy WHERE user_id = 1";
    assert_eq!(
        hotel.ask(books),
        "prefix-purchase:1|prefix_purchase|inventory.prefix.purchase|-1|-15;\
         prefix-purchase:1|prefix_purchase|inventory.prefix.purchase|5|-2;\
         catalog-prefix:1:|catalog_prefix_purchase|inventory.catalog_prefix.purchase|5|-3;\
         nick-icon:1:star:|nick_icon_purchase|inventory.nick_icon.purchase|5|-4"
    );

    store.wear_finery(1, &Wearing::Prefix(made)).unwrap();
    store.wear_finery(1, &Wearing::Prefix(bought)).unwrap();
    store.wear_finery(1, &Wearing::Icon(icon)).unwrap();
    for order in ["prefix-icon-name", "name-prefix-icon"] {
        let order = Wearing::Order(order.to_owned());
        store.wear_finery(1, &order).unwrap();
    }
    let finery = store.finery(1).unwrap();
    assert_eq!(finery.prefixes[0], Prefix { id: made, ..own });
    let style = finery.style();
    assert_eq!(
        [style.prefix, style.icon, style.order],
        ["VIP", "star", "name-prefix-icon"]
    );
    store.drop_prefix(2, bought).unwrap();
    assert_eq!(store.finery(1).unwrap().prefixes.len(), 2);
    store.drop_prefix(1, bought).unwrap();
    assert_eq!(store.finery(1).unwrap().prefixes.len(), 1);
}

#[test]
fn whoever_has_the_most_different_badges_is_first() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current) \
             VALUES (1, 'Ada', '', 0, '', ''), (2, 'Bo', '', 0, '', ''), (3, 'Cy', '', 0, '', '');\n \
         INSERT INTO users_badges (user_id, slot_id, badge_code) VALUES \
             (1, 0, 'A'), (2, 0, 'A'), (2, 0, 'B'), (3, 0, 'C'), (999999, 0, 'A'), (999999, 0, 'B');",
    );
    assert_eq!(hotel.store.most_decorated().unwrap(), [2, 1, 3]);
}
