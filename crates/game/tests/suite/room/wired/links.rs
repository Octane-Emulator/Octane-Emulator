//! Stacks that send things through Links, and those that something comes out of a Link for.

use polaris_game::furniture::wired::{
    Captions, Deed, Extra, Family, Form, FormLimits, Frame, Holder, Intake, Lasting, Letter,
    Listening, Maker, Message, Operand, Parcel, Pointer, Row, Selector, Setup, Signal, Sorts,
    Sought, Speaker, Subject, Taken, Trigger, UserSource, Variable, Worth,
};
use polaris_game::{
    Command, Delivery, Entry, ItemId, LinkRules, LinkStanding, LinkWish, Rights, Settings,
    Shipment, VisitId, WiredCommand, WiredRules,
};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, arrival, at, enter, tick};
use super::{
    FURNITURE, LAMP, OWNER, Stage, after, effect, makes_for_a_stack, news, owner, picked, piece,
    says, tells, toggles,
};

/// The Links there are.
const NORTH: i32 = 5;
const SOUTH: i32 = 6;

/// A room with a lamp and both Links, which something hears.
fn stage(stacks: &[&[Setup]]) -> Stage {
    by(LinkRules::default(), stacks)
}

fn by(links: LinkRules, stacks: &[&[Setup]]) -> Stage {
    opened(0, links, stacks)
}

/// The same room as it is another time it has been opened.
fn opened(seed: u64, links: LinkRules, stacks: &[&[Setup]]) -> Stage {
    let things = vec![
        piece(LAMP, "default", 3, FURNITURE, 0.0),
        piece(NORTH, "wf_link", 2, at(1, 3), 0.0),
        piece(SOUTH, "wf_link", 2, at(2, 3), 0.0),
    ];
    let settings = Settings {
        owner: owner(),
        seed,
        wired: WiredRules {
            links,
            ..WiredRules::default()
        },
        ..Settings::default()
    };
    let mut stage = Stage::opened(settings, things, stacks);
    let links = [NORTH, SOUTH].map(ItemId::new).to_vec();
    let connect = WiredCommand::ConnectLinks(i32::from(OWNER), links).into();
    stage.room.apply(connect);
    stage
}

fn letter(links: &[i32], text: &str) -> Deed {
    Deed::Message(Letter {
        links: picked(links),
        text: text.to_owned(),
        is_typed: true,
    })
}

fn hears(link: i32) -> Setup {
    Setup::Trigger(Trigger::Message(vec![ItemId::new(link)]))
}

/// Finds everybody.
fn everybody() -> Setup {
    Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::Sorts(Sorts::of(1)),
    })
}

/// Tells something to whoever a selector finds. Nobody has set it off, so there is no one else to tell.
fn announces(text: &str) -> Setup {
    effect(Deed::Say {
        message: Message {
            text: text.to_owned(),
            users: UserSource::Selector,
            ..Message::default()
        },
        is_negative: false,
    })
}

/// What has gone through Links since this was last asked.
fn sent(stage: &Stage) -> Vec<Shipment> {
    let entries = stage.pages.take_all().into_iter();
    let sent = entries.filter_map(|entry| match entry {
        Entry::Sent(shipment) => Some(shipment),
        _ => None,
    });
    sent.collect()
}

/// The texts of what has.
fn texts(stage: &Stage) -> Vec<String> {
    let text = |shipment: Shipment| match shipment.parcel {
        Parcel::Message(text) => text.to_string(),
        Parcel::Frame(rows) => format!("{rows:?}"),
    };
    sent(stage).into_iter().map(text).collect()
}

/// Something that somebody has a room send, with nothing about it yet that matters.
fn shipment(text: &str) -> Shipment {
    sent_from(0, text)
}

/// The same, sent the first thing in one that has been opened another time.
fn sent_from(seed: u64, text: &str) -> Shipment {
    let sends = effect(letter(&[NORTH], text));
    let mut other = opened(seed, LinkRules::default(), &[&[says("go"), sends]]);
    let (visit, _) = enter(&mut other.room, 2);
    other.say(visit, "go");
    sent(&other).remove(0)
}

/// Has something come out of a Link that was sent from room 7.
fn deliver(stage: &mut Stage, link: i32, shipment: &Shipment) {
    let delivery = Delivery {
        link: ItemId::new(link),
        shipment: shipment.clone(),
        from: 7,
    };
    stage
        .room
        .apply(WiredCommand::Deliver(Box::new(delivery)).into());
}

/// What people have been told in their ears.
fn whispered(ear: &Ear) -> Vec<String> {
    let mut heard = news(ear);
    heard.retain(|line| line.contains("whispers"));
    heard
}

