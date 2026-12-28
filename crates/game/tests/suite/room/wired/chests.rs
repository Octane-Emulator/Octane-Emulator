//! Boxes that give people what is in chests, or go by what is in them.

use std::sync::Arc;

use polaris_game::furniture::FloorItem;
use polaris_game::furniture::chest::{Chest, Inside, Keeps, Lid, Order as Turn};
use polaris_game::furniture::wired::{
    Aspects, Check, Deed, Earnings, Extra, Family, Form, FurniSource, Holder, Looks, Models,
    Operand, Order, Payment, Payout, Picks, Quantifier,
    Quantifier::{All, Any},
    Selector, Setup, Snapshot, Sorts, Sought, Stocktaking, Stored, Subject, Trigger, UserSource,
    Variable,
};
use polaris_game::{
    ChestCommand, ChestGift, ChestWish, Command, Entry, ItemId, Moved, VisitId, WiredCommand,
};
use polaris_runtime::Room as _;

use super::super::chests::{chest, pieces, with_coins, with_pieces};
use super::super::stage::{Ear, at, enter, tick};
use super::{
    LAMP, STACK, Stage, after, effect, makes_for_a_stack, news, picked, piece, says, tells, toggle,
    toggles, wants,
};

/// The chests: one for coins, one for furniture, and one for coins that belongs to user 2.
const COINS: i32 = 3;
const FURNITURE: i32 = 4;
const OTHER: i32 = 5;

/// What the owner has set wired may do.
fn for_wired(mut inside: Inside) -> Inside {
    inside.care.answers_wired = true;
    inside
}

/// The chests, with 40 coins, 5 coins, and in between two chairs like the lamp and a sofa.
fn furniture() -> Vec<FloorItem> {
    let mut things = pieces(50, 2, 2);
    things.extend(pieces(52, 1, 8));
    let all = [
        (COINS, Keeps::Coins, 1, with_coins(40)),
        (FURNITURE, Keeps::Furniture, 1, with_pieces(things)),
        (OTHER, Keeps::Coins, 2, with_coins(5)),
    ];
    let chests = all.into_iter().map(|(id, keeps, owner, inside)| {
        chest(ItemId::new(id), keeps, owner, for_wired(inside), at(2, 0))
    });
    let lamp = piece(LAMP, "default", 3, at(2, 2), 0.0);
    chests.chain([lamp]).collect()
}

fn chest_of(floor: &[FloorItem], id: i32) -> Arc<Chest> {
    let item = floor.iter().find(|item| item.item.id.get() == id);
    Arc::clone(item.unwrap().item.chest.as_ref().unwrap())
}

fn amount(number: i32) -> Operand {
    Operand {
        number,
        ..Operand::default()
    }
}

fn payout(chests: &[i32], what: Payment, much: i32) -> Payout {
    Payout {
        chests: picked(chests),
        what,
        is_everything: false,
        amount: amount(much),
        users: UserSource::Trigger,
        text: "well done".to_owned(),
        is_shown: true,
    }
}

const PAYS: Payment = Payment::Coins(Earnings::Games);

fn pays(chests: &[i32], what: Payment, much: i32) -> Setup {
    effect(Deed::Pay(Box::new(payout(chests, what, much))))
}

/// What people were given: who, how many coins, which furniture, and what gave it.
fn given(stage: &Stage) -> Vec<(VisitId, i32, Vec<i32>, String)> {
    let entries = stage.pages.take_all().into_iter();
    let gifts = entries.filter_map(|entry| match entry {
        Entry::ChestGave(visit, gift) => {
            let ChestGift { parts, about, .. } = *gift;
            let coins = parts.iter().map(|part| part.coins).sum();
            let furniture = parts.iter().flat_map(|part| &part.furniture);
            let furniture = furniture.map(|stowed| stowed.id).collect();
            Some((visit, coins, furniture, about))
        }
        _ => None,
    });
    gifts.collect()
}

fn guest(stage: &mut Stage) -> (VisitId, Ear) {
    enter(&mut stage.room, 2)
}

