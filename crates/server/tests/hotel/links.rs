//! Links: the window for one, and things that wired sends through them from room to room.
//!
//! `tests/golden/links.txt` goes through what somebody asks of the window, by the emulator's own classes. A `room` has
//! its owner, `rights` are what somebody was given in one, and a `link` has its owner and its room. `go` is to another
//! room, `take` and `put` are of a Link. A `>` is followed by what the client asks and a `*` by an answer.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use polaris_game::furniture::Kind;
use polaris_game::{Definition, ItemId, LinkWish};
use polaris_protocol::{Packet, PacketReader, WriteError};
use polaris_server::link::{self, Answer, Code, Endpoint, Network, Networks, Operation, Wisher};
use polaris_server::sample;

use crate::memory::{Memory, Tables};
use crate::people::*;
use crate::world::{Client, World};

const GOLDEN: &str = include_str!("../golden/links.txt");

/// Whoever is at the window.
const USER: i32 = 2;

fn bytes(hex: &str) -> Vec<u8> {
    let digits = hex.as_bytes().chunks(2);
    let byte = |digits: &[u8]| u8::from_str_radix(std::str::from_utf8(digits).unwrap(), 16);
    digits.map(|digits| byte(digits).unwrap()).collect()
}

/// A Link and what is asked of it.
fn asked(line: &str) -> (ItemId, LinkWish) {
    let (header, body) = line.split_once(' ').unwrap();
    let body = bytes(body);
    let mut body = PacketReader::new(&body);
    let id = body.read_i32().unwrap();
    let mut text = || body.read_string().unwrap().into_owned();
    let wish = match header {
        "3208" => LinkWish::Show,
        "385" => {
            let network = text();
            LinkWish::Connect(network, body.read_bool().unwrap())
        }
        "2192" => LinkWish::Found(text()),
        "2794" => LinkWish::Rename(text(), text()),
        "2731" => LinkWish::Dissolve(text()),
        "9494" => LinkWish::List(text()),
        other => panic!("{other} is no question"),
    };
    (ItemId::new(id), wish)
}

/// Somebody at the window, and all there is of rooms and Links.
#[derive(Default)]
struct Window {
    memory: Memory,
    /// Whose each Link is, and in which room.
    links: HashMap<ItemId, (i32, i32)>,
    /// The room they are in.
    here: i32,
    /// The Link they have asked to see last, and in which room.
    open: Option<(i32, ItemId)>,
}

impl Window {
    /// Has something be so that the recording says is.
    fn arrange(&mut self, what: &str, rest: &str) {
        let words: Vec<&str> = rest.splitn(3, ' ').collect();
        let number = |place: usize| words[place].parse::<i32>().unwrap();
        let first = number(0);
        let mut tables = self.memory.tables.lock().unwrap();
        match what {
            "room" => {
                let mut room = sample::room(first);
                (room.owner_id, room.name) = (number(1), words[2].to_owned());
                tables.rooms.insert(first, room);
            }
            "rights" => tables.standing(first, number(1)).has_rights = true,
            "link" => {
                let link = (number(1), number(2));
                self.links.insert(ItemId::new(first), link);
            }
            "go" => self.here = first,
            "put" => self.links.get_mut(&ItemId::new(first)).unwrap().1 = number(1),
            "take" => {
                self.links.get_mut(&ItemId::new(first)).unwrap().1 = 0;
                for own in tables.networks.values_mut() {
                    own.links.retain(|own| own.link.get() != first);
                }
            }
            other => panic!("{other}"),
        }
    }

    /// Why they may not have anything of a Link, if they may not.
    fn refusal(&self, id: ItemId) -> Option<Code> {
        let link = self.links.get(&id).filter(|&&(_, at)| at == self.here);
        let Some(&(owner, _)) = link else {
            return Some(Code::Gone);
        };
        let mut tables = self.memory.tables.lock().unwrap();
        let may = tables.rooms[&self.here].owner_id == USER;
        let may = may || tables.standing(self.here, USER).has_rights;
        (owner != USER || !may).then_some(Code::NotTheirs)
    }

