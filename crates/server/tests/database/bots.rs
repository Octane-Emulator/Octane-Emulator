//! Bots, and who has been where for them to tell of.

use octane_game::furniture::Owner;
use octane_game::room::bot::{Lodger, Patter, Serve, Trade};
use octane_game::room::profile::Gender;
use octane_game::{Bot, BotId, Direction, Position};
use octane_server::bot::Visitor;
use octane_server::sample;
use octane_server::store::Store;

use crate::PEOPLE;
use crate::fixture::Fixture;

/// Four bots of user 7, of which one is in room 5, one is of a kind nobody knows, and one says
/// nothing; one of nobody; and one of user 8.
const BOTS: &str = r"
INSERT INTO users (id, username, password, account_created, ip_register, ip_current)
    VALUES (8, 'Bob', '', 0, '', ''), (9, 'Cat', '', 0, '', '');
INSERT INTO bots (id, user_id, room_id, name, motto, figure, gender, x, y, z, rot, chat_lines,
        chat_auto, chat_random, chat_delay, dance, freeroam, type, effect, bubble_id)
    VALUES (1, 7, 5, 'Beppe', 'Ciao', 'hd-1', 'F', 3, 4, 1.25, 6, 'one\rtwo\r', '1', '0', 9, 2,
            '1', 'bartender', 7, 34),
        (2, 7, 0, 'Pip', '', '', 'M', 0, 0, 0, 0, '', '0', '1', 7, 0, '0', 'visitor_log', 0, NULL),
        (3, 7, 0, 'Odd', '', '', 'M', 0, 0, 0, 0, '', '0', '1', 7, 0, '0', 'plumber', 0, 31),
        (4, 7, 0, 'Frank', '', '', 'M', 0, 0, 0, 0, '', '0', '1', -1, 0, '0', 'frank', 0, 31),
        (5, 99, 5, 'Lost', '', '', 'M', 0, 0, 0, 0, '', '0', '1', 7, 0, '0', 'generic', 0, 31),
        (6, 8, 5, 'Off', '', '', 'M', -1, 4, 0, 0, '', '0', '1', 7, 0, '0', 'generic', 0, 31);
";

fn beppe() -> Lodger {
    Lodger {
        bot: Bot {
            id: BotId::new(1),
            name: "Beppe".to_owned(),
            motto: "Ciao".to_owned(),
            figure: "hd-1".to_owned(),
            gender: Gender::Female,
            owner: Owner {
                id: 7,
                name: "Séb".into(),
            },
            trade: Trade::Barkeeper,
            dance: 2,
            effect: 7,
            bubble: 34,
            roams: true,
            patter: Patter {
                lines: vec!["one".to_owned(), "two".to_owned()],
                is_spoken: true,
                is_shuffled: false,
                every: 9,
            },
        },
        position: Position::new(3, 4),
        height: 1.25,
        facing: Direction::West,
    }
}

#[test]
fn bots_are_found_where_they_are() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(BOTS);

    let in_room = hotel.store.bots_in(5).unwrap();
    assert_eq!(in_room.len(), 2, "but for the one that is nobody's");
    assert_eq!(in_room[0], beppe());
    assert_eq!(in_room[1].bot.id, BotId::new(6));
    let nowhere = Position::new(u16::MAX, u16::MAX);
    assert_eq!(in_room[1].position, nowhere, "on no floor there is");

    let theirs = hotel.store.bots_of(7).unwrap();
    let names: Vec<&str> = theirs.iter().map(|bot| bot.name.as_str()).collect();
    assert_eq!(names, ["Pip", "Frank"]);
    assert_eq!(
        [theirs[0].trade, theirs[1].trade],
        [Trade::Doorman, Trade::Escort]
    );
    assert_eq!(theirs[0].bubble, 31, "there is one for those without");
    assert_eq!(theirs[0].patter.lines, [""; 0]);
    assert_eq!(theirs[1].patter.every, 0);
}

#[test]
fn what_becomes_of_a_bot_is_written_down() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(BOTS);

    let mut lodger = beppe();
    lodger.bot.id = BotId::new(2);
    hotel.store.put_bot(5, &lodger).unwrap();
    let mut told = hotel.store.bots_in(5).unwrap().remove(1);
    // What it does is not for anybody to change.
    assert_eq!(told.bot.trade, Trade::Doorman);
    told.bot.trade = Trade::Barkeeper;
    assert_eq!(told, lodger);

    lodger.bot.owner = Owner {
        id: 8,
        name: "Bob".into(),
    };
    lodger.bot.gender = Gender::Male;
    lodger.bot.roams = false;
    lodger.bot.patter = Patter {
        lines: Vec::new(),
        is_spoken: false,
        is_shuffled: true,
        every: 32_767,
    };
    hotel.store.put_bot_away(&lodger.bot).unwrap();
    let told = hotel.store.bots_of(8).unwrap();
    lodger.bot.trade = Trade::Doorman;
    assert_eq!(told, [lodger.bot]);
    let place =
        "SELECT CONCAT_WS(' ', room_id, x, y, z, rot, LENGTH(chat_lines)) FROM bots WHERE id = 2";
    assert_eq!(hotel.ask(place), "0 0 0 0.000000 0 0");
}

