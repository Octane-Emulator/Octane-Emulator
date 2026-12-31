//! Buying what is in the shop.

use std::time::Duration;

use octane_game::room::pet::Species;
use octane_protocol::PacketReader;
use octane_server::House;
use octane_server::chat::{Bubble, Word};
use octane_server::furniture::{Article, Make, Sort};
use octane_server::music::Song;
use octane_server::pet::Breed;
use octane_server::purse::{Currency, Purse};
use octane_server::sample;
use octane_server::shop::{Assortment, Good, ShopCare, StoredEdition, StoredOffer, StoredPage};

use crate::achievements::count;
use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const SOLD_OUT: u16 = 377;
const MUTED: u16 = 826;
const BOUGHT: u16 = 869;
const DRAWN_LATER: u16 = 933;
const FAILED: u16 = 1404;
const NAME_CHECKED: u16 = 1503;
const NOTICE: u16 = 1992;
const PET_ADDED: u16 = 2101;
const PET_BOUGHT: u16 = 1111;
const NEW_THINGS: u16 = 2103;
const CHANGED: u16 = 2275;
const DRAWN: u16 = 2316;
const BADGE: u16 = 2493;
const BUBBLE: u16 = 2580;
const EFFECT: u16 = 2867;
const OUT_OF_DATE: u16 = 3151;
const RENEWED: u16 = 1866;
const BREEDS: u16 = 3331;
const CREDITS: u16 = 3475;
const UNAVAILABLE: u16 = 3770;
const ALERT: u16 = 3801;
const TOO_POOR: u16 = 3914;

fn called(id: i32, name: &str, sort: Sort, make: Make) -> Article {
    let article = sample::article(id);
    let mut definition = (*article.definition).clone();
    name.clone_into(&mut definition.name);
    Article {
        definition: definition.into(),
        sort,
        make,
        effect: 9,
        effect_on_women: 10,
        ..article
    }
}

fn offer(id: i32) -> StoredOffer {
    StoredOffer {
        id,
        contents: id.to_string(),
        page: 1,
        name: format!("offer {id}"),
        credits: 3,
        points: 2,
        currency: 5,
        amount: 1,
        is_cheaper_by_the_dozen: true,
        finds: id + 1000,
        ..StoredOffer::default()
    }
}

fn page(id: i32, layout: &str) -> StoredPage {
    StoredPage {
        id,
        parent: -1,
        layout: layout.to_owned(),
        min_rank: 1,
        is_visible: true,
        is_enabled: true,
        ..StoredPage::default()
    }
}

