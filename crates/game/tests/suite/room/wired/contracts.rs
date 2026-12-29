//! People dealing by contracts, as far as that is for the room to see to.

use std::sync::Arc;

use polaris_game::furniture::FloorItem;
use polaris_game::furniture::chest::{Chest, Keeps, Refusal, Sort, Term};
use polaris_game::furniture::wired::contract::{
    Clause, Contract, ContractKind, Dealing, Element, Good, Outcome, Repeats, Rescission, Totals,
    Withdrawal,
};
use polaris_game::furniture::wired::{
    Check, Deed, Extra, FurniSource, Holder, Operand, Order, Picks, Quantifier, Selector, Setup,
    Sorts, Sought, Subject, Trigger, UserSource, Variable,
};
use polaris_game::{
    ChestGift, Due, Entry, GiftReason, Invitation, ItemId, MonitorWish, Ongoing, VisitId, Who,
    WiredCommand, WiredRules,
};
use polaris_runtime::Room as _;

use super::super::chests::{chest, pieces, with_coins, with_pieces};
use super::super::stage::{Ear, at, enter};
use super::{LAMP, Stage, after, effect, news, picked, piece, says, tells, wants};

/// The chests: one for coins, one for furniture, and one for coins that belongs to user 2.
const COINS: i32 = 3;
const FURNITURE: i32 = 4;
const OTHER: i32 = 5;

/// Where the boxes of the second stack are, in which the contracts lie.
const CONTRACT: i32 = 20;
const ANOTHER: i32 = 21;

/// The chests, with 40 coins, 5 coins, and in between two chairs like the lamp and a sofa.
fn furniture() -> Vec<FloorItem> {
    let mut things = pieces(50, 2, 2);
    things.extend(pieces(52, 1, 8));
    let all = [
        (COINS, Keeps::Coins, 1, with_coins(40)),
        (FURNITURE, Keeps::Furniture, 1, with_pieces(things)),
        (OTHER, Keeps::Coins, 2, with_coins(5)),
    ];
    let chests = all.into_iter().map(|(id, keeps, owner, mut inside)| {
        inside.care.answers_wired = true;
        chest(ItemId::new(id), keeps, owner, inside, at(2, 0))
    });
    let lamp = piece(LAMP, "default", 3, at(2, 2), 0.0);
    chests.chain([lamp]).collect()
}

fn chest_of(floor: &[FloorItem], id: i32) -> Arc<Chest> {
    let item = floor.iter().find(|item| item.item.id.get() == id);
    Arc::clone(item.unwrap().item.chest.as_ref().unwrap())
}

fn coins(amount: i32) -> Clause {
    Clause {
        what: Good::Money(-1),
        amount,
    }
}

fn chairs(amount: i32) -> Clause {
    let what = Good::Furniture {
        is_wall: false,
        article: 2,
        poster: String::new(),
    };
    Clause { what, amount }
}

fn contract(kind: ContractKind, price: Vec<Clause>, returns: Vec<Clause>) -> Contract {
    Contract {
        prices: vec![price],
        returns,
        request: "pay".to_owned(),
        praise: "well done".to_owned(),
        is_shown: true,
        ..Contract::fresh(kind)
    }
}

fn says_what(contract: Contract) -> Setup {
    Setup::Extra(Extra::Contract(Box::new(contract)))
}

fn second(ids: &[i32]) -> Picks {
    Picks {
        source: FurniSource::SecondPicks,
        ..picked(ids)
    }
}

fn dealing(chests: &[i32], contracts: &[i32]) -> Dealing {
    Dealing {
        chests: picked(chests),
        contracts: second(contracts),
        is_timed: true,
        seconds: 60,
        ..Dealing::default()
    }
}

fn deals(dealing: Dealing) -> Setup {
    effect(Deed::Deal(Box::new(dealing)))
}

/// What the hotel is to see to: proposals, whether one was to come, and gifts.
#[derive(Debug, PartialEq)]
enum Asked {
    Proposal(VisitId, Box<Invitation>),
    Nothing,
    Withdrawal(VisitId, Withdrawal),
    Gift(VisitId, Box<ChestGift>),
}