#[test]
fn a_box_gives_coins_out_of_chests_until_they_are_empty() {
    let floor = furniture();
    let coins = chest_of(&floor, COINS);
    let mut stage = Stage::around(floor, &[&[says("pay"), pays(&[COINS, OTHER], PAYS, 30)]]);
    let (visit, ear) = guest(&mut stage);
    stage.say(visit, "pay");
    let gift = (visit, 30, Vec::new(), "11, 30".to_owned());
    assert_eq!(
        given(&stage),
        [gift],
        "the other chest is not of whoever has the box"
    );
    assert_eq!(coins.amount(), 10);
    stage.say(visit, "pay");
    assert_eq!(given(&stage)[0].1, 10, "there is no more");
    stage.say(visit, "pay");
    assert_eq!(given(&stage), []);
    assert!(!news(&ear).iter().any(|heard| heard.contains("refused")));
}

#[test]
fn furniture_is_given_in_the_order_a_box_says() {
    let floor = furniture();
    let newest = Payment::Furniture(Turn::Newest);
    let mut all = payout(&[FURNITURE], Payment::Furniture(Turn::Oldest), 1);
    all.is_everything = true;
    let mut stage = Stage::around(
        floor,
        &[
            &[says("one"), pays(&[FURNITURE], newest, 1)],
            &[says("all"), effect(Deed::Pay(Box::new(all)))],
        ],
    );
    let (visit, _) = guest(&mut stage);
    stage.say(visit, "one");
    let gift = (visit, 0, vec![52], "11, 1".to_owned());
    assert_eq!(given(&stage), [gift]);
    stage.say(visit, "all");
    let gift = (visit, 0, vec![50, 51], "21, all".to_owned());
    assert_eq!(given(&stage), [gift]);
}

#[test]
fn a_box_says_so_when_there_is_no_chest_for_it() {
    let floor = furniture();
    chest_of(&floor, COINS).lock();
    let mut stage = Stage::around(floor, &[&[says("pay"), pays(&[COINS], PAYS, 1)]]);
    let (visit, ear) = guest(&mut stage);
    let (_, other) = enter(&mut stage.room, 3);
    ear.take();
    stage.say(visit, "pay");
    let heard = news(&ear);
    assert!(heard.contains(&"chest refused: 15".to_owned()), "{heard:?}");
    assert!(heard.contains(&"notice of wired.error".to_owned()));
    let of_others = news(&other);
    assert!(of_others.contains(&"notice of wired.error".to_owned()));
    // Everybody is told once in a while, and whoever did it each time.
    stage.say(visit, "pay");
    let heard = news(&ear);
    assert!(heard.contains(&"chest refused: 15".to_owned()));
    assert!(!heard.contains(&"notice of wired.error".to_owned()));
    assert_eq!(given(&stage), []);
}

#[test]
fn everything_is_for_one_and_nothing_for_whoever_may_not_trade() {
    let mut all = payout(&[COINS], PAYS, 1);
    (all.is_everything, all.users) = (true, UserSource::Selector);
    let everybody = Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::Sorts(Sorts::of(1)),
    });
    let mut stage = Stage::around(
        furniture(),
        &[
            &[says("all"), everybody, effect(Deed::Pay(Box::new(all)))],
            &[says("pay"), pays(&[COINS], PAYS, 5)],
        ],
    );
    let (visit, ear) = guest(&mut stage);
    let shut_out = Ear::default();
    let arrival = super::super::stage::arrival(3, 3, &shut_out);
    arrival.pocket.let_trade(false);
    stage.room.apply(Command::Enter(Box::new(arrival)));
    ear.take();
    stage.say(visit, "all");
    let heard = news(&ear);
    assert!(heard.contains(&"chest refused: 16".to_owned()), "{heard:?}");

    stage.say(VisitId::new(3), "pay");
    let heard = news(&shut_out);
    assert!(heard.contains(&"chest refused: 8".to_owned()), "{heard:?}");
    assert_eq!(given(&stage), []);
}