/// One of every sort of thing, each under the number of its offer. Of 9 there are two.
pub(crate) fn shop(tables: &mut Tables) {
    rooms(tables);
    let floor = |id, name, make| called(id, name, Sort::Floor, make);
    tables.catalogue = vec![
        floor(1, "chair", Make::Plain),
        floor(2, "trophy", Make::Engraved),
        floor(3, "door", Make::Pair),
        called(4, "ACH_1", Sort::Badge, Make::Plain),
        called(5, "avatar_effect", Sort::Effect, Make::Plain),
        called(6, "bot_bartender", Sort::Robot, Make::Plain),
        called(7, "a0 pet3", Sort::Pet, Make::Plain),
        floor(8, "guild_chair", Make::Guild),
        floor(9, "rare", Make::Plain),
    ];
    let mut offers: Vec<StoredOffer> = (1..=9).map(offer).collect();
    "permanent".clone_into(&mut offers[4].details);
    "name:Bob;motto:Hi;figure:hd-1-1;gender:f".clone_into(&mut offers[5].details);
    "bot_bartender".clone_into(&mut offers[5].name);
    offers[8].edition = 2;
    offers.push(StoredOffer {
        is_for_the_club: true,
        contents: "1".to_owned(),
        ..offer(10)
    });
    offers.push(StoredOffer {
        contents: "1".to_owned(),
        page: 2,
        ..offer(11)
    });
    offers.push(StoredOffer {
        // There is no such piece: it is only the bubble.
        contents: "99".to_owned(),
        ..offer(12)
    });
    tables.bubbles = vec![Bubble {
        number: 77,
        sold_by: 12,
        stirs_furniture: true,
        gives_way: true,
        permission: String::new(),
    }];
    tables.species = vec![Species {
        number: 3,
        ..Species::default()
    }];
    let breed = |number, is_for_the_club| Breed {
        species: 3,
        colours: (number, number),
        has_colours: (true, false),
        is_for_the_club,
    };
    tables.breeds = vec![breed(1, false), breed(2, true)];
    tables.assortment = Assortment {
        pages: vec![
            page(1, "default_3x3"),
            StoredPage {
                min_rank: 5,
                ..page(2, "default_3x3")
            },
            page(3, "recent_purchases"),
            page(4, "club_gift"),
        ],
        offers,
        editions: [(
            9,
            StoredEdition {
                total: 2,
                left: vec![1, 2],
            },
        )]
        .into(),
        ..Assortment::default()
    };
    for user in 1..=4 {
        for (currency, much) in [(-1, 100), (5, 50)] {
            tables.money.insert((user, currency), much);
        }
        with(tables, user, |account| {
            account.purse = Purse::new([(Currency::CREDITS, 100), (Currency::new(5), 50)]);
        });
    }
}

/// A hotel in which nobody has to wait before they buy more.
pub(crate) fn quick() -> House {
    House {
        shop: ShopCare {
            pause: 0,
            shuffles_editions: false,
            ..ShopCare::default()
        },
        ..World::house()
    }
}

pub(crate) async fn buy(client: &mut Client, page: i32, offer: i32, text: &str, amount: i32) {
    // The same is not heard twice within so long.
    tokio::time::sleep(Duration::from_millis(260)).await;
    client
        .say(3492, |body| {
            body.write_i32(page);
            body.write_i32(offer);
            body.write_string(text).unwrap();
            body.write_i32(amount);
        })
        .await;
}

fn first_state(world: &World) -> String {
    world.change(|tables| tables.furniture.values().next().unwrap().state.clone())
}

#[tokio::test]
async fn somebody_buys_a_chair() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    buy(&mut one, 1, 1, "", 1).await;
    assert_eq!(
        one.hear(5).await,
        [CREDITS, CHANGED, NEW_THINGS, BOUGHT, OUT_OF_DATE]
    );
    world.change(|tables| {
        assert_eq!((tables.has(1, -1), tables.has(1, 5)), (97, 48));
        assert_eq!(tables.furniture[&1].owner, 1);
    });
    // By the number it is looked up by, from no page. Six for the price of five.
    buy(&mut one, 1, 1001, "", 6).await;
    assert_eq!(number(&one.until(BOUGHT).await), 1);
    buy(&mut one, -1, 1, "", 1).await;
    one.until(BOUGHT).await;
    world.change(|tables| {
        assert_eq!((tables.has(1, -1), tables.furniture.len()), (79, 8));
    });
}

#[tokio::test]
async fn what_somebody_may_not_buy_they_are_told() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        with(tables, 1, |one| {
            one.purse = Purse::new([(Currency::CREDITS, 2), (Currency::new(5), 50)]);
        });
        with(tables, 2, |two| two.is_safety_locked = true);
    })
    .await;
    let mut one = world.log_in(1).await;
    for (page, offer, amount, header, why) in [
        // For others, not there, on no page of it, and made for a guild.
        (2, 11, 1, FAILED, 0),
        (9, 1, 1, FAILED, 0),
        (1, 11, 1, FAILED, 0),
        (4, 1, 1, FAILED, 0),
        (-1, 11, 1, FAILED, 0),
        (3, 1, 1, FAILED, 0),
        (1, 10, 1, UNAVAILABLE, 1),
        (1, 9, 5, TOO_POOR, 0),
    ] {
        buy(&mut one, page, offer, "", amount).await;
        let body = one.until(header).await;
        if header == TOO_POOR {
            assert_eq!(body, [1, 0, 0, 0, 0, 5]);
        } else {
            assert_eq!(number(&body), why, "{page} {offer}");
        }
    }
    let mut two = world.log_in(2).await;
    buy(&mut two, 1, 1, "", 1).await;
    two.until(ALERT).await;
    assert_eq!(number(&two.until(UNAVAILABLE).await), 2);
    let mut three = world.log_in(3).await;
    buy(&mut three, 1, 8, "", 1).await;
    assert_eq!(number(&three.until(FAILED).await), 0);
    world.change(|tables| assert_eq!(tables.orders, []));
}

