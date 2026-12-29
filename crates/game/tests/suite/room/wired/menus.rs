//! Menus that boxes make, and what somebody chooses in them.

use std::sync::Arc;

use polaris_game::furniture::wired::{
    Button, ButtonChoice, Deed, Enlisting, Extra, Family, Form, Happening, Holder, Insert, Lasting,
    Maker, Message, Notice, Operand, Play, Setup, Side, Sport, Subject, Trigger, UserSource,
    Variable, Words, Written,
};
use polaris_game::furniture::{Mount, WallItem, WallPlace};
use polaris_game::{
    Arrangement, Census, Command, ItemId, Licence, MenuOf, Order, Telling, VisitId, WiredCommand,
};
use polaris_runtime::Room as _;

use super::super::riding::horse;
use super::super::stage::{Ear, at, enter, numbered, settle};
use super::bots::robbie;
use super::{FURNITURE, LAMP, STACK, Stage, effect, news, picked, piece, says, tells};

/// The place of the first clause that says whether a button is seen, and of the first that says whether it works.
const SEEN: usize = 1;
const WORKS: usize = 8;

/// The numbers of the form that nobody has touched.
fn usual() -> [i32; 50] {
    Button::default().numbers
}

/// A button on whatever these numbers say, that are others than usual.
fn button(
    name: &str,
    numbers: &[(usize, i32)],
    variables: &[(usize, Variable, UserSource)],
) -> Button {
    let mut button = Button {
        name: name.to_owned(),
        label: format!("{name}!"),
        ..Button::default()
    };
    for &(index, number) in numbers {
        button.numbers[index] = number;
    }
    for (slot, variable, users) in variables {
        button.variables[*slot] = Some(variable.clone());
        button.users[*slot] = *users;
    }
    button
}

fn on_menu(button: Button) -> Setup {
    Setup::Extra(Extra::Button(Box::new(button)))
}

fn on_furniture(name: &str) -> Button {
    button(name, &[(0, 0)], &[])
}

fn chosen(is_for_people: bool, name: &str) -> Setup {
    Setup::Trigger(Trigger::Happens(Happening::ChoosesButton(ButtonChoice {
        is_for_people,
        button: name.to_owned(),
    })))
}

fn makes(of: Holder) -> Setup {
    Setup::Maker(Maker {
        table: None,
        of,
        name: "points".to_owned(),
        has_value: true,
        lasts: Lasting::Visit,
    })
}

/// A variable that the box with this number makes.
fn made(id: i32) -> Variable {
    Variable::Made(ItemId::new(id))
}

/// Two people in a room with some stacks. The first is the one who clicks, and stands at 1,0.
struct Two {
    stage: Stage,
    first: VisitId,
    second: VisitId,
    own: Ear,
    theirs: Ear,
}

impl Two {
    fn with(stacks: &[&[Setup]]) -> Self {
        Self::on(Stage::with(stacks))
    }

    fn on(mut stage: Stage) -> Self {
        let (first, own) = enter(&mut stage.room, 2);
        settle(&mut stage.room, first, at(1, 0));
        let (second, theirs) = enter(&mut stage.room, 3);
        own.take();
        Self {
            stage,
            first,
            second,
            own,
            theirs,
        }
    }

    fn does(&mut self, command: impl Into<Command<Ear>>) -> Vec<String> {
        self.own.take();
        self.stage.room.apply(command.into());
        news(&self.own)
    }

    /// The menu about whoever goes by a number, as the first sees it.
    fn menu(&mut self, unit: i32) -> String {
        let heard = self.does(WiredCommand::Tap(self.first, unit, Telling::ForMenu));
        let menu = heard.last().cloned().unwrap_or_default();
        let (_, rows) = menu.split_once("opens: true:").unwrap();
        rows.trim().to_owned()
    }

    fn chooses(&mut self, of: MenuOf, button: i32) -> Vec<String> {
        self.does(WiredCommand::Choose(self.first, of, ItemId::new(button)))
    }

    fn clicks(&mut self, item: i32) -> Vec<String> {
        self.does(Command::Click(self.first, ItemId::new(item)))
    }
}

