//! What clients are told of videos in a room, of what it is advertised with, of sounds, of doubles that boxes take away and
//! of boxes that fail, held to the emulator's own packets.
//!
//! `tests/golden/broadcasts.txt` has one packet in each line, with a tab between its parts, and the packet comes last:
//!
//! - `shown`: a video, who has started it, what follows it with a `|` in between, and how much that is;
//! - `watchers`: the numbers of those who watch;
//! - `allowed`: whether there can be videos;
//! - `event`: the number of a room, that of its owner and what they are called, what it is advertised with and what is said of that,
//!   since how many seconds and for how many more, and what it is listed under;
//! - `fails`: the key of what a box cannot do;
//! - `heard`: the number of a room, and that of a sound that a box has it hear;
//! - `gone`: by whom furniture was taken away, 0 being nobody in particular and -1 a box, and which that was.

use polaris_game::ItemId;
use polaris_game::furniture::packet as furniture_packet;
use polaris_game::room::packet as game_packet;
use polaris_server::broadcast::{Showing, packet};
use polaris_server::room::{Promotion, packet as room_packet};
use polaris_server::sample;

use super::{Fields, lines_of};

const GOLDEN: &str = include_str!("../golden/broadcasts.txt");

/// The time it is when a room is told of.
const NOW: i64 = 1_800_000_000;

fn lines(kind: &str) -> impl Iterator<Item = Fields> {
    lines_of(GOLDEN, kind)
}

#[test]
fn a_video_is_told_of_the_same() {
    for mut line in lines("shown") {
        let (video, by, list) = (line.text(), line.text(), line.text());
        let count: usize = line.read();
        let list: Vec<String> = list.split('|').take(count).map(str::to_owned).collect();
        let ours = match Showing::started(&video, (7, &by), list.clone()) {
            Some(showing) => packet::shown(&showing),
            None => packet::over(&by, &list),
        };
        line.compare("video", &ours.unwrap());
    }
}

#[test]
fn who_watches_and_whether_anybody_can_is_told_the_same() {
    for mut line in lines("watchers") {
        let watchers = line.text();
        let watchers = watchers.split(',').filter_map(|user| user.parse().ok());
        let ours = packet::watchers(&watchers.collect()).unwrap();
        line.compare("watchers", &ours);
    }
    for mut line in lines("allowed") {
        let are_allowed = line.text() == "1";
        line.compare("allowed", &packet::allowed(are_allowed).unwrap());
    }
}

#[test]
fn a_room_is_advertised_the_same() {
    for mut line in lines("event") {
        let mut room = sample::room(line.read());
        room.owner_id = line.read();
        room.owner_name = line.text();
        let (title, text) = (line.text(), line.text());
        let (since, left): (i64, i64) = (line.read(), line.read());
        room.promotion = Some(Promotion {
            title,
            text,
            since: NOW - since,
            until: NOW + left,
            category: line.read(),
        });
        line.compare("event", &room_packet::event(&room, NOW).unwrap());
        // It is over by then.
        let over = room_packet::event(&room, NOW + left).unwrap();
        assert_eq!(over.frame(), room_packet::no_event().unwrap().frame());
    }
}

#[test]
fn boxes_fail_in_the_same_words() {
    for mut line in lines("fails") {
        let why = line.text();
        let ours = game_packet::wired_fails(&why).unwrap();
        line.compare("fails", &ours);
    }
}

#[test]
fn a_sound_is_heard_the_same() {
    for mut line in lines("heard") {
        let (room, sound) = (line.read(), line.read());
        line.compare("heard", &game_packet::sound(room, sound).unwrap());
    }
}

#[test]
fn doubles_are_taken_away_the_same() {
    for mut line in lines("gone") {
        let by: i32 = line.read();
        let ids = line.text();
        let ids = ids.split(',').filter_map(|id| id.parse().ok());
        let ids: Vec<ItemId> = ids.map(ItemId::new).collect();
        let ours = if by == -1 {
            furniture_packet::doubles_removed(&ids)
        } else {
            furniture_packet::floor_items_removed(&ids)
        };
        line.compare("gone", &ours.unwrap());
    }
}