#[tokio::test]
async fn furniture_of_a_group_is_for_who_is_in_it() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        with(tables, 1, |one| one.guilds = vec![3, 4]);
    })
    .await;
    let mut one = world.log_in(1).await;
    for text in ["", "5", "x"] {
        buy(&mut one, 1, 8, text, 1).await;
        assert_eq!(number(&one.until(FAILED).await), 0, "{text}");
    }
    buy(&mut one, 1, 8, "4", 1).await;
    one.until(BOUGHT).await;
    world.change(|tables| {
        let chair = tables.furniture.values().next().unwrap();
        assert_eq!(chair.crest.as_ref().unwrap().guild, 4);
        assert_eq!(chair.state, "");
    });
}

#[tokio::test]
async fn whoever_buys_a_forum_is_told_that_the_group_has_it() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        tables.catalogue[7] = called(8, "guild_forum", Sort::Floor, Make::Guild);
        with(tables, 1, |one| one.guilds = vec![4]);
    })
    .await;
    let mut one = world.log_in(1).await;
    buy(&mut one, 1, 8, "4", 1).await;
    let told = one.until(NOTICE).await;
    let mut told = PacketReader::new(&told);
    assert_eq!(told.read_string().unwrap(), "forums.delivered");
    assert_eq!(told.read_i32().unwrap(), 2);
    let mut words = Vec::new();
    for _ in 0..4 {
        words.push(told.read_string().unwrap().into_owned());
    }
    assert_eq!(words, ["GROUPID", "4", "GROUPNAME", "group 4"]);
}

#[tokio::test]
async fn somebody_has_to_wait_before_they_buy_more() {
    let house = House {
        shop: ShopCare {
            pause: 60,
            ..quick().shop
        },
        ..World::house()
    };
    let world = World::open(house, shop).await;
    let mut one = world.log_in(1).await;
    buy(&mut one, 1, 1, "", 1).await;
    one.until(BOUGHT).await;
    buy(&mut one, 1, 1, "", 1).await;
    assert_eq!(number(&one.until(FAILED).await), 0);
}

#[tokio::test]
async fn a_trophy_says_whose_it_is() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    buy(&mut one, 1, 2, "For\tnothing", 1).await;
    one.until(BOUGHT).await;
    let state = first_state(&world);
    let parts: Vec<&str> = state.split('\t').collect();
    let [name, date, text] = parts.as_slice() else {
        panic!("{state:?}");
    };
    assert_eq!((*name, *text), ("user-1", "Fornothing"));
    assert_eq!(date.split('-').count(), 3);
}

