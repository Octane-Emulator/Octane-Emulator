//! Bots in a room, as the clients of the people there see them.

use std::sync::Arc;

use octane_game::Licence;
use octane_game::furniture::{FloorItem, Owner};
use octane_game::room::bot::{
    Account, BotEntry, BotRules, Briefing, Lesson, Lodger, Patter, Phrases, Serve, Serving, Trade,
};
use octane_game::room::profile::Gender;
use octane_game::{
    Answer, Arrangement, Bot, BotId, BotRule, Command, Direction, Ears, ItemId, Order, Position,
    Question, Rights, Room, Settings, VisitId, Voice,
};
use octane_runtime::Room as _;

use super::building::item;
use super::stage::{
    Ear, Pages, arrival, at, enter, furnished, line, room_with_ledger, settle, tick,
};

/// Whose room it is, and whose bots are in it.
const OWNER: u8 = 1;

const BOT: BotId = BotId::new(50);

pub(super) fn bot(id: i32) -> Bot {
    Bot {
        id: BotId::new(id),
        name: format!("bot {id}"),
        motto: "at your service".to_owned(),
        figure: "hd-180-1".to_owned(),
        gender: Gender::Male,
        owner: Owner {
            id: i32::from(OWNER),
            name: "user 1".into(),
        },
        trade: Trade::None,
        dance: 0,
        effect: 0,
        bubble: 31,
        roams: false,
        patter: Patter::default(),
    }
}

fn barkeeper() -> Bot {
    Bot {
        trade: Trade::Barkeeper,
        ..bot(50)
    }
}

pub(super) fn standing(bot: Bot, position: Position) -> Lodger {
    Lodger {
        bot,
        position,
        height: 0.0,
        facing: Direction::East,
    }
}

pub(super) fn settings() -> Settings {
    let serve = |word: &str, item| Serve {
        word: word.to_owned(),
        item,
    };
    Settings {
        name: "The bar".to_owned(),
        owner: Owner {
            id: i32::from(OWNER),
            name: "user 1".into(),
        },
        bots: BotRules {
            serving: Serving {
                menu: [serve("tea", 27), serve("ice tea", 28)].into(),
                hears: 3,
                hands_over: 2,
                reaches: 1,
                ..Serving::default()
            },
            ..BotRules::default()
        },
        ..Settings::default()
    }
}

/// A room with these bots in it, and nobody else.
pub(super) fn room_of(settings: Settings, bots: Vec<Lodger>) -> (Room<Ear>, Pages) {
    let (room, pages) = room_with_ledger(settings);
    (room.with_bots(bots), pages)
}

/// Lets the owner in, who then has every right, and has them walk to a square.
pub(super) fn enter_owner(room: &mut Room<Ear>, to: Position) -> (VisitId, Ear) {
    let ear = Ear::default();
    let mut arrival = arrival(i32::from(OWNER), u64::from(OWNER), &ear);
    arrival.rights = Rights::Owner;
    room.apply(Command::Enter(Box::new(arrival)));
    let visit = VisitId::new(u64::from(OWNER));
    settle(room, visit, to);
    ear.take();
    (visit, ear)
}

pub(super) fn ticks(room: &mut Room<Ear>, count: u32) {
    for _ in 0..count {
        tick(room);
    }
}

pub(super) fn say(room: &mut Room<Ear>, visit: VisitId, text: &str) {
    room.apply(Command::Say(visit, Box::new(line(Voice::Talk, text))));
}

/// What a client hears of one unit, of all there is to hear.
pub(super) fn of_unit(heard: Vec<String>, unit: &str) -> Vec<String> {
    heard.into_iter().filter(|h| h.starts_with(unit)).collect()
}

#[test]
fn a_newcomer_is_told_of_the_bots_before_the_people() {
    let dancer = Bot {
        dance: 2,
        effect: 5,
        ..bot(50)
    };
    let bots = vec![standing(dancer, at(3, 1)), standing(bot(51), at(4, 2))];
    let (mut room, _) = room_of(settings(), bots);
    let ear = Ear::default();
    room.apply(Command::Enter(Box::new(arrival(2, 2, &ear))));
    assert_eq!(
        ear.take(),
        [
            "heights",
            "floor",
            "bots: 2, first bot 50: at your service",
            "users: 1",
            "0 at 3,1 facing 2 /; 1 at 4,2 facing 2 /; 2 at 0,1 facing 2 /",
            "0 dances 2",
            "0 wears 5",
            "things on the walls",
            "things on the floor",
            "wired here: ",
        ]
    );
}

