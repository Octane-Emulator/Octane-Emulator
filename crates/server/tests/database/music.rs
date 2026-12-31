//! Songs, and the discs in the jukeboxes of rooms.

use octane_game::ItemId;
use octane_server::music::Pause;
use octane_server::store::Store as _;

use super::Fixture;

#[test]
fn what_is_in_a_jukebox_is_kept() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO rooms (id, owner_id, owner_name, name) VALUES (5, 7, 'Ada', 'Five');
         INSERT INTO items (id, user_id, room_id, item_id, extra_data) VALUES
             (700, 7, 5, 1, ''), (701, 7, 0, 1, 'a'), (702, 7, -1, 1, 'b'), (703, 7, 0, 1, 'c');
         INSERT INTO trax_playlist (trax_item_id, item_id) VALUES (700, 702), (700, 703), (700, 799);",
    );
    let store = &hotel.store;
    let (jukebox, disc) = (ItemId::new(700), ItemId::new(701));
    let discs = || {
        let discs = store.discs_in(jukebox).unwrap().into_iter();
        discs.map(|disc| disc.id).collect::<Vec<_>>()
    };
    let listed = || hotel.ask("SELECT COUNT(*) FROM trax_playlist");
    assert_eq!((discs(), listed()), (vec![702], "2".to_owned()));
    store.put_disc(jukebox, disc).unwrap();
    assert_eq!(discs(), [702, 701]);
    store.take_disc(jukebox, ItemId::new(702)).unwrap();
    assert_eq!(discs(), [701]);
    let room = hotel.ask("SELECT GROUP_CONCAT(room_id ORDER BY id) FROM items WHERE id > 700");
    assert_eq!(room, "-1,0,0");

    assert_eq!(store.music_in(5).unwrap(), None);
    store.set_jukebox(5, Some(disc)).unwrap();
    store.set_jukebox(5, Some(jukebox)).unwrap();
    let paused = |played| Some(Pause { jukebox, played });
    assert_eq!(store.music_in(5).unwrap(), paused(None));
    for played in [Some((disc, 1234)), None, Some((disc, 5))] {
        store.keep_song(5, played).unwrap();
        assert_eq!(store.music_in(5).unwrap(), paused(played));
    }
    store.set_jukebox(5, None).unwrap();
    assert_eq!(store.music_in(5).unwrap(), None);
    assert_eq!(
        hotel.ask("SELECT jukebox_active FROM rooms WHERE id = 5"),
        "0"
    );
}

#[test]
fn songs_are_read_as_they_are() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "DELETE FROM soundtracks;
         INSERT INTO soundtracks (id, code, name, author, track, length)
             VALUES (4, 'tune', 'Tüne', 'Ada', '1:2,3', 90);",
    );
    let songs = hotel.store.songs().unwrap();
    let [song] = songs.as_slice() else {
        panic!("{songs:?}")
    };
    let texts = [&song.code, &song.name, &song.author, &song.notes];
    assert_eq!(texts, ["tune", "Tüne", "Ada", "1:2,3"]);
    assert_eq!((song.id, song.lasts), (4, 90));
}

#[test]
fn playlists_for_screens_are_listed() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run("DELETE FROM youtube_playlists");
    for (number, playlist) in [(9, "one"), (4, "two")] {
        hotel.store.add_playlist(number, playlist).unwrap();
    }
    let listed = [(4, "two".to_owned()), (9, "one".to_owned())];
    assert_eq!(hotel.store.playlists().unwrap(), listed);
}

#[test]
fn discs_in_a_jukebox_that_is_gone_come_back() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO items (id, user_id, room_id, item_id, extra_data) VALUES
             (700, 7, 5, 1, ''), (701, 7, -1, 1, 'a'), (702, 7, -1, 1, 'b'), (703, 7, 6, 1, 'c');
         INSERT INTO trax_playlist (trax_item_id, item_id) VALUES (700, 701), (799, 702), (799, 703), (799, 798);",
    );
    hotel.store.begin_anew(0).unwrap();
    let rooms = "SELECT GROUP_CONCAT(room_id ORDER BY id) FROM items WHERE id >= 700";
    assert_eq!(hotel.ask(rooms), "5,-1,0,6");
    let listed = "SELECT GROUP_CONCAT(item_id ORDER BY item_id) FROM trax_playlist";
    assert_eq!(hotel.ask(listed), "701");
}