#[tokio::test]
async fn a_word_is_not_engraved_that_may_not_be_said_whoever_buys_it() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        with(tables, 1, |account| grant(account, "acc_chat_no_filter"));
        tables.words.push(Word {
            text: "darn".to_owned(),
            replacement: "bobba".to_owned(),
            mute_for: 30,
            ..Word::default()
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    buy(&mut one, 1, 2, "darn it", 1).await;
    // Whoever writes such a word is muted, wherever they write it.
    assert_eq!(number(&one.until(MUTED).await), 30);
    world.wait_for(|tables| !tables.furniture.is_empty()).await;
    let state = first_state(&world);
    assert_eq!(state.split('\t').next_back(), Some("bobba it"), "{state:?}");
}

#[tokio::test]
async fn doors_are_sold_two_at_a_time() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    buy(&mut one, 1, 3, "", 1).await;
    let body = one.until(NEW_THINGS).await;
    let mut body = PacketReader::new(&body);
    let numbers: Vec<i32> = (0..5).map(|_| body.read_i32().unwrap()).collect();
    assert_eq!(numbers, [1, 1, 2, 1, 2]);
}

#[tokio::test]
async fn a_badge_is_had_once() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    buy(&mut one, 1, 4, "", 1).await;
    one.until(BADGE).await;
    assert_eq!(text(&mut one, NOTICE).await, "received.badge");
    one.until(BOUGHT).await;
    buy(&mut one, 1, 4, "", 1).await;
    assert_eq!(number(&one.until(FAILED).await), 1);
    world.change(|tables| assert_eq!(tables.has(1, -1), 97));
}

#[tokio::test]
async fn an_effect_is_as_somebody_is_drawn() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    buy(&mut one, 1, 5, "", 1).await;
    let effect = one.until(EFFECT).await;
    assert_eq!(number(&effect), 9);
    // For good.
    assert_eq!(effect.last(), Some(&1));
}

#[tokio::test]
async fn bots_and_pets_are_bought_with_their_names() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        count(tables, &["PetLover"]);
    })
    .await;
    let mut one = world.log_in(1).await;
    buy(&mut one, 1, 6, "", 1).await;
    one.until(BOUGHT).await;
    for (text, header, why) in [
        ("Rex\n1", UNAVAILABLE, 0),
        ("R x\n1\nFFFFFF", UNAVAILABLE, 0),
        ("Rexy\n9\nFFFFFF", FAILED, 0),
        ("Rexy\n1\nblue", FAILED, 0),
        // For the club.
        ("Rexy\n2\nFFFFFF", FAILED, 0),
    ] {
        buy(&mut one, 1, 7, text, 1).await;
        assert_eq!(number(&one.until(header).await), why, "{text:?}");
    }
    buy(&mut one, 1, 7, "Rexy\n1\nFFFFFF", 1).await;
    one.until(PET_ADDED).await;
    assert_eq!(one.hear(1).await, [PET_BOUGHT]);
    one.until(BOUGHT).await;
    world.change(|tables| {
        let bot = &tables.orders[0].goods[0];
        let Good::Bot { kind, gender, .. } = bot else {
            panic!("{bot:?}");
        };
        assert_eq!((kind.as_str(), gender.as_str()), ("bartender", "F"));
        assert_eq!(tables.pets.values().next().unwrap().1.pet.name, "Rexy");
    });
    world
        .keeps(|tables| tables.achieved.of(1, "PetLover"), 1)
        .await;
}

#[tokio::test]
async fn nobody_has_more_bots_than_they_may() {
    let mut house = quick();
    house.bots.per_person = 0;
    house.pets.per_person = 0;
    let world = World::open(house, shop).await;
    let mut one = world.log_in(1).await;
    for offer in [6, 7] {
        buy(&mut one, 1, offer, "Rexy\n1\nFFFFFF", 1).await;
        one.until(ALERT).await;
        assert_eq!(number(&one.until(UNAVAILABLE).await), 2);
    }
}

#[tokio::test]
async fn there_is_an_end_to_an_edition() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    for _ in 0..2 {
        // However many are asked for, it is one.
        buy(&mut one, 1, 9, "", 5).await;
        one.until(BOUGHT).await;
    }
    buy(&mut one, 1, 9, "", 1).await;
    one.until(SOLD_OUT).await;
    let numbers = world.change(|tables| {
        let sold = tables.furniture.values();
        sold.map(|item| item.limited.unwrap().number)
            .collect::<Vec<_>>()
    });
    assert_eq!(numbers, [1, 2]);
}

