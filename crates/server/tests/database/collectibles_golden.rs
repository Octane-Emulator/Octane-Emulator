//! Collectibles in the same database and after the same things, held to what the emulator's own classes made of them.

use std::fmt::Write as _;

use polaris_game::ItemId;
use polaris_protocol::Packet;
use polaris_server::collectible::packet::{self, Passing};
use polaris_server::collectible::{Collector, Way, draw, gender, is_code, token_id};
use polaris_server::furniture::Catalogue;
use polaris_server::sample;
use polaris_server::store::Store as _;

use super::Fixture;

/// What the emulator was asked for as far as a score goes.
const STEP: i32 = 10;

fn hex(packet: &Packet) -> String {
    packet.frame().iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

fn number(text: &str) -> i32 {
    text.parse().unwrap()
}

fn or_none(list: &[String]) -> String {
    if list.is_empty() {
        "-".to_owned()
    } else {
        list.join(",")
    }
}

/// Somebody does something, and gets this for it.
fn done(hotel: &Fixture, line: &[&str], things: &mut i32) -> Option<String> {
    let deeds = [
        "given", "set", "levels", "box", "relic", "stamps", "passed", "wear",
    ];
    if !deeds.contains(&line[0]) {
        return None;
    }
    let (user, now) = (number(line[1]), line[2].parse().unwrap());
    // What somebody gives up for it has to be there.
    let mut has = |article: &str, room: i32| {
        *things += 1;
        let item = format!("{things}, {user}, {room}, {article}, ''");
        hotel.run(&format!(
            "INSERT INTO items (id, user_id, room_id, item_id, extra_data) VALUES ({item})"
        ));
        (*things, number(article))
    };
    let way = match line {
        ["given", _, _, code, _] => Way::Given((*code).to_owned()),
        ["set", _, _, set, is_bonus, _] => Way::Set((*set).to_owned(), *is_bonus == "1"),
        ["levels", _, _, step, _] => {
            let score = hotel.store.collector(user).unwrap().score();
            hotel.store.raise_score(user, score).unwrap();
            Way::Levels(number(step))
        }
        ["box", _, _, article, _] => {
            let (item, article) = has(article, 5);
            Way::Box(item, article)
        }
        ["relic", _, _, article, _] => {
            let (item, article) = has(article, 0);
            Way::Relic(item, article)
        }
        ["stamps", _, _, amount, _] => {
            let bought = hotel.store.buy_stamps(user, number(amount), None).unwrap();
            return Some(bought.unwrap().1.to_string());
        }
        ["passed", _, _, to, _] => {
            let to = (user, number(to));
            let handover = hotel.store.pass_collectibles_on(to, None).unwrap().unwrap();
            let tokens = handover.tokens.iter();
            let tokens = tokens.map(|one| format!("{}:{}:{}", one.id, one.product, one.serial));
            return Some(or_none(&tokens.collect::<Vec<_>>()));
        }
        ["wear", _, _, token, look, of, _] => {
            let look = (*look, gender(of));
            let token = token.parse().unwrap();
            let outfit = hotel.store.put_on(user, token, look, now).unwrap();
            return Some(outfit.map_or_else(|| "-".to_owned(), |outfit| outfit.figure));
        }
        _ => return None,
    };
    let gains = hotel.store.collect(user, &way, false, now).unwrap();
    let tokens = gains.into_iter().flat_map(|gains| gains.tokens);
    let tokens = tokens.map(|one| format!("{}:{}:{}", one.id, one.product, one.serial));
    Some(or_none(&tokens.collect::<Vec<_>>()))
}

/// What somebody is told of what they have.
fn told(hotel: &Fixture, line: &[&str], catalogue: &Catalogue) -> Option<String> {
    let [what, user, now, ..] = line else {
        return None;
    };
    let is_told = [
        "standing",
        "sets",
        "rewards",
        "shop",
        "inventory",
        "changed",
        "relics",
        "offers",
        "outfits",
        "outfit",
        "worn",
        "parts",
        "opened",
    ];
    if !is_told.contains(what) {
        return None;
    }
    let (user, now): (i32, i64) = (number(user), now.parse().unwrap());
    let mut all: Collector = hotel.store.collector(user).unwrap();
    all.highest = hotel.store.raise_score(user, all.score()).unwrap();
    let outfit = |look: &str| {
        let outfit = hotel.store.outfit(user).unwrap();
        outfit.filter(|outfit| outfit.is_worn(look))
    };
    let packet = match line {
        ["standing", ..] => packet::standing(all.standing(STEP)),
        ["sets", ..] => packet::sets(&all.progress(now), catalogue),
        ["rewards", ..] => packet::rewards(user, &all, &all.open_rewards(STEP, now), catalogue),
        ["shop", ..] => packet::shop(&all.products, catalogue),
        ["inventory", ..] => packet::inventory(&all, catalogue),
        ["changed", _, _, half, _] => {
            let (new, gone) = all.tokens.split_at(half.parse().unwrap());
            packet::inventory_changed(new, gone, &all, catalogue)
        }
        ["relics", ..] => packet::relics(&hotel.store.relics().unwrap(), catalogue),
        ["offers", ..] => packet::stamp_offers(&hotel.store.stamp_offers().unwrap()),
        ["outfits", ..] => packet::outfits(&hotel.store.outfits(user).unwrap()),
        ["outfit", _, _, look, _] => match outfit(look) {
            Some(outfit) => packet::outfit(&outfit),
            None => return Some("-".to_owned()),
        },
        ["worn", _, _, look, _] => {
            let outfit = outfit(look).map(|outfit| outfit.token);
            packet::worn(4, (look, outfit), &all, catalogue)
        }
        ["parts", ..] => {
            let mut parts = all.parts();
            parts.sort_unstable();
            return Some(or_none(
                &parts.iter().map(ToString::to_string).collect::<Vec<_>>(),
            ));
        }
        ["opened", _, _, code, _] => {
            let product = all.product(code).unwrap();
            packet::box_opened(now % 2 == 1, user, product, catalogue)
        }
        _ => return None,
    };
    Some(hex(&packet.unwrap()))
}

/// What does not depend on what there is.
fn single(line: &[&str]) -> String {
    let packet = match line {
        ["draw", weights, roll, _] => {
            let lots = weights.split(',').enumerate();
            let lots: Vec<_> = lots
                .map(|(n, one)| (format!("p{n}"), number(one)))
                .collect();
            let drawn = draw(&lots, &mut |below| number(roll) % below);
            return drawn.map_or_else(|| "-".to_owned(), |lot| lot.0.clone());
        }
        ["emeralds", name, _] => {
            let mut definition = (*sample::article(1).definition).clone();
            (*name).clone_into(&mut definition.name);
            return definition.emeralds().to_string();
        }
        ["token", id, _] => {
            return token_id(id).map_or_else(|| "-".to_owned(), |id| id.to_string());
        }
        ["code", code, _] => return i32::from(is_code(code)).to_string(),
        ["bought", is, _] => packet::bought(*is == "1"),
        ["claimed", is, _] => packet::rewards_claimed(*is == "1"),
        ["box_answer", is, _] => packet::box_answer(*is == "1"),
        ["minted", is, _] => packet::minted(*is == "1"),
        ["may_mint", is, _] => packet::may_mint(*is == "1"),
        ["not_redeemed", is, _] => packet::not_redeemed(ItemId::new(700), *is == "1"),
        ["set_claimed", bonus, is, _] => {
            let wallet = if *bonus == "1" { "hotel-7" } else { "" };
            packet::set_claimed(*bonus == "1", "one", wallet, *is == "1")
        }
        ["passing", how, _] => packet::passed_on(match *how {
            "0" => Passing::Done,
            "1" => Passing::Nothing,
            "2" => Passing::Nobody,
            "3" => Passing::TooPoor,
            "4" => Passing::ToThemselves,
            _ => Passing::Failed,
        }),
        ["emerald_count", amount, _] => packet::emeralds(number(amount)),
        ["silver", amount, _] => packet::silver(number(amount)),
        ["fee", amount, _] => packet::fee(number(amount)),
        ["stamp_count", amount, _] => packet::stamps(number(amount)),
        ["wallets", user, _] => packet::wallets(number(user)),
        _ => panic!("{line:?}"),
    };
    hex(&packet.unwrap())
}

#[test]
#[ignore = "collect.txt is made, and is still to be put into tests/golden by hand"]
fn collectibles_come_and_go_as_in_the_emulator() {
    let Some(hotel) = Fixture::new() else { return };
    let path = std::env::var("POLARIS_COLLECT_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/collect.txt").to_owned()
    });
    let golden = std::fs::read_to_string(path).unwrap();
    let (mut catalogue, mut things, mut count) = (Catalogue::default(), 1000, 0);
    let mut last = "";
    for text in golden.lines().filter(|line| !line.starts_with('#')) {
        let line: Vec<&str> = text.split('\t').collect();
        match line[..] {
            ["hotel"] => {
                let articles = hotel.store.catalogue().unwrap();
                catalogue = articles.into_iter().collect();
                continue;
            }
            ["sql", sql] => {
                hotel.run(sql);
                continue;
            }
            _ => {}
        }
        let answer = done(&hotel, &line, &mut things).inspect(|_| last = text);
        let answer = answer.or_else(|| told(&hotel, &line, &catalogue));
        let answer = answer.unwrap_or_else(|| single(&line));
        assert_eq!(answer, *line.last().unwrap(), "{text}\nafter {last}");
        count += 1;
    }
    assert_eq!(count, 3553);
}
