//! Screens with videos, and asking `YouTube` what is in a playlist.

use std::sync::{Arc, Mutex};

use octane_game::furniture::Kind;
use octane_game::{Playlist, Playlists};
use octane_protocol::PacketReader;
use octane_server::House;
use octane_server::reception::care::Secret;
use octane_server::sample;
use octane_server::video::{VideoError, YouTube};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{BETWEEN_QUESTIONS, Client, World};

const PLAYLISTS: u16 = 1112;
const VIDEO: u16 = 1411;
const RUNS: u16 = 1554;

/// What `YouTube` says to a question. There are playlists `ab` and `more`, and one that nobody may see anything of.
fn answer(question: &str) -> Value {
    let is_about = |what: &str| question.contains(what);
    let listed = |id: &str, status: &str| json!({"snippet": {"resourceId": {"videoId": id}}, "status": {"privacyStatus": status}});
    if is_about("/playlists?") {
        if is_about("id=nothing&") {
            return json!({"items": []});
        }
        return json!({"items": [{"snippet": {"title": "Nice", "description": "Good ones"}}]});
    }
    if is_about("/playlistItems?") {
        if is_about("playlistId=hidden&") {
            return json!({"items": [listed("x", "private")]});
        }
        if is_about("pageToken=two") {
            return json!({"items": [listed("c", "public")]});
        }
        let items = [
            listed("a", "public"),
            listed("x", "private"),
            listed("live", "public"),
        ];
        return json!({"items": items, "nextPageToken": "two"});
    }
    let lasts = |id: &str, lasts: &str| json!({"id": id, "contentDetails": {"duration": lasts}});
    if is_about("id=c&") {
        return json!({"items": [lasts("c", "PT1M1S")]});
    }
    assert!(
        is_about("id=a%2Clive&") || is_about("id=a,live&"),
        "{question}"
    );
    json!({"items": [lasts("a", "PT1H"), lasts("live", "P0D"), {"id": "y", "contentDetails": {}}]})
}

/// Something that answers as `YouTube` does, and what it has been asked. To whoever has no key it says no.
async fn youtube() -> (YouTube, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::<Mutex<Vec<String>>>::default();
    let questions = Arc::clone(&asked);
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let questions = Arc::clone(&questions);
            tokio::spawn(async move {
                let mut said = Vec::new();
                while stream.read_buf(&mut said).await.unwrap_or(0) > 0 {
                    if !said.ends_with(b"\r\n\r\n") {
                        continue;
                    }
                    let question = String::from_utf8(std::mem::take(&mut said)).unwrap();
                    let line = question.lines().next().unwrap().to_owned();
                    let (status, body) = if line.contains("key=the-key") {
                        ("200 OK", answer(&line).to_string())
                    } else {
                        ("403 Forbidden", "{}".to_owned())
                    };
                    questions.lock().unwrap().push(line);
                    let length = body.len();
                    let said =
                        format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\n\r\n{body}");
                    stream.write_all(said.as_bytes()).await.unwrap();
                }
            });
        }
    });
    let key = Secret("the-key".to_owned());
    (YouTube { key, address }, asked)
}

/// Room 1 of user 1 with a screen in it.
fn hall(tables: &mut Tables) {
    let mut room = sample::room(1);
    room.owner_id = 1;
    tables.rooms.insert(1, room);
    let mut screen = sample::article(1);
    Arc::make_mut(&mut screen.definition).kind = Kind::named("youtube");
    tables.catalogue = vec![screen];
    let mut item = sample::stored(5, 1);
    (item.place.room, item.place.x, item.place.y) = (1, 2, 1);
    tables.furniture.insert(5, item);
    tables.playlists = ["nothing", "ab", "hidden"]
        .map(|id| (1, id.to_owned()))
        .to_vec();
    with(tables, 1, |account| {
        for permission in ["cmd_add_youtube_playlist", "cmd_update_youtube_playlists"] {
            grant(account, permission);
        }
    });
}

async fn open(youtube: YouTube) -> (World, Client) {
    let house = House {
        youtube,
        ..World::house()
    };
    let world = World::open(house, hall).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    (world, one)
}

/// The playlists somebody is told of for the screen, once there are as many as this, and the one that is on.
async fn playlists(client: &mut Client, count: usize) -> (Vec<[String; 3]>, String) {
    for _ in 0..50 {
        client.say(336, |body| body.write_i32(5)).await;
        let body = client.until(PLAYLISTS).await;
        let mut body = PacketReader::new(&body);
        assert_eq!(body.read_i32().unwrap(), 5);
        let told = body.read_i32().unwrap();
        let lists: Vec<_> = (0..told)
            .map(|_| [(); 3].map(|()| body.read_string().unwrap().into_owned()))
            .collect();
        if lists.len() == count {
            return (lists, body.read_string().unwrap().into_owned());
        }
        tokio::time::sleep(BETWEEN_QUESTIONS).await;
    }
    panic!("there are not that many");
}

/// Which video is on, how far it is, how long it lasts and whether it runs.
async fn video(client: &mut Client) -> (String, [i32; 3]) {
    let body = client.until(VIDEO).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), 5);
    let video = body.read_string().unwrap().into_owned();
    (video, [(); 3].map(|()| body.read_i32().unwrap()))
}

async fn choose(client: &mut Client, playlist: &str) {
    client
        .say(2069, |body| {
            body.write_i32(5);
            body.write_string(playlist).unwrap();
        })
        .await;
}

async fn steer(client: &mut Client, how: i32) {
    client
        .say(3005, |body| {
            body.write_i32(5);
            body.write_i32(how);
        })
        .await;
}