    /// What they are told when they ask for something.
    fn ask(&mut self, id: ItemId, wish: &LinkWish) -> Vec<String> {
        let here = self.here;
        if let Some(why) = self.refusal(id) {
            let what = Operation::of(wish);
            let refused = what.map(|what| link::refused(here, id, what, why));
            return refused.into_iter().map(in_hex).collect();
        }
        if *wish == LinkWish::Show {
            self.open = Some((here, id));
        }
        let by = Wisher {
            user: USER,
            room: here,
            link: id,
            most: 50,
        };
        let answer = link::grant(&self.memory, by, wish).answer;
        let gone = match answer {
            Answer::Done { dissolved, .. } => dissolved,
            _ => None,
        };
        let open = self.open.filter(|&(_, open)| open != id);
        let told = gone.zip(open);
        let told = told.map(|(network, (at, open))| link::dissolved(at, open, network));
        let answer = link::answered(here, id, &answer);
        std::iter::once(answer).chain(told).map(in_hex).collect()
    }
}

/// A packet the way the recording writes it down.
fn in_hex(packet: Result<Packet, WriteError>) -> String {
    let packet = packet.unwrap();
    let mut hex = format!("{} ", packet.header().get());
    // The length and the header come before what is in it.
    for byte in &packet.frame()[6..] {
        write!(hex, "{byte:02x}").unwrap();
    }
    hex
}

#[test]
fn the_window_is_told_the_same_whatever_somebody_asks() {
    let mut window = Window::default();
    let mut questions = 0;
    let mut lines = GOLDEN
        .lines()
        .filter(|line| !line.starts_with('#'))
        .peekable();
    while let Some(line) = lines.next() {
        let (what, rest) = line.split_once(' ').unwrap();
        if what != ">" {
            window.arrange(what, rest);
            continue;
        }
        questions += 1;
        let (id, wish) = asked(rest);
        let mut answers = Vec::new();
        while let Some(answer) = lines.next_if(|line| line.starts_with('*')) {
            answers.push(&answer[2..]);
        }
        assert_eq!(window.ask(id, &wish), answers, "to {line}");
    }
    assert!(questions > 300, "only {questions} questions");
}

const PICKED_UP: u16 = 2703;
const STATES: u16 = 1453;
const SHOWN: u16 = 3405;
const DONE: u16 = 3961;
const DISSOLVED: u16 = 999;

/// The Links there are: one in room 1, and one of the same user in room 3, which belongs to user 7.
const HERE: i32 = 20;
const THERE: i32 = 30;

/// The network both are on.
const NETWORK: i32 = 5;