#[test]
fn a_bot_without_a_square_stands_by_the_door() {
    let (mut room, _) = room_of(settings(), vec![standing(bot(50), at(9, 9))]);
    let (_, ear) = enter(&mut room, 2);
    tick(&mut room);
    ear.take();
    room.apply(Command::MoveBot(
        VisitId::new(2),
        BOT,
        at(1, 1),
        Direction::East,
    ));
    assert_eq!(ear.take(), [""; 0], "it is not theirs to move");

    let ear = Ear::default();
    room.apply(Command::Enter(Box::new(arrival(3, 3, &ear))));
    let heard = ear.take().join("; ");
    assert!(heard.contains("0 at 0,1 facing 2 /"), "{heard}");
}

#[test]
fn the_owner_puts_a_bot_down_and_it_says_hello() {
    let settings = Settings {
        bots: BotRules {
            greetings: vec!["Yo!".to_owned()],
            ..settings().bots
        },
        ..settings()
    };
    let (mut room, pages) = room_of(settings, Vec::new());
    let (visit, ear) = enter_owner(&mut room, at(1, 1));
    let place = |bot, to| Command::PlaceBot(visit, Box::new(bot), to, Licence::default());

    room.apply(place(bot(50), at(3, 1)));
    assert_eq!(
        ear.take(),
        [
            "bots: 1, first bot 50: at your service",
            "1 at 3,1 facing 2 /",
            "1 wears 0",
            "1 says Yo!",
        ]
    );
    let there = Box::new(standing(bot(50), at(3, 1)));
    assert_eq!(pages.take(), [BotEntry::MovedIn(visit, there)]);

    // It is in the way now, for another as for anybody.
    room.apply(place(bot(51), at(3, 1)));
    room.apply(place(bot(52), at(1, 1)));
    assert_eq!(ear.take(), ["bot refused: 3"; 2]);
    room.apply(place(bot(53), at(9, 9)));
    assert_eq!(ear.take(), [""; 0], "there is no such square");
    let refused = [51, 52, 53].map(|id| BotEntry::Refused(visit, BotId::new(id)));
    assert_eq!(pages.take(), refused);
}

#[test]
fn a_room_holds_so_many_bots_and_only_from_some() {
    let mut settings = settings();
    settings.bots.limit = 1;
    let (mut room, pages) = room_of(settings, vec![standing(bot(50), at(4, 1))]);
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    let place = |visit, id, licence| Command::PlaceBot(visit, Box::new(bot(id)), at(2, 0), licence);

    room.apply(place(owner, 51, Licence::default()));
    assert_eq!(ear.take(), ["bot refused: 2"]);
    let (guest, ear) = enter(&mut room, 2);
    room.apply(place(guest, 51, Licence::default()));
    assert_eq!(ear.take(), ["refused"]);
    pages.take();

    let licence = Licence {
        anywhere: true,
        without_limit: true,
    };
    room.apply(place(guest, 51, licence));
    assert_eq!(pages.take().len(), 1);
    assert_eq!(ear.take().len(), 3, "it is there");
    // Nobody is there to have it any more.
    room.apply(place(VisitId::new(9), 52, licence));
    let gone = BotEntry::Refused(VisitId::new(9), BotId::new(52));
    assert_eq!(pages.take(), [gone]);
}

