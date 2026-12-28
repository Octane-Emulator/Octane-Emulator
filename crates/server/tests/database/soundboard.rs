//! Pads of the soundboard, and what is written down of them.

use polaris_server::soundboard::{PadDraft, PadRefusal, Pressers};
use polaris_server::store::Store as _;

use super::Fixture;

const PADS: &str = r"
DELETE FROM soundboard_sounds;
INSERT INTO soundboard_sounds (id, name, classname, url, enabled, sort_order, min_rank, cooldown_seconds) VALUES
    (3, 'Three', NULL, '/three.mp3', 1, 5, 0, -4), (1, 'One', 'one', '', 0, 20, 2, 8), (2, 'Two', 'two', '', 1, 5, 1, 0);
";

fn draft(id: i32, name: &str, classname: &str) -> PadDraft {
    PadDraft {
        id,
        name: name.to_owned(),
        classname: classname.to_owned(),
        url: String::new(),
        rank: 1,
        is_on: true,
        pause: -1,
    }
}

fn pads(hotel: &Fixture) -> Vec<(i32, i32, bool, i32, i32)> {
    let sounds = hotel.store.sounds().unwrap().into_iter();
    sounds
        .map(|pad| (pad.id, pad.place, pad.is_on, pad.rank, pad.pause))
        .collect()
}

/// Who did what last, to which pad, and what it was and is.
fn log(hotel: &Fixture) -> String {
    hotel.ask(
        "SELECT CONCAT_WS(' ', staff_user_id, action, COALESCE(sound_id, '-'), COALESCE(before_snapshot, '-'), \
         after_snapshot) FROM logs_soundboard ORDER BY id DESC LIMIT 1",
    )
}

#[test]
fn pads_are_changed_and_that_is_written_down() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PADS);
    let before = [(2, 5, true, 1, 0), (3, 5, true, 1, 0), (1, 20, false, 2, 8)];
    assert_eq!(pads(&hotel), before);

    let put = |draft: &PadDraft| hotel.store.put_sound(7, draft).unwrap();
    assert_eq!(put(&draft(1, "It's <one>", "one")), Ok(1));
    assert_eq!(
        log(&hotel),
        "7 enable 1 {\"id\":1,\"name\":\"One\",\"classname\":\"one\",\"url\":\"\",\"enabled\":false,\
         \"sortOrder\":20,\"minRank\":2,\"cooldownSeconds\":8} \
         {\"id\":1,\"name\":\"It\\u0027s \\u003cone\\u003e\",\"classname\":\"one\",\"url\":\"\",\"enabled\":true,\
         \"sortOrder\":20,\"minRank\":1,\"cooldownSeconds\":8}"
    );
    // As it is already, which is no reason not to write it down.
    assert_eq!(put(&draft(1, "It's <one>", "one")), Ok(1));
    assert!(log(&hotel).starts_with("7 update 1 "));
    assert_eq!(put(&draft(99, "None", "none")), Err(PadRefusal::Unknown));

    let new = put(&draft(0, "Four", "")).unwrap();
    assert!(log(&hotel).starts_with(&format!("7 create {new} - ")));
    assert_eq!(pads(&hotel).last(), Some(&(new, 30, true, 1, 0)));
    assert!(hotel.store.put_sound(7, &draft(0, "Two", "two")).is_err());
    assert_eq!(hotel.ask("SELECT COUNT(*) FROM logs_soundboard"), "3");

    hotel.store.order_sounds(8, &[new, 1, 3, 2]).unwrap();
    let ids: Vec<i32> = pads(&hotel).iter().map(|pad| pad.0).collect();
    assert_eq!(ids, [new, 1, 3, 2]);
    let written = log(&hotel);
    assert!(written.starts_with("8 reorder - [{\"id\":2,"), "{written}");
    assert!(written.ends_with(&format!("] [{new},1,3,2]")), "{written}");
}

#[test]
fn there_are_only_so_many_pads() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run("DELETE FROM soundboard_sounds");
    let rows: Vec<String> = (0..500).map(|n| format!("('{n}')")).collect();
    let rows = rows.join(",");
    hotel.run(&format!(
        "INSERT INTO soundboard_sounds (name) VALUES {rows}"
    ));
    assert_eq!(hotel.store.sounds().unwrap().len(), 500);
    let more = hotel.store.put_sound(7, &draft(0, "More", "more")).unwrap();
    assert_eq!(more, Err(PadRefusal::Full));
    hotel.run("INSERT INTO soundboard_sounds (name) VALUES ('more')");
    assert!(hotel.store.sounds().is_err());
}

#[test]
fn who_may_press_pads_and_how_loud_they_are_is_kept() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO room_models_custom (id, name, door_x, door_y, door_dir, heightmap) VALUES (900, 'own', 0, 0, 2, '00'); \
         INSERT INTO rooms (id, owner_id, owner_name, name, model, override_model) VALUES (900, 1, 'one', 'pads', 'own', '1')",
    );
    hotel.run("INSERT INTO users_settings (user_id) VALUES (77)");
    hotel
        .store
        .open_soundboard(900, Pressers::WithRights)
        .unwrap();
    hotel.store.set_sound_volume(77, 35).unwrap();
    let kept = "SELECT CONCAT((SELECT soundboard_enabled FROM rooms WHERE id = 900), ' ', \
                (SELECT volume_soundboard FROM users_settings WHERE user_id = 77))";
    assert_eq!(hotel.ask(kept), "2 35");
    assert_eq!(
        hotel
            .store
            .room(900, 77, 0)
            .unwrap()
            .map(|(room, _)| room.soundboard),
        Some(Pressers::WithRights)
    );
    let pauses: Vec<i32> = hotel
        .store
        .ranks()
        .unwrap()
        .iter()
        .map(|rank| rank.sound_pause)
        .collect();
    assert!(pauses.iter().all(|&pause| pause >= 0), "{pauses:?}");
}