fn stored(
    chests: &[i32],
    (quantifier, order, much): (Quantifier, Order, i32),
    sorts: Option<Models>,
) -> Setup {
    let source = if sorts.is_some() {
        FurniSource::SecondPicks
    } else {
        FurniSource::Picked
    };
    wants(
        false,
        Check::Stored(Box::new(Stored {
            chests: Picks {
                source,
                ..picked(chests)
            },
            sorts,
            order,
            amount: amount(much),
            quantifier,
        })),
    )
}

/// Whether a stack with this condition goes off.
fn holds(floor: Vec<FloorItem>, condition: Setup) -> bool {
    let mut stage = Stage::around(floor, &[&[says("so"), condition, effect(tells("yes"))]]);
    let (visit, ear) = guest(&mut stage);
    stage.say(visit, "so");
    news(&ear).iter().any(|heard| heard.contains("yes"))
}

#[test]
fn a_condition_goes_by_how_much_there_is_in_each_chest() {
    let is_so = |chests: &[i32], wanted| holds(furniture(), stored(chests, wanted, None));
    // Coins and furniture count alike, whosever they are: 40, 3 and 5.
    let chests = &[COINS, FURNITURE, OTHER];
    assert!(is_so(chests, (All, Order::AtLeast, 3)));
    assert!(!is_so(chests, (All, Order::AtLeast, 4)));
    assert!(is_so(chests, (Any, Order::AtLeast, 40)));
    assert!(
        !is_so(chests, (Any, Order::Same, 48)),
        "nor are they added up"
    );
    assert!(!is_so(&[COINS], (All, Order::AtLeast, 41)));
    // Without a chest it is always so.
    assert!(is_so(&[LAMP], (All, Order::Same, 48)));

    let with_one_shut = |wanted| {
        let floor = furniture();
        chest_of(&floor, COINS).inside_mut().care.answers_wired = false;
        holds(floor, stored(&[COINS, OTHER], wanted, None))
    };
    assert!(
        with_one_shut((Any, Order::Same, 0)),
        "wired finds nothing in it"
    );
    assert!(!with_one_shut((All, Order::AtLeast, 1)));
}

#[test]
fn a_condition_goes_by_how_much_there_is_of_each_sort() {
    let like = |picks: &[i32], article| {
        Some(Models {
            picks: picked(picks),
            article,
        })
    };
    let is_so = |quantifier, much, sorts| {
        let wanted = (quantifier, Order::Same, much);
        holds(furniture(), stored(&[FURNITURE, COINS], wanted, sorts))
    };
    assert!(is_so(All, 2, like(&[LAMP], 0)));
    assert!(is_so(All, 1, like(&[], 8)));
    assert!(is_so(Any, 1, like(&[LAMP], 8)));
    assert!(is_so(Any, 2, like(&[LAMP], 8)));
    assert!(!is_so(All, 2, like(&[LAMP], 8)));
    assert!(!is_so(Any, 3, like(&[LAMP], 8)), "nor are they added up");
    assert!(
        is_so(Any, 0, like(&[LAMP], 77)),
        "there is none of the other"
    );
    assert!(is_so(All, 0, like(&[], 0)));
}

#[test]
fn sorts_are_added_up_over_all_chests() {
    let sorts = Models {
        picks: picked(&[LAMP]),
        article: 0,
    };
    let mut floor = furniture();
    let more = with_pieces(pieces(60, 1, 2));
    let id = ItemId::new(OTHER);
    floor.retain(|item| item.item.id != id);
    floor.push(chest(id, Keeps::Furniture, 2, for_wired(more), at(2, 0)));
    let wanted = (All, Order::Same, 3);
    assert!(holds(
        floor,
        stored(&[FURNITURE, OTHER], wanted, Some(sorts))
    ));
}

