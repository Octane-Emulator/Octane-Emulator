//! Rooms made after others, in the database.

use polaris_server::rcon::bounty::BountyRecords as _;
use polaris_server::room::replica::{Kept, Replica};

use crate::fixture::Fixture;

/// Room 5 of user 1 with two chairs, a box that lets others in from outside, a bot and a floor of its own.
fn hotel() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current) \
             VALUES (1, 'Ada', '', 0, '', ''), (2, 'Bo', '', 0, '', '');\n \
         INSERT INTO rooms (id, owner_id, owner_name, name, description, override_model) \
             VALUES (5, 1, 'Ada', 'Five', 'Mine', '1');\n \
         INSERT INTO room_models_custom (id, name, door_x, door_y, door_dir, heightmap) \
             VALUES (5, 'custom_5', 1, 2, 4, 'x00');\n \
         INSERT INTO items_base (id, sprite_id, item_name, interaction_type) \
             VALUES (9001, 1, 'replica_chair', 'default'), (9002, 2, 'replica_api', 'wf_xtra_var_web_api');\n \
         INSERT INTO items (user_id, room_id, item_id, x, extra_data, limited_data) \
             VALUES (1, 5, 9001, 3, '1', '0:0'), (1, 5, 9001, 4, '', '2:10'), (1, 5, 9002, 5, '', '0:0');\n \
         INSERT INTO bots (user_id, room_id, name) VALUES (1, 5, 'Bob');",
    );
    Some(hotel)
}

#[test]
fn a_room_is_copied_with_what_is_in_it() {
    let Some(hotel) = hotel() else { return };
    let made = hotel.store.copy_room(5, 2, "Bo").unwrap().unwrap();
    let Replica { room, pieces, bots } = made;
    assert_eq!(
        (pieces, bots),
        (1, 1),
        "what is limited stays, as does the way in"
    );
    let theirs = format!("SELECT CONCAT(owner_name, ' ', name) FROM rooms WHERE id = {room}");
    assert_eq!(hotel.ask(&theirs), "Bo Five");
    let items =
        format!("SELECT GROUP_CONCAT(CONCAT(user_id, ' ', x)) FROM items WHERE room_id = {room}");
    assert_eq!(hotel.ask(&items), "2 3");
    assert_eq!(hotel.store.copy_room(404, 2, "Bo").unwrap(), None);
}

#[test]
fn a_room_is_kept_for_newcomers_to_begin_with() {
    let Some(hotel) = hotel() else { return };
    let kept = hotel.store.keep_as_template(5).unwrap().unwrap();
    let Kept {
        template,
        pieces,
        left_out,
    } = kept;
    assert_eq!((pieces, left_out), (2, 1));
    let shape = format!(
        "SELECT CONCAT(title, ' ', room_description, ' ', enabled, ' ', door_x, door_y, door_dir, ' ', heightmap) \
         FROM room_templates WHERE template_id = {template}"
    );
    assert_eq!(hotel.ask(&shape), "Five Mine 1 124 x00");
    let items = format!(
        "SELECT GROUP_CONCAT(CONCAT(x, ':', extra_data) ORDER BY x) FROM room_templates_items \
         WHERE template_id = {template}"
    );
    assert_eq!(hotel.ask(&items), "3:1,4:");
    assert_eq!(hotel.store.keep_as_template(404).unwrap(), None);
}
