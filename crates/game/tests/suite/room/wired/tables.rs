//! Variables that are whole tables, and what has to do with them beyond one thing that happens.

use std::sync::Arc;

use polaris_game::furniture::wired::{
    Address, Bookmark, Captions, Deed, Description, Extra, Family, Form, FormLimits, Holder,
    Insert, Lasting, Layout, Lent, Maker, Neighbour, Offer, Offered, Operand, Operation, Reference,
    Selector, Setup, SharedId, Sorts, Sought, StoredRows, Subject, Table, TableLimits, Upkeep,
    UserSource, Variable, Written,
};
use polaris_game::{
    Command, Entry, ItemId, Keeper, Loan, Settings, SharedNews, Told, VariableEntry, VisitId,
    WiredCommand, WiredRules,
};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, enter};
use super::{
    CARPET, FURNITURE, LAMP, OWNER, Stage, after, effect, makes_for_a_stack, news, owner, picked,
    piece, says, tells,
};

/// The box that makes the table most tests are about: the first of the first stack.
const LIST: i32 = 10;

const GUEST: Keeper = Keeper::Somebody(2);

/// How a table is laid out with a column `a` and a column `b`, and rows that follow one another.
fn layout(most: u16) -> Layout {
    let text = format!(
        r#"{{"name":"list","valueShape":"array","arrayFormat":"record","arrayMode":"list","maxEntries":{most},
            "nextFieldId":3,"fields":[{{"id":1,"name":"a","order":0}},{{"id":2,"name":"b","order":1}}]}}"#
    );
    let description: Description = serde_json::from_str(&text).unwrap();
    Layout::described(&description, most).unwrap().unwrap()
}

fn maker(of: Holder, lasts: Lasting) -> Maker {
    let maker = Maker {
        table: None,
        of,
        name: "list".to_owned(),
        has_value: false,
        lasts,
    };
    maker.laid_out(Some(layout(3)))
}

fn makes(of: Holder, lasts: Lasting) -> Setup {
    Setup::Maker(maker(of, lasts))
}

/// Somebody's or something's table that a box makes: that of whoever set the stack off, or the lamp's, or the room's.
fn of(holder: Holder) -> Subject {
    Subject {
        variable: Some(Variable::Made(ItemId::new(LIST))),
        holder,
        furni: picked(&[LAMP]),
        users: UserSource::Trigger,
        cell: None,
    }
}

/// Finds everybody who is there.
fn everybody() -> Setup {
    Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::Sorts(Sorts::of(1)),
    })
}

fn gives(holder: Holder) -> Setup {
    effect(Deed::Give {
        what: of(holder),
        number: Operand::default(),
        replaces: false,
    })
}

/// Does something with the rows of such a table, by the client's number for that. A row that is put in has this for `a`.
fn handles(holder: Holder, what: i32, number: i64) -> Setup {
    effect(handling(holder, what, number))
}

fn handling(holder: Holder, what: i32, number: i64) -> Deed {
    let (code, source) = match holder {
        Holder::Furni => (0, 100),
        Holder::Room => (1, 0),
        Holder::User => (2, 0),
        Holder::Context => (3, 0),
    };
    let text = format!(
        r#"{{"variableType":{code},"variableItemId":{LIST},"operation":{what},"ownerSource":{source},
            "fieldInputs":{{"1":{{"value":"{number}"}}}},"itemIds":[{LAMP}]}}"#
    );
    Deed::Tabulate(Box::new(Upkeep::read(&text).unwrap().0))
}

const APPENDS: i32 = 0;
const REMOVES_FIRST: i32 = 4;
const CLEARS: i32 = 8;
const SHUFFLES: i32 = 10;

fn address(text: &str) -> Address {
    serde_json::from_str(text).unwrap()
}

/// Has a message say what the number in some row and column is.
fn writes(name: &str, what: Subject) -> Setup {
    Setup::Extra(Extra::Insert(Insert {
        name: name.to_owned(),
        what: Written::Number {
            what,
            in_words: false,
        },
        is_every: false,
        between: String::new(),
    }))
}

