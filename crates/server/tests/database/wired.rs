//! What wired boxes are set to, and who may set them.

use std::sync::Arc;

use polaris_game::furniture::window::{Body, Dialog, Window, WindowKind};
use polaris_game::furniture::wired::{
    BoxKind, Check, Condition, Description, Holder, Layout, Once, PersonCheck, Setup, SharedId,
    StoredRows, Table,
};
use polaris_game::furniture::{Kind, Record, Spot};
use polaris_game::{
    Arrangement, Definition, Direction, Held, Item, ItemId, Keeper, Position, TableEntry,
    VariableEntry,
};
use polaris_server::furniture::window;
use polaris_server::link::{Endpoint, Network, Networks};
use polaris_server::sample;
use polaris_server::store::{Change, Store};
use polaris_server::wired::{Masks, stored};

use super::NOW;
use super::fixture::Fixture;

const BOXES: &str = "
INSERT INTO items_base (id, item_name, interaction_type) VALUES (1, 'box', 'wf_act_kick_user');
INSERT INTO items (id, user_id, room_id, item_id, wired_data)
    VALUES (10, 7, 1, 1, '{\"delay\":2}'), (11, 7, 1, 1, ''), (12, 7, 1, 1, 'kept');
";

const ROOMS: &str = "
INSERT INTO room_models (name, door_x, door_y, door_dir, heightmap, public_items)
    VALUES ('model_a', 0, 0, 2, '0', '');
INSERT INTO rooms (id, owner_id, model) VALUES (1, 7, 'model_a'), (2, 7, 'model_a');
INSERT INTO room_wired_settings (room_id, inspect_mask, modify_mask, timezone) VALUES (2, 7, 2, 'Asia/Tokyo');
";

#[test]
fn what_a_box_is_set_to_is_kept_until_it_is_taken_away() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(BOXES);
    let setups = || -> Vec<String> {
        let mut stored = hotel.store.furniture_in(1).unwrap();
        stored.sort_by_key(|item| item.id);
        stored.into_iter().map(|item| item.setup).collect()
    };
    assert_eq!(setups(), ["{\"delay\":2}", "", "kept"]);

    let set = "{\"message\":\"così, ☃\"}";
    hotel.store.wire(ItemId::new(11), set).unwrap();
    assert_eq!(setups(), ["{\"delay\":2}", set, "kept"]);

    let mut taken = sample::item(10, 7);
    hotel.store.put_away(&taken).unwrap();
    let data = |id| hotel.ask(&format!("SELECT wired_data FROM items WHERE id = {id}"));
    assert_eq!(data(10), "{\"delay\":2}", "it is no box as far as is known");
    taken.definition = Arc::new(Definition {
        kind: Kind::named("wf_act_kick_user"),
        service: polaris_game::furniture::Service::default(),
        ..(*taken.definition).clone()
    });
    hotel.store.put_away(&taken).unwrap();
    assert_eq!([data(10), data(12)], ["", "kept"]);
}

#[test]
fn what_is_in_a_window_goes_along_with_its_furniture() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO items_base (id, item_name, interaction_type) VALUES (1, 'w', 'wf_ui_warning');\n\
         INSERT INTO items (id, user_id, room_id, item_id, wired_data) VALUES (10, 7, 1, 1, '');\n",
    );
    let kind = WindowKind::Warning;
    let shown = Window {
        title: "Così, ☃".to_owned(),
        body: Body::Dialog(Dialog {
            kind,
            text: "\"x\"\n\\".repeat(300),
            first: "<Sì>".to_owned(),
            second: Some("No".to_owned()),
        }),
        ..Window::new(kind)
    };
    let id = ItemId::new(10);
    hotel.store.wire(id, &window::write(&shown)).unwrap();
    let item = Item {
        definition: Arc::new(Definition {
            kind: Kind::named("wf_ui_warning"),
            ..(*sample::article(1).definition).clone()
        }),
        ..sample::item(10, 7)
    };
    let stored = hotel.store.furniture_in(1).unwrap();
    assert_eq!(window::read(kind, &stored[0].setup), shown);
    hotel.store.put_away(&item).unwrap();
    let left = hotel.store.furniture_in(1).unwrap();
    assert!(left.is_empty(), "{left:?}");
    let held = hotel.store.furniture_of(7).unwrap();
    assert_eq!(window::read(kind, &held[0].setup), shown);
}

