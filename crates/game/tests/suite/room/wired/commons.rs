//! Variables and texts that several rooms go by.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use polaris_game::furniture::wired::{
    Bidding, Check, Condition, Deed, Extra, Family, Form, Holder, Insert, Lasting, Lent, Maker,
    Moments, Neighbour, Notice, Offer, Offered, Operand, Operation, Origins, Quantifier, Reference,
    Selector, Setup, SharedId, Sorts, Sought, Subject, Trigger, UserSource, Variable,
    VariableWatch, Words, Written,
};
use polaris_game::{
    Command, Entry, Held, ItemId, Keeper, Loan, Needs, Settings, SharedNews, Told, WiredCommand,
};
use polaris_runtime::Room as _;

use super::super::bots::{bot, standing};
use super::super::stage::{Ear, at, enter};
use super::{
    CARPET, FURNITURE, LAMP, OWNER, Stage, after, effect, news, owner, picked, piece, says, tells,
};

/// When the rooms opened, in thousandths of a second since 1970.
const OPENED: i64 = 1_800_000_000_000;

/// The room most tests borrow from, and its variables: one that people have and one that is the room's.
const BANK: i32 = 7;
const COINS: SharedId = SharedId {
    room: BANK,
    item: ItemId::new(70),
};
const TILL: SharedId = SharedId {
    room: BANK,
    item: ItemId::new(71),
};

/// Whoever comes in, and somebody who does not.
const GUEST: Keeper = Keeper::Somebody(2);
const STRANGER: Keeper = Keeper::Somebody(9);

/// The box that has a variable of the bank be one here: the first of the first stack.
const BORROWED: i32 = 10;

fn maker(of: Holder, name: &str) -> Maker {
    Maker {
        table: None,
        of,
        name: name.to_owned(),
        has_value: true,
        lasts: Lasting::Shared,
    }
}

/// What the bank offers, or somebody else's room that is like it.
fn bank(owner: i32) -> Offer {
    let offered = |of: SharedId, made| Offered {
        item: of.item,
        made,
        lent: Lent::default(),
    };
    Offer {
        room: BANK,
        owner,
        variables: vec![
            offered(COINS, maker(Holder::User, "coins")),
            offered(TILL, maker(Holder::Room, "till")),
        ],
        notices: vec![("news".to_owned(), "closed today".to_owned())],
    }
}

fn borrows(of: SharedId, holder: Holder) -> Setup {
    Setup::Reference(Reference {
        of,
        is_read_only: false,
        ..Reference::new(holder, "borrowed".to_owned(), true)
    })
}

fn of(holder: Holder) -> Subject {
    Subject {
        cell: None,
        variable: Some(Variable::Made(ItemId::new(BORROWED))),
        holder,
        furni: picked(&[LAMP]),
        users: UserSource::Trigger,
    }
}

fn changing(holder: Holder, operation: Operation, by: i32) -> Deed {
    Deed::Change {
        what: of(holder),
        operation,
        by: Operand {
            number: by,
            ..Operand::default()
        },
    }
}

fn gives(number: i32) -> Setup {
    effect(Deed::Give {
        what: of(Holder::User),
        number: Operand {
            number,
            ..Operand::default()
        },
        replaces: false,
    })
}

/// Goes off for whatever becomes of the variable, if that comes from there.
fn watches(holder: Holder, origins: Origins) -> Setup {
    Setup::Trigger(Trigger::Varied(VariableWatch {
        variable: Some(Variable::Made(ItemId::new(BORROWED))),
        holder,
        moments: Moments::ALL,
        origins,
        ..VariableWatch::default()
    }))
}

/// Has a message say what the variable is.
fn writes(holder: Holder) -> Setup {
    Setup::Extra(Extra::Insert(Insert {
        name: "it".to_owned(),
        what: Written::Number {
            what: of(holder),
            in_words: false,
        },
        is_every: false,
        between: String::new(),
    }))
}