#[test]
fn a_bot_goes_back_to_whose_it_is() {
    let others = Bot {
        owner: Owner {
            id: 2,
            name: "user 2".into(),
        },
        dance: 3,
        ..bot(50)
    };
    let bots = vec![
        standing(others.clone(), at(3, 1)),
        standing(bot(51), at(4, 1)),
        standing(bot(52), at(4, 2)),
    ];
    let (mut room, pages) = room_of(settings(), bots);
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    let (guest, _) = enter(&mut room, 3);
    ear.take();
    let none = Licence::default();
    let any = Licence {
        without_limit: true,
        ..none
    };

    room.apply(Command::TakeBot(guest, BotId::new(50), any));
    assert_eq!(pages.take(), [], "it is not theirs, nor is the room");

    // Someone else's is no weight on how many they may keep.
    room.apply(Command::TakeBot(owner, BotId::new(50), none));
    let idle = Bot { dance: 0, ..others };
    assert_eq!(pages.take(), [BotEntry::MovedOut(Box::new(idle))]);
    assert_eq!(ear.take(), ["removed 0"]);
    room.apply(Command::TakeBot(owner, BotId::new(51), none));
    assert_eq!(pages.take(), [BotEntry::Kept(owner)]);
    assert_eq!(ear.take(), [""; 0]);
    room.apply(Command::TakeBot(owner, BotId::new(51), any));
    assert_eq!(ear.take(), ["removed 1"]);

    let anywhere = Licence {
        anywhere: true,
        ..none
    };
    room.apply(Command::TakeBot(guest, BotId::new(52), anywhere));
    assert_eq!(ear.take(), ["removed 2"]);
    // The squares are free again.
    room.apply(Command::Walk(owner, at(4, 1)));
    ticks(&mut room, 4);
    assert!(ear.take().last().unwrap().starts_with("3 at 4,1"));
}

#[test]
fn people_move_a_bot_who_may_decorate_or_have_it() {
    let (mut room, pages) = room_of(settings(), vec![standing(bot(50), at(3, 1))]);
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    let mv = |visit, to| Command::MoveBot(visit, BOT, to, Direction::SouthWest);

    room.apply(mv(owner, at(4, 0)));
    assert_eq!(ear.take(), ["0 at 4,0 facing 5 /"]);
    let moved = Lodger {
        facing: Direction::SouthWest,
        ..standing(bot(50), at(4, 0))
    };
    assert_eq!(pages.take(), [BotEntry::Changed(Box::new(moved))]);
    // Turned where it is, it is not in its own way.
    room.apply(Command::MoveBot(owner, BOT, at(4, 0), Direction::North));
    assert_eq!(ear.take(), ["0 at 4,0 facing 0 /"]);
    room.apply(mv(owner, at(1, 1)));
    assert_eq!(ear.take(), [""; 0], "somebody stands there");

    let guest_ear = Ear::default();
    let mut guest = arrival(2, 2, &guest_ear);
    guest.rights = Rights::Given;
    room.apply(Command::Enter(Box::new(guest)));
    pages.take();
    room.apply(mv(VisitId::new(2), at(3, 1)));
    assert_eq!(pages.take().len(), 1);
}

/// A bot is in the way, and people walk around it.
#[test]
fn people_walk_around_a_bot() {
    let mut settings = settings();
    settings.walking.allow_walkthrough = false;
    // Close to the door nobody is in the way.
    let bots = vec![standing(bot(50), at(3, 1)), standing(bot(51), at(3, 0))];
    let (mut room, _) = room_of(settings, bots);
    let (visit, ear) = enter(&mut room, 2);
    settle(&mut room, visit, at(4, 1));
    let way = ear.take().join(" ");
    assert!(way.contains("mv 3,2"), "{way}");
    assert!(!way.contains("mv 3,1"), "{way}");
}

#[test]
fn a_bot_says_its_lines_one_after_the_other() {
    let chatty = Bot {
        patter: Patter {
            lines: vec![
                "%name% of %owner%, %roomname%".to_owned(),
                "%user_count% here, %item_count% things".to_owned(),
                "o/".to_owned(),
            ],
            is_spoken: true,
            is_shuffled: false,
            every: 5,
        },
        ..bot(50)
    };
    let (mut room, _) = room_of(settings(), vec![standing(chatty, at(3, 1))]);
    let (_, ear) = enter(&mut room, 2);

    ticks(&mut room, 9);
    assert_eq!(of_unit(ear.take(), "0"), [""; 0]);
    tick(&mut room);
    let first = "0 says bot 50 of user 1, The bar";
    assert_eq!(of_unit(ear.take(), "0"), [first]);
    ticks(&mut room, 10);
    assert_eq!(of_unit(ear.take(), "0"), ["0 says 1 here, 0 things"]);
    ticks(&mut room, 10);
    assert_eq!(of_unit(ear.take(), "0"), ["0 says o/", "0 does 1"]);
    ticks(&mut room, 10);
    assert_eq!(of_unit(ear.take(), "0"), [first]);

    let deaf = Ears {
        ignores_bots: true,
        ..Ears::default()
    };
    room.apply(Command::Hear(VisitId::new(2), Box::new(deaf)));
    ticks(&mut room, 20);
    // They see it wave, which is nothing it says.
    assert_eq!(of_unit(ear.take(), "0"), ["0 does 1"]);
}