#[test]
fn a_room_says_whom_its_owner_lets_at_its_boxes_and_what_clocks_they_go_by() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    let room = |room| hotel.store.room(room, 7, NOW).unwrap().unwrap().0;
    let masks = |id| room(id).wired;
    assert_eq!(masks(1), None);
    // Whoever runs a group is in it as well.
    let said = Masks {
        inspect: 15,
        modify: 2,
    };
    assert_eq!(masks(2), Some(said));
    assert_eq!([1, 2].map(|id| room(id).timezone), ["", "Asia/Tokyo"]);
}

#[test]
fn the_owner_of_a_room_says_who_may_do_what_with_its_boxes() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    let masks = |inspect, modify| Masks { inspect, modify };
    let rules = |room| {
        let room = hotel.store.room(room, 7, NOW).unwrap().unwrap().0;
        (room.wired, room.timezone)
    };
    assert_eq!(rules(1), (None, String::new()), "nobody has said");
    hotel.store.set_wired_rules(1, masks(3, 2), "").unwrap();
    assert_eq!(rules(1), (Some(masks(3, 2)), String::new()));

    hotel
        .store
        .set_wired_rules(2, masks(0, 0), "Europe/Rome")
        .unwrap();
    assert_eq!(rules(2), (Some(masks(0, 0)), "Europe/Rome".to_owned()));
}

#[test]
fn how_somebody_likes_the_creator_tools_is_written_down() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run("INSERT INTO users_settings (user_id) VALUES (7), (8);\n");
    let liked = |user: i32| {
        hotel.ask(&format!(
            "SELECT CONCAT(wired_menu_preferences, ' ', wired_whisper_disabled) \
             FROM users_settings WHERE user_id = {user}"
        ))
    };
    hotel.store.keep_menu(7, "1,0,1,1,volter", true).unwrap();
    assert_eq!(liked(7), "1,0,1,1,volter 1");
    hotel.store.keep_menu(7, "0,0,0,0,", false).unwrap();
    assert_eq!([liked(7), liked(8)], ["0,0,0,0, 0", " 0"]);
}

#[test]
fn variables_are_kept_by_what_has_them_until_they_are_lost() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    let [person, pet, piece, room] = [
        (Keeper::Somebody(7), 20),
        (Keeper::Somebody(-14), 20),
        (Keeper::Piece(ItemId::new(12)), 21),
        (Keeper::Room, 22),
    ];
    let held = |number, since, changed| Held {
        number,
        since,
        changed,
    };
    let keep = |(keeper, id), held| {
        let entry = VariableEntry::Kept(keeper, ItemId::new(id), held);
        hotel.store.note_variable(1, entry).unwrap();
    };
    let kept = || -> Vec<_> {
        let all = hotel.store.variables_in(1).unwrap().into_iter();
        all.map(|(keeper, id, held)| ((keeper, id.get()), held))
            .collect()
    };
    assert_eq!(kept(), []);

    keep(person, held(Some(-5), 100, 100));
    keep(pet, held(None, 100, 100));
    keep(piece, held(Some(i32::MAX), 100, 100));
    keep(room, held(Some(1), 0, 100));
    // It is another number later, and is had since the same time.
    keep(person, held(Some(6), 100, 200));
    let all = [
        (piece, held(Some(i32::MAX), 100, 100)),
        (pet, held(None, 100, 100)),
        (person, held(Some(6), 100, 200)),
        (room, held(Some(1), 0, 100)),
    ];
    assert_eq!(kept(), all);
    assert_eq!(hotel.store.variables_in(2).unwrap(), []);

    let lose = |entry| hotel.store.note_variable(1, entry).unwrap();
    lose(VariableEntry::Lost(person.0, ItemId::new(20)));
    lose(VariableEntry::Lost(room.0, ItemId::new(22)));
    // One of another sort does not go with this, whatever its number.
    lose(VariableEntry::Gone(ItemId::new(20), Holder::Furni));
    assert_eq!(kept(), all[..2]);
    lose(VariableEntry::Gone(ItemId::new(20), Holder::User));
    assert_eq!(kept(), all[..1]);
    lose(VariableEntry::Gone(ItemId::new(21), Holder::Furni));
    assert_eq!(kept(), []);
}