fn held(number: i32) -> Held {
    Held {
        number: Some(number),
        since: 5,
        changed: 6,
    }
}

/// A room with these stacks that goes by what the bank offers, or whoever is like it.
fn borrower(room: i32, offers: Vec<Offer>, stacks: &[&[Setup]]) -> Stage {
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.1);
    let carpet = piece(CARPET, "default", 1, FURNITURE, 0.0);
    let settings = Settings {
        owner: owner(),
        ..Settings::default()
    };
    let mut stage = Stage::numbered(room, settings, vec![lamp, carpet], stacks);
    let loan = Loan {
        tables: Vec::new(),
        offers: offers.into_iter().map(Arc::new).collect(),
        variables: [COINS, TILL].into(),
        held: Vec::new(),
    };
    stage.room = stage.room.with_variables([], OPENED).with_loan(loan);
    stage
}

/// The same with a stack that says what the variable of whoever says "what" is, or of the room.
fn asked(holder: Holder, of: SharedId, others: &[&[Setup]]) -> Stage {
    let made = [borrows(of, holder)];
    let answers = [says("what"), writes(holder), effect(tells("$(it)"))];
    let mut stacks: Vec<&[Setup]> = vec![&made, &answers];
    stacks.extend(others);
    borrower(1, vec![bank(OWNER.into())], &stacks)
}

/// What everybody is told when somebody says something, but for that.
fn answer(stage: &mut Stage, visit: polaris_game::VisitId, ear: &Ear, text: &str) -> Vec<String> {
    ear.take();
    stage.say(visit, text);
    let mut heard = news(ear);
    heard.retain(|line| line.contains("whispers"));
    let words = |line: String| line.replace("0 whispers ", "");
    heard.into_iter().map(words).collect()
}

/// What the room has told the hotel of variables that others go by.
fn told(stage: &Stage) -> Vec<SharedNews> {
    let entries = stage.pages.take_all().into_iter();
    let shared = entries.filter_map(|entry| match entry {
        Entry::Shared(news) => Some(news),
        Entry::Variable(entry) => panic!("it is not this room's: {entry:?}"),
        _ => None,
    });
    shared.collect()
}

fn hears(stage: &mut Stage, of: SharedId, what: Told, is_own: bool) {
    let news = SharedNews { of, what };
    stage.room.apply(WiredCommand::HearOf(news, is_own).into());
}

/// The number something was said to have, if anything was.
fn numbers(told: &[SharedNews]) -> Vec<Option<i32>> {
    let kept = told.iter().filter_map(|news| match news.what {
        Told::Kept(_, held) => Some(held.number),
        _ => None,
    });
    kept.collect()
}

#[test]
fn what_is_done_with_a_borrowed_variable_is_told_and_not_written_down_as_the_rooms_own() {
    let adds = effect(changing(Holder::User, Operation::Add, 3));
    let takes = effect(Deed::Take(of(Holder::User)));
    let mut stage = borrower(
        1,
        vec![bank(OWNER.into())],
        &[
            &[borrows(COINS, Holder::User)],
            &[says("get"), gives(5)],
            &[says("more"), adds],
            &[says("lose"), takes],
        ],
    );
    let (visit, _) = enter(&mut stage.room, 2);
    stage.pages.take_all();

    stage.say(visit, "get");
    let now = 1_800_000_000;
    let first = told(&stage);
    let kept = Held {
        number: Some(5),
        since: now,
        changed: now,
    };
    let became = |moments, numbers| Told::Became {
        keeper: GUEST,
        moments,
        numbers,
    };
    let of = |what| SharedNews { of: COINS, what };
    assert_eq!(
        first,
        [
            of(Told::Kept(GUEST, kept)),
            of(became(Moments::GOT, (0, 5)))
        ]
    );
    stage.say(visit, "more");
    let more = told(&stage);
    assert_eq!(numbers(&more), [Some(8)]);
    assert_eq!(more[1], of(became(Moments::RAISED, (5, 8))));
    stage.say(visit, "lose");
    let lost = [of(Told::Lost(GUEST)), of(became(Moments::LOST, (8, 0)))];
    assert_eq!(told(&stage), lost);
}