fn asked(stage: &Stage) -> Vec<Asked> {
    let entries = stage.pages.take_all().into_iter();
    let asked = entries.filter_map(|entry| match entry {
        Entry::Proposed(visit, Some(invitation)) => Some(Asked::Proposal(visit, invitation)),
        Entry::Proposed(_, None) => Some(Asked::Nothing),
        Entry::Withdrawn(visit, withdrawal) => Some(Asked::Withdrawal(visit, withdrawal)),
        Entry::ChestGave(visit, gift) => Some(Asked::Gift(visit, gift)),
        _ => None,
    });
    asked.collect()
}

fn guest(stage: &mut Stage) -> (VisitId, Ear) {
    let guest = enter(&mut stage.room, 2);
    guest.1.take();
    guest
}

/// A trigger that says something once something has come of a deal, or nothing.
fn waits(by: &[i32], has_failed: bool) -> Setup {
    Setup::Trigger(Trigger::Dealt {
        by: by.iter().copied().map(ItemId::new).collect(),
        has_failed,
    })
}

fn hears(ear: &Ear, what: &str) -> bool {
    news(ear).iter().any(|heard| heard.contains(what))
}

/// The number of something about somebody or about what has happened has to be this.
fn is(holder: Holder, name: &str, number: i32) -> Setup {
    wants(
        false,
        Check::Compares {
            what: Subject {
                variable: Some(Variable::BuiltIn(name.to_owned())),
                holder,
                ..Subject::default()
            },
            order: Order::Same,
            with: Operand {
                number,
                ..Operand::default()
            },
            quantifier: Quantifier::default(),
        },
    )
}

#[test]
fn the_hotel_is_told_what_somebody_is_to_deal_by() {
    let floor = furniture();
    let coin_chest = chest_of(&floor, COINS);
    let mut how = dealing(&[OTHER, COINS, LAMP], &[CONTRACT]);
    how.repeats = Repeats::Any;
    how.times.number = 900;
    let price = contract(
        ContractKind::Payment,
        vec![coins(10), chairs(700)],
        Vec::new(),
    );
    let mut stage = Stage::around(floor, &[&[says("deal"), deals(how)], &[says_what(price)]]);
    let (visit, _) = guest(&mut stage);
    stage.say(visit, "deal");
    let asked = asked(&stage);
    let [Asked::Proposal(who, invitation), Asked::Nothing] = &asked[..] else {
        panic!("{asked:?}");
    };
    assert_eq!(
        (invitation.by, invitation.is_quiet),
        (Some(Who::Visitor(visit)), false)
    );
    assert_eq!(invitation.dealer, ItemId::new(11));
    let proposal = &invitation.proposal;
    assert_eq!((*who, proposal.contract), (visit, ItemId::new(CONTRACT)));
    // Whosever they are, the one with the lowest number comes first.
    assert_eq!(proposal.chests.len(), 2);
    assert!(Arc::ptr_eq(&proposal.chests[0], &coin_chest));
    assert_eq!((&*proposal.text, proposal.seconds), ("pay", Some(60)));
    assert_eq!(proposal.times.most(), 500);
    let sort = Sort {
        is_wall: false,
        article: 2,
        sprite: 2,
        poster: String::new(),
    };
    let price = vec![Term::Coins(10), Term::Furniture(sort, 500)];
    assert_eq!(proposal.bargain.as_ref().unwrap().prices, [price]);
    assert_eq!(coin_chest.amount(), 40);
}

