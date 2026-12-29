//! The jukebox of a room.

use std::collections::BTreeSet;

use polaris_game::furniture::{FloorItem, ItemId};
use polaris_game::{
    Arrangement, Command, Direction, Disc, Entry, Jukebox, MusicOrder, MusicRules, Placement,
    Rights, Room, Settings, VisitId,
};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, tick};

/// A disc with a song of the same number less a hundred on it, which lasts this many seconds.
fn disc(id: i32, lasts: i32) -> Disc {
    Disc {
        item: item("musicdisc", ItemId::new(id), ""),
        song: id - 100,
        lasts,
        packs: BTreeSet::new(),
    }
}

fn jukebox(id: i32, x: u16) -> FloorItem {
    FloorItem {
        item: item("jukebox", ItemId::new(id), "1"),
        position: at(x, 0),
        rotation: Direction::North,
        z: 0.0,
    }
}

/// A room with a jukebox 5, in which are a disc of a second and one of two, and a silent one that is number 6.
fn hall(settings: Settings, played: Option<(i32, u32)>) -> (Room<Ear>, Pages, VisitId, Ear) {
    let boxes = [jukebox(5, 2), jukebox(6, 3)];
    let (room, pages) = furnished(settings, Arrangement::new(boxes, [], false));
    let mut room = room.with_music(Some(Jukebox {
        item: ItemId::new(5),
        discs: vec![disc(101, 1), disc(102, 2)],
        played: played.map(|(disc, at)| (ItemId::new(disc), at)),
    }));
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    pages.take_all();
    ear.take();
    (room, pages, one, ear)
}

fn entries(pages: &Pages) -> Vec<String> {
    let entries = pages.take_all().into_iter();
    let words = entries.map(|entry| match entry {
        Entry::DiscIn(_, jukebox, disc) => format!("{disc} into {jukebox}"),
        Entry::DiscOut(jukebox, disc) => format!("{} out of {jukebox}", disc.id),
        Entry::Refused(_, disc) => format!("{disc} refused"),
        Entry::Placed(_, record) => format!("{} put down", record.id),
        Entry::PickedUp(_, item) => format!("{} taken in {}", item.id, item.state),
        Entry::Played(what) => format!("played {:?}", what.map(|(disc, at)| (disc.get(), at))),
        other => format!("{other:?}"),
    });
    words.collect()
}

/// What is told of the music.
fn music(ear: &Ear) -> Vec<String> {
    let mut told = ear.take();
    let is_music = |said: &String| {
        ["plays", "silence", "discs", "it is full"]
            .iter()
            .any(|start| said.starts_with(start))
    };
    told.retain(is_music);
    told
}

fn insert(room: &mut Room<Ear>, who: VisitId, disc: Disc) {
    room.apply(Command::Music(who, MusicOrder::Insert(Box::new(disc))));
}

#[test]
fn the_discs_play_one_after_the_other_and_again() {
    let (mut room, _, one, ear) = hall(Settings::default(), None);
    room.apply(Command::UseAt(one, ItemId::new(6), -2));
    assert_eq!(music(&ear), ["plays 1 at 0, then 2 at 1, 0 on"]);
    tick(&mut room);
    room.apply(Command::Music(one, MusicOrder::AskSong));
    assert_eq!(music(&ear), ["plays 1 at 0, then 2 at 1, 500 on"]);
    tick(&mut room);
    assert_eq!(music(&ear), ["plays 2 at 1, then 1 at 0, 0 on"]);
    for _ in 0..3 {
        tick(&mut room);
    }
    assert_eq!(music(&ear), [""; 0]);
    tick(&mut room);
    assert_eq!(music(&ear), ["plays 1 at 0, then 2 at 1, 0 on"]);
    room.apply(Command::UseAt(one, ItemId::new(5), 1));
    room.apply(Command::Music(one, MusicOrder::AskSong));
    assert_eq!(music(&ear), ["silence", "silence"]);
}

#[test]
fn it_counts_for_how_many_minutes_somebody_has_music_play() {
    let (mut room, pages, one, _) = hall(Settings::default(), None);
    room.apply(Command::UseAt(one, ItemId::new(5), 0));
    for _ in 0..250 {
        tick(&mut room);
    }
    let (two, _) = enter(&mut room, 2, Rights::Given);
    room.apply(Command::UseAt(two, ItemId::new(5), 0));
    assert_eq!(pages.take_feats(), ["1 MusicPlayer +2"]);
}

#[test]
fn a_disc_is_played_from_its_place_if_there_is_one() {
    let (mut room, _, one, ear) = hall(Settings::default(), None);
    for place in [2, -1] {
        room.apply(Command::UseAt(one, ItemId::new(5), place));
        assert_eq!(music(&ear), [""; 0], "{place}");
    }
    room.apply(Command::UseAt(one, ItemId::new(5), 1));
    assert_eq!(music(&ear), ["plays 2 at 1, then 1 at 0, 0 on"]);

    let (two, their_ear) = enter(&mut room, 2, Rights::None);
    music(&ear);
    music(&their_ear);
    room.apply(Command::UseAt(two, ItemId::new(5), 0));
    assert_eq!(music(&their_ear), [""; 0], "it is not theirs");
}