#[test]
fn what_others_have_written_before_does_not_count_once_the_room_has_written_itself() {
    let adds = effect(changing(Holder::User, Operation::Add, 1));
    let mut stage = asked(Holder::User, COINS, &[&[says("more"), adds]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    hears(&mut stage, COINS, Told::Kept(GUEST, held(4)), false);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["4"]);

    stage.say(visit, "more");
    stage.say(visit, "more");
    // Another room has written before the hotel heard of either.
    hears(&mut stage, COINS, Told::Kept(GUEST, held(90)), false);
    hears(&mut stage, COINS, Told::Kept(GUEST, held(5)), true);
    hears(&mut stage, COINS, Told::Lost(GUEST), false);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["6"]);
    // Whatever comes after both does count.
    hears(&mut stage, COINS, Told::Kept(GUEST, held(6)), true);
    hears(&mut stage, COINS, Told::Kept(GUEST, held(91)), false);
    stage.ticks(12, &ear);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["91"]);
}

/// Rooms that hear of one another late, and what the hotel has written down.
struct Town {
    rooms: Vec<Stage>,
    /// What each is still to hear.
    letters: Vec<VecDeque<Command<Ear>>>,
    /// What the hotel is still to hear from each.
    notes: Vec<VecDeque<SharedNews>>,
    ears: Vec<(polaris_game::VisitId, Ear)>,
    written: BTreeMap<Keeper, i32>,
    seed: u64,
}

impl Town {
    fn draw(&mut self, below: usize) -> usize {
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        usize::try_from(self.seed >> 33).unwrap() % below
    }

    /// One room says something, or it or the hotel hears of the next thing it is to.
    fn step(&mut self, text: &str) {
        let place = self.draw(self.rooms.len());
        match self.draw(4) {
            0 => {
                let visit = self.ears[place].0;
                self.rooms[place].say(visit, text);
            }
            1 => self.hotel_hears(place),
            _ => self.room_hears(place),
        }
        for (room, notes) in self.rooms.iter().zip(&mut self.notes) {
            notes.extend(told(room));
        }
    }

    fn hotel_hears(&mut self, from: usize) {
        let Some(news) = self.notes[from].pop_front() else {
            return;
        };
        if let Told::Kept(keeper, held) = news.what {
            self.written.insert(keeper, held.number.unwrap());
        }
        for (place, letters) in self.letters.iter_mut().enumerate() {
            letters.push_back(WiredCommand::HearOf(news.clone(), place == from).into());
        }
    }

    fn room_hears(&mut self, place: usize) {
        if let Some(letter) = self.letters[place].pop_front() {
            self.rooms[place].room.apply(letter);
        }
    }
}

