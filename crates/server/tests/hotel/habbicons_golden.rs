//! What people do with habbicons over a connection, beside what the emulator's own classes told them.
//!
//! `tests/golden/habbicons.txt` is of hotels with a few habbicons in random collections, each of which begins with these lines:
//!
//! - `scene`: its number;
//! - `collection`: its number, the habbicon there is for the rest of it, and what it costs: credits, something else, and what
//!   that is. It is called `set` and its number;
//! - `habbicon`: its number, its collection, what it costs, whether anybody can get it and whether everybody has it. It is
//!   called `icon_` and its number;
//! - `has`: how somebody stands with a habbicon, whether they have not looked at it, and its place among those they have used;
//! - `money`: their credits, their diamonds, and whether there is a lock on their account.
//!
//! After that they do one thing after the other:
//!
//! - `> login`: they come in;
//! - `>` and a header with what is sent along;
//! - `> offer`: they buy a habbicon in the ordinary shop, for so many credits and diamonds, so many of it;
//! - `> prize`: they get a prize that says it is this habbicon;
//! - `> give`: a website gives somebody a habbicon, where `2` is them. The number and the text it is answered with follow;
//! - `> send`: they send a habbicon to somebody, where `3` is their friend and `9` is not, with something else that says more;
//! - `> use`: they use one. `< use` says whether they could.
//!
//! What they are told of it is after `<`, with its header. Of a login only what is about habbicons is there. `=` is what is
//! written down of them then: how they stand with which habbicon and whether that is new, those they have used, the first one
//! first, and what they have left of both currencies.

use std::fmt::Write as _;
use std::time::Duration;

use polaris_protocol::PacketWriter;
use polaris_server::habbicon::{Collection, Found, Icon, Price, Standing, packet};
use polaris_server::purse::{Currency, Purse};
use polaris_server::shop::{Assortment, StoredOffer, StoredPage};
use polaris_server::track::{Prize, Track};
use serde_json::json;

use crate::buying::{buy, quick};
use crate::friends::{nothing, people};
use crate::memory::Tables;
use crate::people::with;
use crate::tasks::reward;
use crate::world::{Client, World};

const GOLDEN: &str = include_str!("../golden/habbicons.txt");

/// What is written down of what they are told.
const HEARD: [u16; 12] = [
    9465, 9466, 9467, 9463, 2103, 1404, 3770, 3475, 2018, 869, 4903, 3914,
];
const FURTHER: u16 = 9451;
const ME: i32 = 1;
const FRIEND: i32 = 3;
/// The offer that the emulator was asked for each time. Here each has a number of its own from the next on.
const OFFER: i32 = 21;