#[test]
fn a_bot_may_say_its_lines_in_any_order_or_not_at_all() {
    let chatty = |id, is_spoken, lines: &[&str]| Bot {
        patter: Patter {
            lines: lines.iter().map(|&line| line.to_owned()).collect(),
            is_spoken,
            is_shuffled: true,
            every: 1,
        },
        ..bot(id)
    };
    let bots = vec![
        standing(chatty(50, true, &["a", "b", "c"]), at(3, 1)),
        standing(chatty(51, false, &["never"]), at(3, 0)),
        standing(chatty(52, true, &[]), at(4, 1)),
    ];
    let (mut room, _) = room_of(settings(), bots);
    let (_, ear) = enter(&mut room, 2);
    ticks(&mut room, 120);
    let heard = ear.take();
    let said = of_unit(heard.clone(), "0 says");
    assert_eq!(said.len(), 60);
    assert_eq!(
        said.first().unwrap(),
        "0 says a",
        "it starts with the first"
    );
    let in_turn = said
        .windows(3)
        .filter(|w| w.concat() == "0 says a0 says b0 says c");
    assert!(in_turn.count() < 12, "{said:?}");
    for line in ["0 says a", "0 says b", "0 says c"] {
        assert!(said.iter().filter(|l| *l == line).count() > 10, "{said:?}");
    }
    let rest = of_unit(heard, "1 says").len();
    assert_eq!(rest, 0);
}

#[test]
fn everybody_looks_at_a_bot_that_speaks() {
    let chatty = Bot {
        patter: Patter {
            lines: vec!["hey".to_owned()],
            is_spoken: true,
            is_shuffled: false,
            every: 30,
        },
        ..bot(50)
    };
    let (mut room, _) = room_of(settings(), vec![standing(chatty, at(4, 2))]);
    let (visit, ear) = enter(&mut room, 2);
    settle(&mut room, visit, at(3, 0));
    ticks(&mut room, 51);
    ear.take();
    ticks(&mut room, 2);
    let heard = ear.take();
    assert_eq!(heard.first().unwrap(), "0 says hey");
    let look = heard.last().unwrap();
    assert!(
        look.starts_with("1 at 3,0"),
        "they turn their head: {heard:?}"
    );
}

/// Strolls for a while, and gives back every square the bot was on.
fn strolls(settings: Settings, bot: Bot) -> Vec<String> {
    let layout = vec!["0000000000000000"; 16].join("\r");
    let layout = octane_game::Layout::parse(&layout, 0, 1, 2).unwrap();
    let mut room = Room::new(
        octane_runtime::RoomId::new(1),
        layout,
        settings,
        Arrangement::default(),
        Pages::default(),
    )
    .with_bots([standing(bot, at(8, 8))]);
    let (_, ear) = enter(&mut room, 2);
    ticks(&mut room, 2_000);
    ear.take()
        .into_iter()
        .filter_map(|heard| {
            let place = heard.strip_prefix("0 at ")?;
            Some(place.split_once(' ')?.0.to_owned())
        })
        .collect()
}

fn furthest(squares: &[String]) -> u16 {
    let from_home = |square: &String| {
        let (x, y) = square.split_once(',').unwrap();
        let away = |c: &str| c.parse::<u16>().unwrap().abs_diff(8);
        away(x).max(away(y))
    };
    squares.iter().map(from_home).max().unwrap_or_default()
}

