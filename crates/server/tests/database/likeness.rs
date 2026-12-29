//! Pictures that people put on their profiles, in the database.

use polaris_server::likeness::Kind;
use polaris_server::likeness::records::{Likeness, LikenessRecords as _};

use super::Fixture;

const PEOPLE: &str =
    "INSERT INTO users (id, username, password, account_created, ip_register, ip_current) VALUES
    (1, 'one', '', 0, '', ''), (2, 'two', '', 0, '', '');
";

fn likeness(user: i32, kind: Kind, file: &str) -> Likeness {
    Likeness {
        id: 0,
        user,
        kind,
        file: file.to_owned(),
        made: 100,
    }
}

#[test]
fn pictures_are_kept_shown_and_dropped() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(PEOPLE);
    let store = &hotel.store;
    assert_eq!(store.shown_likeness(1).unwrap().files, ["", ""]);
    for (kind, file) in [
        (Kind::Banner, "a.jpg"),
        (Kind::Banner, "b.gif"),
        (Kind::Background, "c.jpg"),
    ] {
        store.put_up_likeness(&likeness(1, kind, file)).unwrap();
    }
    store.show_likeness(2, Kind::Banner, Some("d.jpg")).unwrap();
    assert_eq!(store.shown_likeness(1).unwrap().files, ["b.gif", "c.jpg"]);
    let own = store.likenesses(1, Kind::Banner).unwrap();
    let files: Vec<&str> = own.iter().map(|one| one.file.as_str()).collect();
    assert_eq!(files, ["b.gif", "a.jpg"]);
    let first = own.last().unwrap();
    assert_eq!(store.likeness(first.id).unwrap().as_ref(), Some(first));
    assert_eq!((first.user, first.kind, first.made), (1, Kind::Banner, 100));

    store.drop_likeness("a.jpg", 2, 200).unwrap();
    assert_eq!(store.likeness(first.id).unwrap(), None);
    let mut files: Vec<String> = store.likeness_files().unwrap().into_iter().collect();
    files.sort_unstable();
    assert_eq!(files, ["b.gif", "c.jpg", "d.jpg"]);
    store.show_likeness(1, Kind::Banner, None).unwrap();
    assert_eq!(store.shown_likeness(1).unwrap().files, ["", "c.jpg"]);

    store.bar_likeness(1, true).unwrap();
    assert!(store.shown_likeness(1).unwrap().is_barred);
    store.bar_likeness(1, false).unwrap();
    assert!(!store.shown_likeness(1).unwrap().is_barred);
    store.keep_mixture(1, "aabbcc;001122;45;3").unwrap();
    let kept = hotel.ask("SELECT profile_background_style FROM users WHERE id = 1");
    assert_eq!(kept, "aabbcc;001122;45;3");
}