#[test]
fn there_has_to_be_one_contract_and_a_chest_that_can_be_used() {
    let price = || says_what(contract(ContractKind::Payment, vec![coins(10)], Vec::new()));
    let try_it = |how: Dealing, rules: WiredRules| {
        let floor = furniture();
        chest_of(&floor, FURNITURE).lock();
        let stacks: [&[Setup]; 3] = [
            &[says("deal"), deals(how)],
            &[price(), price()],
            &[waits(&[], true), effect(tells("nothing"))],
        ];
        let mut stage = Stage::by(rules, floor, &stacks);
        let (visit, ear) = guest(&mut stage);
        stage.say(visit, "deal");
        let heard = news(&ear);
        assert!(heard.iter().any(|heard| heard.contains("nothing")));
        assert_eq!(asked(&stage), [Asked::Nothing]);
        let refused = heard.iter().find(|heard| heard.contains("refused"));
        refused.map(|heard| heard.rsplit(' ').next().unwrap().to_owned())
    };
    let usual = WiredRules::default;
    let why = |number: &str| Some(number.to_owned());
    assert_eq!(
        try_it(dealing(&[COINS], &[CONTRACT, ANOTHER]), usual()),
        why("21")
    );
    assert_eq!(try_it(dealing(&[COINS], &[]), usual()), why("21"));
    // It is locked.
    assert_eq!(
        try_it(dealing(&[FURNITURE], &[CONTRACT]), usual()),
        why("15")
    );
    let own_only = WiredRules {
        own_chests_only: true,
        ..WiredRules::default()
    };
    assert_eq!(try_it(dealing(&[OTHER], &[CONTRACT]), own_only), why("15"));
    // Whoever set it off can do nothing about it if it is about nobody.
    let mut nobody = dealing(&[COINS], &[CONTRACT]);
    nobody.users = UserSource::Selector;
    assert_eq!(try_it(nobody, usual()), None);
}

#[test]
fn whoever_gives_nothing_gets_all_of_it_or_nothing() {
    let floor = furniture();
    let (coin_chest, things) = (chest_of(&floor, COINS), chest_of(&floor, FURNITURE));
    // It is one reward if it says so twice.
    let reward = vec![chairs(1), coins(15), coins(5), chairs(1)];
    let reward = contract(ContractKind::Reward, Vec::new(), reward);
    let mut stage = Stage::around(
        floor,
        &[
            &[
                says("get"),
                deals(dealing(&[COINS, FURNITURE], &[CONTRACT])),
            ],
            &[says_what(reward)],
            &[waits(&[CONTRACT], true), effect(tells("nothing"))],
        ],
    );
    let (visit, ear) = guest(&mut stage);
    stage.say(visit, "get");
    let entered = asked(&stage);
    let [Asked::Gift(who, gift), Asked::Nothing] = &entered[..] else {
        panic!("{entered:?}");
    };
    assert_eq!(*who, visit);
    let said = (&*gift.text, gift.is_shown, &*gift.about, gift.times);
    assert_eq!(said, ("well done", true, "20, x1", 1));
    assert_eq!(
        gift.why,
        GiftReason::Contract(ItemId::new(CONTRACT), ItemId::new(11))
    );
    let ids: Vec<i32> = gift
        .parts
        .iter()
        .flat_map(|part| &part.furniture)
        .map(|s| s.id)
        .collect();
    assert_eq!((gift.parts[0].coins, ids), (20, vec![50, 51]));
    assert_eq!((coin_chest.amount(), things.amount()), (20, 1));
    assert!(!hears(&ear, "nothing"));

    // There are coins for it, but no chairs.
    stage.say(visit, "get");
    let heard = news(&ear);
    assert!(heard.contains(&"chest refused: 7".to_owned()), "{heard:?}");
    assert!(heard.iter().any(|heard| heard.contains("nothing")));
    assert_eq!(asked(&stage), [Asked::Nothing]);
    assert_eq!((coin_chest.amount(), things.amount()), (20, 1));
}