/// A table with two columns that has these rows.
fn table(mode: &str, rows: impl IntoIterator<Item = (i32, i64)>) -> Arc<Table> {
    let text = format!(
        r#"{{"name":"t","valueShape":"array","arrayFormat":"record","arrayMode":"{mode}","maxEntries":2048,
            "nextFieldId":9,"fields":[{{"id":1,"name":"a","order":0}},{{"id":3,"name":"b","order":1}}]}}"#
    );
    let description: Description = serde_json::from_str(&text).unwrap();
    let layout = Layout::described(&description, Layout::MOST_ROWS).unwrap();
    let rows = rows.into_iter();
    let rows: Vec<_> = rows
        .map(|(place, number)| (place, vec![(1, number), (3, 7)]))
        .collect();
    let length = if mode == "list" { rows.len() } else { 0 };
    let length = i32::try_from(length).unwrap();
    let table = Table::stored(
        Arc::new(layout.unwrap()),
        StoredRows { length, rows },
        10_000,
    );
    Arc::new(table.unwrap())
}

#[test]
fn tables_are_kept_row_by_row() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    let (slots, list) = (ItemId::new(30), ItemId::new(31));
    let piece = Keeper::Piece(ItemId::new(12));
    let keep = |keeper, id, table, touched: Option<&[u16]>, at| {
        let entry = TableEntry {
            table,
            touched: touched.map(<[u16]>::to_vec),
            at,
        };
        let entry = VariableEntry::Tabled(keeper, id, entry);
        hotel.store.note_variable(1, entry).unwrap();
    };
    let kept = |of| {
        let all = hotel.store.tables_in(1, of).unwrap().into_iter();
        let first = |(place, numbers): (i32, Vec<(i32, i64)>)| {
            assert_eq!(numbers[1], (3, 7));
            (place, numbers[0].1)
        };
        all.map(|(keeper, id, stored)| {
            let rows = stored.rows.into_iter().map(first).collect();
            (keeper, id.get(), stored.length, rows)
        })
        .collect::<Vec<(Keeper, i32, i32, Vec<(i32, i64)>)>>()
    };
    assert_eq!(kept(None), []);

    keep(
        Keeper::Room,
        slots,
        table("slots", [(0, 5), (3, i64::MIN)]),
        None,
        100,
    );
    // Only what may have changed is written: what is said of another place is not believed.
    let changed = table("slots", [(0, 99), (4, 8)]);
    keep(Keeper::Room, slots, changed, Some(&[3, 4]), 200);
    keep(Keeper::Somebody(7), list, table("list", []), None, 100);
    let long = (0..450).map(|place| (place, i64::from(place)));
    keep(piece, list, table("list", long.clone()), None, 100);
    let all = [
        (Keeper::Room, 30, 0, vec![(0, 5), (4, 8)]),
        (piece, 31, 450, long.collect()),
        (Keeper::Somebody(7), 31, 0, vec![]),
    ];
    assert_eq!(kept(None), all);
    assert_eq!(kept(Some(slots)), all[..1]);
    assert_eq!(hotel.store.tables_in(2, None).unwrap(), []);
    let times = "SELECT CONCAT(owner_id, ' ', version, ' ', created_at, ' ', updated_at) \
        FROM room_wired_array_values WHERE variable_item_id = 30";
    assert_eq!(hotel.ask(times), "1 2 100 200");

    // What is behind the last row is gone, whatever is said to have changed.
    let short = table("list", (0..3).map(|place| (place, 1)));
    keep(piece, list, short, Some(&[2]), 250);
    let rows = vec![(0, 0), (1, 1), (2, 1)];
    assert_eq!(kept(Some(list))[0], (piece, 31, 3, rows));
    keep(piece, list, table("list", [(0, 1)]), None, 300);
    assert_eq!(kept(Some(list))[0], (piece, 31, 1, vec![(0, 1)]));
    let lose = |entry| hotel.store.note_variable(1, entry).unwrap();
    lose(VariableEntry::Untabled(Keeper::Room, slots));
    lose(VariableEntry::Gone(list, Holder::User));
    assert_eq!(kept(None), [(piece, 31, 1, vec![(0, 1)])]);
    lose(VariableEntry::Gone(list, Holder::Furni));
    assert_eq!(kept(None), []);
    let rows = "SELECT COUNT(*) FROM room_wired_array_entries";
    assert_eq!(hotel.ask(rows), "0");
}