/// A stack that says what is in the first two rows.
fn answers(holder: Holder) -> [Setup; 4] {
    let cell = |row| Subject {
        cell: Some(address(&format!(r#"{{"value":{row},"fieldId":1}}"#))),
        ..of(holder)
    };
    [
        says("what"),
        writes("one", cell(0)),
        writes("two", cell(1)),
        effect(tells("$(one) $(two).")),
    ]
}

/// What everybody is told when somebody says something, but for that.
fn answer(stage: &mut Stage, visit: VisitId, ear: &Ear, text: &str) -> Vec<String> {
    ear.take();
    stage.say(visit, text);
    let mut heard = news(ear);
    heard.retain(|line| line.contains(" whispers "));
    let words = heard
        .iter()
        .filter_map(|line| line.split_once(" whispers "));
    words.map(|(_, words)| words.to_owned()).collect()
}

/// What was written down of tables since last asked: the rows there are, and which of them may have changed.
type Noted = (Keeper, Option<(Vec<i64>, Option<Vec<u16>>)>);

fn rows(table: &Table) -> Vec<i64> {
    let rows = table.rows();
    rows.map(|(_, row)| table.numbers(row).next().unwrap().1)
        .collect()
}

fn noted(stage: &Stage) -> Vec<Noted> {
    let entries = stage.pages.take_all().into_iter();
    let tables = entries.filter_map(|entry| match entry {
        Entry::Variable(VariableEntry::Tabled(keeper, id, entry)) => {
            assert_eq!(id.get(), LIST);
            Some((keeper, Some((rows(&entry.table), entry.touched))))
        }
        Entry::Variable(VariableEntry::Untabled(keeper, _)) => Some((keeper, None)),
        Entry::Variable(entry) => panic!("it is no table: {entry:?}"),
        _ => None,
    });
    tables.collect()
}

fn stored(numbers: &[i64]) -> StoredRows {
    let rows = (0..).zip(numbers);
    StoredRows {
        length: i32::try_from(numbers.len()).unwrap(),
        rows: rows
            .map(|(place, &number)| (place, vec![(1, number), (2, 0)]))
            .collect(),
    }
}

fn reopened(stacks: &[&[Setup]], kept: Vec<(Keeper, i32, StoredRows)>) -> Stage {
    let mut stage = Stage::with(stacks);
    let kept = kept.into_iter();
    let kept = kept.map(|(keeper, id, rows)| (keeper, ItemId::new(id), rows));
    stage.room = stage.room.with_tables(kept);
    stage
}

#[test]
fn a_table_is_written_down_row_by_row_and_is_there_again() {
    let user = Holder::User;
    let made = [makes(user, Lasting::Always), says("get"), gives(user)];
    let adds = [says("add"), handles(user, APPENDS, 7)];
    let drops = [says("drop"), handles(user, REMOVES_FIRST, 0)];
    let answers = answers(user);
    let stacks: [&[Setup]; 4] = [&made, &adds, &drops, &answers];
    let mut stage = Stage::with(&stacks);
    let (visit, ear) = enter(&mut stage.room, 2);

    stage.say(visit, "add");
    assert_eq!(noted(&stage), [], "they have none yet");
    stage.say(visit, "get");
    assert_eq!(noted(&stage), [(GUEST, Some((vec![], None)))]);
    stage.say(visit, "add");
    let one = (GUEST, Some((vec![7], Some(vec![0]))));
    assert_eq!(noted(&stage), [one]);
    stage.say(visit, "add");
    noted(&stage);
    stage.say(visit, "drop");
    let moved = (GUEST, Some((vec![7], Some(vec![0, 1]))));
    assert_eq!(noted(&stage), [moved], "the second has moved up");
    stage.ticks(2, &ear);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["7 ."]);

    let kept = vec![(GUEST, LIST, stored(&[4, -5]))];
    let mut stage = reopened(&stacks, kept);
    let (visit, ear) = enter(&mut stage.room, 2);
    assert_eq!(noted(&stage), []);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["4 -5."]);
}

#[test]
fn a_table_that_was_not_for_good_goes_with_whoever_has_it() {
    let user = Holder::User;
    let made = [makes(user, Lasting::Visit), says("get"), gives(user)];
    let adds = [says("add"), handles(user, APPENDS, 7)];
    let answers = answers(user);
    let mut stage = Stage::with(&[&made, &adds, &answers]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "get");
    stage.say(visit, "add");
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["7 ."]);
    stage.room.apply(Command::Leave(visit));
    let (visit, ear) = enter(&mut stage.room, 2);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), [" ."]);
    assert_eq!(noted(&stage), []);
}