#[test]
fn a_bespoke_contract_goes_by_what_is_there() {
    let bespoke = |amount: Operand, models: &[i32]| {
        let price = Element {
            is_on: true,
            is_furniture: true,
            models: picked(models),
            amount,
        };
        Contract {
            bespoke: Some(Box::new([price, Element::fresh(true)])),
            ..Contract::fresh(ContractKind::Bespoke)
        }
    };
    let fixed = |number| Operand {
        number,
        ..Operand::default()
    };
    let as_the_lamp = Operand {
        is_variable: true,
        what: Subject {
            variable: Some(Variable::BuiltIn("@state".to_owned())),
            holder: Holder::Furni,
            furni: picked(&[]),
            ..Subject::default()
        },
        ..Operand::default()
    };
    let deal = |contract: Contract, state: i32| {
        let mut floor = furniture();
        let lamp = floor.iter_mut().find(|item| item.item.id.get() == LAMP);
        lamp.unwrap().item.state = state.to_string();
        let mut stage = Stage::around(
            floor,
            &[
                &[says("deal"), deals(dealing(&[COINS], &[CONTRACT]))],
                &[says_what(contract)],
            ],
        );
        let (visit, _) = guest(&mut stage);
        stage.say(visit, "deal");
        match asked(&stage).swap_remove(0) {
            Asked::Proposal(_, invitation) => {
                match &invitation.proposal.bargain.unwrap().prices[0][..] {
                    [Term::Furniture(sort, amount)] => Some((sort.article, *amount)),
                    other => panic!("{other:?}"),
                }
            }
            _ => None,
        }
    };
    assert_eq!(deal(bespoke(fixed(4), &[LAMP]), 0), Some((2, 4)));
    // What it stands for has to be there.
    assert_eq!(deal(bespoke(fixed(4), &[99]), 0), None);
    // As many as the state of the lamp says, which is what was picked for this side.
    assert_eq!(deal(bespoke(as_the_lamp.clone(), &[LAMP]), 2), Some((2, 2)));
    assert_eq!(deal(bespoke(as_the_lamp, &[LAMP]), 0), None);
}

#[test]
fn whoever_is_to_deal_no_more_may_be_to_deal_by_something_else() {
    let price = says_what(contract(ContractKind::Payment, vec![coins(10)], Vec::new()));
    let stops = |is_any| {
        Deed::Rescind(Rescission {
            contracts: picked(&[CONTRACT, LAMP]),
            is_any,
            is_old: false,
        })
    };
    let how = || dealing(&[COINS], &[CONTRACT]);
    let mut stage = Stage::around(
        furniture(),
        &[
            &[says("stop"), effect(stops(false))],
            &[price],
            &[says("other"), effect(stops(true)), deals(how())],
            &[
                says("later"),
                effect(stops(true)),
                after(1, Deed::Deal(Box::new(how()))),
            ],
        ],
    );
    let (visit, _) = guest(&mut stage);
    let withdrawal = |contracts, is_replaced| {
        let withdrawal = Withdrawal {
            contracts,
            is_replaced,
            otherwise: None,
            is_quiet: false,
        };
        Asked::Withdrawal(visit, withdrawal)
    };
    stage.say(visit, "stop");
    let by = Some(vec![ItemId::new(CONTRACT)]);
    assert_eq!(asked(&stage), [withdrawal(by, false)]);
    stage.say(visit, "other");
    let entered = asked(&stage);
    assert_eq!(entered[0], withdrawal(None, true));
    assert!(matches!(
        entered[1..],
        [Asked::Proposal(..), Asked::Nothing]
    ));
    // By then its client has long been told.
    stage.say(visit, "later");
    assert_eq!(asked(&stage), [withdrawal(None, false)]);
}

#[test]
fn triggers_wait_for_what_comes_of_a_deal() {
    let number = |name: &str, number| is(Holder::Context, name, number);
    let price = says_what(contract(ContractKind::Payment, vec![coins(10)], Vec::new()));
    let mut stage = Stage::around(
        furniture(),
        &[
            &[
                waits(&[CONTRACT], false),
                number("@event.transaction_complete.multiplier", 3),
                number("@event.transaction_complete.deposit.coins_count", 30),
                effect(tells("three")),
            ],
            &[price],
            &[waits(&[99], true), effect(tells("gone"))],
            &[
                waits(&[], true),
                number("@event.transaction_failed.reason", 2),
                effect(tells("late")),
            ],
        ],
    );
    let (visit, ear) = guest(&mut stage);
    let mut conclude = |visit, outcome| {
        let concluded =
            WiredCommand::Conclude(Some(Who::Visitor(visit)), ItemId::new(CONTRACT), outcome);
        stage.room.apply(concluded.into());
        news(&ear)
            .into_iter()
            .filter(|heard| heard.contains("says") || heard.contains("whispers"))
            .collect::<Vec<_>>()
    };
    let done = |times| {
        let totals = Totals {
            times,
            coins_in: times * 10,
            ..Totals::default()
        };
        Outcome::Done(totals)
    };
    let heard = conclude(visit, done(3));
    assert!(
        matches!(&heard[..], [heard] if heard.contains("three")),
        "{heard:?}"
    );
    assert_eq!(conclude(visit, done(2)).len(), 0);
    // What a trigger waits for is not there any more, but it does not wait for anything else instead.
    let heard = conclude(visit, Outcome::Failed(Refusal::TooLate));
    assert!(
        matches!(&heard[..], [heard] if heard.contains("late")),
        "{heard:?}"
    );
    assert_eq!(conclude(visit, Outcome::Failed(Refusal::Busy)).len(), 0);
}