#[test]
fn a_bot_strolls_about_near_where_it_was_put() {
    let roams = Bot {
        roams: true,
        ..bot(50)
    };
    let near = strolls(settings(), roams.clone());
    assert!(near.len() > 100, "{}", near.len());
    assert_eq!(furthest(&near), 5);

    let mut anywhere = settings();
    anywhere.bots.stroll = None;
    assert!(furthest(&strolls(anywhere, roams.clone())) > 5);

    let mut frozen = settings();
    frozen.bots.may_walk = false;
    assert_eq!(strolls(frozen, roams), [""; 0]);
    assert_eq!(strolls(settings(), bot(50)), [""; 0]);
}

#[test]
fn bots_stop_where_they_are_when_they_may_not_walk_any_more() {
    let roams = Bot {
        roams: true,
        ..bot(50)
    };
    let (mut room, _) = room_of(settings(), vec![standing(roams, at(4, 2))]);
    let (_, ear) = enter(&mut room, 2);
    while !ear.take().iter().any(|h| h.contains("/mv")) {
        tick(&mut room);
    }
    room.apply(Command::RuleBots(BotRule::MayWalk(false)));
    ticks(&mut room, 2);
    ear.take();
    ticks(&mut room, 200);
    assert_eq!(ear.take(), [""; 0]);
    room.apply(Command::RuleBots(BotRule::MayWalk(true)));
    ticks(&mut room, 200);
    assert_ne!(ear.take(), [""; 0]);
}

#[test]
fn the_owner_teaches_a_bot() {
    let (mut room, pages) = room_of(settings(), vec![standing(bot(50), at(3, 1))]);
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    room.apply(Command::Order(owner, Order::Wear(7)));
    ear.take();
    let menu = ["menu of -50", "opens -50"];
    let mut teach = |lesson| {
        room.apply(Command::Teach(owner, BOT, Box::new(lesson)));
        let entries = pages.take();
        let [BotEntry::Changed(lodger)] = entries.as_slice() else {
            panic!("something else was entered: {entries:?}");
        };
        (ear.take(), Lodger::clone(lodger))
    };

    let (heard, bot) = teach(Lesson::Look);
    assert_eq!(
        heard[..2],
        ["bots: 1, first bot 50: at your service", "0 wears 7"]
    );
    assert_eq!(heard[2..], menu);
    assert_eq!((bot.bot.gender, bot.bot.effect), (Gender::Female, 7));

    for (dance, after) in [(1, "0 dances 1"), (2, "0 dances 2"), (3, "0 dances 3")] {
        let (heard, bot) = teach(Lesson::Dance);
        assert_eq!(heard, [after, menu[0], menu[1]]);
        assert_eq!(bot.bot.dance, dance);
    }
    teach(Lesson::Dance);
    assert_eq!(teach(Lesson::Dance).0[0], "0 dances 0");

    let (heard, bot) = teach(Lesson::Roam);
    assert_eq!(
        (heard, bot.bot.roams),
        (menu.map(str::to_owned).to_vec(), true)
    );
    assert!(!teach(Lesson::Roam).1.bot.roams);
    let (heard, bot) = teach(Lesson::Name("Ed".to_owned()));
    assert_eq!(
        (heard, bot.bot.name.as_str()),
        (vec!["named Ed".to_owned()], "Ed")
    );
    let (heard, _) = teach(Lesson::Motto("zzz".to_owned()));
    assert_eq!(heard, ["bots: 1, first Ed: zzz"]);
    let (heard, bot) = teach(Lesson::Turn);
    assert_eq!(heard, ["0 at 3,1 facing 4 /"]);
    assert_eq!(bot.facing, Direction::South);

    let patter = Patter {
        lines: vec!["hi".to_owned()],
        is_spoken: true,
        is_shuffled: false,
        every: 5,
    };
    let (heard, bot) = teach(Lesson::Patter(patter.clone()));
    assert_eq!((heard.len(), bot.bot.patter), (0, patter));
    ticks(&mut room, 10);
    assert_eq!(of_unit(ear.take(), "0 says"), ["0 says hi"]);
}

#[test]
fn a_menu_may_stay_closed() {
    let mut settings = settings();
    settings.bots.reopens_menu = false;
    let (mut room, _) = room_of(settings, vec![standing(bot(50), at(3, 1))]);
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    room.apply(Command::Teach(owner, BOT, Box::new(Lesson::Dance)));
    assert_eq!(ear.take(), ["0 dances 1"]);
}