#[test]
fn a_table_that_nothing_makes_any_more_is_forgotten() {
    let lamp = Keeper::Piece(ItemId::new(LAMP));
    let gone = Keeper::Piece(ItemId::new(77));
    let made = [makes(Holder::Furni, Lasting::Always)];
    let answers = answers(Holder::Furni);
    let kept = vec![
        (lamp, LIST, stored(&[1, 2])),
        (gone, LIST, stored(&[3])),
        (lamp, 99, stored(&[4])),
        // This has more rows than there is room for, and is left alone.
        (
            Keeper::Piece(ItemId::new(CARPET)),
            LIST,
            stored(&[1, 2, 3, 4]),
        ),
    ];
    let mut stage = reopened(&[&made, &answers], kept);
    assert_eq!(noted(&stage), [(gone, None), (lamp, None)]);
    let (owner, ear) = stage.enter_owner();
    assert_eq!(answer(&mut stage, owner, &ear, "what"), ["1 2."]);

    stage.pages.take_all();
    stage.room.apply(Command::PickUp(owner, ItemId::new(LAMP)));
    assert_eq!(noted(&stage), [(lamp, None)]);
    stage.room.apply(Command::PickUp(owner, ItemId::new(LIST)));
    let entries = stage.pages.take_all();
    let gone = VariableEntry::Gone(ItemId::new(LIST), Holder::Furni);
    let is_gone = |entry: &Entry| matches!(entry, Entry::Variable(entry) if *entry == gone);
    assert!(entries.iter().any(is_gone));
}

#[test]
fn a_table_that_nobody_can_read_is_left_as_it_is() {
    let room = Holder::Room;
    let made = [
        makes(room, Lasting::Always),
        says("add"),
        handles(room, APPENDS, 7),
    ];
    let answers = answers(room);
    let kept = vec![(Keeper::Room, LIST, stored(&[1, 2, 3, 4]))];
    let mut stage = reopened(&[&made, &answers], kept);
    let (owner, ear) = stage.enter_owner();
    stage.say(owner, "add");
    assert_eq!(answer(&mut stage, owner, &ear, "what"), [" ."]);
    let narrower = described(3, r#"{"id":1,"name":"a","order":0}"#);
    let answer = set(&mut stage, (owner, &ear), 10, &narrower);
    assert!(answer.starts_with("not set: "), "{answer}");
    assert_eq!(noted(&stage), [], "somebody may still put it right");

    let user = Holder::User;
    let made = [makes(user, Lasting::Always), says("get"), gives(user)];
    let kept = vec![(GUEST, LIST, stored(&[1, 2, 3, 4]))];
    let mut stage = reopened(&[&made], kept);
    let (visit, _) = enter(&mut stage.room, 2);
    stage.say(visit, "get");
    assert_eq!(noted(&stage), []);
}

/// Sets the box that makes the table anew, and says what the owner is told of that.
fn set(stage: &mut Stage, (owner, ear): (VisitId, &Ear), lasts: i32, text: &str) -> String {
    ear.take();
    let form = Form {
        text: text.to_owned(),
        numbers: vec![lasts],
        ..Form::default()
    };
    let form = Some(Box::new(form));
    let id = ItemId::new(LIST);
    let set = WiredCommand::SetBox(owner, id, Family::Maker, form);
    stage.room.apply(set.into());
    ear.take().remove(0)
}

fn described(most: u16, fields: &str) -> String {
    format!(
        r#"{{"name":"list","valueShape":"array","arrayFormat":"record","arrayMode":"list","maxEntries":{most},
            "nextFieldId":0,"fields":[{fields}]}}"#
    )
}