#[test]
fn an_extra_counts_what_is_there_for_the_boxes_beside_it() {
    let count = |is_shown_only| {
        let floor = furniture();
        let stocktaking = Setup::Extra(Extra::Stocktaking(Box::new(Stocktaking {
            sorts: picked(&[LAMP]),
            chests: Picks {
                source: FurniSource::SecondPicks,
                ..picked(&[FURNITURE])
            },
            is_shown_only,
            variable: Some(ItemId::new(20)),
        })));
        let number = Operand {
            is_variable: true,
            what: Subject {
                variable: Some(Variable::Made(ItemId::new(20))),
                holder: Holder::Context,
                ..Subject::default()
            },
            ..Operand::default()
        };
        let mut paid = payout(&[COINS], PAYS, 1);
        paid.amount = number;
        let mut stage = Stage::around(
            floor,
            &[
                &[says("pay"), stocktaking, effect(Deed::Pay(Box::new(paid)))],
                &[makes_for_a_stack()],
            ],
        );
        let (visit, _) = guest(&mut stage);
        stage.say(visit, "pay");
        given(&stage).first().map(|gift| gift.1)
    };
    assert_eq!(count(false), Some(2));
    assert_eq!(
        count(true),
        None,
        "it shows nothing, and nobody is given nothing"
    );
}

#[test]
fn wired_opens_a_chest_that_is_left_to_it() {
    let floor = furniture();
    let coins = chest_of(&floor, COINS);
    let mut stage = Stage::around(floor, &[&[says("open"), toggles(&[COINS])]]);
    let (visit, ear) = guest(&mut stage);
    stage.say(visit, "open");
    assert!(!news(&ear).iter().any(|heard| heard.contains("chest")));
    coins.inside_mut().care.lid = Lid::ByWired;
    for picture in [2, 0] {
        tick(&mut stage.room);
        ear.take();
        stage.say(visit, "open");
        let heard = news(&ear);
        // It is told of with the boxes that light up.
        let seen = format!("chest {COINS}: {picture} with 40 ");
        assert!(
            heard.iter().any(|heard| heard.starts_with(&seen)),
            "{heard:?}"
        );
    }
    // Everybody has seen it like that, so looking into it changes nothing.
    let look = ChestCommand::Wish(visit, ItemId::new(COINS), ChestWish::Look);
    stage.room.apply(Command::Chests(look));
    assert_eq!(news(&ear), ["40 coins in 3"]);
}

#[test]
fn everything_about_a_chest_is_told_when_its_lid_moves_later() {
    let floor = furniture();
    chest_of(&floor, COINS).inside_mut().care.lid = Lid::ByWired;
    let mut stage = Stage::around(floor, &[&[says("open"), after(1, toggle(&[COINS]))]]);
    let (visit, ear) = guest(&mut stage);
    stage.say(visit, "open");
    let heard: Vec<String> = stage.ticks(3, &ear).concat();
    assert!(
        heard.contains(&"chest 3: 2 with 40".to_owned()),
        "{heard:?}"
    );
}

#[test]
fn what_goes_back_into_a_chest_is_seen_in_it_again() {
    let floor = furniture();
    let coins = chest_of(&floor, COINS);
    coins.inside_mut().care.lid = Lid::ByWired;
    let pays = pays(&[COINS], PAYS, 40);
    let mut stage = Stage::around(floor, &[&[says("open"), toggles(&[COINS]), pays]]);
    let (visit, ear) = guest(&mut stage);
    stage.say(visit, "open");
    let heard = news(&ear);
    assert!(heard[0].starts_with("chest 3: 1 with 0 "), "{heard:?}");
    coins.put_coins(40);
    let moved = ChestCommand::Moved(ItemId::new(COINS), Moved::default());
    stage.room.apply(Command::Chests(moved));
    assert_eq!(news(&ear), ["chest 3: 2 with 40"]);
}