#[test]
fn a_message_goes_through_every_link_that_anything_hears() {
    let sends = effect(letter(&[NORTH, SOUTH], "%user% said $(trigger_text)"));
    let mut stage = stage(&[&[says("go"), sends]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go on");
    assert_eq!(news(&ear), ["5=1 6=1 10=1 11=1", "0 says go on"]);
    let through: Vec<_> = sent(&stage)
        .into_iter()
        .map(|sent| (sent.link.get(), sent.owner, sent.hops, sent.parcel))
        .collect();
    let message = Parcel::message("%user% said go on");
    let owner = i32::from(OWNER);
    let expected = [NORTH, SOUTH].map(|link| (link, owner, 1, message.clone()));
    assert_eq!(through, expected);

    let connect = WiredCommand::ConnectLinks(owner, vec![ItemId::new(SOUTH)]).into();
    stage.room.apply(connect);
    tick(&mut stage.room);
    stage.say(visit, "go");
    assert!(!news(&ear)[0].contains("5="));
    let only: Vec<_> = sent(&stage).into_iter().map(|sent| sent.link).collect();
    assert_eq!(only, [ItemId::new(SOUTH)]);
}

#[test]
fn what_comes_out_of_a_link_sets_off_those_that_wait_for_that_one() {
    let mut stage = stage(&[
        &[
            hears(NORTH),
            everybody(),
            announces("north: $(trigger_text)"),
            toggles(&[LAMP]),
            effect(tells("nobody has done it")),
        ],
        &[hears(SOUTH), everybody(), announces("south")],
        &[says("post"), everybody(), announces("said")],
    ]);
    let (_, ear) = enter(&mut stage.room, 2);
    deliver(&mut stage, NORTH, &shipment("the post"));
    assert_eq!(
        news(&ear),
        [
            "item 5 is 1",
            "1=1 10=1 11=1 13=1 12=1",
            "0 whispers north: the post"
        ]
    );
}

#[test]
fn nothing_comes_out_of_a_link_that_is_not_there_or_somebody_elses() {
    let mut stage = stage(&[&[hears(NORTH), everybody(), announces("heard")]]);
    let (_, ear) = enter(&mut stage.room, 2);
    let sent = shipment("");
    deliver(&mut stage, LAMP, &sent);
    deliver(&mut stage, 99, &sent);
    let theirs = Shipment { owner: 9, ..sent };
    deliver(&mut stage, NORTH, &theirs);
    assert_eq!(news(&ear), Vec::<String>::new());
}

#[test]
fn something_goes_on_through_so_many_links_and_no_more() {
    let rules = LinkRules {
        hops: 3,
        ..LinkRules::default()
    };
    let sent_on = |hops| {
        let passes_on = effect(letter(&[SOUTH], "$(trigger_text)+"));
        let mut stage = by(rules, &[&[hears(NORTH), passes_on]]);
        enter(&mut stage.room, 2);
        let first = Shipment {
            hops,
            ..shipment("a")
        };
        deliver(&mut stage, NORTH, &first);
        tick(&mut stage.room);
        let sent = sent(&stage);
        sent.first().map(|sent| (sent.hops, sent.parcel.clone()))
    };
    assert_eq!(sent_on(2), Some((3, Parcel::message("a+"))));
    assert_eq!(sent_on(3), None);
}

#[test]
fn what_has_waited_has_come_through_no_links() {
    let mut stage = stage(&[&[hears(NORTH), after(1, letter(&[SOUTH], "$(trigger_text)"))]]);
    enter(&mut stage.room, 2);
    let first = Shipment {
        hops: 9,
        ..shipment("a")
    };
    deliver(&mut stage, NORTH, &first);
    assert_eq!(sent(&stage), []);
    tick(&mut stage.room);
    tick(&mut stage.room);
    let sent = sent(&stage);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].hops, 1);
}

#[test]
fn an_effect_goes_off_once_for_the_same_thing_however_it_comes_back() {
    let mut stage = stage(&[&[hears(NORTH), toggles(&[LAMP])]]);
    let (_, ear) = enter(&mut stage.room, 2);
    let first = shipment("");
    let lights = |stage: &mut Stage, sent: &Shipment| {
        deliver(stage, NORTH, sent);
        news(&ear).iter().any(|told| told.contains("1="))
    };
    assert!(lights(&mut stage, &first));
    let again = Shipment {
        hops: 5,
        ..first.clone()
    };
    assert!(!lights(&mut stage, &again));

    // Somebody has something else sent, right after that.
    let mut other = by(
        LinkRules::default(),
        &[&[says("go"), effect(letter(&[NORTH], ""))]],
    );
    let (visit, _) = enter(&mut other.room, 2);
    other.say(visit, "go");
    other.say(visit, "go");
    assert!(lights(&mut stage, &sent(&other)[1]));

    // What happens is counted anew once a room has closed, and is something else all the same.
    assert!(lights(&mut stage, &sent_from(1, "")));
    assert!(lights(&mut stage, &sent_from(2, "")));
}