#[test]
fn a_table_with_something_in_it_can_only_grow() {
    let made = [makes(Holder::Room, Lasting::Always)];
    let answers = answers(Holder::Room);
    let clears = [says("clear"), handles(Holder::Room, CLEARS, 0)];
    let adds = [says("add"), handles(Holder::Room, APPENDS, 9)];
    let stacks: [&[Setup]; 4] = [&made, &answers, &clears, &adds];
    let mut stage = reopened(&stacks, vec![(Keeper::Room, LIST, stored(&[5, 6]))]);
    let (owner, ear) = stage.enter_owner();
    let a = r#"{"id":1,"name":"a","order":0}"#;
    let b = r#"{"id":2,"name":"b","order":1}"#;
    let c = r#"{"id":4,"name":"c","order":2}"#;
    let own = 10;

    let who = (owner, &ear);
    for (lasts, text) in [
        (own, described(3, a)),
        (own, described(2, &[a, b].join(","))),
        (own, "list".to_owned()),
        // This one would not be for good any more.
        (0, described(3, &[a, b].join(","))),
    ] {
        let answer = set(&mut stage, who, lasts, &text);
        assert!(answer.starts_with("not set: "), "{text}: {answer}");
    }
    let wider = described(9, &[a, b, c].join(","));
    assert_eq!(set(&mut stage, who, own, &wider), "set");
    assert_eq!(noted(&stage), [], "what is there stays as it is written");
    assert_eq!(answer(&mut stage, owner, &ear, "what"), ["5 6."]);

    stage.say(owner, "clear");
    assert_eq!(noted(&stage).len(), 1);
    stage.ticks(4, &ear);
    assert_eq!(set(&mut stage, who, own, &described(1, a)), "set");
    stage.say(owner, "add");
    stage.say(owner, "add");
    assert_eq!(answer(&mut stage, owner, &ear, "what"), ["9 ."]);
}

#[test]
fn a_table_gets_no_bigger_than_the_hotel_lets_it() {
    let made = [makes(Holder::Room, Lasting::Always)];
    let answers = answers(Holder::Room);
    let adds = [says("add"), handles(Holder::Room, APPENDS, 9)];
    let floor = vec![piece(LAMP, "default", 3, FURNITURE, 0.1)];
    let limits = FormLimits {
        tables: TableLimits {
            cells: 3,
            ..TableLimits::default()
        },
        ..FormLimits::default()
    };
    let rules = WiredRules {
        limits,
        ..WiredRules::default()
    };
    let mut stage = Stage::by(rules, floor, &[&made, &answers, &adds]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "add");
    stage.say(visit, "add");
    assert_eq!(noted(&stage).len(), 1, "a row has two numbers");
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["9 ."]);
}

#[test]
fn rows_are_shuffled_by_chance() {
    let made = [makes(Holder::Room, Lasting::Always)];
    let shuffles = [says("mix"), handles(Holder::Room, SHUFFLES, 0)];
    let kept = vec![(Keeper::Room, LIST, stored(&[1, 2, 3]))];
    let mut stage = reopened(&[&made, &shuffles], kept);
    let (visit, ear) = enter(&mut stage.room, 2);
    let mut seen = Vec::new();
    for _ in 0..60 {
        stage.say(visit, "mix");
        stage.ticks(2, &ear);
        for (_, noted) in noted(&stage) {
            let (rows, touched) = noted.unwrap();
            assert_eq!(touched, Some(vec![0, 1, 2]));
            if !seen.contains(&rows) {
                seen.push(rows);
            }
        }
    }
    assert_eq!(seen.len(), 6, "every order there is: {seen:?}");
}

/// Marks the row that has a number for `a`, under the name of the box with the number 21.
fn marks(number: i64) -> Setup {
    marks_any(&[(1, number)])
}

/// The same with a number in any of these columns.
fn marks_any(numbers: &[(i32, i64)]) -> Setup {
    let criteria = numbers.iter().map(|(column, number)| {
        format!(r#"{{"fieldId":{column},"comparison":2,"reference":{{"value":"{number}"}}}}"#)
    });
    let criteria: Vec<String> = criteria.collect();
    let text = format!(
        r#"{{"variableType":1,"variableItemId":{LIST},"contextVariableItemId":21,"captureMode":1,"criteriaMode":1,
            "criteria":[{}]}}"#,
        criteria.join(",")
    );
    Setup::Extra(Extra::Bookmark(Box::new(Bookmark::read(&text).unwrap())))
}

/// What there is to know of the marked row, or a number in it.
fn marked(what: &str) -> Subject {
    Subject {
        variable: Some(Variable::BuiltIn(format!("number.{what}"))),
        holder: Holder::Context,
        ..of(Holder::Context)
    }
}

