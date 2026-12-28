//! What contracts say, as a client's own window for them has it, and what people have to give.
//!
//! In `tests/golden/contracts.txt` a `ware` is a piece of furniture: its number, that of its picture, whether it hangs on walls,
//! whether it can be traded, its behaviour and what it is called. A `contract` has its number, its behaviour and its text. After
//! a `?` comes what the client is told is in there, if that fits in its window, after a `>` what it sends in, after a `*` what it
//! is told of that, and after a `=` the text from then on.
//!
//! A `deal` says how often somebody can have what there is: once, so many times, or as often as they like up to so many times.
//! What they can give for it follows, one `price` after the other, and what they get, which `returns`. After `open` it says whether
//! that is in place of something else, how many seconds they have, how it is laid out, what they read, and what they are shown.
//! Every `offer` is a piece that they put down: whether it is for a wall, its article, which poster it is, how many coins it is
//! worth, why it is not taken, if it is not, whether it is taken, how many times there is enough then, how many times they would
//! have it, and whether they can agree. Each `row` is a piece out of a chest, and `table` what they see if they get all of them.

use std::sync::Arc;
use std::time::Instant;

use polaris_game::furniture::chest::{Chest, Inside, Keeps, Seeds, Size, Sort, Spot, Term};
use polaris_game::furniture::wired::contract::{
    Bargain, Contract, Draft, Layout, Proposal, Repeats, Times, Wares, contents, drafted, edit,
};
use polaris_game::furniture::wired::{BoxKind, Extra, Setup};
use polaris_game::furniture::{Kind, Limited, Mount};
use polaris_game::{Arrangement, Definition, ItemId, VisitId};
use polaris_protocol::{Packet, PacketReader};
use polaris_server::chest::counter::{Counter, Offer};
use polaris_server::chest::{StoredChest, StoredPiece, keeps, packet};
use polaris_server::furniture::{Article, Catalogue, StoredItem};
use polaris_server::sample;
use polaris_server::wired::stored;

use crate::hex;

const GOLDEN: &str = include_str!("../golden/contracts.txt");

/// The article that stands for a chest, which is none of the wares.
const CHEST: i32 = 900;

/// A frame as the file has it, which is without its length.
fn frame(packet: &Packet) -> String {
    hex(packet)[8..].to_owned()
}

/// The same without the number of what it is.
fn body(packet: &Packet) -> String {
    frame(packet)[4..].to_owned()
}

fn lines(kind: &'static str) -> impl Iterator<Item = &'static str> {
    GOLDEN.lines().filter_map(move |line| {
        let (word, rest) = line.split_once(' ')?;
        (word == kind).then_some(rest)
    })
}

fn catalogue() -> Catalogue {
    let article = |id: i32, sprite: i32, mount, behaviour: &str, name: &str| {
        let plain = sample::article(id);
        Article {
            is_storable: keeps(behaviour, name),
            definition: Arc::new(Definition {
                sprite,
                mount,
                kind: Kind::of(behaviour, name, ""),
                name: name.to_owned(),
                ..Definition::clone(&plain.definition)
            }),
            ..plain
        }
    };
    let wares = lines("ware").map(|line| {
        let words: Vec<&str> = line.split(' ').collect();
        let [id, sprite] = [0, 1].map(|index: usize| words[index].parse().unwrap());
        let mount = if words[2] == "1" {
            Mount::Wall
        } else {
            Mount::Floor
        };
        Article {
            is_tradable: words[3] == "1",
            ..article(id, sprite, mount, words[4], words[5])
        }
    });
    let chest = "wf_storage_furni1";
    let chest = article(CHEST, 1, Mount::Floor, chest, chest);
    wares.chain([chest]).collect()
}

/// A contract, and the kind of box that it is.
struct Bench {
    id: ItemId,
    kind: BoxKind,
    contract: Contract,
    wares: Arc<Wares>,
}

fn read(kind: BoxKind, text: &str) -> Contract {
    let nothing = Arrangement::new(Vec::new(), Vec::new(), false);
    match stored::read(kind, text, &nothing) {
        Some(Setup::Extra(Extra::Contract(contract))) => *contract,
        other => panic!("this is no contract: {other:?}"),
    }
}

impl Bench {
    fn text(&self) -> String {
        let contract = Box::new(self.contract.clone());
        stored::write(&Setup::Extra(Extra::Contract(contract)))
    }

    /// Somebody sends something in, and is told what comes of it, if they are told anything.
    fn answer(&mut self, body_sent: &str) -> String {
        let bytes: Vec<u8> = (0..body_sent.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&body_sent[at..at + 2], 16).unwrap())
            .collect();
        let Ok(Some(draft)) = Draft::read(&mut PacketReader::new(&bytes)) else {
            return "-".to_owned();
        };
        let settled = draft.settle(&self.contract, &self.wares);
        let answer = drafted(self.id, settled.is_some()).unwrap();
        if let Some(settled) = settled {
            self.contract = settled;
        }
        body(&answer)
    }
}

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn a_contract_in_the_window_of_a_client_says_the_same() {
    let wares = catalogue().wares();
    let mut bench: Option<Bench> = None;
    let (mut shown, mut settled, mut answer) = (0, 0, String::new());
    for (number, line) in (1..).zip(GOLDEN.lines()) {
        let Some((word, rest)) = line.split_once(' ') else {
            continue;
        };
        if word == "contract" {
            let words: Vec<&str> = rest.splitn(3, ' ').collect();
            let kind = BoxKind::named(words[1]).unwrap();
            bench = Some(Bench {
                id: ItemId::new(words[0].parse().unwrap()),
                kind,
                contract: read(kind, words[2]),
                wares: Arc::clone(&wares),
            });
            continue;
        }
        let Some(bench) = &mut bench else {
            continue;
        };
        match word {
            "?" => {
                let draft = Draft::of(bench.id, &bench.contract, &wares);
                let ours = draft.map(|draft| body(&contents(&draft).unwrap()));
                assert_eq!(ours.as_deref().unwrap_or("-"), rest, "line {number}");
                shown += i32::from(rest != "-");
            }
            ">" => answer = bench.answer(rest),
            "*" => {
                assert_eq!(answer, rest, "line {number}");
                settled += i32::from(rest.ends_with("0000") && rest.contains("01"));
            }
            "=" => {
                let ours = bench.text();
                assert_eq!(json(&ours), json(rest), "line {number}");
                // What is written down is read again as it was.
                assert_eq!(read(bench.kind, &ours), bench.contract, "line {number}");
            }
            _ => {}
        }
    }
    assert!(shown > 100 && settled > 30, "{shown} {settled}");
}