#[test]
fn a_menu_has_the_buttons_of_the_room_from_the_floor_up() {
    let nothing = Setup::Extra(Extra::Button(Box::default()));
    let mut two = Two::with(&[
        &[says("x"), on_menu(button("high", &[], &[]))],
        &[
            on_menu(button("low", &[], &[])),
            nothing,
            on_menu(on_furniture("lamp")),
        ],
    ]);
    // The one that is not set is not there, and that for furniture is in another menu.
    assert_eq!(two.menu(1), "20=low! 11=high!");
}

#[test]
fn a_menu_is_told_about_furniture_that_was_clicked() {
    let mut on_floor = on_furniture("lamp");
    on_floor.numbers[44] = 0;
    let mut two = Two::with(&[&[says("x"), on_menu(on_floor)]]);
    assert_eq!(two.clicks(LAMP), ["menu of piece 1: 11=lamp!"]);
    let mut two = Two::with(&[&[says("x"), on_menu(button("wave", &[], &[]))]]);
    assert_eq!(two.clicks(LAMP), [""; 0], "there is nothing in it");
}

#[test]
fn what_hangs_on_a_wall_goes_by_its_number_below_zero() {
    let mut on_walls = on_furniture("window");
    on_walls.numbers[43] = 0;
    let setups = [
        (ItemId::new(10), chosen(false, "window")),
        (ItemId::new(11), on_menu(on_walls)),
        (ItemId::new(12), effect(tells("chosen"))),
    ];
    let mut floor = vec![piece(LAMP, "default", 3, FURNITURE, 0.1)];
    for (id, setup) in &setups {
        let mut laid = piece(
            id.get(),
            super::behaviour(setup),
            1,
            STACK,
            f64::from(id.get()),
        );
        let definition = Arc::make_mut(&mut laid.item.definition);
        definition.kind.nature = polaris_game::furniture::Nature::Wired(Some(setup.kind()));
        floor.push(laid);
    }
    let mut window = piece(5, "default", 2, FURNITURE, 0.0).item;
    Arc::make_mut(&mut window.definition).mount = Mount::Wall;
    let window = WallItem {
        item: window,
        place: WallPlace::parse(":w=1,1 l=1,1 l").unwrap(),
    };
    let settings = polaris_game::Settings::default();
    let (room, pages) = numbered(1, settings, Arrangement::new(floor, [window], false));
    let room = room.with_wired(setups, Arc::new(Census::default()));
    let mut two = Two::on(Stage { room, pages });
    assert_eq!(two.clicks(5), ["menu of piece -5: 11=window!"]);
    assert_eq!(two.clicks(LAMP), [""; 0]);
    assert_eq!(two.chooses(MenuOf::Piece(5), 11), [""; 0]);
    assert_eq!(two.chooses(MenuOf::Piece(-LAMP), 11), [""; 0]);
    let told = ["10=1 11=1 12=1", "0 whispers chosen"];
    assert_eq!(two.chooses(MenuOf::Piece(-5), 11), told);
}

#[test]
fn a_button_is_for_some_players_only() {
    // The second is in the team of the first, or in another.
    let whose = |whose| {
        let of = button("b", &[(48, whose)], &[]);
        Two::with(&[&[says("x"), on_menu(of)]])
    };
    let is_there = |two: &mut Two, unit| !two.menu(unit).is_empty();
    for (number, own, theirs) in [
        (0, true, true),
        (1, false, false),
        (2, false, true),
        (3, true, false),
        (4, false, false),
    ] {
        let mut two = whose(number);
        assert_eq!(
            (is_there(&mut two, 0), is_there(&mut two, 1)),
            (own, theirs),
            "{number}"
        );
    }
}

#[test]
fn a_button_can_be_for_those_in_a_team() {
    let joins = |team| {
        effect(Deed::Play(Play::Enlist(Enlisting {
            side: Side::of(team).unwrap(),
            sport: Sport::Wired,
            ..Enlisting::default()
        })))
    };
    let own = on_menu(button("own", &[(48, 1)], &[]));
    let others = on_menu(button("others", &[(48, 4)], &[]));
    let mut two = Two::with(&[
        &[says("red"), joins(1), own, others],
        &[says("blue"), joins(3)],
    ]);
    assert_eq!(two.menu(1), "", "nobody is in any");
    two.stage.say(two.second, "red");
    assert_eq!(
        two.menu(1),
        "13=others!",
        "they are in one, and the first is in none"
    );
    two.stage.say(two.first, "red");
    assert_eq!(two.menu(1), "12=own!");
    two.stage.say(two.first, "blue");
    assert_eq!(two.menu(1), "13=others!");
}