/// What a stack says it knows of the row it has marked, having done these things in a room whose list has 1, 2 and 3 in
/// it.
fn knows(what: &str, does: &[Setup]) -> String {
    let made = [makes(Holder::Room, Lasting::Always)];
    let names = [says("nothing"), makes_for_a_stack()];
    let says_it = [writes("it", marked(what)), effect(tells("$(it)."))];
    let stack = [&[says("go")], does, &says_it].concat();
    let kept = vec![(Keeper::Room, LIST, stored(&[1, 2, 3]))];
    let mut stage = reopened(&[&made, &names, &stack], kept);
    let (visit, ear) = enter(&mut stage.room, 2);
    answer(&mut stage, visit, &ear, "go").concat()
}

#[test]
fn a_mark_goes_along_with_its_row() {
    let drops = || handles(Holder::Room, REMOVES_FIRST, 0);
    assert_eq!(knows("index", &[marks(3)]), "2.");
    assert_eq!(knows("index", &[marks(3), drops()]), "1.");
    assert_eq!(knows("a", &[marks(3), drops()]), "3.");
    assert_eq!(knows("length", &[marks(3), drops()]), "2.");

    // Of one that has been taken out only the mark is left.
    assert_eq!(knows("found", &[marks(1), drops()]), "1.");
    assert_eq!(knows("occupied", &[marks(1), drops()]), "0.");
    assert_eq!(knows("index", &[marks(1), drops()]), "0.");
    assert_eq!(knows("a", &[marks(1), drops()]), ".");
}

#[test]
fn a_mark_without_a_row_says_so() {
    assert_eq!(knows("found", &[marks(9)]), "0.");
    assert_eq!(knows("index", &[marks(9)]), "-1.");
    assert_eq!(knows("length", &[marks(9)]), "3.");
    assert_eq!(knows("a", &[marks(9)]), ".");
    // There is no column 9. It only matters if nothing else is met before.
    assert_eq!(knows("index", &[marks_any(&[(1, 3), (9, 0)])]), "2.");
    assert_eq!(knows("index", &[marks_any(&[(9, 0), (1, 3)])]), "-1.");
    // Two in one stack would mark something under the same name.
    assert_eq!(knows("found", &[marks(1), marks(2)]), "0.");
    assert_eq!(knows("length", &[marks(1), marks(2)]), "0.");
}

#[test]
fn a_number_in_a_marked_row_is_changed_by_its_name() {
    let adds = |what| {
        effect(Deed::Change {
            what,
            operation: Operation::Add,
            by: Operand {
                number: 40,
                ..Operand::default()
            },
        })
    };
    assert_eq!(knows("a", &[marks(3), adds(marked("A"))]), "43.");
    assert_eq!(knows("index", &[marks(3), adds(marked("index"))]), "2.");
}

/// The room most tables are borrowed from, and the box that makes them there.
const BANK: SharedId = SharedId {
    room: 7,
    item: ItemId::new(70),
};

/// What the bank offers if its list has room for so many rows.
fn offer(most: u16) -> Arc<Offer> {
    let made = maker(Holder::Room, Lasting::Shared).laid_out(Some(layout(most)));
    let offered = Offered {
        item: BANK.item,
        made,
        lent: Lent::default(),
    };
    Arc::new(Offer {
        room: BANK.room,
        owner: OWNER.into(),
        variables: vec![offered],
        notices: Vec::new(),
    })
}

/// A room that has the list of the bank be one of its own, with these numbers in it.
fn borrower(numbers: &[i64]) -> Stage {
    borrower_from(offer(3), numbers)
}

/// The same where the bank offers this, whatever the box here says.
fn borrower_from(offer: Arc<Offer>, numbers: &[i64]) -> Stage {
    let unset = Reference::new(Holder::Room, "borrowed".to_owned(), false);
    let borrows = Setup::Reference(Reference {
        of: BANK,
        is_read_only: false,
        made: unset.made.clone().laid_out(Some(layout(3))),
        ..unset
    });
    let adds = [says("add"), handles(Holder::Room, APPENDS, 7)];
    let settings = Settings {
        owner: owner(),
        ..Settings::default()
    };
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.1);
    let answers = answers(Holder::Room);
    let mut stage = Stage::numbered(1, settings, vec![lamp], &[&[borrows], &adds, &answers]);
    let loan = Loan {
        offers: vec![offer],
        variables: [BANK].into(),
        held: Vec::new(),
        tables: vec![(BANK, Keeper::Room, stored(numbers))],
    };
    stage.room = stage.room.with_loan(loan);
    stage
}