/// So much of something, as `c5` for coins, or `s11~x2` and `i20~7x2` for furniture, which can be some poster.
fn term(text: &str, wares: &Wares) -> Term {
    let (kind, rest) = text.split_at(1);
    if kind == "c" {
        return Term::Coins(rest.parse().unwrap());
    }
    let (article, rest) = rest.split_once('~').unwrap();
    let (poster, amount) = rest.split_once('x').unwrap();
    let article = article.parse().unwrap();
    let sort = Sort {
        is_wall: kind == "i",
        article,
        sprite: wares.sprite(article),
        poster: poster.to_owned(),
    };
    Term::Furniture(sort, amount.parse().unwrap())
}

fn terms(text: &str, wares: &Wares) -> Vec<Term> {
    text.split_whitespace()
        .map(|word| term(word, wares))
        .collect()
}

fn proposal(bargain: Option<Bargain>, times: Times, words: (&str, &str), seconds: u32) -> Proposal {
    Proposal {
        contract: ItemId::new(600),
        chests: Vec::new(),
        bargain,
        times,
        text: words.0.to_owned(),
        layout: Layout::of(words.1).unwrap(),
        seconds: (seconds > 0).then_some(seconds),
    }
}

fn counter(proposal: Proposal) -> Counter {
    let who = (2, "Prova".to_owned());
    let visit = VisitId::new(1);
    Counter::dealing(who, (1, visit), Box::new(proposal), Instant::now())
}

/// Somebody puts something down. Says why it is not taken, and what there is on the counter then, as the file does.
fn offer(counter: &mut Counter, offer: Offer) -> [i32; 5] {
    let asked = counter.asked().unwrap();
    let tally = counter.tally(&asked);
    let refusal = match counter.takes(&offer, Some(&tally)) {
        Ok(()) => -1,
        Err(mistake) => mistake.number(),
    };
    if refusal == -1 {
        counter.put(offer);
    }
    let is_enough = counter.is_enough();
    [
        refusal,
        i32::from(refusal == -1),
        counter.times_shown(is_enough),
        counter.times(),
        is_enough.into(),
    ]
}

