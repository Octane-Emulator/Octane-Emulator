//! What wired boxes are set to, and who may set them.

use std::sync::Arc;

use polaris_game::furniture::Kind;
use polaris_game::furniture::wired::Holder;
use polaris_game::{Definition, Held, ItemId, Keeper, VariableEntry};
use polaris_server::sample;
use polaris_server::store::Store;
use polaris_server::wired::Masks;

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
fn a_room_says_whom_its_owner_lets_at_its_boxes_and_what_clocks_they_go_by() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    let room = |room| hotel.store.room(room, 7, NOW).unwrap().unwrap().0;
    let masks = |id| room(id).wired;
    assert_eq!(masks(1), None);
    let said = Masks {
        inspect: 7,
        modify: 2,
    };
    assert_eq!(masks(2), Some(said));
    assert_eq!([1, 2].map(|id| room(id).timezone), ["", "Asia/Tokyo"]);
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