/// What the room has told the hotel of tables that others go by.
fn told(stage: &Stage) -> Vec<(Keeper, Vec<i64>)> {
    let entries = stage.pages.take_all().into_iter();
    let shared = entries.filter_map(|entry| match entry {
        Entry::Shared(SharedNews {
            of,
            what: Told::Tabled(keeper, table, _),
        }) if of == BANK => Some((keeper, rows(&table))),
        Entry::Shared(news) => panic!("it is something else: {news:?}"),
        Entry::Variable(entry) => panic!("it is not this room's: {entry:?}"),
        _ => None,
    });
    shared.collect()
}

fn hears(stage: &mut Stage, numbers: &[i64], is_own: bool) {
    let table = Table::stored(Arc::new(layout(3)), stored(numbers), 100).unwrap();
    let news = SharedNews {
        of: BANK,
        what: Told::Tabled(Keeper::Room, Arc::new(table), 0),
    };
    stage.room.apply(WiredCommand::HearOf(news, is_own).into());
}

#[test]
fn rooms_go_by_the_table_that_was_told_of_last() {
    let mut stage = borrower(&[4]);
    let (visit, ear) = enter(&mut stage.room, 2);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["4 ."]);
    stage.pages.take_all();
    stage.say(visit, "add");
    assert_eq!(told(&stage), [(Keeper::Room, vec![4, 7])]);

    // Another room has written before the hotel heard of it.
    hears(&mut stage, &[1, 1], false);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["4 7."]);
    hears(&mut stage, &[4, 7], true);
    hears(&mut stage, &[2, 2], false);
    stage.ticks(12, &ear);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["2 2."]);
}

#[test]
fn a_table_that_is_laid_out_anew_elsewhere_is_nothing_here() {
    let mut stage = borrower(&[4]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.room.apply(WiredCommand::NoteOffer(offer(9)).into());
    stage.pages.take_all();
    stage.say(visit, "add");
    assert_eq!(told(&stage), []);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), [" ."]);
    stage.room.apply(WiredCommand::NoteOffer(offer(3)).into());
    stage.ticks(12, &ear);
    assert_eq!(answer(&mut stage, visit, &ear, "what"), ["4 ."]);
}