#[test]
fn only_the_owner_teaches_a_bot_and_asks_after_it() {
    let (mut room, pages) = room_of(settings(), vec![standing(bot(50), at(3, 1))]);
    let ear = Ear::default();
    let mut decorator = arrival(2, 2, &ear);
    decorator.rights = Rights::GroupAdmin;
    room.apply(Command::Enter(Box::new(decorator)));
    ear.take();
    let visit = VisitId::new(2);
    room.apply(Command::Teach(visit, BOT, Box::new(Lesson::Dance)));
    room.apply(Command::AskBot(visit, BOT, 5));
    assert_eq!((ear.take(), pages.take()), (vec![], vec![]));

    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    room.apply(Command::AskBot(owner, BOT, 5));
    room.apply(Command::AskBot(owner, BotId::new(1), 5));
    assert_eq!(ear.take(), ["set to bot 50"]);
}

#[test]
fn a_barkeeper_who_stays_put_hands_things_over_at_once() {
    let (mut room, _) = room_of(settings(), vec![standing(barkeeper(), at(4, 1))]);
    let (visit, ear) = enter(&mut room, 2);
    settle(&mut room, visit, at(1, 1));
    ear.take();

    say(&mut room, visit, "an ICE TEA please");
    let heard = ear.take();
    let served = ["1 holds 27", "0 says Here is your tea user 2"];
    assert_eq!(
        heard[heard.len() - 2..],
        served,
        "the first on the menu decides"
    );
    say(&mut room, visit, "steak");
    assert_eq!(ear.take().len(), 2, "that is not on it");
    let whisper = line(Voice::Whisper(2), "tea");
    room.apply(Command::Say(visit, Box::new(whisper)));
    assert_eq!(ear.take().len(), 2, "nobody hears that");

    settle(&mut room, visit, at(0, 0));
    ear.take();
    say(&mut room, visit, "tea");
    assert_eq!(ear.take().len(), 2, "it is too far off to hear");
}

#[test]
fn a_barkeeper_hears_a_word_the_room_does_not_like() {
    let mut settings = settings();
    settings.chat.banned_words = vec!["tea".to_owned()];
    let (mut room, _) = room_of(settings, vec![standing(barkeeper(), at(3, 1))]);
    let (visit, ear) = enter(&mut room, 2);
    say(&mut room, visit, "tea");
    assert!(ear.take().contains(&"1 holds 27".to_owned()));
}

/// A room with a barkeeper who walks, but does not stroll off while somebody watches it.
fn bar_with_waiter(position: Position) -> (Room<Ear>, Pages) {
    let mut settings = settings();
    // It strolls no further than where it is.
    settings.bots.stroll = Some(0);
    let waiter = Bot {
        roams: true,
        ..barkeeper()
    };
    room_of(settings, vec![standing(waiter, position)])
}

#[test]
fn a_barkeeper_who_walks_brings_things_over() {
    let (mut room, _) = bar_with_waiter(at(4, 1));
    let (visit, ear) = enter(&mut room, 2);
    settle(&mut room, visit, at(1, 1));
    ear.take();
    say(&mut room, visit, "tea");
    assert_eq!(ear.take().last().unwrap(), "0 holds 27");
    // One more waits until it is done.
    say(&mut room, visit, "tea");
    assert_eq!(ear.take().len(), 2);

    ticks(&mut room, 6);
    let heard = ear.take();
    let expected = ["1 holds 27", "0 holds 0", "0 says Here is your tea user 2"];
    let handed = heard.iter().position(|h| h == expected[0]).unwrap();
    assert_eq!(heard[handed..handed + 3], expected);
    // It calls out as soon as it is about to be there, and walks the rest.
    assert_eq!(heard[3], "0 at 4,1 facing 6 /mv 3,1,0.0/");
    let last = heard.iter().rfind(|h| h.starts_with("0 at")).unwrap();
    assert!(last.starts_with("0 at 2,1"), "it stops beside them: {last}");
}