#[tokio::test]
async fn a_copy_that_was_sold_while_the_shop_was_read_again_is_not_in_the_way() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        with(tables, 1, |one| grant(one, "cmd_update_catalogue"));
    })
    .await;
    let [mut one, _two] = together(&world).await;
    buy(&mut one, 1, 9, "", 1).await;
    one.until(BOUGHT).await;
    // What is read says still that nobody has the first one.
    talk(&mut one, ":update_catalogue").await;
    one.until(RENEWED).await;
    buy(&mut one, 1, 9, "", 1).await;
    one.until(BOUGHT).await;
    buy(&mut one, 1, 9, "", 1).await;
    one.until(SOLD_OUT).await;
    let numbers = world.change(|tables| {
        let sold = tables.orders.iter();
        sold.map(|order| order.edition.unwrap().number)
            .collect::<Vec<_>>()
    });
    assert_eq!(numbers, [1, 2]);
}

#[tokio::test]
async fn nobody_pays_for_nothing() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        // The bubble is not sold by this one any more, and an effect that is only for women is nothing for a man.
        tables.bubbles.clear();
        tables.catalogue[4].effect = 0;
    })
    .await;
    let mut one = world.log_in(1).await;
    for offer in [12, 5] {
        buy(&mut one, 1, offer, "", 1).await;
        assert_eq!(number(&one.until(FAILED).await), 0);
    }
    world.change(|tables| {
        assert_eq!(tables.orders, []);
        assert_eq!(tables.has(1, -1), 100);
    });
}

#[tokio::test]
async fn whatever_is_had_once_is_paid_for_once() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    // A badge, an effect for good and a bubble.
    for offer in [4, 5, 12] {
        buy(&mut one, 1, offer, "", 6).await;
        one.until(BOUGHT).await;
    }
    world.change(|tables| {
        let amounts: Vec<i32> = tables.orders.iter().map(|order| order.amount).collect();
        assert_eq!(amounts, [1, 1, 1]);
        assert_eq!(tables.has(1, -1), 91);
    });
}

#[tokio::test]
async fn nobody_buys_more_pets_at_once_than_they_may_have() {
    let mut house = quick();
    house.pets.per_person = 2;
    let world = World::open(house, shop).await;
    let mut one = world.log_in(1).await;
    let rexy = "Rexy\n1\nFFFFFF";
    buy(&mut one, 1, 7, rexy, 3).await;
    one.until(ALERT).await;
    assert_eq!(number(&one.until(UNAVAILABLE).await), 2);
    buy(&mut one, 1, 7, rexy, 2).await;
    one.until(BOUGHT).await;
    world.change(|tables| assert_eq!(tables.pets.len(), 2));
}

#[tokio::test]
async fn lots_are_drawn_for_what_many_want() {
    let mut house = quick();
    house.shop.draws_after = Some(1);
    let world = World::open(house, |tables| {
        shop(tables);
        tables.assortment.editions.get_mut(&9).unwrap().left = vec![2];
    })
    .await;
    let mut people = together(&world).await;
    for client in &mut people {
        buy(client, 1, 9, "", 1).await;
        assert_eq!(text(client, DRAWN_LATER).await, "rare");
    }
    let mut results = Vec::new();
    for client in &mut people {
        results.push(client.until(DRAWN).await.last().copied());
    }
    results.sort_unstable();
    assert_eq!(results, [Some(0), Some(1)]);
    world.change(|tables| assert_eq!(tables.orders.len(), 1));
}

#[tokio::test]
async fn a_bubble_can_be_worn_once_it_is_bought() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    buy(&mut one, 1, 12, "", 1).await;
    one.until(BOUGHT).await;
    assert_eq!(one.until(BUBBLE).await, [1, 0, 0, 0, 77]);
}