#[test]
fn a_late_effect_has_the_table_of_its_occasion_with_it() {
    let occasion = Holder::Context;
    let made = [makes(occasion, Lasting::Visit)];
    let first = Subject {
        cell: Some(address(r#"{"value":0,"fieldId":1}"#)),
        ..of(occasion)
    };
    let stack = [
        says("go"),
        gives(occasion),
        handles(occasion, APPENDS, 7),
        writes("one", first),
        after(2, tells("$(one).")),
    ];
    let mut stage = Stage::with(&[&made, &stack]);
    let (visit, ear) = enter(&mut stage.room, 2);
    assert_eq!(answer(&mut stage, visit, &ear, "go"), [""; 0]);
    let later = stage.ticks(6, &ear).concat();
    let told = later
        .iter()
        .filter_map(|line| line.split_once(" whispers "));
    assert_eq!(told.map(|(_, words)| words).collect::<Vec<_>>(), ["7."]);
    assert_eq!(noted(&stage), [], "nothing of it is for good");
}

#[test]
fn numbers_in_a_table_are_told_by_the_names_of_their_column() {
    let holder = Holder::Room;
    let names = |text: &str, column| Setup::Extra(Extra::Captions(Captions::new(text, column)));
    let made = [
        makes(holder, Lasting::Always),
        // What is said of the variable itself, or of another column, is not about this one.
        names("7=itself", 0),
        names("7=other", 2),
        names("7=lucky number\n8=", 1),
        names("7=second\n_=many", 1),
    ];
    let cell = |row| Subject {
        cell: Some(address(&format!(r#"{{"value":{row},"fieldId":1}}"#))),
        ..of(holder)
    };
    let asks = [
        says("what"),
        writes("a", cell(0)),
        writes("b", cell(1)),
        writes("c", cell(2)),
        effect(tells("$(a),$(b),$(c).")),
    ];
    let mut stage = reopened(
        &[&made, &asks],
        vec![(Keeper::Room, LIST, stored(&[7, 8, 5]))],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    let told = answer(&mut stage, visit, &ear, "what");
    assert_eq!(told, ["lucky\u{a0}number,,many."]);
}

#[test]
fn a_table_is_that_of_whoever_set_it_off_if_nobody_was_walked_up_to() {
    let user = Holder::User;
    let reached = Subject {
        users: UserSource::Reached,
        ..of(user)
    };
    let gives = effect(Deed::Give {
        what: reached,
        number: Operand::default(),
        replaces: false,
    });
    let mut stage = Stage::with(&[&[makes(user, Lasting::Always), says("get"), gives]]);
    let (visit, _) = enter(&mut stage.room, 2);
    stage.say(visit, "get");
    assert_eq!(noted(&stage), [(GUEST, Some((vec![], None)))]);
}

#[test]
fn an_effect_about_too_many_does_nothing() {
    let to_all = Subject {
        users: UserSource::Selector,
        ..of(Holder::User)
    };
    let made = [
        makes(Holder::User, Lasting::Always),
        says("get"),
        everybody(),
        effect(Deed::Give {
            what: to_all,
            number: Operand::default(),
            replaces: false,
        }),
    ];
    let limits = |tables| FormLimits {
        tables: TableLimits {
            tables,
            ..TableLimits::default()
        },
        ..FormLimits::default()
    };
    let given = |tables| {
        let rules = WiredRules {
            limits: limits(tables),
            ..WiredRules::default()
        };
        let mut stage = Stage::by(rules, Vec::new(), &[&made]);
        let (visit, _) = enter(&mut stage.room, 2);
        enter(&mut stage.room, 3);
        stage.say(visit, "get");
        noted(&stage).len()
    };
    assert_eq!(given(2), 2);
    assert_eq!(given(1), 0);
}

#[test]
fn a_room_that_was_closed_while_a_table_got_wider_has_all_of_it_once_its_box_is_set() {
    // The bank has room for nine by now, and the box here still says three.
    let mut stage = borrower_from(offer(9), &[4, 5]);
    let (owner, ear) = stage.enter_owner();
    assert_eq!(answer(&mut stage, owner, &ear, "what"), [" ."]);
    let form = Form {
        text: "borrowed".to_owned(),
        numbers: vec![0],
        variables: vec!["room:70".to_owned()],
        ..Form::default()
    };
    let form = Some((Family::Maker, Box::new(form)));
    let neighbours = Arc::new([Neighbour::new("Bank", (*offer(9)).clone())]);
    let set = WiredCommand::Consult(owner, ItemId::new(LIST), form, neighbours);
    stage.room.apply(set.into());
    assert_eq!(answer(&mut stage, owner, &ear, "what"), ["4 5."]);
    stage.pages.take_all();
    stage.say(owner, "add");
    assert_eq!(told(&stage), [(Keeper::Room, vec![4, 5, 7])]);
}

#[test]
fn a_table_that_others_changed_before_they_heard_of_its_new_columns_gets_them() {
    let made = [makes(Holder::Room, Lasting::Shared)];
    let mut stage = Stage::numbered(BANK.room, Settings::default(), Vec::new(), &[&made]);
    enter(&mut stage.room, 2);
    stage.pages.take_all();
    let of = SharedId {
        item: ItemId::new(LIST),
        ..BANK
    };
    let mut hears = |most| {
        let table = Table::stored(Arc::new(layout(most)), stored(&[4]), 100).unwrap();
        let what = Told::Tabled(Keeper::Room, Arc::new(table), 0);
        let news = WiredCommand::HearOf(SharedNews { of, what }, false);
        stage.room.apply(news.into());
        let entries = stage.pages.take_all().into_iter();
        let shared = entries.filter_map(|entry| match entry {
            Entry::Shared(SharedNews {
                what: Told::Tabled(_, table, _),
                ..
            }) => Some((table.layout().most, rows(&table))),
            _ => None,
        });
        shared.collect::<Vec<_>>()
    };
    assert_eq!(hears(3), []);
    assert_eq!(hears(2), [(3, vec![4])], "everybody is told how it is now");
}