#[test]
fn a_barkeeper_beside_somebody_takes_a_second() {
    let (mut room, _) = bar_with_waiter(at(2, 1));
    let (visit, ear) = enter(&mut room, 2);
    settle(&mut room, visit, at(1, 1));
    ear.take();
    say(&mut room, visit, "tea");
    assert_eq!(ear.take().last().unwrap(), "0 holds 27");
    tick(&mut room);
    assert_eq!(ear.take(), ["0 at 2,1 facing 6 /"], "it looks at them");
    tick(&mut room);
    assert_eq!(ear.take()[..2], ["1 holds 27", "0 holds 0"]);
}

#[test]
fn a_barkeeper_whose_guest_has_left_puts_things_away() {
    let (mut room, _) = bar_with_waiter(at(2, 1));
    let (visit, _) = enter(&mut room, 2);
    settle(&mut room, visit, at(1, 1));
    let (_, ear) = enter(&mut room, 3);
    say(&mut room, visit, "tea");
    room.apply(Command::Leave(visit));
    ear.take();
    ticks(&mut room, 2);
    let heard = ear.take();
    assert!(heard.contains(&"0 holds 0".to_owned()), "{heard:?}");
    assert!(!heard.iter().any(|h| h.contains("says")), "{heard:?}");
}

/// Moved elsewhere on its way, it gives up, and still hands things over if it is near enough.
#[test]
fn a_barkeeper_who_is_moved_gives_up_its_errand() {
    for (to, is_near) in [(at(2, 0), true), (at(4, 2), false)] {
        let (mut room, _) = bar_with_waiter(at(4, 1));
        let (visit, ear) = enter(&mut room, 2);
        settle(&mut room, visit, at(1, 1));
        say(&mut room, visit, "tea");
        let owner_ear = Ear::default();
        let mut owner = arrival(1, 1, &owner_ear);
        owner.rights = Rights::Owner;
        room.apply(Command::Enter(Box::new(owner)));
        room.apply(Command::MoveBot(VisitId::new(1), BOT, to, Direction::East));
        ear.take();
        tick(&mut room);
        let heard = ear.take();
        assert!(heard.contains(&"0 holds 0".to_owned()), "{heard:?}");
        assert_eq!(
            heard.contains(&"1 holds 27".to_owned()),
            is_near,
            "{heard:?}"
        );
    }
}

/// With no square free beside somebody there is no way to them.
#[test]
fn a_barkeeper_who_cannot_get_there_hands_over_what_it_can() {
    let hemmed_in = || {
        [(0, 0), (1, 0), (2, 0), (0, 2), (1, 2), (2, 2), (2, 1)]
            .into_iter()
            .zip(60..)
            .map(|((x, y), id)| standing(bot(id), at(x, y)))
    };
    for (from, is_near) in [(at(3, 1), true), (at(4, 1), false)] {
        let mut settings = settings();
        settings.bots.stroll = Some(0);
        let waiter = Bot {
            roams: true,
            ..barkeeper()
        };
        let mut bots = vec![standing(waiter, from)];
        bots.extend(hemmed_in());
        let (mut room, _) = room_of(settings, bots);
        // They stand on the door with everything around it taken, but for the square inside.
        let (visit, ear) = enter(&mut room, 2);
        settle(&mut room, visit, at(1, 1));
        let (_, _) = enter(&mut room, 3);
        ear.take();
        say(&mut room, visit, "tea");
        let heard = ear.take();
        assert_eq!(
            heard.contains(&"8 holds 27".to_owned()),
            is_near,
            "{heard:?}"
        );
        assert!(heard.contains(&"0 holds 0".to_owned()), "{heard:?}");
    }
}