#[test]
fn a_stack_can_ask_what_somebody_deals_by() {
    let is_dealing = is(Holder::User, "@transaction.contract_id", 77);
    let mut stage = Stage::with(&[&[says("so"), is_dealing, effect(tells("yes"))]]);
    let ear = Ear::default();
    let arrival = super::super::stage::arrival(2, 2, &ear);
    let pocket = Arc::clone(&arrival.pocket);
    stage
        .room
        .apply(polaris_game::Command::Enter(Box::new(arrival)));
    ear.take();
    let visit = VisitId::new(2);
    stage.say(visit, "so");
    assert!(!hears(&ear, "yes"));
    pocket.deal_by(Some(Ongoing {
        contract: 77,
        since: 5,
        is_open: true,
        can_agree: false,
        times: 1,
    }));
    stage.say(visit, "so");
    assert!(hears(&ear, "yes"));
}

#[test]
fn chests_that_were_picked_for_a_contract_move_to_where_it_is_picked() {
    let mut old = contract(ContractKind::Payment, vec![coins(10)], Vec::new());
    old.chests = vec![ItemId::new(COINS), ItemId::new(OTHER)];
    let mut stage = Stage::around(
        furniture(),
        &[
            &[says("deal"), deals(dealing(&[COINS], &[CONTRACT]))],
            &[says_what(old)],
        ],
    );
    let (one, ear) = stage.enter_owner();
    let touch = polaris_game::Command::Use(one, ItemId::new(CONTRACT));
    stage.room.apply(touch);
    let heard = news(&ear);
    assert!(
        heard.iter().any(|heard| heard.contains("contract")),
        "{heard:?}"
    );
    let entries = stage.pages.take_all().into_iter();
    let setups = entries.filter_map(|entry| match entry {
        Entry::Wired(id, setup) => Some((id.get(), *setup)),
        _ => None,
    });
    let setups: Vec<(i32, Setup)> = setups.collect();
    let [
        (11, Setup::Effect(effect)),
        (CONTRACT, Setup::Extra(Extra::Contract(contract))),
    ] = &setups[..]
    else {
        panic!("{setups:?}");
    };
    let Deed::Deal(dealing) = &effect.deed else {
        panic!("{effect:?}");
    };
    assert_eq!(dealing.chests, picked(&[COINS, OTHER]));
    assert_eq!(contract.chests, []);
}

#[test]
fn whoever_gives_what_they_like_does_so_once() {
    let mut how = dealing(&[COINS], &[CONTRACT]);
    (how.repeats, how.times.number) = (Repeats::Fixed, 3);
    let mut donation = contract(ContractKind::Payment, Vec::new(), Vec::new());
    donation.is_donation = true;
    let stacks: [&[Setup]; 2] = [&[says("give"), deals(how)], &[says_what(donation)]];
    let mut stage = Stage::around(furniture(), &stacks);
    let (visit, _) = guest(&mut stage);
    stage.say(visit, "give");
    let Asked::Proposal(_, invitation) = asked(&stage).swap_remove(0) else {
        panic!("they are to deal");
    };
    assert_eq!(invitation.proposal.bargain, None);
    assert_eq!(invitation.proposal.times.most(), 1);
}