#[tokio::test]
async fn what_somebody_had_before_they_can_have_again() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        tables.bought.insert(1, vec![1, 11]);
    })
    .await;
    let mut one = world.log_in(1).await;
    buy(&mut one, 3, 1, "", 1).await;
    one.until(BOUGHT).await;
    // Not any more, for its page is for others.
    buy(&mut one, 3, 11, "", 1).await;
    assert_eq!(number(&one.until(FAILED).await), 0);
}

#[tokio::test]
async fn somebody_asks_about_a_pet_before_they_buy_it() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    for pet in ["a0 pet99", "a0 pet3x", "a0 pet3"] {
        one.say(1756, |body| body.write_string(pet).unwrap()).await;
        tokio::time::sleep(Duration::from_millis(510)).await;
    }
    let body = one.until(BREEDS).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_string().unwrap(), "a0 pet3");
    assert_eq!(body.read_i32().unwrap(), 2);

    for (name, code, detail) in [
        ("Rexy", 0, "Rexy"),
        ("Rexyyyyyyyyyyyyyyyyy", 1, "15"),
        ("Re", 2, "3"),
        ("R!e x!", 3, "! "),
    ] {
        one.say(2109, |body| {
            body.write_string(name).unwrap();
            body.write_i32(0);
        })
        .await;
        let body = one.until(NAME_CHECKED).await;
        let mut body = PacketReader::new(&body);
        assert_eq!(body.read_i32().unwrap(), code);
        assert_eq!(body.read_string().unwrap(), detail);
    }
}

#[tokio::test]
async fn a_disc_has_the_song_on_it_that_the_offer_names() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        count(tables, &["MusicCollector"]);
        tables.catalogue[0].make = Make::Disc;
        tables.assortment.offers[0].details = "tune".to_owned();
        tables.songs = vec![Song {
            id: 7,
            code: "tune".to_owned(),
            name: "A tune".to_owned(),
            author: "Ada".to_owned(),
            notes: String::new(),
            lasts: 90,
        }];
    })
    .await;
    let mut one = world.log_in(1).await;
    buy(&mut one, 1, 1, "", 1).await;
    one.until(BOUGHT).await;
    let state = first_state(&world);
    let lines: Vec<&str> = state.split('\n').collect();
    let [name, day, month, year, rest @ ..] = lines.as_slice() else {
        panic!("{state:?}")
    };
    assert_eq!((*name, rest), ("user-1", &["90", "A tune", "7"][..]));
    let numbers = [day, month, year].map(|number| number.parse::<i32>().unwrap());
    assert!(numbers[0] <= 31 && numbers[1] <= 12 && numbers[2] > 2000);

    world.change(|tables| assert_eq!(tables.has(1, -1), 97));
    let discs = |tables: &Tables| tables.achieved.of(1, "MusicCollector");
    world.keeps(discs, 1).await;
}

#[tokio::test]
async fn clothing_can_go_straight_into_a_wardrobe() {
    let mut house = quick();
    house.shop.unlocks_clothing = true;
    let world = World::open(house, |tables| {
        shop(tables);
        tables.clothing = vec![octane_server::clothing::Cloth {
            id: 4,
            name: "chair".to_owned(),
            sets: vec![81],
        }];
    })
    .await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    buy(&mut one, 1, 1, "", 2).await;
    let told = one.hear(7).await;
    assert_eq!(told[2..4], [1450, NOTICE], "{told:?}");
    world
        .keeps(|tables| tables.redeemed.clone(), vec![(1, 4)])
        .await;
    world.keeps(|tables| tables.furniture.len(), 1).await;
    // They have it by now, so another one is furniture.
    buy(&mut one, 1, 1, "", 1).await;
    assert_eq!(
        one.hear(5).await,
        [CREDITS, CHANGED, NEW_THINGS, BOUGHT, OUT_OF_DATE]
    );
    world.keeps(|tables| tables.furniture.len(), 2).await;
}