#[test]
fn what_is_signalled_because_of_that_waits_for_what_was_signalled_first() {
    const ANTENNAS: [i32; 3] = [7, 8, 9];
    let signals = |antennas: &[i32]| {
        effect(Deed::Signal {
            signal: Signal {
                antennas: picked(antennas),
                ..Signal::default()
            },
            is_negative: false,
        })
    };
    let listens = |antenna: i32| {
        Setup::Trigger(Trigger::Signalled(Listening {
            antennas: picked(&[antenna]),
            channel: antenna,
        }))
    };
    let [first, second, third] = ANTENNAS;
    let mut things = vec![piece(NORTH, "wf_link", 2, at(1, 3), 0.0)];
    things.extend(ANTENNAS.map(|id| piece(id, "antenna", 2, at(2, 3), 0.0)));
    let stacks: [&[Setup]; 4] = [
        &[hears(NORTH), signals(&[first, second])],
        &[
            listens(first),
            signals(&[third]),
            everybody(),
            announces("first"),
        ],
        &[listens(second), everybody(), announces("second")],
        &[listens(third), everybody(), announces("third")],
    ];
    let mut stage = Stage::around(things, &stacks);
    let (_, ear) = enter(&mut stage.room, 2);
    deliver(&mut stage, NORTH, &shipment(""));
    let told = ["first", "second", "third"].map(|who| format!("0 whispers {who}"));
    assert_eq!(whispered(&ear), told);
}

#[test]
fn what_was_said_can_be_sent_on_as_it_was() {
    let passes_on = effect(Deed::Message(Letter {
        links: picked(&[SOUTH]),
        text: "typed".to_owned(),
        is_typed: false,
    }));
    let clicked = Setup::Trigger(Trigger::Clicks(picked(&[LAMP])));
    let stacks: [&[Setup]; 3] = [
        &[says("go"), passes_on.clone()],
        &[hears(NORTH), passes_on.clone()],
        &[clicked, passes_on],
    ];
    let mut stage = stage(&stacks);
    let (visit, _) = enter(&mut stage.room, 2);
    stage.say(visit, "go on");
    deliver(&mut stage, NORTH, &shipment("the post"));
    stage.room.apply(Command::Click(visit, ItemId::new(LAMP)));
    let sent = ["go on", "the post", "null"];
    assert_eq!(texts(&stage), sent, "there is nothing said in a click");
}

#[test]
fn a_room_sends_and_receives_so_much_in_a_second() {
    let rules = LinkRules {
        sends: 3,
        receives: 2,
        ..LinkRules::default()
    };
    let stacks: [&[Setup]; 2] = [
        &[says("go"), effect(letter(&[NORTH, SOUTH], "a"))],
        &[hears(NORTH), announces("heard")],
    ];
    let mut stage = by(rules, &stacks);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    stage.say(visit, "go");
    assert_eq!(sent(&stage).len(), 3);
    tick(&mut stage.room);
    stage.say(visit, "go");
    assert_eq!(sent(&stage).len(), 0, "it is not a second yet");
    tick(&mut stage.room);
    stage.say(visit, "go");
    assert_eq!(sent(&stage).len(), 2);

    news(&ear);
    let post = shipment("");
    for _ in 0..3 {
        deliver(&mut stage, NORTH, &post);
    }
    let lit = news(&ear);
    let lit = lit.iter().filter(|told| told.starts_with("item 5"));
    assert_eq!(lit.count(), 2);
}