#[test]
fn a_contract_that_says_nothing_is_done_with_in_the_room() {
    let stacks: [&[Setup]; 3] = [
        &[says("go"), deals(dealing(&[COINS], &[CONTRACT]))],
        &[says_what(Contract::fresh(ContractKind::Reward))],
        // This would never end if anybody else had to do with it.
        &[
            waits(&[], false),
            deals(dealing(&[COINS], &[CONTRACT])),
            effect(tells("done")),
        ],
    ];
    let mut stage = Stage::around(furniture(), &stacks);
    let (visit, ear) = guest(&mut stage);
    stage.say(visit, "go");
    assert!(hears(&ear, "done"));
    assert!(asked(&stage).iter().all(|asked| *asked == Asked::Nothing));
}

#[test]
fn all_that_is_due_comes_out_of_chests_or_nothing_does() {
    let floor = furniture();
    let chests = [COINS, FURNITURE].map(|id| (chest_of(&floor, id), 1));
    let sort = |article| Sort {
        is_wall: false,
        article,
        sprite: article,
        poster: String::new(),
    };
    let due = |coins| {
        Due::of(&[
            Term::Furniture(sort(8), 1),
            Term::Coins(coins),
            Term::Furniture(sort(2), 1),
        ])
    };
    let left = || chests.each_ref().map(|(chest, _)| chest.amount());
    assert_eq!(due(41).take_from(&chests), None);
    assert_eq!(left(), [40, 3], "what had come out is in there again");
    // It is shown in the order in which it is said, and not in that of the chest.
    let shown = due(40).preview(chests.iter().map(|(chest, _)| chest));
    assert_eq!(
        shown.iter().map(|stowed| stowed.id).collect::<Vec<_>>(),
        [52, 50]
    );
    assert_eq!(due(40).take_from(&chests).unwrap().len(), 2);
    assert_eq!(left(), [0, 1]);
}

#[test]
fn only_so_much_of_what_somebody_gets_is_shown() {
    let inside = with_pieces(pieces(100, 1_500, 2));
    let full = chest(ItemId::new(9), Keeps::Furniture, 1, inside, at(2, 0));
    let full = full.item.chest.unwrap();
    let sort = full.inside().furniture[0].sort();
    let due = Due::of(&[Term::Furniture(sort, 1_400)]);
    assert!(due.is_in([&full]));
    assert_eq!(due.preview([&full]).len(), 1_000);
}

#[test]
fn triggers_hear_of_whoever_set_it_off_and_not_of_whoever_deals() {
    let everybody = || {
        Setup::Selector(Selector {
            narrows: false,
            inverts: false,
            seeks: Sought::Sorts(Sorts::of(1)),
        })
    };
    let by = |contract: Contract| {
        let mut how = dealing(&[COINS], &[CONTRACT]);
        how.users = UserSource::Selector;
        let stacks: [&[Setup]; 2] = [
            &[says("deal"), everybody(), deals(how)],
            &[says_what(contract)],
        ];
        let mut stage = Stage::around(furniture(), &stacks);
        let (one, _) = guest(&mut stage);
        let (two, _) = enter(&mut stage.room, 3);
        stage.say(one, "deal");
        let asked = asked(&stage).into_iter().filter_map(|asked| match asked {
            Asked::Proposal(who, invitation) => Some((who, invitation.by)),
            Asked::Gift(who, gift) => Some((who, gift.by)),
            _ => None,
        });
        let it_was = Some(Who::Visitor(one));
        assert_eq!(asked.collect::<Vec<_>>(), [(one, it_was), (two, it_was)]);
    };
    by(contract(ContractKind::Payment, vec![coins(1)], Vec::new()));
    by(contract(ContractKind::Reward, Vec::new(), vec![coins(1)]));
}