#[test]
fn a_doorman_tells_the_owner_once_who_has_called() {
    let doorman = Bot {
        trade: Trade::Doorman,
        ..bot(50)
    };
    let (mut room, pages) = room_of(settings(), vec![standing(doorman, at(3, 1))]);
    enter(&mut room, 2);
    assert_eq!(pages.take(), [], "it is not they who live here");
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    assert_eq!(pages.take(), [BotEntry::OwnerIsHere(owner)]);
    let brief = |account| {
        Command::Brief(Box::new(Briefing {
            greeting: "Good evening".to_owned(),
            account,
        }))
    };
    room.apply(brief(Some(Account {
        password: "Sì".to_owned(),
        text: "Nobody but Bob".to_owned(),
    })));
    assert_eq!(ear.take(), ["0 says Good evening"]);

    say(&mut room, VisitId::new(2), "sì");
    say(&mut room, owner, "sì!");
    assert_eq!(of_unit(ear.take(), "0 says"), [""; 0]);
    say(&mut room, owner, "SÌ");
    say(&mut room, owner, "SÌ");
    assert_eq!(of_unit(ear.take(), "0 says"), ["0 says Nobody but Bob"]);
    enter_owner(&mut room, at(1, 1));
    assert_eq!(pages.take(), [], "it has nothing more to tell");
    room.apply(brief(None));
    assert_eq!(of_unit(ear.take(), "0 says"), [""; 0]);
}

#[test]
fn a_survey_lists_the_bots() {
    let bots = vec![standing(bot(50), at(3, 1)), standing(bot(51), at(4, 1))];
    let (mut room, _) = room_of(settings(), bots);
    let (visit, ear) = enter(&mut room, 2);
    let question = Question::new(None, |survey| {
        let names: Vec<String> = survey
            .bots
            .iter()
            .map(|(id, name)| format!("{id} {name}"))
            .collect();
        Answer::Notice(names.join(", "))
    });
    room.apply(Command::Survey(visit, question));
    assert_eq!(ear.take(), ["2 whispers 50 bot 50, 51 bot 51"]);
}

/// A sign left empty stands for nothing, and not for every place between two letters.
#[test]
fn an_empty_sign_is_not_filled_in() {
    let mut settings = settings();
    settings.bots.phrases = Phrases {
        owner: String::new(),
        ..Phrases::default()
    };
    let chatty = Bot {
        patter: Patter {
            lines: vec!["hi".to_owned()],
            is_spoken: true,
            is_shuffled: false,
            every: 1,
        },
        ..bot(50)
    };
    let (mut room, _) = room_of(settings, vec![standing(chatty, at(3, 1))]);
    let (_, ear) = enter(&mut room, 2);
    ticks(&mut room, 2);
    assert_eq!(ear.take(), ["0 says hi"]);
}

#[test]
fn a_bot_is_where_it_has_walked_to_when_the_room_opens_again() {
    let (mut room, pages) = room_of(settings(), vec![standing(bot(50), at(3, 1))]);
    let (_owner, ear) = enter_owner(&mut room, at(1, 1));
    ticks(&mut room, 200);
    let place = |pages: &Pages| {
        let entries = pages.take();
        let [BotEntry::Changed(lodger)] = entries.as_slice() else {
            panic!("something else was entered: {entries:?}");
        };
        lodger.position
    };
    ear.take();

    let (told, hears) = std::sync::mpsc::channel::<()>();
    room.apply(Command::WriteDown(Box::new(told)));
    assert!(hears.recv().is_err(), "the room is through with it");
    let there = place(&pages);
    drop(room);
    assert_eq!(place(&pages), there);
}

/// Whoever is set down by hand is on what is under them as if they had walked there.
#[test]
fn a_plate_is_down_under_a_bot_that_is_set_down_on_it_and_up_once_it_is_taken_off() {
    let mut plate = item("pressureplate", ItemId::new(5), "0");
    Arc::make_mut(&mut plate.definition).allows_walking = true;
    let plate = FloorItem {
        item: plate,
        position: at(4, 1),
        rotation: Direction::North,
        z: 0.0,
    };
    let (room, _) = furnished(settings(), Arrangement::new([plate], [], false));
    let mut room = room.with_bots([standing(bot(50), at(3, 1))]);
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    let mv = |to| Command::MoveBot(owner, BOT, to, Direction::East);
    room.apply(mv(at(4, 1)));
    let heard = ear.take();
    assert!(heard.contains(&"item 5 is 1".to_owned()), "{heard:?}");
    room.apply(Command::MoveBot(owner, BOT, at(4, 1), Direction::North));
    assert_eq!(ear.take().len(), 1, "it is only turned");
    room.apply(mv(at(3, 1)));
    let heard = ear.take();
    assert!(heard.contains(&"item 5 is 0".to_owned()), "{heard:?}");
}