#[test]
fn rooms_that_write_to_one_variable_at_once_come_to_the_same() {
    let adds = [
        says("go"),
        effect(changing(Holder::Room, Operation::Multiply, 3)),
        effect(changing(Holder::Room, Operation::Add, 1)),
    ];
    let made = [Setup::Maker(maker(Holder::Room, "till"))];
    let answers = [says("what"), writes(Holder::Room), effect(tells("$(it)"))];
    let id = SharedId {
        room: BANK,
        item: ItemId::new(BORROWED),
    };
    let mut offer = bank(OWNER.into());
    offer.variables[1].item = id.item;
    for seed in 0..40 {
        let own: [&[Setup]; 3] = [&made, &adds, &answers];
        let theirs = [borrows(id, Holder::Room)];
        let theirs: [&[Setup]; 3] = [&theirs, &adds, &answers];
        let mut rooms = vec![
            borrower(BANK, Vec::new(), &own),
            borrower(1, vec![offer.clone()], &theirs),
            borrower(2, vec![offer.clone()], &theirs),
        ];
        let ears = rooms.iter_mut().map(|stage| enter(&mut stage.room, 2));
        let ears = ears.collect();
        for stage in &rooms {
            stage.pages.take_all();
        }
        let mut town = Town {
            letters: (0..3).map(|_| VecDeque::new()).collect(),
            notes: vec![VecDeque::new(); 3],
            ears,
            written: BTreeMap::new(),
            rooms,
            seed,
        };
        // Nobody says more than wired lets them set off.
        for _ in 0..60 {
            town.step("go");
        }
        while town.notes.iter().any(|notes| !notes.is_empty()) {
            (0..3).for_each(|from| town.hotel_hears(from));
        }
        while town.letters.iter().any(|letters| !letters.is_empty()) {
            (0..3).for_each(|place| town.room_hears(place));
        }

        let right = town.written[&Keeper::Room].to_string();
        for (stage, (visit, ear)) in town.rooms.iter_mut().zip(&town.ears) {
            stage.ticks(12, ear);
            assert_eq!(answer(stage, *visit, ear, "what"), [&*right], "{seed}");
        }
    }
}

#[test]
fn what_the_room_has_said_as_it_was_open_before_is_news_to_it() {
    let mut stage = asked(Holder::User, COINS, &[]);
    let (visit, ear) = enter(&mut stage.room, 2);
    hears(&mut stage, COINS, Told::Kept(GUEST, held(4)), true);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["4"]);
}

#[test]
fn bots_have_nothing_of_another_room() {
    let bots = Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::Sorts(Sorts::of(4)),
    });
    let has = Setup::Condition(Condition {
        is_negated: false,
        check: Check::Has {
            by_row: false,
            what: Subject {
                users: UserSource::Selector,
                ..of(Holder::User)
            },
            quantifier: Quantifier::All,
        },
    });
    let asks = [says("bot"), bots, has, effect(tells("it has"))];
    let mut stage = asked(Holder::User, COINS, &[&asks]);
    let lodger = standing(bot(3), at(2, 0));
    stage.room = stage.room.with_bots([lodger]);
    let (visit, ear) = enter(&mut stage.room, 2);
    // That is the number of bot 3 among people.
    let bot = Keeper::Somebody(-7);
    hears(&mut stage, COINS, Told::Kept(bot, held(4)), false);
    assert_eq!(answer(&mut stage, visit, &ear, "bot"), [""; 0]);
}

#[test]
fn a_shared_variable_that_was_not_for_good_for_a_while_goes_by_the_others_again() {
    let own = [Setup::Maker(maker(Holder::Room, "till"))];
    let sets = effect(changing(Holder::Room, Operation::Set, 9));
    let answers = [says("what"), writes(Holder::Room), effect(tells("$(it)"))];
    let stacks: [&[Setup]; 3] = [&own, &[says("set"), sets], &answers];
    let mut stage = borrower(BANK, Vec::new(), &stacks);
    let (owner, ear) = stage.enter_owner();
    let own = SharedId {
        room: BANK,
        item: ItemId::new(BORROWED),
    };
    let lasts = |stage: &mut Stage, availability: i32| {
        let form = Form {
            text: "till".to_owned(),
            numbers: vec![availability],
            ..Form::default()
        };
        let set = WiredCommand::SetBox(owner, own.item, Family::Maker, Some(Box::new(form))).into();
        stage.room.apply(set);
    };
    stage.say(owner, "set");
    assert_eq!(numbers(&told(&stage)), [Some(9)]);
    lasts(&mut stage, 11);
    assert_eq!(told(&stage), [], "others may have written since");
    lasts(&mut stage, 0);
    // Only now does the hotel say that it has heard of it.
    hears(&mut stage, own, Told::Kept(Keeper::Room, held(9)), true);
    lasts(&mut stage, 11);
    let told = numbers(&told(&stage)).len();
    for _ in 0..told {
        hears(&mut stage, own, Told::Kept(Keeper::Room, held(9)), true);
    }
    hears(&mut stage, own, Told::Kept(Keeper::Room, held(3)), false);
    ear.take();
    assert_eq!(answer(&mut stage, owner, &ear, "what"), ["3"]);
}