#[test]
fn a_row_nobody_can_read_makes_a_table_that_does_not_fit() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    hotel.run(
        "INSERT INTO room_wired_array_values (room_id, variable_item_id, owner_type, owner_id, logical_length)
            VALUES (1, 30, 1, 1, 1);
        INSERT INTO room_wired_array_entries (room_id, variable_item_id, owner_type, owner_id, entry_index, entry_data)
            VALUES (1, 30, 1, 1, 0, '[1]');",
    );
    let mut all = hotel.store.tables_in(1, None).unwrap();
    let (keeper, _, stored) = all.remove(0);
    assert_eq!(keeper, Keeper::Room);
    let layout = Arc::clone(table("list", []).layout());
    assert_eq!(Table::stored(layout, stored, 10_000), None);
}

#[test]
fn links_are_on_the_networks_of_whoever_has_them() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    hotel.run(
        "INSERT INTO rooms (id, owner_id, model) VALUES (3, 8, 'model_a'), (4, 8, 'model_a');
         INSERT INTO room_rights (room_id, user_id) VALUES (3, 7), (4, 9);
         UPDATE rooms SET name = 'Più ☃' WHERE id = 3;",
    );
    let networks = || hotel.store.networks_of(7).unwrap();
    assert_eq!(networks(), Networks::default());

    let home = hotel.store.found_network(7, "Città ☃").unwrap();
    let other = hotel.store.found_network(7, "other").unwrap();
    let theirs = hotel.store.found_network(8, "other").unwrap();
    assert!(home < other && other < theirs);
    let set = |link, network, room, hears_itself, is_trusted| {
        let set = Endpoint {
            link: ItemId::new(link),
            network,
            room,
            hears_itself,
            is_trusted,
        };
        let now = hotel.store.connect_link(7, &set).unwrap();
        assert_eq!(
            now.endpoint(set.link),
            Some(&set),
            "whoever writes it knows"
        );
        set
    };
    // They own the first room, have rights in the third, and have lost those in the fourth.
    let first = set(20, Some(home), 1, false, true);
    let third = set(22, Some(home), 3, true, true);
    let fourth = set(21, None, 4, false, false);
    let stored = networks();
    assert_eq!(stored.links, [first, fourth, third]);
    let named = |id: i32, name: &str| Network {
        id,
        name: name.to_owned(),
    };
    assert_eq!(stored.all, [named(home, "Città ☃"), named(other, "other")]);

    let first = set(20, Some(other), 1, true, true);
    hotel.store.rename_network(other, "work").unwrap();
    hotel.store.dissolve_network(home).unwrap();
    let third = Endpoint {
        network: None,
        ..third
    };
    let stored = networks();
    assert_eq!(stored.links, [first, fourth, third]);
    assert_eq!(stored.all, [named(other, "work")]);
    assert_eq!(hotel.store.networks_of(8).unwrap().all.len(), 1);

    let name = |room| hotel.store.room_name(room).unwrap();
    assert_eq!(name(3).as_deref(), Some("Più ☃"));
    assert_eq!(name(99), None);
}