#[test]
fn a_chest_beside_no_selector_finds_nothing_for_another_stack() {
    let elsewhere = Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::Elsewhere {
            items: vec![ItemId::new(COINS)],
            by_all: false,
            count: 0,
        },
    });
    let mut found = payout(&[], PAYS, 1);
    found.chests.source = FurniSource::Selector;
    let mut stage = Stage::around(
        furniture(),
        &[&[says("pay"), elsewhere, effect(Deed::Pay(Box::new(found)))]],
    );
    let (visit, _) = guest(&mut stage);
    stage.say(visit, "pay");
    assert_eq!(given(&stage), []);
}

#[test]
fn the_lid_goes_back_with_everything_else() {
    let floor = furniture();
    let coins = chest_of(&floor, COINS);
    let was = Snapshot {
        aspects: Aspects {
            state: true,
            rotation: false,
            position: false,
            altitude: false,
        },
        source: FurniSource::Picked,
        quantifier: All,
        looks: vec![Looks {
            id: ItemId::new(COINS),
            state: "1".to_owned(),
            rotation: 0,
            square: (2, 0),
            z: 0.0,
            wall: None,
        }],
    };
    let mut stage = Stage::around(floor, &[&[says("back"), effect(Deed::Restore(was))]]);
    let (visit, ear) = guest(&mut stage);
    stage.say(visit, "back");
    assert!(!news(&ear).iter().any(|heard| heard.contains("chest")));
    coins.inside_mut().care.lid = Lid::ByWired;
    stage.say(visit, "back");
    let heard = news(&ear);
    let seen = format!("chest {COINS}: 2 with 40");
    assert!(heard.contains(&seen), "{heard:?}");
    assert_ne!(STACK, at(2, 0));
}

#[test]
fn an_article_that_somebody_typed_stays_until_something_is_picked() {
    let sorts = Some(Models {
        picks: picked(&[]),
        article: 8,
    });
    let condition = stored(&[FURNITURE], (All, Order::Same, 1), sorts);
    let mut stage = Stage::around(
        furniture(),
        &[&[says("so"), condition, effect(tells("yes"))]],
    );
    let (owner, ear) = stage.enter_owner();
    let set = |stage: &mut Stage, picks: &[i32]| {
        let form = Form {
            numbers: vec![1, 0, 1, 1],
            picks: picks.to_vec(),
            second_picks: vec![FURNITURE],
            furni_sources: vec![100, 101, 0],
            ..Form::default()
        };
        let form = Some(Box::new(form));
        let set = WiredCommand::SetBox(owner, ItemId::new(11), Family::Condition, form);
        stage.room.apply(set.into());
        assert_eq!(ear.take().remove(0), "set");
        stage.say(owner, "so");
        news(&ear).iter().any(|heard| heard.contains("yes"))
    };
    assert!(set(&mut stage, &[]), "there is one sofa");
    assert!(!set(&mut stage, &[LAMP]), "there are two chairs");
    assert!(!set(&mut stage, &[]), "it is forgotten by now");
}

#[test]
fn an_amount_that_is_no_amount_is_a_fault_unless_somebody_typed_it() {
    let hears_of_it = |amount: Operand| {
        let mut paid = payout(&[COINS], PAYS, 1);
        paid.amount = amount;
        let fails = Setup::Trigger(Trigger::Dealt {
            by: Vec::new(),
            has_failed: true,
        });
        let stacks: [&[Setup]; 2] = [
            &[says("pay"), effect(Deed::Pay(Box::new(paid)))],
            &[fails, effect(tells("nothing"))],
        ];
        let mut stage = Stage::around(furniture(), &stacks);
        let (visit, ear) = guest(&mut stage);
        stage.say(visit, "pay");
        assert_eq!(given(&stage), []);
        news(&ear).iter().any(|heard| heard.contains("nothing"))
    };
    let state = Operand {
        is_variable: true,
        what: Subject {
            variable: Some(Variable::BuiltIn("@state".to_owned())),
            holder: Holder::Furni,
            furni: Picks {
                source: FurniSource::SecondPicks,
                ..picked(&[LAMP])
            },
            ..Subject::default()
        },
        ..Operand::default()
    };
    assert!(hears_of_it(state));
    assert!(!hears_of_it(amount(0)));
}