#[test]
fn a_button_can_be_for_bots_and_for_pets_of_ones_own() {
    let mine = on_menu(button("mine", &[(49, 1)], &[]));
    let not_mine = on_menu(button("not", &[(49, 2), (47, 0), (45, 0)], &[]));
    let no_pets = on_menu(button("none", &[(46, 0)], &[]));
    let mut stage = Stage::with(&[&[says("x"), mine, not_mine, no_pets]]);
    let (owner, _) = stage.enter_owner();
    let bot = Box::new(robbie(at(2, 2)).bot);
    let place = Command::PlaceBot(owner, bot, at(2, 2), Licence::default());
    stage.room.apply(place);
    let pet = Command::PlacePet(
        owner,
        Box::new(horse(true, false)),
        Some(at(3, 2)),
        Licence::default(),
    );
    stage.room.apply(pet);
    settle(&mut stage.room, owner, at(1, 2));
    let mut two = Two::on(stage);
    // The owner is 0, the bot 1 and the pet 2.
    assert_eq!(two.menu(1), "11=mine! 13=none!");
    assert_eq!(two.menu(2), "12=not!");
}

#[test]
fn a_clause_asks_for_a_variable_of_whoever_looks_or_was_clicked() {
    let sees = |users| {
        let numbers = [(SEEN, 1), (SEEN + 1, 0)];
        on_menu(button("b", &numbers, &[(0, made(10), users)]))
    };
    let gives = effect(Deed::Give {
        what: Subject {
            cell: None,
            variable: Some(made(10)),
            holder: Holder::User,
            furni: picked(&[]),
            users: UserSource::Trigger,
        },
        number: Operand {
            number: 5,
            ..Operand::default()
        },
        replaces: false,
    });
    let mut two = Two::with(&[
        &[
            makes(Holder::User),
            sees(UserSource::Trigger),
            sees(UserSource::Clicked),
        ],
        &[says("give"), gives],
    ]);
    assert_eq!(two.menu(1), "");
    two.stage.say(two.second, "give");
    assert_eq!(two.menu(1), "12=b!", "whoever was clicked has it");
    two.stage.say(two.first, "give");
    assert_eq!(two.menu(1), "11=b! 12=b!");
}

#[test]
fn a_clause_compares_in_every_way() {
    // The room has 0 of this until anybody writes to it.
    let compares = |order, number| {
        let numbers = [
            (SEEN, 1),
            (SEEN + 1, 2),
            (SEEN + 2, -10),
            (SEEN + 3, order),
            (SEEN + 5, number),
        ];
        on_menu(button("b", &numbers, &[(0, made(10), UserSource::Trigger)]))
    };
    for (order, holds) in [
        (0, [false, false, true]),
        (1, [false, true, false]),
        (2, [true, false, false]),
        (3, [false, true, true]),
        (4, [true, false, true]),
        (5, [true, true, false]),
        (6, [false, false, false]),
    ] {
        let is_there = [-1, 0, 1].map(|number| {
            let mut two = Two::with(&[&[makes(Holder::Room), compares(order, number)]]);
            !two.menu(1).is_empty()
        });
        assert_eq!(is_there, holds, "{order}");
    }
}

#[test]
fn a_clause_compares_with_another_variable() {
    let hand = || Variable::BuiltIn("@handitem_id".to_owned());
    // What somebody holds has to be as much as what whoever was clicked does.
    let numbers = [(SEEN, 1), (SEEN + 1, 2), (SEEN + 4, 1), (SEEN + 6, 1)];
    let variables = [
        (0, hand(), UserSource::Trigger),
        (1, hand(), UserSource::Clicked),
    ];
    let mut two = Two::with(&[&[says("x"), on_menu(button("same", &numbers, &variables))]]);
    let holds = |two: &mut Two, visit, item| {
        two.stage
            .room
            .apply(Command::Order(visit, Order::Hold(item)));
    };
    let (first, second) = (two.first, two.second);
    holds(&mut two, first, 5);
    holds(&mut two, second, 6);
    assert_eq!(two.menu(1), "");
    holds(&mut two, second, 5);
    assert_eq!(two.menu(1), "11=same!");
}

