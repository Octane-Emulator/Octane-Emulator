//! Furniture as staff look for it and change it.

use polaris_server::refit::records::RefitRecords as _;
use polaris_server::refit::{Note, Removal, Search, behaviours, changes};

use super::Fixture;

const FURNITURE: &str = "
    DELETE FROM items;
    DELETE FROM catalog_items;
    DELETE FROM items_base;
    INSERT INTO items_base (id, sprite_id, item_name, public_name, interaction_type, customparams, clothing_on_walk) VALUES
        (1, 101, 'chair', 'A chair', 'default', '', ''),
        (2, 102, 'big_chair', '', 'default', '', ''),
        (3, 103, 'lamp', '50% off', 'default', '', '');
    INSERT INTO users (id, username, password, account_created, ip_register, ip_current)
        VALUES (31, 'Ann', '', 1, '', '');
    INSERT INTO items (id, user_id, room_id, item_id, wall_pos, extra_data) VALUES (900, 31, 0, 1, '', '');
    DELETE FROM wired_chest_items;
    INSERT INTO wired_chest_items (id, chest_id, item_id) VALUES (5, 900, 2);
";

fn search(text: &str) -> Search {
    let order = ("id".to_owned(), "desc".to_owned());
    Search::new(text, String::new(), 1, order)
}

#[test]
fn a_piece_is_found_by_its_name_and_by_what_people_call_it() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(FURNITURE);
    let found = |search: &Search| {
        let (pieces, total) = hotel.store.search_furniture(search).unwrap();
        assert_eq!(usize::try_from(total).unwrap(), pieces.len());
        pieces.into_iter().map(|piece| piece.id).collect::<Vec<_>>()
    };
    assert_eq!(found(&search("chair")), [2, 1]);
    assert_eq!(found(&search("%")), [3], "that is a sign like any other");
    let mut called = search("Bright light");
    called.called = vec!["lamp".to_owned()];
    assert_eq!(found(&called), [3]);
    assert_eq!(hotel.store.piece_with_sprite(102).unwrap(), Some(2));
}

#[test]
fn a_piece_goes_only_when_nobody_has_it() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(FURNITURE);
    let store = &hotel.store;
    assert_eq!(store.remove_piece(1).unwrap(), Removal::InUse(1));
    assert_eq!(
        store.remove_piece(2).unwrap(),
        Removal::InUse(1),
        "it is in a chest"
    );
    assert_eq!(store.remove_piece(3).unwrap(), Removal::Gone);
    assert_eq!(store.remove_piece(3).unwrap(), Removal::NotFound);
    let copies = store.piece_dossier(2).unwrap().unwrap().copies;
    assert_eq!(
        copies, 0,
        "what is told of it leaves chests out, as the emulator does"
    );
}

#[test]
fn a_piece_is_changed_in_what_was_said_of_it() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(FURNITURE);
    let wish = r#"{"publicName":"Seat","width":3,"allowSit":true}"#;
    let Ok(wish) = changes(wish, behaviours()) else {
        panic!("that is nothing odd")
    };
    assert!(hotel.store.refit_piece(1, &wish).unwrap());
    assert!(!hotel.store.refit_piece(9, &wish).unwrap());
    let rows =
        hotel.rows("SELECT public_name, width, allow_sit, item_name FROM items_base WHERE id = 1");
    assert_eq!(rows, [["Seat", "3", "1", "chair"]]);
}

#[test]
fn it_is_known_when_somebody_added_a_piece_to_the_files() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run("DELETE FROM furnidata_edit_log;");
    let note = |action, at| Note {
        user: 31,
        classname: "chair".to_owned(),
        action,
        after: "A seat".to_owned(),
        at,
        ..Note::default()
    };
    assert_eq!(hotel.store.piece_added_at("chair").unwrap(), None);
    for (action, at) in [("create", 7), ("edit", 9)] {
        hotel.store.note_refit(&note(action, at)).unwrap();
    }
    assert_eq!(hotel.store.piece_added_at("chair").unwrap(), Some(7));
    let rows = hotel.rows(
        "SELECT user_id, classname, action, new_name FROM furnidata_edit_log WHERE timestamp = 9",
    );
    assert_eq!(rows, [["31", "chair", "edit", "A seat"]]);
}