#[test]
fn only_bots_in_no_room_are_done_away_with() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(BOTS);
    hotel
        .store
        .delete_bots(&[1, 2, 77].map(BotId::new))
        .unwrap();
    let left = hotel.ask("SELECT GROUP_CONCAT(id ORDER BY id) FROM bots");
    assert_eq!(left, "1,3,4,5,6");
}

#[test]
fn what_barkeepers_have_goes_by_each_of_its_words() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run("INSERT INTO bot_serves (`keys`, item) VALUES ('Tea;ice tea', 1), ('cola;', 19);\n");
    let serve = |word: &str, item| Serve {
        word: word.to_owned(),
        item,
    };
    assert_eq!(
        hotel.store.serves().unwrap(),
        [serve("tea", 1), serve("ice tea", 1), serve("cola", 19)]
    );
}

#[test]
fn whoever_has_called_is_told_of() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(BOTS);
    let store = &hotel.store;
    let callers = |since| store.visitors(5, 7, since).unwrap();
    let visitor = |name: &str, at| Visitor {
        name: name.to_owned(),
        at,
    };
    assert_eq!(callers(0), []);

    for (room, user, at) in [
        (5, 8, 100),
        (5, 9, 200),
        (5, 7, 250),
        (6, 8, 260),
        (5, 8, 300),
    ] {
        store.entered(room, user, at).unwrap();
    }
    assert_eq!(callers(0), [visitor("Bob", 300), visitor("Cat", 200)]);
    assert_eq!(callers(300), [visitor("Bob", 300)]);
    assert_eq!(callers(301), []);

    // Of more visits than a doorman remembers, the last count.
    for at in 301..=310 {
        store.entered(5, 8, at).unwrap();
    }
    assert_eq!(callers(0), [visitor("Bob", 310)]);

    // The owner's own do not count, however many there are, and nor does what was before.
    for at in 400..520 {
        store.entered(5, 7, at).unwrap();
    }
    store.entered(5, 9, 520).unwrap();
    assert_eq!(callers(310), [visitor("Cat", 520), visitor("Bob", 310)]);
    assert_eq!(callers(400), [visitor("Cat", 520)]);
}

#[test]
fn a_visit_ends_once() {
    let Some(hotel) = Fixture::new() else { return };
    let store = &hotel.store;
    for (room, user, at) in [(5, 8, 100), (5, 8, 200), (6, 8, 200), (5, 9, 200)] {
        store.entered(room, user, at).unwrap();
    }
    store.left(5, 8, 200, 220).unwrap();
    store.left(5, 8, 200, 230).unwrap();
    let ends = hotel.ask("SELECT GROUP_CONCAT(exit_timestamp ORDER BY id) FROM room_enter_log");
    assert_eq!(ends, "0,220,0,0");
}

/// What the tests of the hotel use is something the database can hold.
#[test]
fn a_bot_to_test_with_is_one() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(BOTS);
    let mut bot = sample::bot(2, 7);
    bot.trade = Trade::Doorman;
    bot.owner.name = "Séb".into();
    hotel.store.put_bot_away(&bot).unwrap();
    assert_eq!(hotel.store.bots_of(7).unwrap()[0], bot);
}

#[test]
fn frank_says_what_the_emulator_has_him_say() {
    let Some(hotel) = Fixture::new() else { return };
    let golden = std::env::var("OCTANE_FRANK_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/frank.txt").to_owned()
    });
    let golden = std::fs::read_to_string(golden).unwrap();
    let quoted = |text: &serde_json::Value| {
        let text = text.as_str().unwrap();
        format!("'{}'", text.replace('\\', "\\\\").replace('\'', "''"))
    };
    let mut heard = 0;
    for line in golden.lines() {
        let line: serde_json::Value = serde_json::from_str(line).unwrap();
        hotel.run("DELETE FROM bot_chat_responses;\n");
        for row in line["rows"].as_array().unwrap() {
            let row: Vec<String> = row.as_array().unwrap().iter().map(quoted).collect();
            hotel.run(&format!(
                "INSERT INTO bot_chat_responses (bot_type, `keys`, responses) VALUES ({});\n",
                row.join(", ")
            ));
        }
        let manners = octane_server::bot::manners(&hotel.store.answers().unwrap());
        assert_eq!(
            serde_json::json!(manners.door_lines),
            line["door"],
            "{line}"
        );
        assert_eq!(line["busy"], manners.excuse, "{line}");
        assert_eq!(line["replies"], manners.replies.len(), "{line}");
        for said in line["said"].as_array().unwrap() {
            let text = said["text"].as_str().unwrap().to_lowercase();
            assert_eq!(
                said["door"],
                manners.hears_a_farewell(&text),
                "{said} {line}"
            );
            let mut replies: Vec<String> = manners
                .replies_to(&text)
                .map(|lines| lines.join("|"))
                .collect();
            replies.sort();
            replies.dedup();
            assert_eq!(serde_json::json!(replies), said["replies"], "{said} {line}");
            heard += 1;
        }
    }
    assert_eq!(heard, 60 * 25);
}