#[test]
fn others_hear_what_everybody_has_once_a_variable_is_shared() {
    let own = [Setup::Maker(Maker {
        lasts: Lasting::Always,
        ..maker(Holder::Room, "till")
    })];
    let sets = effect(changing(Holder::Room, Operation::Set, 9));
    let mut stage = borrower(BANK, Vec::new(), &[&own, &[says("set"), sets]]);
    let (owner, _) = stage.enter_owner();
    stage.say(owner, "set");
    stage.pages.take_all();
    let form = Form {
        text: "till".to_owned(),
        numbers: vec![11],
        ..Form::default()
    };
    let id = ItemId::new(BORROWED);
    let set = WiredCommand::SetBox(owner, id, Family::Maker, Some(Box::new(form))).into();
    stage.room.apply(set);
    let told = told(&stage);
    let anew = |news: &SharedNews| matches!(news.what, Told::Anew(Holder::Room));
    assert!(
        anew(&told[0]),
        "nobody is to go by what it was when it was shared before"
    );
    assert_eq!(numbers(&told), [Some(9)]);
}

#[test]
fn nobody_writes_to_what_is_still_being_looked_up() {
    let sets = effect(changing(Holder::Room, Operation::Add, 1));
    let mut stage = asked(Holder::Room, TILL, &[&[says("more"), sets]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let (owner, _) = stage.enter_owner();
    let id = ItemId::new(BORROWED);
    let form = |text: &str| Form {
        text: text.to_owned(),
        numbers: vec![0],
        variables: vec!["room:72".to_owned()],
        ..Form::default()
    };
    let mut offer = bank(OWNER.into());
    offer.variables[1].item = ItemId::new(72);
    let safe = SharedId {
        room: BANK,
        item: ItemId::new(72),
    };
    let neighbours = Arc::new([Neighbour::new("Bank", offer.clone())]);
    let form = Some((Family::Maker, Box::new(form("safe"))));
    let set = WiredCommand::Consult(owner, id, form, neighbours).into();
    stage.room.apply(set);
    stage
        .room
        .apply(WiredCommand::NoteOffer(Arc::new(offer.clone())).into());
    stage.pages.take_all();

    stage.say(visit, "more");
    assert_eq!(told(&stage), [], "there may be something in it");
    // Something that was looked up before says nothing of it.
    let older = Loan {
        tables: Vec::new(),
        offers: vec![Arc::new(offer.clone())],
        variables: [TILL].into(),
        held: Vec::new(),
    };
    stage
        .room
        .apply(WiredCommand::Borrow(Box::new(older)).into());
    stage.say(visit, "more");
    assert_eq!(told(&stage), []);
    let loan = Loan {
        tables: Vec::new(),
        offers: vec![Arc::new(offer)],
        variables: [safe].into(),
        held: vec![(safe, Keeper::Room, held(40))],
    };
    stage
        .room
        .apply(WiredCommand::Borrow(Box::new(loan)).into());
    stage.say(visit, "more");
    assert_eq!(numbers(&told(&stage)), [Some(41)]);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["41"]);
}

#[test]
fn nobody_writes_to_what_is_only_read_or_no_longer_offered() {
    let sets = effect(changing(Holder::Room, Operation::Set, 9));
    let mut stage = asked(Holder::Room, TILL, &[&[says("set"), sets]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    hears(&mut stage, TILL, Told::Kept(Keeper::Room, held(4)), false);
    stage.pages.take_all();

    let nothing = Offer {
        room: BANK,
        owner: OWNER.into(),
        ..Offer::default()
    };
    stage
        .room
        .apply(WiredCommand::NoteOffer(Arc::new(nothing)).into());
    stage.say(visit, "set");
    assert_eq!(told(&stage), []);
    // What it was last is still known.
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["4"]);

    let again = Arc::new(bank(OWNER.into()));
    stage.room.apply(WiredCommand::NoteOffer(again).into());
    stage.say(visit, "set");
    assert_eq!(numbers(&told(&stage)), [Some(9)]);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["9"]);

    let Setup::Reference(mut reads) = borrows(TILL, Holder::Room) else {
        unreachable!()
    };
    reads.is_read_only = true;
    let sets = effect(changing(Holder::Room, Operation::Set, 9));
    let stacks: [&[Setup]; 2] = [&[Setup::Reference(reads)], &[says("set"), sets]];
    let mut stage = borrower(1, vec![bank(OWNER.into())], &stacks);
    let (visit, _) = enter(&mut stage.room, 2);
    stage.pages.take_all();
    stage.say(visit, "set");
    assert_eq!(told(&stage), []);
}

#[test]
fn triggers_go_off_for_what_is_done_in_another_room_and_do_not_answer_it() {
    let adds = |delay| after(delay, changing(Holder::User, Operation::Add, 1));
    let mut stage = asked(
        Holder::User,
        COINS,
        &[
            &[watches(Holder::User, Origins::of(8)), adds(0), adds(2)],
            &[
                watches(Holder::User, Origins::of(1)),
                effect(tells("not from here")),
            ],
        ],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.ticks(1, &ear);
    stage.pages.take_all();
    let became = |keeper| Told::Became {
        keeper,
        moments: Moments::RAISED,
        numbers: (0, 4),
    };
    hears(&mut stage, COINS, Told::Kept(STRANGER, held(4)), false);
    hears(&mut stage, COINS, became(STRANGER), false);
    assert_eq!(told(&stage), [], "they are not here");

    hears(&mut stage, COINS, Told::Kept(GUEST, held(4)), false);
    hears(&mut stage, COINS, became(GUEST), true);
    assert_eq!(told(&stage), [], "it has said so itself");
    hears(&mut stage, COINS, became(GUEST), false);
    let at_once = told(&stage);
    assert_eq!(numbers(&at_once), [Some(5)]);
    assert_eq!(at_once.len(), 1, "no other room answers what comes of it");
    // What is done later is told on, as in the reference implementation.
    stage.ticks(4, &ear);
    let later = told(&stage);
    assert_eq!(numbers(&later), [Some(6)]);
    assert_eq!(later.len(), 2);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["6"]);
}

#[test]
fn boxes_that_borrow_the_same_variable_go_by_the_same_number() {
    let both = [borrows(TILL, Holder::Room), borrows(TILL, Holder::Room)];
    let mut second = of(Holder::Room);
    second.variable = Some(Variable::Made(ItemId::new(BORROWED + 1)));
    let sets = effect(Deed::Change {
        what: second,
        operation: Operation::Set,
        by: Operand {
            number: 9,
            ..Operand::default()
        },
    });
    let answers = [says("what"), writes(Holder::Room), effect(tells("$(it)"))];
    let stacks: [&[Setup]; 3] = [&both, &[says("set"), sets], &answers];
    let mut stage = borrower(1, vec![bank(OWNER.into())], &stacks);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.pages.take_all();

    stage.say(visit, "set");
    assert_eq!(numbers(&told(&stage)), [Some(9)], "it is told once");
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["9"]);
    hears(&mut stage, TILL, Told::Kept(Keeper::Room, held(9)), true);
    hears(&mut stage, TILL, Told::Kept(Keeper::Room, held(3)), false);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["3"]);
}