#[test]
fn a_link_that_is_taken_away_is_on_no_network() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    hotel.run(
        "INSERT INTO wired_link_endpoints (item_id, room_id, owner_id) VALUES (10, 1, 7), (11, 1, 7);",
    );
    let mut taken = sample::item(10, 7);
    taken.definition = Arc::new(Definition {
        kind: Kind::named("wf_link"),
        ..(*taken.definition).clone()
    });
    hotel.store.put_away(&taken).unwrap();
    // Whatever else is taken away has no place there.
    hotel.store.put_away(&sample::item(11, 7)).unwrap();
    let left = hotel.store.networks_of(7).unwrap().links;
    let left: Vec<_> = left.into_iter().map(|own| own.link.get()).collect();
    assert_eq!(left, [11]);
}

const SHARED: &str = "
INSERT INTO rooms (id, owner_id, name, model)
    VALUES (3, 7, 'Attic', 'model_a'), (4, 7, 'attic', 'model_a'), (5, 8, 'Theirs', 'model_a'), (6, 7, 'Empty', 'model_a');
INSERT INTO items_base (id, item_name, interaction_type)
    VALUES (1, 'x', 'wf_var_user'), (2, 'wf_var_room', 'default'), (3, 'x', 'wf_xtra_text_output_global'),
        (4, 'x', 'wf_act_kick_user');
INSERT INTO items (id, user_id, room_id, item_id, wired_data)
    VALUES (10, 7, 3, 1, 'one'), (11, 7, 3, 4, 'kick'), (12, 7, 3, 2, ''), (13, 7, 4, 2, 'two'), (14, 8, 5, 3, 'three'),
        (15, 7, 6, 4, 'kick'), (16, 7, 2, 3, 'four'), (17, 7, 1, 3, '');
";

#[test]
fn the_rooms_of_somebody_say_what_others_may_go_by() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    hotel.run(SHARED);
    let store = &hotel.store;
    let shown = |owner, but| -> Vec<(i32, String, Vec<i32>)> {
        let rooms = store.neighbour_rooms(owner, but).unwrap().into_iter();
        let rooms = rooms.map(|room| {
            let mut items: Vec<i32> = room.items.iter().map(|item| item.id).collect();
            items.sort_unstable();
            (room.room, room.title, items)
        });
        rooms.collect()
    };
    let attics = [
        (3, "Attic".to_owned(), vec![10]),
        (4, "attic".to_owned(), vec![13]),
    ];
    assert_eq!(shown(7, 2), attics, "nobody has set any box in the others");
    assert_eq!(shown(8, 2), [(5, "Theirs".to_owned(), vec![14])]);
    assert_eq!(shown(8, 5), []);

    let mut boxes = store.boxes_in(3).unwrap();
    boxes.sort_by_key(|item| item.id);
    let setups: Vec<&str> = boxes.iter().map(|item| item.setup.as_str()).collect();
    assert_eq!(setups, ["one", "kick"]);
    assert_eq!(
        [3, 5, 99].map(|room| store.owner_of(room).unwrap()),
        [Some(7), Some(8), None]
    );
}