/// Whoever says "hi" in room 1 has a message go through the Link there. Everybody in room 3 is told what comes out of
/// the one in that.
pub(crate) fn linked(tables: &mut Tables) {
    rooms(tables);
    let mut other = sample::room(3);
    other.owner_id = 7;
    tables.rooms.insert(3, other);
    tables.standing(3, 1).has_rights = true;

    let behaviours = [
        "wf_link",
        "wf_trg_says_something",
        "wf_act_send_message",
        "wf_trg_receive_message",
        "wf_act_show_message",
        "wf_slc_users_area",
    ];
    for (id, behaviour) in (1..).zip(behaviours) {
        let mut article = sample::article(id);
        article.definition = Arc::new(Definition {
            kind: Kind::named(behaviour),
            height: 0.5,
            states: 2,
            ..(*article.definition).clone()
        });
        tables.catalogue.push(article);
    }
    let mut lay = |id: i32, article: i32, room: i32, x: i32, setup: &str| {
        let mut item = sample::stored(id, 1);
        item.article = article;
        item.place.room = room;
        (item.place.x, item.place.y) = (x, 2);
        item.place.z = f64::from(id % 10) * 0.5;
        setup.clone_into(&mut item.setup);
        tables.furniture.insert(id, item);
    };
    lay(HERE, 1, 1, 1, "");
    lay(21, 2, 1, 2, r#"{"key":"hi"}"#);
    let sends =
        r#"{"itemIds":[20],"endpointSource":100,"source":1,"message":"$(trigger_text) there"}"#;
    lay(22, 3, 1, 2, sends);
    lay(THERE, 1, 3, 1, "");
    lay(31, 4, 3, 2, r#"{"itemIds":[30]}"#);
    let tells = r#"{"message":"heard: $(trigger_text)","userSource":200}"#;
    lay(32, 5, 3, 2, tells);
    lay(33, 6, 3, 2, r#"{"rootX":0,"rootY":0,"width":9,"height":9}"#);

    let link = |link, room| Endpoint {
        link: ItemId::new(link),
        network: Some(NETWORK),
        room,
        hears_itself: false,
        is_trusted: true,
    };
    let networks = Networks {
        all: vec![Network {
            id: NETWORK,
            name: "home".to_owned(),
        }],
        links: vec![link(HERE, 1), link(THERE, 3)],
    };
    tables.networks.insert(1, networks);
    tables.last_network = NETWORK;
}

/// Says the word, and gives back whether the Link in room 1 has lit up by the time the line is heard.
pub(crate) async fn lights_up(client: &mut Client) -> bool {
    talk(client, "hi").await;
    let before = client.all_before(TALK).await;
    let mut states = before.iter().filter(|(header, _)| *header == STATES);
    states.any(|(_, body)| {
        let mut body = PacketReader::new(body);
        let pieces = body.read_i32().unwrap();
        (0..pieces).any(|_| {
            let id = body.read_i32().unwrap();
            assert_eq!(body.read_i32().unwrap(), 0);
            body.read_string().unwrap();
            id == HERE
        })
    })
}

/// The Link lights up no more, once word has gone round of what has just been done.
async fn goes_out(client: &mut Client) {
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!lights_up(client).await, "something still hears it");
}

/// Somebody wants something with a Link, once it is long enough after the last.
async fn wish(client: &mut Client, header: u16, link: i32, texts: &[&str]) {
    tokio::time::sleep(Duration::from_millis(210)).await;
    client
        .say(header, |body| {
            body.write_i32(link);
            for text in texts {
                body.write_string(text).unwrap();
            }
            if header == 385 {
                body.write_bool(false);
            }
        })
        .await;
}

/// What has become of a wish: which it was, and why not if it was refused.
async fn outcome(client: &mut Client) -> (i32, i32) {
    let done = client.until(DONE).await;
    let mut body = PacketReader::new(&done);
    let [_room, _link, what, why] = [(); 4].map(|()| body.read_i32().unwrap());
    (what, why)
}

#[tokio::test]
async fn what_goes_through_a_link_comes_out_in_another_room() {
    let world = World::with(linked).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    // Nobody is in the other room yet, so that it is not open.
    lights_up(&mut one).await;

    let mut seven = world.log_in(7).await;
    seven.go_to(3).await;
    assert!(lights_up(&mut one).await);
    assert_eq!(line(&mut seven, WHISPER).await.0, "heard: hi there");
}

#[tokio::test]
async fn nothing_comes_out_of_a_link_that_has_been_taken_away() {
    let world = World::with(linked).await;
    let mut one = world.log_in(1).await;
    one.go_to(3).await;
    let mut other = world.log_in(12).await;
    other.go_to(1).await;
    assert!(lights_up(&mut other).await);

    one.say(3456, |body| {
        body.write_i32(10);
        body.write_i32(THERE);
    })
    .await;
    one.until(PICKED_UP).await;
    goes_out(&mut other).await;
}

#[tokio::test]
async fn nothing_comes_out_of_a_link_whose_rent_has_run_out() {
    let world = World::with(|tables| {
        linked(tables);
        let link = tables.furniture.get_mut(&THERE).unwrap();
        link.rented_until = Some(now() + 1);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(3).await;
    let mut other = world.log_in(12).await;
    other.go_to(1).await;
    assert!(lights_up(&mut other).await);
    // It is looked every half a minute.
    tokio::time::sleep(Duration::from_secs(31)).await;
    goes_out(&mut other).await;
}

#[tokio::test]
async fn nothing_comes_out_where_the_owner_of_a_link_has_no_rights_any_more() {
    let world = World::with(linked).await;
    let mut seven = world.log_in(7).await;
    seven.go_to(3).await;
    let mut other = world.log_in(12).await;
    other.go_to(1).await;
    assert!(lights_up(&mut other).await);
    assert_eq!(line(&mut seven, WHISPER).await.0, "heard: hi there");

    seven
        .say(2064, |body| {
            body.write_i32(1);
            body.write_i32(1);
        })
        .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    seven.so_far().await;
    // Whoever sends it is none the wiser.
    assert!(lights_up(&mut other).await);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!seven.so_far().await.contains(&WHISPER));
}

#[tokio::test]
async fn an_owner_sees_to_their_networks_in_the_window() {
    let world = World::with(linked).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    wish(&mut one, 3208, HERE, &[]).await;
    let shown = one.until(SHOWN).await;
    let mut body = PacketReader::new(&shown);
    assert_eq!([(); 2].map(|()| body.read_i32().unwrap()), [1, HERE]);
    assert_eq!(body.read_string().unwrap(), "5");

    // It is taken off the network, so that nothing hears it, and is put on it again.
    wish(&mut one, 385, HERE, &["0"]).await;
    assert_eq!(outcome(&mut one).await, (1, 0));
    goes_out(&mut one).await;
    wish(&mut one, 385, HERE, &["5"]).await;
    assert_eq!(outcome(&mut one).await, (1, 0));
    assert!(lights_up(&mut one).await);

    // A new one has a number of its own, and only one can have a name.
    wish(&mut one, 2192, HERE, &["Home"]).await;
    assert_eq!(outcome(&mut one).await, (2, 4));
    wish(&mut one, 2192, HERE, &["work"]).await;
    assert_eq!(outcome(&mut one).await, (2, 0));
    assert_eq!(world.change(|tables| tables.networks[&1].all.len()), 2);
}

#[tokio::test]
async fn whoever_has_a_window_open_hears_that_a_network_is_gone() {
    let world = World::with(|tables| {
        linked(tables);
        let mut second = tables.furniture[&HERE].clone();
        second.id = 29;
        second.place.x = 3;
        tables.furniture.insert(29, second);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    wish(&mut one, 3208, HERE, &[]).await;
    one.until(SHOWN).await;
    wish(&mut one, 2731, 29, &["5"]).await;
    assert_eq!(outcome(&mut one).await.1, 0);
    let gone = one.until(DISSOLVED).await;
    let mut body = PacketReader::new(&gone);
    assert_eq!([(); 2].map(|()| body.read_i32().unwrap()), [1, HERE]);
    assert_eq!(body.read_string().unwrap(), "5");
    assert!(!lights_up(&mut one).await);

    // The window that has it done away with hears of it in the answer.
    wish(&mut one, 2192, HERE, &["another"]).await;
    outcome(&mut one).await;
    wish(&mut one, 2731, HERE, &["6"]).await;
    assert_eq!(outcome(&mut one).await.1, 0);
    assert!(!one.so_far().await.contains(&DISSOLVED));
}

#[tokio::test]
async fn nobody_sees_to_the_link_of_somebody_else() {
    let world = World::with(linked).await;
    let mut seven = world.log_in(7).await;
    seven.go_to(3).await;
    wish(&mut seven, 3208, THERE, &[]).await;
    assert!(!seven.so_far().await.contains(&SHOWN));
    wish(&mut seven, 385, THERE, &["0"]).await;
    let (what, why) = outcome(&mut seven).await;
    assert_eq!((what, why), (1, 1));
    wish(&mut seven, 385, HERE, &["0"]).await;
    let (_, why) = outcome(&mut seven).await;
    assert_ne!(why, 0, "it is in another room");
}
