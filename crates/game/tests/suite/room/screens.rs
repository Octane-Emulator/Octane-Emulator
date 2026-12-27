//! Screens that show videos.

use std::sync::Arc;

use polaris_game::furniture::FloorItem;
use polaris_game::{
    Arrangement, Command, Direction, ItemId, Playlist, Playlists, Rights, Room, ScreenOrder,
    Settings, Video, VisitId,
};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, tick};

const SCREEN: ItemId = ItemId::new(5);

fn playlist(id: &str, videos: &[(&str, i32)]) -> Arc<Playlist> {
    let video = |&(id, lasts): &(&str, i32)| Video {
        id: id.to_owned(),
        lasts,
    };
    Arc::new(Playlist {
        id: id.to_owned(),
        name: id.to_uppercase(),
        description: "nice".to_owned(),
        videos: videos.iter().map(video).collect(),
    })
}

/// One of two videos for all screens of the sort of number 5, and one for number 5 alone, which does not count then.
fn playlists() -> Arc<Playlists> {
    let mut playlists = Playlists::default();
    playlists.add(1, playlist("ab", &[("a", 1), ("b", 2)]));
    playlists.add(1, playlist("none", &[]));
    playlists.add(5, playlist("own", &[("c", 9)]));
    Arc::new(playlists)
}

/// Somebody who owns neither the room nor the screen in it, and whoever owns the room.
fn hall() -> (Room<Ear>, Pages, [(VisitId, Ear); 2]) {
    let screen = FloorItem {
        item: item("youtube", SCREEN, ""),
        position: at(3, 0),
        rotation: Direction::North,
        z: 0.0,
    };
    let screens = Arrangement::new([screen], [], false);
    let (mut room, pages) = furnished(Settings::default(), screens);
    let one = enter(&mut room, 1, Rights::Owner);
    let nine = enter(&mut room, 9, Rights::Given);
    heard(&one.1);
    heard(&nine.1);
    (room, pages, [one, nine])
}

/// What is told of the screen.
fn heard(ear: &Ear) -> Vec<String> {
    let mut told = ear.take();
    told.retain(|said| said.starts_with("screen"));
    told
}

fn order(room: &mut Room<Ear>, who: VisitId, order: ScreenOrder) {
    room.apply(Command::Screen(who, SCREEN, order));
}

fn choose(room: &mut Room<Ear>, who: VisitId, playlist: &str) {
    let choice = ScreenOrder::Choose(playlists(), playlist.to_owned());
    order(room, who, choice);
}

#[test]
fn a_screen_shows_the_videos_of_a_playlist_over_and_over() {
    let (mut room, _, [(one, ear), (_, their_ear)]) = hall();
    choose(&mut room, one, "ab");
    assert_eq!(heard(&ear), ["screen 5 is at 0 of 1 of 'a', 1"]);
    tick(&mut room);
    assert_eq!(heard(&ear), [""; 0]);
    tick(&mut room);
    assert_eq!(heard(&ear), ["screen 5 is at 0 of 2 of 'b', 1"]);
    for _ in 0..4 {
        assert_eq!(heard(&ear), [""; 0]);
        tick(&mut room);
    }
    assert_eq!(heard(&ear), ["screen 5 is at 0 of 1 of 'a', 1"]);
    assert_eq!(heard(&their_ear).len(), 3);
}

#[test]
fn whoever_looks_at_a_screen_sees_what_is_on() {
    let (mut room, _, [(one, _), (nine, ear)]) = hall();
    order(&mut room, nine, ScreenOrder::Ask(playlists()));
    room.apply(Command::Use(nine, SCREEN));
    let lists = "screen 5 may show ab/AB/nice none/NONE/nice and shows";
    assert_eq!(heard(&ear), [format!("{lists} ''")]);
    choose(&mut room, one, "ab");
    order(&mut room, one, ScreenOrder::Next);
    tick(&mut room);
    tick(&mut room);
    heard(&ear);
    order(&mut room, nine, ScreenOrder::Ask(playlists()));
    let video = "screen 5 is at 1 of 2 of 'b', 1";
    assert_eq!(heard(&ear), [format!("{lists} 'ab'"), video.to_owned()]);
    room.apply(Command::Use(nine, SCREEN));
    assert_eq!(heard(&ear), [video]);
}

#[test]
fn a_video_that_stands_still_goes_on_where_it_was() {
    let (mut room, _, [(one, ear), _]) = hall();
    for silent in [ScreenOrder::Pause, ScreenOrder::Resume, ScreenOrder::Next] {
        order(&mut room, one, silent);
    }
    choose(&mut room, one, "ab");
    order(&mut room, one, ScreenOrder::Previous);
    let shown = [
        "screen 5 is at 0 of 1 of 'a', 1",
        "screen 5 is at 0 of 2 of 'b', 1",
    ];
    assert_eq!(heard(&ear), shown);
    tick(&mut room);
    tick(&mut room);
    order(&mut room, one, ScreenOrder::Pause);
    order(&mut room, one, ScreenOrder::Pause);
    for _ in 0..9 {
        tick(&mut room);
    }
    assert_eq!(heard(&ear), ["screen 5 goes to 2"]);
    room.apply(Command::Use(one, SCREEN));
    order(&mut room, one, ScreenOrder::Resume);
    order(&mut room, one, ScreenOrder::Resume);
    let still = "screen 5 is at 1 of 2 of 'b', 2";
    assert_eq!(heard(&ear), [still, "screen 5 goes to 1"]);
    tick(&mut room);
    assert_eq!(heard(&ear), [""; 0]);
    tick(&mut room);
    assert_eq!(heard(&ear), ["screen 5 is at 0 of 1 of 'a', 1"]);
}

#[test]
fn only_its_owner_and_that_of_the_room_say_what_is_on() {
    let (mut room, pages, [(one, ear), (nine, _)]) = hall();
    choose(&mut room, nine, "ab");
    for playlist in ["none", "own", "other", ""] {
        choose(&mut room, one, playlist);
    }
    assert_eq!(heard(&ear), [""; 0]);
    choose(&mut room, one, "ab");
    choose(&mut room, nine, "");
    order(&mut room, nine, ScreenOrder::Pause);
    assert_eq!(heard(&ear), ["screen 5 is at 0 of 1 of 'a', 1"]);
    choose(&mut room, one, "");
    assert_eq!(heard(&ear), ["screen 5 is at 0 of 0 of '', 2"]);

    choose(&mut room, one, "ab");
    pages.take_all();
    room.apply(Command::PickUp(one, SCREEN));
    heard(&ear);
    for _ in 0..4 {
        tick(&mut room);
    }
    assert_eq!(heard(&ear), [""; 0]);
}
