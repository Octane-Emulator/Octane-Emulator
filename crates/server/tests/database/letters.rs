//! What friends have written to each other.

use octane_server::friend::letter::{Draft, Letter};
use octane_server::store::Store;

use crate::fixture::Fixture;

const PEOPLE: &str = "
INSERT INTO users (id, username, password, account_created, ip_register, ip_current)
    VALUES (1, 'Ada', '', 0, '', ''), (2, 'Zoe', '', 0, '', ''), (3, 'Bo', '', 0, '', '');
";

fn hotel_with_people() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    Some(hotel)
}

fn draft(from: i32, text: &str) -> Draft {
    Draft {
        from,
        kind: 0,
        text: text.to_owned(),
        extra: None,
    }
}

fn texts(letters: &[Letter]) -> Vec<&str> {
    letters.iter().map(|letter| letter.text.as_str()).collect()
}

#[test]
fn a_conversation_is_of_the_two_whoever_writes_first() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let first = store.write_to(1, &draft(2, "one"), 50).unwrap();
    assert_eq!((first.from, first.at), (2, 50));
    let with_extra = Draft {
        extra: Some("more".to_owned()),
        ..draft(1, "two")
    };
    let second = store.write_to(2, &with_extra, 51).unwrap();
    assert_eq!(second.conversation, first.conversation);
    let third = store
        .write_in(first.conversation, &draft(2, "three"), 52)
        .unwrap();
    assert!(first.id < second.id && second.id < third.id);

    let conversation = first.conversation;
    let mut members = store.members(conversation).unwrap();
    members.sort_unstable();
    assert_eq!(members, [1, 2]);
    let all = store.letters(conversation, 1, 0, 50).unwrap();
    assert_eq!(texts(&all), ["three", "two", "one"]);
    assert_eq!((all[1].extra.as_str(), all[1].from), ("more", 1));
    assert!(all[1].at > 1_000_000_000, "the database's own time");
    let before = store.letters(conversation, 1, third.id, 1).unwrap();
    assert_eq!(texts(&before), ["two"]);
    assert_eq!(store.letters(conversation, 3, 0, 50).unwrap(), []);

    let seen = |user| {
        let all = store.conversations(user).unwrap();
        let [one] = &all[..] else { panic!("{all:?}") };
        (
            one.is_group,
            one.with,
            one.name.clone(),
            one.last,
            one.unread,
        )
    };
    assert_eq!(seen(1), (false, 2, "Zoe".to_owned(), third.id, 2));
    // Reading the same again is reading it, and nobody reads backwards.
    for letter in [third.id, third.id, first.id] {
        assert!(store.mark_read(conversation, 1, letter).unwrap());
    }
    assert!(!store.mark_read(conversation, 1, third.id + 1).unwrap());
    assert!(!store.mark_read(conversation, 3, third.id).unwrap());
    assert_eq!(seen(1).4, 0);
    assert_eq!(seen(2), (false, 1, "Ada".to_owned(), third.id, 1));
    assert_eq!(store.conversations(3).unwrap(), []);
}

#[test]
fn a_group_is_read_by_those_who_are_in_it() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let first = store.write_to(1, &draft(2, "one"), 50).unwrap();
    let id = first.conversation;
    hotel.run(&format!(
        "UPDATE messenger_conversations SET type = 'group', name = 'Us', direct_key = NULL WHERE id = {id};
         INSERT INTO messenger_members (conversation_id, user_id, joined_message_id) VALUES ({id}, 3, {});
         UPDATE messenger_members SET left_at = NOW() WHERE user_id = 2;",
        first.id + 1
    ));
    let second = store.write_in(id, &draft(1, "two"), 50).unwrap();
    let mut members = store.members(id).unwrap();
    members.sort_unstable();
    assert_eq!(members, [1, 3]);
    assert_eq!(texts(&store.letters(id, 3, 0, 9).unwrap()), ["two"]);
    assert!(!store.mark_read(id, 3, first.id).unwrap());
    assert!(store.mark_read(id, 3, second.id).unwrap());
    assert!(!store.mark_read(id, 2, first.id).unwrap());
    let [us] = &store.conversations(3).unwrap()[..] else {
        panic!("there is one");
    };
    assert_eq!((us.is_group, us.with, us.name.as_str()), (true, 0, "Us"));
}