#[test]
fn what_has_a_shared_variable_is_people_and_the_room_but_no_pets() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    let held = |number| Held {
        number,
        since: 100,
        changed: 200,
    };
    let (item, other) = (ItemId::new(20), ItemId::new(21));
    let in_the_room = Held {
        since: 0,
        ..held(Some(-4))
    };
    for (room, keeper, item, held) in [
        (1, Keeper::Somebody(7), item, held(Some(5))),
        (1, Keeper::Somebody(6), item, held(None)),
        (1, Keeper::Somebody(-14), item, held(Some(1))),
        (1, Keeper::Room, other, in_the_room),
        (1, Keeper::Somebody(7), other, held(Some(3))),
        (2, Keeper::Somebody(7), item, held(Some(9))),
    ] {
        let entry = VariableEntry::Kept(keeper, item, held);
        hotel.store.note_variable(room, entry).unwrap();
    }
    let shared = |room, item| hotel.store.shared(SharedId { room, item }).unwrap();
    let people = [
        (Keeper::Somebody(6), held(None)),
        (Keeper::Somebody(7), held(Some(5))),
    ];
    assert_eq!(shared(1, item), people);
    let both = [
        (Keeper::Somebody(7), held(Some(3))),
        (Keeper::Room, in_the_room),
    ];
    assert_eq!(shared(1, other), both);
    assert_eq!(shared(2, other), []);
}

#[test]
fn whom_a_box_has_let_by_comes_back_with_it() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(BOXES);
    let kind = BoxKind::named("wf_cnd_daily_trg").unwrap();
    let days = Once::Daily(vec![(9, 20_000), (7, 19_998)]);
    let check = Check::Person(Box::new(PersonCheck::Once(days)));
    let set = Setup::Condition(Condition {
        is_negated: false,
        check,
    });
    let text = stored::write(&set);
    hotel.store.wire(ItemId::new(10), &text).unwrap();
    let mut furniture = hotel.store.furniture_in(1).unwrap().into_iter();
    let read = furniture.find(|item| item.id == 10).unwrap().setup;
    let around = Arrangement::new([], [], false);
    assert_eq!(stored::read(kind, &read, &around), Some(set));
}

#[test]
fn what_changes_in_rooms_is_written_down_together_and_nothing_keeps_the_rest_from_it() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(BOXES);
    let record = |id, state: String| Record {
        id: ItemId::new(id),
        owner: 7,
        spot: Spot::Floor {
            position: Position::new(5, 6),
            rotation: Direction::West,
            z: 1.0,
        },
        state,
        allows_underpass: false,
    };
    let state = |id: i32| hotel.ask(&format!("SELECT extra_data FROM items WHERE id = {id}"));
    let held = |number| {
        let held = Held {
            number: Some(number),
            since: 1,
            changed: 2,
        };
        VariableEntry::Kept(Keeper::Room, ItemId::new(21), held)
    };
    let number = || {
        hotel.ask(
            "SELECT value FROM room_wired_variables WHERE room_id = 1 AND variable_item_id = 21",
        )
    };
    let changes = |state: &str, number| {
        vec![
            Change::Furniture(1, record(10, state.to_owned())),
            Change::Variable(1, held(number)),
            Change::Furniture(1, record(12, state.to_owned())),
        ]
    };
    hotel.store.keep_up(changes("5", 3)).unwrap();
    assert_eq!(
        (state(10), state(12), number()),
        ("5".into(), "5".into(), "3".into())
    );

    // One of them is more than there is room for.
    let mut some = changes("6", 4);
    some.insert(1, Change::Furniture(1, record(12, "x".repeat(5_000))));
    assert!(hotel.store.keep_up(some).is_err());
    assert_eq!(
        (state(10), state(12), number()),
        ("6".into(), "6".into(), "4".into())
    );

    // It may take more than one lot.
    let many = (0..1_201).map(|state| Change::Furniture(1, record(10, state.to_string())));
    hotel.store.keep_up(many.collect()).unwrap();
    assert_eq!(state(10), "1200");
}