#[test]
fn people_have_to_give_the_same() {
    let catalogue = catalogue();
    let wares = catalogue.wares();
    let (mut bargain, mut times) = (Bargain::default(), Times::default());
    let mut table = None;
    let mut offers = 0;
    for (number, line) in (1..).zip(GOLDEN.lines()) {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let words: Vec<&str> = rest.split(' ').collect();
        match word {
            "deal" => {
                let [repeats, most] = [0, 1].map(|index: usize| words[index].parse().unwrap());
                times = Times::new(Repeats::of(repeats), most);
                bargain = Bargain::default();
            }
            "price" => bargain.prices.push(terms(rest, &wares)),
            "returns" => bargain.returns = terms(rest, &wares),
            "open" => {
                let said = words[3].replace('-', "");
                let seconds = words[1].parse().unwrap();
                let bargain = Some(bargain.clone());
                let counter = counter(proposal(bargain, times, (&said, words[2]), seconds));
                let ours = packet::opened(&counter, words[0] == "1");
                assert_eq!(frame(&ours.unwrap()), words[4], "line {number}");
                table = Some(counter);
            }
            "offer" => {
                let article: i32 = words[1].parse().unwrap();
                let stored = StoredItem {
                    article,
                    state: words[2].replace('-', ""),
                    ..sample::stored(offers + 1, 2)
                };
                let mut item = catalogue.items(vec![stored], 0).remove(0);
                if words[2] != "-" {
                    // In the file more than those are posters.
                    let mut definition = Definition::clone(&item.definition);
                    definition.name = "poster".to_owned();
                    item.definition = Arc::new(definition);
                }
                let coins = words[3].parse().unwrap();
                let article = catalogue.article(article).unwrap();
                let ours = offer(table.as_mut().unwrap(), Offer::new(item, article, coins));
                let mut theirs: Vec<i32> = words[4..].iter().map(|w| w.parse().unwrap()).collect();
                if times.repeats() == Repeats::Once {
                    // It only says then whether they can agree.
                    theirs[2] = theirs[4];
                }
                assert_eq!(ours, theirs[..], "line {number}");
                offers += 1;
            }
            _ => {}
        }
    }
    assert!(offers > 300, "{offers}");
}

#[test]
fn whoever_gives_what_they_like_and_whoever_edits_are_shown_the_same() {
    let donation = proposal(None, Times::default(), ("dona", "games"), 0);
    let ours = packet::opened(&counter(donation), false).unwrap();
    assert_eq!(frame(&ours), lines("donate").next().unwrap());
    let ours = edit(ItemId::new(600)).unwrap();
    assert_eq!(frame(&ours), lines("edit").next().unwrap());
}

#[test]
fn what_somebody_gets_out_of_chests_is_shown_the_same() {
    let catalogue = catalogue();
    let pieces = lines("row").map(|line| {
        let words: Vec<&str> = line.split(' ').collect();
        let numbers: Vec<i32> = words[..5]
            .iter()
            .map(|word| word.parse().unwrap())
            .collect();
        let limited = Limited {
            number: numbers[4],
            of: numbers[3],
        };
        let piece = StoredPiece {
            id: numbers[0],
            batch: 1,
            article: numbers[1],
            state: words[5].replace('-', ""),
            limited: (limited.of > 0).then_some(limited),
        };
        (piece, words[2] == "1")
    });
    let (pieces, piled): (Vec<StoredPiece>, Vec<bool>) = pieces.unzip();
    let stored = StoredItem {
        article: CHEST,
        chest: Some(StoredChest {
            furniture: pieces,
            ..StoredChest::default()
        }),
        ..sample::stored(5, 2)
    };
    let item = catalogue.items(vec![stored], 0).remove(0);
    let furniture = item.chest.unwrap();
    for (stowed, is_piled) in furniture.inside_mut().furniture.iter_mut().zip(piled) {
        stowed.is_stackable = is_piled;
    }
    let size = Size {
        keeps: Keeps::Coins,
        is_starter: false,
    };
    let inside = Inside {
        coins: 12,
        ..Inside::default()
    };
    let coins = Chest::new(ItemId::new(6), size, true, Seeds::default(), inside);
    let chests = vec![furniture, Arc::new(coins)];
    for chest in &chests {
        chest.inside_mut().stands = Some(Spot {
            room: 1,
            owner: 2,
            name: "Prova".into(),
        });
    }

    let returns = lines("row").map(|line| {
        let id: i32 = line.split(' ').next().unwrap().parse().unwrap();
        let held = chests[0].inside();
        let piece = held.furniture.iter().find(|piece| piece.id == id);
        Term::Furniture(piece.unwrap().sort(), 1)
    });
    let returns: Vec<Term> = returns.collect();
    let bargain = Bargain {
        prices: vec![vec![Term::Coins(5)]],
        returns: returns.into_iter().chain([Term::Coins(12)]).collect(),
    };
    let proposal = Proposal {
        chests,
        ..proposal(Some(bargain), Times::default(), ("", "generic"), 0)
    };
    let ours = packet::counter(&counter(proposal), &catalogue).unwrap();
    assert_eq!(frame(&ours), lines("table").next().unwrap());
}