#[test]
fn a_number_in_words_is_called_what_that_of_a_pointer_is() {
    let makes = |of, name: &str, lasts| {
        Setup::Maker(Maker {
            table: None,
            of,
            name: name.to_owned(),
            has_value: true,
            lasts,
        })
    };
    let what = |holder, id: i32| Subject {
        variable: Some(Variable::Made(ItemId::new(id))),
        holder,
        ..Subject::default()
    };
    let gives = |what, number| {
        effect(Deed::Give {
            what,
            number: Operand {
                number,
                ..Operand::default()
            },
            replaces: true,
        })
    };
    let row = |key: &str, id| Row {
        key: key.to_owned(),
        worth: Worth::InWords,
        number: 0,
        what: what(Holder::User, id),
    };
    let sends = effect(Deed::Frame(Frame {
        links: picked(&[NORTH]),
        rows: vec![row("itself", 10), row("pointer", 11)],
        furni: Vec::new(),
    }));
    let mut from = stage(&[
        &[
            makes(Holder::User, "points", Lasting::Always),
            Setup::Pointer(Pointer::new(
                Holder::User,
                "pointer".to_owned(),
                Some(ItemId::new(12)),
            )),
            makes(Holder::Context, "choice", Lasting::Visit),
            Setup::Extra(Extra::Captions(Captions::new("5=five", 0))),
        ],
        &[
            says("go"),
            gives(what(Holder::User, 10), 5),
            gives(what(Holder::Context, 12), 10),
            sends,
        ],
    ]);
    let (visit, _) = enter(&mut from.room, 2);
    from.say(visit, "go");
    let five = |key: &str| (key.to_owned(), "five".to_owned());
    let expected = Parcel::frame([five("itself"), five("pointer")]);
    assert_eq!(sent(&from).remove(0).parcel, expected);
}