#[test]
fn the_monitor_says_why_nothing_has_come_of_a_deal() {
    let price = says_what(contract(ContractKind::Payment, vec![coins(10)], Vec::new()));
    let deals = deals(dealing(&[LAMP], &[CONTRACT]));
    let mut stage = Stage::around(furniture(), &[&[says("deal"), deals], &[price]]);
    let (owner, ear) = stage.enter_owner();
    let told = |stage: &mut Stage| {
        news(&ear);
        let wish = MonitorWish::Everything { clears: false };
        stage.room.apply(WiredCommand::Watch(owner, wish).into());
        let told = news(&ear).concat();
        let clear = WiredCommand::Watch(owner, MonitorWish::Clear);
        stage.room.apply(clear.into());
        let lines = told.split("; ").skip(1);
        lines.map(str::to_owned).collect::<Vec<_>>()
    };
    // The room sees by itself that there is no chest.
    let (visit, _) = guest(&mut stage);
    stage.say(visit, "deal");
    let no_chest = "TRANSACTION_FAILURE 11: Transaction failed: no usable chest (15)";
    let first = told(&mut stage);
    assert!(first.concat().contains(no_chest), "{first:?}");

    // The hotel says what else there is, be the contract still here or not. What people do themselves is nobody's fault.
    let gone = ItemId::new(999);
    for (why, item) in [
        (Refusal::CalledOff, ItemId::new(CONTRACT)),
        (Refusal::TooLittle, ItemId::new(CONTRACT)),
        (Refusal::OwnerMayNotTrade, ItemId::new(11)),
        (Refusal::Full, gone),
    ] {
        let command = WiredCommand::NoteNoDeal(why, item);
        stage.room.apply(command.into());
    }
    let then = told(&mut stage);
    let [is_full, owner_may_not] = &then[..] else {
        panic!("{then:?}");
    };
    assert!(owner_may_not.ends_with("11: Transaction failed: a chest owner may not trade (9)"));
    assert!(is_full.ends_with("999: Transaction failed: the chests are full (11)"));
}

#[test]
fn an_effect_that_a_deal_set_off_does_not_go_on_for_ever() {
    let old = Deed::Rescind(Rescission {
        contracts: picked(&[]),
        is_any: false,
        is_old: true,
    });
    let stacks: [&[Setup]; 2] = [
        &[says("stop"), effect(old.clone())],
        &[waits(&[], true), effect(old)],
    ];
    let mut stage = Stage::around(furniture(), &stacks);
    let (visit, _) = guest(&mut stage);
    stage.say(visit, "stop");
    let heard = |entered: Vec<Asked>| match &entered[..] {
        [Asked::Withdrawal(_, withdrawal)] => (withdrawal.otherwise.is_some(), withdrawal.is_quiet),
        other => panic!("{other:?}"),
    };
    assert_eq!(heard(asked(&stage)), (true, false));
    let failed = Outcome::Failed(Refusal::CalledOff);
    let who = Some(Who::Visitor(visit));
    let concluded = WiredCommand::Conclude(who, ItemId::new(11), failed);
    stage.room.apply(concluded.into());
    assert_eq!(heard(asked(&stage)), (false, true));
}

#[test]
fn only_so_much_is_on_its_way_to_somebody() {
    let reward = contract(ContractKind::Reward, Vec::new(), vec![coins(1)]);
    let stacks: [&[Setup]; 2] = [
        &[waits(&[], false), deals(dealing(&[COINS], &[CONTRACT]))],
        &[says_what(reward)],
    ];
    let mut stage = Stage::around(furniture(), &stacks);
    let (visit, _) = guest(&mut stage);
    let is_gift = |asked: &&Asked| matches!(asked, Asked::Gift(..));
    let mut once_more = || {
        let who = Some(Who::Visitor(visit));
        let done = Outcome::Done(Totals::default());
        let concluded = WiredCommand::Conclude(who, ItemId::new(99), done);
        stage.room.apply(concluded.into());
        asked(&stage)
    };
    let mut on_their_way = Vec::new();
    for _ in 0..35 {
        on_their_way.extend(once_more());
    }
    assert_eq!(on_their_way.iter().filter(is_gift).count(), 32);
    // Once they have it there can be more.
    drop(on_their_way);
    assert_eq!(once_more().iter().filter(is_gift).count(), 1);
}