/// What a room has declared since last asked: how much it offers, and which rooms and how many variables it goes by.
fn declared(stage: &Stage) -> Vec<(usize, Vec<i32>, usize)> {
    let entries = stage.pages.take_all().into_iter();
    let declared = entries.filter_map(|entry| match entry {
        Entry::Declared(offer, needs) => Some((
            offer.variables.len() + offer.notices.len(),
            needs.rooms.into_iter().collect(),
            needs.variables.len(),
        )),
        _ => None,
    });
    declared.collect()
}

fn notice(name: &str, words: Words) -> Setup {
    Setup::Extra(Extra::Notice(Notice {
        name: name.to_owned(),
        words,
    }))
}

fn from_the_bank(name: &str) -> Words {
    Words::Of {
        room: BANK,
        name: name.to_owned(),
        otherwise: "as it was".to_owned(),
    }
}

#[test]
fn a_room_says_what_it_offers_and_goes_by_once_and_again_when_that_changes() {
    let own = [
        Setup::Maker(maker(Holder::Room, "till")),
        notice("typed", Words::Typed("x".to_owned())),
        notice("theirs", from_the_bank("news")),
        borrows(COINS, Holder::User),
    ];
    let mut stage = borrower(1, vec![bank(OWNER.into())], &[&own]);
    let (owner, ear) = stage.enter_owner();
    assert_eq!(declared(&stage), [(2, vec![BANK], 1)]);
    stage.ticks(3, &ear);
    assert_eq!(declared(&stage), []);

    stage.room.apply(Command::PickUp(owner, ItemId::new(10)));
    assert_eq!(declared(&stage), [(1, vec![BANK], 1)]);
    stage.room.apply(Command::PickUp(owner, ItemId::new(13)));
    assert_eq!(declared(&stage), [(1, vec![BANK], 0)]);
    stage.room.apply(Command::PickUp(owner, ItemId::new(12)));
    assert_eq!(declared(&stage), [(1, vec![], 0)]);

    let mut plain = Stage::with(&[&[says("hi"), effect(tells("hi"))]]);
    plain.enter_owner();
    assert_eq!(declared(&plain), [], "there is nothing to say");
}