fn list(id: &str) -> [String; 3] {
    [id, "Nice", "Good ones"].map(str::to_owned)
}

#[tokio::test]
async fn a_screen_shows_what_youtube_has_in_a_playlist() {
    let (youtube, _) = youtube().await;
    let (_world, mut one) = open(youtube).await;
    let lists = playlists(&mut one, 1).await;
    assert_eq!(lists, (vec![list("ab")], String::new()));
    choose(&mut one, " ab ").await;
    assert_eq!(video(&mut one).await, ("a".to_owned(), [0, 3600, 1]));
    steer(&mut one, 1).await;
    assert_eq!(video(&mut one).await, ("c".to_owned(), [0, 61, 1]));
    steer(&mut one, 9).await;
    steer(&mut one, 2).await;
    let body = one.until(RUNS).await;
    assert_eq!(body[4..], 2_i32.to_be_bytes());
    assert_eq!(playlists(&mut one, 1).await.1, "ab");
    choose(&mut one, "").await;
    // The first is of the list, which says what is on as well.
    let (on, _) = video(&mut one).await;
    let (then, state) = video(&mut one).await;
    assert_eq!((on.as_str(), then.as_str(), state), ("c", "", [0, 0, 2]));
}

#[tokio::test]
async fn staff_add_a_playlist() {
    let (youtube, asked) = youtube().await;
    let (world, mut one) = open(youtube).await;
    playlists(&mut one, 1).await;
    for (line, answer) in [
        (":add_youtube 1", "Usage: base_item_id youtube_playlist_id"),
        (
            ":add_youtube 7 more",
            "A base item with that ID could not be found.",
        ),
        (
            ":add_youtube x more",
            "A base item with that ID could not be found.",
        ),
        (
            ":add_youtube 1 hidden",
            "Error: unable to fetch the given YouTube playlist.",
        ),
        (
            ":add_youtube 1 more",
            "The playlist has been added successfully!",
        ),
    ] {
        talk(&mut one, line).await;
        told(&mut one, answer).await;
    }
    world.keeps(|tables| tables.playlists.len(), 4).await;
    let lists = vec![list("ab"), list("more")];
    assert_eq!(playlists(&mut one, 2).await.0, lists);

    // One that is known is not asked about again.
    let before = asked.lock().unwrap().len();
    world.change(|tables| tables.catalogue.push(sample::article(2)));
    talk(&mut one, ":add_playlist 1 ab").await;
    told(&mut one, "The playlist has been added successfully!").await;
    assert_eq!(asked.lock().unwrap().len(), before);

    // The screen had it already.
    world.keeps(|tables| tables.playlists.len(), 4).await;
    assert_eq!(playlists(&mut one, 2).await.0, lists);
    world.change(|tables| tables.playlists.truncate(2));
    talk(&mut one, ":update_youtube").await;
    told(&mut one, "YouTube playlists have been refreshed!").await;
    assert_eq!(playlists(&mut one, 1).await.0, [list("ab")]);
}

#[tokio::test]
async fn without_a_key_screens_show_nothing() {
    let (mut youtube, asked) = youtube().await;
    youtube.key = Secret::default();
    let (_world, mut one) = open(youtube).await;
    assert_eq!(playlists(&mut one, 0).await, (Vec::new(), String::new()));
    talk(&mut one, ":add_youtube 1 ab").await;
    told(
        &mut one,
        "Error: unable to fetch the given YouTube playlist.",
    )
    .await;
    assert_eq!(asked.lock().unwrap().len(), 0);
}

#[tokio::test]
async fn it_says_why_a_playlist_is_not_known() {
    let (youtube, _) = youtube().await;
    let refused = YouTube {
        key: Secret("another".to_owned()),
        ..youtube.clone()
    };
    let nowhere = YouTube {
        address: "http://127.0.0.1:1".to_owned(),
        ..youtube.clone()
    };
    let why = |youtube: YouTube, id: &'static str| async move {
        let asked = tokio::task::spawn_blocking(move || youtube.playlist(id));
        asked.await.unwrap().unwrap_err()
    };
    assert!(matches!(
        why(youtube.clone(), "nothing").await,
        VideoError::NoSuchPlaylist
    ));
    assert!(matches!(why(youtube, "hidden").await, VideoError::NoVideos));
    for of_one in [refused, nowhere] {
        let error = why(of_one, "ab").await;
        assert!(matches!(error, VideoError::Refused(_)), "{error}");
        // Whoever reads the log does not get the key with it.
        assert!(!error.to_string().contains("another"), "{error}");
        assert!(!error.to_string().contains("the-key"), "{error}");
    }
}

#[tokio::test]
async fn a_playlist_that_youtube_says_nothing_of_now_stays() {
    let (youtube, _) = youtube().await;
    let refused = YouTube {
        key: Secret("another".to_owned()),
        ..youtube.clone()
    };
    let listed = || ["ab", "more"].map(|id| (1, id.to_owned())).to_vec();
    let (known, kept, gone) = tokio::task::spawn_blocking(move || {
        let known = youtube.playlists(listed(), &Playlists::default());
        let kept = refused.playlists(listed(), &known);
        // One that is not there any more is not kept.
        let mut before = Playlists::default();
        before.add(
            1,
            Arc::new(Playlist {
                id: "nothing".to_owned(),
                ..youtube.playlist("ab").unwrap()
            }),
        );
        let gone = youtube.playlists(vec![(1, "nothing".to_owned())], &before);
        (known, kept, gone)
    })
    .await
    .unwrap();
    assert!(known.get("ab").is_some() && known.get("more").is_some());
    assert_eq!(kept, known);
    assert_eq!(gone, Playlists::default());
}