#[test]
fn a_clause_can_be_about_the_piece_that_was_clicked() {
    let state = Variable::BuiltIn("@state".to_owned());
    let numbers = [
        (0, 0),
        (SEEN, 1),
        (SEEN + 1, 2),
        (SEEN + 2, 0),
        (SEEN + 5, 1),
    ];
    let of = button("on", &numbers, &[(0, state, UserSource::Trigger)]);
    let toggles = super::toggles(&[LAMP]);
    let mut two = Two::with(&[&[says("light"), on_menu(of), toggles]]);
    assert_eq!(two.clicks(LAMP), [""; 0]);
    two.stage.say(two.second, "light");
    assert_eq!(two.clicks(LAMP), ["menu of piece 1: 11=on!"]);
}

#[test]
fn a_button_that_does_not_work_is_there_and_cannot_be_chosen() {
    let hand = Variable::BuiltIn("@handitem_id".to_owned());
    let numbers = [(WORKS, 1), (WORKS + 1, 2), (WORKS + 5, 5)];
    let of = on_menu(button("b", &numbers, &[(2, hand, UserSource::Trigger)]));
    let mut two = Two::with(&[&[chosen(true, "b"), of, effect(tells("chosen"))]]);
    assert_eq!(two.menu(1), "11=b! (not now)");
    assert_eq!(two.chooses(MenuOf::Somebody(1), 11), [""; 0]);
    two.stage
        .room
        .apply(Command::Order(two.first, Order::Hold(5)));
    assert_eq!(two.menu(1), "11=b!");
    let told = ["10=1 11=1 12=1", "0 whispers chosen"];
    assert_eq!(two.chooses(MenuOf::Somebody(1), 11), told);
}

#[test]
fn whoever_was_clicked_is_somebody_boxes_can_be_about() {
    let tells_them = effect(Deed::Say {
        message: Message {
            text: "you".to_owned(),
            users: UserSource::Clicked,
            ..Message::default()
        },
        is_negative: false,
    });
    let mut two = Two::with(&[&[
        chosen(true, "wave"),
        on_menu(button("wave", &[], &[])),
        tells_them,
    ]]);
    two.theirs.take();
    two.chooses(MenuOf::Somebody(1), 11);
    assert_eq!(news(&two.theirs), ["10=1 11=1 12=1", "1 whispers you"]);
}

#[test]
fn only_the_trigger_for_a_button_goes_off() {
    let tells = |text| effect(tells(text));
    let mut two = Two::with(&[
        &[
            chosen(true, "wave"),
            on_menu(button("wave", &[], &[])),
            tells("wave"),
        ],
        &[
            chosen(false, "wave"),
            on_menu(on_furniture("wave")),
            tells("lamp"),
        ],
        &[chosen(true, "WAVE"), tells("other")],
        &[chosen(true, ""), tells("none")],
    ]);
    let whispers = |heard: Vec<String>| {
        let heard = heard.into_iter();
        heard
            .filter(|line| line.contains("whispers"))
            .collect::<Vec<_>>()
    };
    let heard = two.chooses(MenuOf::Somebody(1), 11);
    assert_eq!(whispers(heard), ["0 whispers wave"]);
    let heard = two.chooses(MenuOf::Piece(LAMP), 21);
    assert_eq!(whispers(heard), ["0 whispers lamp"]);
    // Neither is in the other menu, and what is no button is in none.
    for (of, button) in [
        (MenuOf::Piece(LAMP), 11),
        (MenuOf::Somebody(1), 21),
        (MenuOf::Somebody(9), 11),
        (MenuOf::Piece(99), 21),
        (MenuOf::Somebody(1), 12),
        (MenuOf::Somebody(1), 99),
    ] {
        assert_eq!(two.chooses(of, button), [""; 0], "{of:?} {button}");
    }
}