#[test]
fn a_text_of_another_room_is_what_it_is_there_now() {
    let extras = [notice("news", from_the_bank("news"))];
    let says_it = [says("read"), effect(tells("$(news)"))];
    let mut stage = borrower(1, vec![bank(OWNER.into())], &[&extras, &says_it]);
    let (visit, ear) = enter(&mut stage.room, 2);
    assert_eq!(answer(&mut stage, visit, &ear, "read"), ["closed today"]);

    let mut other = bank(OWNER.into());
    other.notices[0].1 = "open".to_owned();
    stage
        .room
        .apply(WiredCommand::NoteOffer(Arc::new(other)).into());
    assert_eq!(answer(&mut stage, visit, &ear, "read"), ["open"]);
    // It belongs to somebody else now, or says nothing.
    let theirs = Arc::new(bank(99));
    stage.room.apply(WiredCommand::NoteOffer(theirs).into());
    assert_eq!(answer(&mut stage, visit, &ear, "read"), ["as it was"]);
}

#[test]
fn a_box_that_borrows_is_set_once_the_hotel_has_said_what_there_is() {
    let unset = Setup::Reference(Reference::unset());
    let mut stage = borrower(1, Vec::new(), &[&[unset]]);
    let (owner, ear) = stage.enter_owner();
    let id = ItemId::new(BORROWED);
    let form = Form {
        text: "gold".to_owned(),
        numbers: vec![0],
        variables: vec!["user:70".to_owned()],
        ..Form::default()
    };
    stage.pages.take_all();
    let set = WiredCommand::SetBox(owner, id, Family::Maker, Some(Box::new(form))).into();
    stage.room.apply(set);
    assert_eq!(ear.take(), [""; 0], "it is not known yet");
    let asked = stage
        .pages
        .take_all()
        .into_iter()
        .find_map(|entry| match entry {
            Entry::Consulted(visit, item, form) => Some((visit, item, form)),
            _ => None,
        });
    let (visit, item, form) = asked.unwrap();
    assert_eq!((visit, item), (owner, id));

    let nobody = WiredCommand::Consult(visit, item, form.clone(), Arc::new([])).into();
    stage.room.apply(nobody);
    assert!(ear.take()[0].starts_with("not set: "));
    let neighbours = Arc::new([Neighbour::new("Bank", bank(OWNER.into()))]);
    stage
        .room
        .apply(WiredCommand::Consult(visit, item, form, neighbours).into());
    assert_eq!(ear.take(), ["set"]);
    let entries = stage.pages.take_all();
    let is_kept = |entry: &Entry| {
        matches!(entry, Entry::Wired(_, setup)
            if matches!(&**setup, Setup::Reference(r) if r.of == COINS && r.made.name == "gold"))
    };
    assert!(entries.iter().any(is_kept));
    let goes_by = |entry: &Entry| matches!(entry, Entry::Declared(_, n) if n.rooms.contains(&BANK));
    assert!(entries.iter().any(goes_by));
}