#[test]
fn what_is_in_the_log_becomes_a_conversation() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let lines = [
        (1, 2, "one", 1_000_000),
        (2, 1, "", 1_000_001),
        (2, 1, "two", 1_000_002),
        (3, 1, "other", 1_000_003),
        (1, 1, "self", 1_000_004),
        (2, 3, "not theirs", 1_000_005),
    ];
    for (from, to, text, at) in lines {
        store.log_letter(from, to, text, at).unwrap();
    }
    for _ in 0..2 {
        store.bring_letters_along(1).unwrap();
    }
    let all = store.conversations(1).unwrap();
    let with: Vec<_> = all.iter().map(|one| (one.with, one.last, one.at)).collect();
    assert_eq!(with, [(3, 0, 1_000_003), (2, 0, 1_000_002)]);

    let zoe = all[1].id;
    let logged = store.letters(zoe, 1, 0, 2).unwrap();
    assert_eq!(texts(&logged), ["two", ""]);
    assert_eq!((logged[0].from, logged[0].at), (2, 1_000_002));
    let rest = store.letters(zoe, 1, logged[1].id, 2).unwrap();
    assert_eq!(texts(&rest), ["one"]);
    assert_eq!(store.letters(zoe, 3, 0, 2).unwrap(), []);

    // The first letter takes along what says anything.
    assert_eq!(
        store
            .write_to(2, &draft(1, "three"), 0)
            .unwrap()
            .conversation,
        zoe
    );
    let letters = store.letters(zoe, 1, 0, 50).unwrap();
    assert_eq!(texts(&letters), ["three", "two", "one"]);
    assert_eq!(letters[2].at, 1_000_000);
    store.write_to(2, &draft(1, "four"), 0).unwrap();
    assert_eq!(store.letters(zoe, 1, 0, 50).unwrap().len(), 4);
}

#[test]
fn what_is_too_old_or_too_much_is_thrown_away() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let many = store
        .write_to(1, &draft(2, "first"), 0)
        .unwrap()
        .conversation;
    let few = store.write_to(3, &draft(2, "old"), 0).unwrap().conversation;
    hotel.run(&format!(
        "UPDATE messenger_messages SET created_at = NOW() - INTERVAL 40 DAY WHERE conversation_id = {few};
         INSERT INTO messenger_messages (conversation_id, sender_id, message)
             SELECT {many}, 1, seq FROM seq_1_to_501;"
    ));
    store.write_to(3, &draft(2, "new"), 0).unwrap();
    assert!(!store.throw_away_old_letters().unwrap());
    assert_eq!(texts(&store.letters(few, 2, 0, 9).unwrap()), ["new"]);
    let left = store.letters(many, 2, 0, 900).unwrap();
    assert_eq!(left.len(), 500);
    assert_eq!(left.last().unwrap().text, "2");
}

/// The emulator throws away a thousand each hour, so a hotel in which more is written keeps ever more of it.
#[test]
fn a_hotel_in_which_much_is_written_does_not_fall_behind() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let many = store.write_to(1, &draft(2, "one"), 0).unwrap().conversation;
    let old = store.write_to(3, &draft(2, "two"), 0).unwrap().conversation;
    hotel.run(&format!(
        "INSERT INTO messenger_messages (conversation_id, sender_id, message)
             SELECT {many}, 1, seq FROM seq_1_to_2600;
         INSERT INTO messenger_messages (conversation_id, sender_id, message, created_at)
             SELECT {old}, 2, seq, NOW() - INTERVAL 40 DAY FROM seq_1_to_2600;"
    ));
    let times = (1..9).find(|_| !store.throw_away_old_letters().unwrap());
    // 2,600 and 2,101 of them, a thousand at once.
    assert_eq!(times, Some(5));
    assert_eq!(texts(&store.letters(old, 2, 0, 9000).unwrap()), ["two"]);
    assert_eq!(store.letters(many, 2, 0, 9000).unwrap().len(), 500);
}

#[test]
fn what_is_kept_for_somebody_is_handed_over_once() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    store.keep_letter(1, 2, "one", 7).unwrap();
    store.keep_letter(3, 2, "other", 8).unwrap();
    store.keep_letter(1, 3, "two", 9).unwrap();
    let kept = store.hand_over(1).unwrap();
    let kept: Vec<_> = kept
        .iter()
        .map(|k| (k.from, k.text.as_str(), k.at))
        .collect();
    assert_eq!(kept, [(2, "one", 7), (3, "two", 9)]);
    assert_eq!(store.hand_over(1).unwrap(), []);
    assert_eq!(store.hand_over(3).unwrap().len(), 1);
}