#[test]
fn a_room_that_opens_plays_on() {
    let (mut room, pages, one, ear) = hall(Settings::default(), Some((102, 750)));
    room.apply(Command::Music(one, MusicOrder::AskSong));
    assert_eq!(music(&ear), ["plays 2 at 1, then 1 at 0, 750 on"]);
    room.apply(Command::Leave(one));
    for _ in 0..1000 {
        if tick(&mut room) == polaris_runtime::Next::Close {
            break;
        }
    }
    let written = entries(&pages);
    assert!(
        written.last().unwrap().starts_with("played Some((10"),
        "{written:?}"
    );

    let (mut room, _, one, ear) = hall(Settings::default(), Some((99, 750)));
    room.apply(Command::Music(one, MusicOrder::AskSong));
    assert_eq!(music(&ear), ["plays 1 at 0, then 2 at 1, 0 on"]);
}

#[test]
fn discs_are_put_in_as_far_as_there_is_room() {
    let settings = Settings {
        music: MusicRules {
            holds: 3,
            ..MusicRules::default()
        },
        ..Settings::default()
    };
    let (mut room, pages, one, ear) = hall(settings, None);
    let (two, _their_ear) = enter(&mut room, 2, Rights::None);
    pages.take_all();
    insert(&mut room, two, disc(103, 4));
    insert(&mut room, one, disc(103, 4));
    insert(&mut room, one, disc(104, 4));
    let said = ["103 refused", "103 into 5", "104 refused"];
    assert_eq!(entries(&pages), said);
    let said = ["discs of 7 101:1 102:2 103:3", "it is full"];
    assert_eq!(music(&ear), said);
}

#[test]
fn only_the_owner_of_a_jukebox_changes_what_is_in_it_if_so_settled() {
    let settings = Settings {
        music: MusicRules {
            is_for_owner: true,
            ..MusicRules::default()
        },
        ..Settings::default()
    };
    let (mut room, pages, one, _ear) = hall(settings, None);
    let (two, _their_ear) = enter(&mut room, 2, Rights::GroupAdmin);
    pages.take_all();
    room.apply(Command::Music(two, MusicOrder::Eject(0)));
    insert(&mut room, two, disc(103, 4));
    room.apply(Command::Music(one, MusicOrder::Eject(0)));
    assert_eq!(entries(&pages), ["103 refused", "101 out of 5"]);
}

#[test]
fn a_disc_taken_out_gives_way_to_the_next() {
    let (mut room, pages, one, ear) = hall(Settings::default(), Some((102, 500)));
    for place in [-1, 2] {
        room.apply(Command::Music(one, MusicOrder::Eject(place)));
    }
    assert_eq!(music(&ear), [""; 0]);
    room.apply(Command::Music(one, MusicOrder::Eject(0)));
    let told = ["discs of 2 102:2", "plays 2 at 0, then 2 at 0, 500 on"];
    assert_eq!(music(&ear), told);
    room.apply(Command::Music(one, MusicOrder::Eject(0)));
    assert_eq!(music(&ear), ["silence", "discs of 0"]);
    assert_eq!(entries(&pages), ["101 out of 5", "102 out of 5"]);
}

#[test]
fn another_jukebox_takes_over_from_one_that_is_taken_away() {
    let (mut room, pages, one, ear) = hall(Settings::default(), Some((101, 0)));
    room.apply(Command::PickUp(one, ItemId::new(5)));
    assert_eq!(
        entries(&pages),
        ["JukeboxOut", "JukeboxIn(ItemId(6))", "5 taken in 0"]
    );
    assert_eq!(music(&ear), ["silence"]);
    // Nothing goes into it before it is known what is in it.
    insert(&mut room, one, disc(103, 4));
    assert_eq!(entries(&pages), ["103 refused"]);
    room.apply(Command::LoadDiscs(ItemId::new(9), vec![disc(109, 1)]));
    room.apply(Command::LoadDiscs(ItemId::new(6), vec![disc(108, 1)]));
    room.apply(Command::LoadDiscs(ItemId::new(6), Vec::new()));
    assert_eq!(music(&ear), ["discs of 1 108:8"]);
}

#[test]
fn a_jukebox_that_is_put_down_becomes_that_of_the_room_if_there_is_none() {
    let (mut room, pages) = furnished(Settings::default(), Arrangement::default());
    let (one, _ear) = enter(&mut room, 1, Rights::Owner);
    pages.take_all();
    for (id, x) in [(5, 2), (6, 3)] {
        let item = Box::new(jukebox(id, x).item);
        let place = Placement::Floor(at(x, 0), Direction::North);
        room.apply(Command::Place(one, item, place));
    }
    let said = ["JukeboxIn(ItemId(5))", "5 put down", "6 put down"];
    assert_eq!(entries(&pages), said);
}