#[test]
fn a_guest_does_not_have_the_hotel_look_for_what_they_may_not_see() {
    let mut stage = borrower(1, Vec::new(), &[&[borrows(COINS, Holder::User)]]);
    let (guest, _) = enter(&mut stage.room, 2);
    stage.pages.take_all();
    let id = ItemId::new(BORROWED);
    stage.room.apply(Command::Use(guest, id));
    let form = Some(Box::new(Form::default()));
    let set = WiredCommand::SetBox(guest, id, Family::Maker, form).into();
    stage.room.apply(set);
    let entries = stage.pages.take_all();
    assert!(!entries.iter().any(|e| matches!(e, Entry::Consulted(..))));
}

#[test]
fn those_who_are_told_to_sit_read_the_texts_of_the_room_as_well() {
    let sits = effect(Deed::Bid {
        users: UserSource::Trigger,
        what: Bidding::Sit,
        message: "$(news): sit, %user%".to_owned(),
    });
    let extras = [notice("news", from_the_bank("news"))];
    let stacks: [&[Setup]; 2] = [&extras, &[says("sit"), sits]];
    let mut stage = borrower(1, vec![bank(OWNER.into())], &stacks);
    let (visit, ear) = enter(&mut stage.room, 2);
    let heard = answer(&mut stage, visit, &ear, "sit");
    assert_eq!(heard, ["closed today: sit, user 2"]);
}

#[test]
fn a_text_goes_to_other_rooms_no_longer_than_there_is_room_for() {
    // What the hotel does not want to read has been replaced by something longer.
    let long = notice("news", Words::Typed("x".repeat(140)));
    let mut stage = Stage::with(&[&[long]]);
    stage.enter_owner();
    let offers = stage.pages.take_all().into_iter();
    let texts = offers.filter_map(|entry| match entry {
        Entry::Declared(offer, _) => Some(offer.notices[0].1.len()),
        _ => None,
    });
    assert_eq!(texts.collect::<Vec<_>>(), [100]);
}

#[test]
fn what_a_room_does_not_need_any_more_is_left_out() {
    let needs = |variables: &[SharedId]| Needs {
        rooms: variables.iter().map(|of| of.room).collect(),
        variables: variables.iter().copied().collect(),
    };
    let other = SharedId { room: 8, ..COINS };
    let loan = Loan {
        tables: Vec::new(),
        offers: vec![Arc::new(bank(1)), Arc::new(Offer { room: 8, ..bank(1) })],
        variables: [COINS, TILL, other].into(),
        held: vec![(COINS, GUEST, held(1)), (other, GUEST, held(2))],
    };
    let left = loan.only(&needs(&[COINS]));
    assert_eq!(left.offers.len(), 1);
    assert_eq!(left.variables, [COINS].into());
    assert_eq!(left.held, [(COINS, GUEST, held(1))]);

    let all = needs(&[COINS, TILL, other]);
    assert_eq!(all.both(&needs(&[COINS])), needs(&[COINS]));
    let rest = all.without(&needs(&[COINS, other]));
    assert_eq!(rest, needs(&[TILL]), "its room goes with it");
}