#[test]
fn a_frame_takes_texts_and_numbers_along() {
    const NUMBER: i32 = 22;
    let row = |key: &str, worth, number| Row {
        key: key.to_owned(),
        worth,
        number,
        what: Subject::default(),
    };
    let rows = vec![
        row("n", Worth::Number, 12),
        row("t", Worth::Text("from %user%".to_owned()), 0),
        row("none", Worth::Variable, 0),
        row("w", Worth::InWords, 0),
    ];
    let sends = effect(Deed::Frame(Frame {
        links: picked(&[NORTH]),
        rows,
        furni: Vec::new(),
    }));
    let mut from = stage(&[&[says("go"), sends]]);
    let (visit, _) = enter(&mut from.room, 2);
    from.say(visit, "go");
    let sent = sent(&from).remove(0);
    let expected = [("n", "12"), ("t", "from %user%"), ("w", "")];
    let expected = expected.map(|(key, text)| (key.to_owned(), text.to_owned()));
    assert_eq!(sent.parcel, Parcel::frame(expected));

    let taken = |key: &str, place: &str, variable: Option<i32>| Taken {
        key: key.to_owned(),
        is_variable: variable.is_some(),
        place: place.to_owned(),
        variable: variable.map(ItemId::new),
    };
    let intake = Setup::Trigger(Trigger::Frame(Intake {
        links: vec![ItemId::new(NORTH)],
        rows: vec![
            taken("n", "", Some(NUMBER)),
            taken("other", "who", None),
            taken("t", "who", None),
            taken("other", "gone", None),
        ],
    }));
    let holds = effect(letter(&[SOUTH], "$(who) $(gone)"));
    let passes_on = effect(Deed::Frame(Frame {
        links: picked(&[SOUTH]),
        rows: vec![Row {
            what: Subject {
                variable: Some(Variable::Made(ItemId::new(NUMBER))),
                holder: Holder::Context,
                ..Subject::default()
            },
            ..row("n", Worth::Variable, 0)
        }],
        furni: Vec::new(),
    }));
    let other: &[Setup] = &[says("x"), says("y"), makes_for_a_stack()];
    let mut to = stage(&[&[intake, holds, passes_on], other]);
    enter(&mut to.room, 2);
    deliver(&mut to, NORTH, &sent);
    assert_eq!(texts(&to), ["from %user% null", r#"[("n", "12")]"#]);
}

#[test]
fn a_speaker_has_the_effects_beside_it_send_through_its_links_as_well() {
    let speaker = |messages| {
        Setup::Extra(Extra::Speaker(Speaker {
            links: vec![ItemId::new(SOUTH), ItemId::new(NORTH)],
            messages,
            frames: !messages,
        }))
    };
    let through = |messages| {
        let sends = effect(letter(&[NORTH], "a"));
        let mut stage = stage(&[&[says("go"), sends, speaker(messages)]]);
        let (visit, _) = enter(&mut stage.room, 2);
        stage.say(visit, "go");
        let sent = sent(&stage).into_iter();
        sent.map(|sent| sent.link.get()).collect::<Vec<_>>()
    };
    assert_eq!(through(true), [NORTH, SOUTH], "through each once");
    assert_eq!(through(false), [NORTH]);
}

#[test]
fn an_effect_sends_through_as_many_links_as_can_be_picked() {
    let ids: Vec<i32> = (50..75).collect();
    let links = ids.iter().map(|&id| piece(id, "wf_link", 2, at(1, 1), 0.0));
    let sends = effect(letter(&ids, "a"));
    let mut stage = Stage::around(links.collect(), &[&[says("go"), sends]]);
    let all = ids.iter().copied().map(ItemId::new).collect();
    let connect = WiredCommand::ConnectLinks(i32::from(OWNER), all).into();
    stage.room.apply(connect);
    let (visit, _) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    let through: Vec<i32> = sent(&stage).iter().map(|sent| sent.link.get()).collect();
    assert_eq!(through, ids[..20]);
}

#[test]
fn whoever_a_link_belongs_to_opens_its_window() {
    let mut stage = stage(&[]);
    let touch = |visit| Command::Use(visit, ItemId::new(NORTH));
    let (owner, ear) = stage.enter_owner();
    stage.room.apply(touch(owner));
    assert_eq!(news(&ear), ["opens link 5"]);

    let ear = Ear::default();
    let mut trusted = arrival(3, 3, &ear);
    trusted.rights = Rights::Given;
    stage.room.apply(Command::Enter(Box::new(trusted)));
    ear.take();
    stage.room.apply(touch(VisitId::new(3)));
    assert_eq!(news(&ear), ["notice of wired.error"]);

    let (guest, ear) = enter(&mut stage.room, 4);
    stage.room.apply(touch(guest));
    assert_eq!(whispered(&ear), Vec::<String>::new());
    assert_eq!(news(&ear), Vec::<String>::new());
}

#[test]
fn the_hotel_hears_whether_somebody_may_have_what_they_want_with_a_link() {
    let mut stage = stage(&[]);
    let (owner, _) = stage.enter_owner();
    let (guest, _) = enter(&mut stage.room, 2);
    stage.pages.take_all();
    let mut standing = |visit, link| {
        let link = ItemId::new(link);
        let wish = LinkWish::Found("home".to_owned());
        let wants = WiredCommand::WishForLink(visit, link, wish.clone()).into();
        stage.room.apply(wants);
        let entered = stage.pages.take_all();
        let [Entry::Wished(who, which, what, standing)] = &entered[..] else {
            panic!("{entered:?}");
        };
        assert_eq!((*who, *which, what), (visit, link, &wish));
        *standing
    };
    assert_eq!(standing(owner, NORTH), LinkStanding::Theirs);
    assert_eq!(standing(guest, NORTH), LinkStanding::NotTheirs);
    assert_eq!(standing(owner, LAMP), LinkStanding::Gone);
    assert_eq!(standing(owner, 99), LinkStanding::Gone);
}

#[test]
fn the_hotel_says_how_much_can_be_picked_and_how_long_an_effect_waits() {
    let limits = FormLimits {
        picks: 2,
        delay: 60,
        ..FormLimits::default()
    };
    let speaker = Setup::Extra(Extra::Speaker(Speaker {
        links: vec![ItemId::new(SOUTH), ItemId::new(7)],
        messages: true,
        frames: true,
    }));
    let sends = effect(letter(&[NORTH], "a"));
    let things = [NORTH, SOUTH, 7].map(|id| piece(id, "wf_link", 2, at(1, 1), 0.0));
    let rules = WiredRules {
        limits,
        ..WiredRules::default()
    };
    let mut stage = Stage::by(rules, things.to_vec(), &[&[says("go"), sends, speaker]]);
    let links = [NORTH, SOUTH, 7].map(ItemId::new).to_vec();
    stage
        .room
        .apply(WiredCommand::ConnectLinks(i32::from(OWNER), links).into());
    let (owner, ear) = stage.enter_owner();
    stage.say(owner, "go");
    let through: Vec<i32> = sent(&stage).iter().map(|sent| sent.link.get()).collect();
    assert_eq!(through, [NORTH, SOUTH], "those of a speaker count as well");

    news(&ear);
    let id = ItemId::new(11);
    stage.room.apply(WiredCommand::OpenBox(owner, id).into());
    let told = news(&ear);
    assert!(told[0].starts_with("box 11 with [5] of 2: "), "{told:?}");
    let form = Form {
        numbers: vec![100, 1],
        text: "later".to_owned(),
        picks: vec![NORTH],
        delay: 100,
        furni_sources: vec![100],
        ..Form::default()
    };
    let set = WiredCommand::SetBox(owner, id, Family::Effect, Some(Box::new(form))).into();
    stage.room.apply(set);
    let entered = stage.pages.take_all();
    let is_shortened = |entry: &Entry| {
        matches!(entry, Entry::Wired(_, setup)
            if matches!(&**setup, Setup::Effect(effect) if effect.delay.number() == 60))
    };
    assert!(entered.iter().any(is_shortened), "{entered:?}");
}