fn numbers(line: &str) -> Vec<i32> {
    let words = line.split(' ').skip(1);
    words.map(|word| word.parse().unwrap()).collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

/// Everything that is there before anybody comes in.
fn fill(tables: &mut Tables, scene: &[&str]) {
    people(&[(ME, &[FRIEND]), (FRIEND, &[ME])], nothing)(tables);
    tables.ranks_of = [(ME, 1), (FRIEND, 1)].into();
    let mut used = Vec::new();
    for line in scene {
        let numbers = |line| numbers(line);
        if line.starts_with("collection ") {
            let [id, reward, credits, points, currency] = numbers(line)[..] else {
                panic!("{line}");
            };
            tables.habbicons.collections.push(Collection {
                id,
                name: format!("set {id}"),
                reward,
                price: Price {
                    credits,
                    points,
                    currency,
                },
                is_complete: false,
                reward_standing: Standing::Unavailable,
                icons: Vec::new(),
            });
        } else if line.starts_with("habbicon ") {
            let [
                id,
                collection,
                credits,
                points,
                currency,
                available,
                everybodys,
            ] = numbers(line)[..]
            else {
                panic!("{line}");
            };
            tables.habbicons.icons.push(Found {
                icon: Icon {
                    id,
                    name: format!("icon_{id}"),
                    collection,
                    standing: Standing::Missing,
                    price: Price {
                        credits,
                        points,
                        currency,
                    },
                },
                kept: None,
                is_everybodys: everybodys == 1,
                is_available: available == 1,
                is_unseen: false,
            });
        } else if line.starts_with("has ") {
            let [id, state, is_new, place] = numbers(line)[..] else {
                panic!("{line}");
            };
            let standing = Standing::kept(state);
            tables
                .habbicons
                .had
                .insert((ME, id), (standing, is_new == 1));
            used.push((place, id));
        } else if line.starts_with("money ") {
            let [credits, points, locked] = numbers(line)[..] else {
                panic!("{line}");
            };
            tables.money = [((ME, -1), credits), ((ME, 5), points)].into();
            with(tables, ME, |account| {
                account.purse =
                    Purse::new([(Currency::CREDITS, credits), (Currency::new(5), points)]);
                account.is_safety_locked = locked == 1;
            });
        }
    }
    let sort = |one: &Found| (one.icon.collection, one.icon.id);
    tables.habbicons.icons.sort_by_key(sort);
    tables.habbicons.collections.sort_by_key(|set| set.id);
    used.sort_unstable();
    let used = used.into_iter().filter(|(place, _)| *place > 0);
    tables.habbicons.used = used.map(|(_, id)| (ME, id)).collect();
    stock(tables, scene);
}

/// The offers and the prizes that are asked for later.
fn stock(tables: &mut Tables, scene: &[&str]) {
    let offers = scene.iter().filter(|line| line.starts_with("> offer "));
    let offer = |(id, line): (i32, &&str)| {
        let [habbicon, credits, points, _, _] = numbers(&line[2..])[..] else {
            panic!("{line}");
        };
        StoredOffer {
            id,
            contents: "0".to_owned(),
            page: 1,
            name: format!("offer {OFFER}"),
            credits,
            points,
            currency: 5,
            amount: 1,
            is_cheaper_by_the_dozen: true,
            finds: 0,
            icon: habbicon,
            ..StoredOffer::default()
        }
    };
    tables.assortment = Assortment {
        pages: vec![StoredPage {
            id: 1,
            parent: -1,
            layout: "default_3x3".to_owned(),
            min_rank: 1,
            is_visible: true,
            is_enabled: true,
            ..StoredPage::default()
        }],
        offers: (OFFER + 1..).zip(offers).map(offer).collect(),
        ..Assortment::default()
    };
    let prizes = scene
        .iter()
        .filter_map(|line| line.strip_prefix("> prize "));
    let prize = |(id, extra): (usize, &str)| Prize {
        id: id.to_string(),
        reward: reward("habbicon", extra, 1),
        ..Prize::default()
    };
    tables.tracks.all = vec![Track {
        id: "icons".to_owned(),
        is_on: true,
        prizes: prizes.enumerate().map(prize).collect(),
        ..Track::default()
    }];
}

/// Those who play a scene, and how much of what there is to get they have had.
struct Player {
    world: World,
    client: Client,
    offers: i32,
    prizes: usize,
    has_sent: bool,
}

impl Player {
    async fn say(&mut self, header: u16, write: impl FnOnce(&mut PacketWriter)) {
        self.client.breathe().await;
        self.client.say(header, write).await;
    }

    /// Does what the line says, and looks whether it comes to the same.
    async fn act(&mut self, line: &str, told: &[&str]) {
        let words: Vec<&str> = line.split(' ').collect();
        let number = |at: usize| words[at].parse::<i32>().unwrap();
        match words[0] {
            "login" => self.client.offer(&format!("a-ticket-for-{ME}")).await,
            "offer" => {
                self.offers += 1;
                buy(&mut self.client, 1, OFFER + self.offers, "", number(4)).await;
            }
            "prize" => {
                let which = self.prizes.to_string();
                self.prizes += 1;
                self.say(1111, |body| {
                    body.write_string("icons").unwrap();
                    body.write_string(&which).unwrap();
                })
                .await;
            }
            "give" => {
                let user = if number(1) == 2 { ME } else { number(1) };
                let data = json!({"user_id": user, "habbicon_id": number(2)});
                let (status, answer) = self.world.order("givehabbicon", data).await;
                let theirs = words[4..].join(" ");
                let theirs = theirs.strip_prefix('-').unwrap_or(&theirs);
                assert_eq!((i32::from(status), &*answer), (number(3), theirs));
            }
            "send" => {
                if std::mem::replace(&mut self.has_sent, true) {
                    tokio::time::sleep(Duration::from_millis(800)).await;
                }
                let (to, extra) = (number(1), words[3].trim_start_matches('-'));
                self.say(4902, |body| {
                    for number in [0, to, 7, 4] {
                        body.write_i32(number);
                    }
                    body.write_string(words[2]).unwrap();
                    body.write_string(extra).unwrap();
                })
                .await;
            }
            "use" => return self.use_one(number(1), told),
            header => {
                self.say(header.parse().unwrap(), |body| {
                    words[1..]
                        .iter()
                        .for_each(|word| body.write_i32(word.parse().unwrap()));
                })
                .await;
            }
        }
        if ["2343", "3493"].contains(&words[0]) {
            // Nobody is told anything of that, and what comes next may come another way.
            self.client.so_far().await;
        }
        for theirs in told {
            assert_eq!(self.hears().await, self.as_here(theirs), "after {line}");
        }
        if words[0] == "prize" {
            let more = self.client.before(FURTHER).await;
            assert!(!more.iter().any(|header| HEARD.contains(header)), "{line}");
        }
    }

    /// Of the offers that somebody buys the emulator had only ever one.
    fn as_here(&self, theirs: &str) -> String {
        let of_theirs = format!("869 {OFFER:08x}");
        let rest = theirs.strip_prefix(&of_theirs);
        rest.map_or_else(
            || theirs.to_owned(),
            |rest| format!("869 {:08x}{rest}", OFFER + self.offers),
        )
    }

    /// The next thing they are told that is written down.
    async fn hears(&mut self) -> String {
        loop {
            let (header, body) = self.client.next().await.unwrap();
            // Of what is new only habbicons count.
            if HEARD.contains(&header) && (header != 2103 || body[4..8] == [0, 0, 0, 8]) {
                let body = if body.is_empty() {
                    "-".to_owned()
                } else {
                    hex(&body)
                };
                return format!("{header} {body}");
            }
        }
    }

    /// That takes a room and a second each time, so only what becomes of it is looked at.
    fn use_one(&self, id: i32, told: &[&str]) {
        let album = self.world.change(|tables| tables.use_habbicon(ME, id));
        assert_eq!(told[0], format!("use {}", album.is_some()));
        if let Some(album) = album {
            let packet = packet::own(&album).unwrap();
            assert_eq!(told[1], format!("9465 {}", hex(&packet.frame()[6..])));
        }
    }
}

/// What is written down of them, in the words of the recording.
fn kept(tables: &Tables) -> String {
    let had = tables.habbicons.had.iter();
    let had = had.filter(|((user, _), _)| *user == ME);
    let had = had
        .map(|((_, id), (state, is_new))| format!("{id}:{}:{}", *state as i32, u8::from(*is_new)));
    let had: Vec<String> = had.collect();
    let mut used: Vec<String> = Vec::new();
    for (_, id) in &tables.habbicons.used {
        let id = id.to_string();
        used.retain(|other| *other != id);
        used.push(id);
    }
    let or_none = |all: Vec<String>| {
        if all.is_empty() {
            "-".to_owned()
        } else {
            all.join(",")
        }
    };
    let (credits, points) = (tables.has(ME, -1), tables.has(ME, 5));
    format!("{} {} {credits} {points}", or_none(had), or_none(used))
}

async fn play(scene: Vec<&'static str>) -> usize {
    let mut house = quick();
    house.money.shown = vec!["0".to_owned(), "5".to_owned()];
    let world = World::open(house, |tables| fill(tables, &scene)).await;
    let client = world.connect().await;
    let mut player = Player {
        world,
        client,
        offers: 0,
        prizes: 0,
        has_sent: false,
    };
    let mut steps = 0;
    let begin = scene.iter().position(|line| line.starts_with('>')).unwrap();
    for act in scene[begin..].chunk_by(|_, next| !next.starts_with('>')) {
        let (done, rest) = act.split_first().unwrap();
        let told = rest.iter().filter_map(|line| line.strip_prefix("< "));
        let told: Vec<&str> = told.collect();
        player.act(&done[2..], &told).await;
        if let Some(left) = rest.iter().find_map(|line| line.strip_prefix("= ")) {
            player.world.keeps(kept, left.to_owned()).await;
        }
        steps += 1;
    }
    steps
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn habbicons_are_owned_the_way_the_emulator_has_it() {
    let lines: Vec<&str> = GOLDEN.lines().filter(|l| !l.starts_with('#')).collect();
    let scenes = lines.chunk_by(|_, next| !next.starts_with("scene "));
    let scenes: Vec<_> = scenes
        .map(|scene| tokio::spawn(play(scene.to_vec())))
        .collect();
    let mut steps = 0;
    for scene in scenes {
        steps += scene.await.unwrap();
    }
    assert!(steps > 500, "only {steps} steps");
}