#[test]
fn things_are_written_into_what_is_on_a_button() {
    let mut greets = button("b", &[], &[]);
    greets.label = "%user% of %online_count%: $(who)".to_owned();
    let who = Setup::Extra(Extra::Insert(Insert {
        name: "who".to_owned(),
        what: Written::People(UserSource::Clicked),
        is_every: false,
        between: String::new(),
    }));
    let mut two = Two::with(&[&[says("x"), on_menu(greets), who]]);
    assert_eq!(two.menu(1), "11=user 2 of 7: user 3");
}

#[test]
fn a_menu_ends_somewhere() {
    let mut button = button("b", &[], &[]);
    button.label = "$(long)".to_owned();
    let long = Setup::Extra(Extra::Notice(Notice {
        name: "long".to_owned(),
        words: Words::Typed("x".repeat(400)),
    }));
    let mut two = Two::with(&[&[says("x"), on_menu(button), long]]);
    assert_eq!(two.menu(1), format!("11={}", "x".repeat(256)));
}

/// The answer to a form for a button.
fn sets(two: &mut (Stage, VisitId, Ear), id: i32, text: &str, numbers: &[i32]) -> Vec<String> {
    let label = text.split_once('\t').map_or("", |(_, label)| label);
    let form = Form {
        text: text.to_owned(),
        label: label.to_owned(),
        numbers: numbers.to_vec(),
        ..Form::default()
    };
    let (stage, owner, ear) = two;
    let set = WiredCommand::SetBox(*owner, ItemId::new(id), Family::Extra, Some(Box::new(form)));
    stage.room.apply(set.into());
    news(ear)
}

#[test]
fn a_button_is_there_once_in_each_menu() {
    let buttons = [
        on_menu(button("wave", &[], &[])),
        on_menu(Button::default()),
    ];
    let mut stage = Stage::with(&[&buttons]);
    let (owner, ear) = stage.enter_owner();
    let mut two = (stage, owner, ear);
    let refused = |why| format!("not set: wiredfurni.error.context_menu.{why}");
    let mut numbers = usual();
    assert_eq!(
        sets(&mut two, 11, "wave\tAgain", &numbers),
        [refused("duplicate_id")]
    );
    assert_eq!(
        sets(&mut two, 11, "no way\tText", &numbers),
        [refused("invalid_id")]
    );
    assert_eq!(
        sets(&mut two, 11, "Wave\tAgain", &numbers),
        ["set"],
        "that is another"
    );
    numbers[0] = 0;
    let told = [
        "set",
        "wired here: ; clicks are asked after; furniture has a menu",
    ];
    assert_eq!(sets(&mut two, 11, "wave\tAgain", &numbers), told);
    assert_eq!(
        sets(&mut two, 10, "wave\tItself", &usual()),
        ["set"],
        "itself does not count"
    );
    // It is about a variable that is not there.
    numbers[SEEN] = 1;
    assert_eq!(
        sets(&mut two, 11, "wave\tAgain", &numbers),
        [refused("invalid_predicate")]
    );
}

#[test]
fn a_trigger_waits_for_a_button_that_is_there() {
    let mut stage = Stage::with(&[&[
        chosen(true, ""),
        on_menu(button("wave", &[], &[])),
        on_menu(on_furniture("lamp")),
    ]]);
    let (owner, ear) = stage.enter_owner();
    let mut set = |text: &str, menu| {
        let form = Form {
            text: text.to_owned(),
            numbers: vec![menu],
            ..Form::default()
        };
        let set = WiredCommand::SetBox(
            owner,
            ItemId::new(10),
            Family::Trigger,
            Some(Box::new(form)),
        );
        stage.room.apply(set.into());
        news(&ear)
    };
    let refused = ["not set: wiredfurni.error.context_menu.invalid_item"];
    assert_eq!(set(" wave ", 1), ["set"]);
    assert_eq!(set("wave", 0), refused);
    assert_eq!(set("lamp", 0), ["set"]);
    assert_eq!(set("lamp", 1), refused);
    assert_eq!(set("", 1), ["set"]);
}
