//! Who hears what in a running room.

use std::collections::HashSet;

use polaris_game::{
    Arrival, ChatRules, Command, Ears, Layout, Presence, Rights, Room, Settings, VisitId, Voice,
};
use polaris_runtime::Room as _;

use super::stage::{Ear, arrival, at, bare, enter, line, room, room_with, settle, tick};

/// Somebody with something out of the ordinary, let in like anybody else.
fn enter_as(
    room: &mut Room<Ear>,
    user: u8,
    change: impl FnOnce(&mut Arrival<Ear>),
) -> (VisitId, Ear) {
    let ear = Ear::default();
    let mut arrival = arrival(i32::from(user), u64::from(user), &ear);
    change(&mut arrival);
    room.apply(Command::Enter(Box::new(arrival)));
    ear.take();
    (VisitId::new(u64::from(user)), ear)
}

fn say(room: &mut Room<Ear>, visit: VisitId, voice: Voice, text: &str) {
    room.apply(Command::Say(visit, Box::new(line(voice, text))));
}

fn ignoring(users: &[i32]) -> HashSet<i32> {
    users.iter().copied().collect()
}

/// A room of one row, its door at one end.
fn corridor(chat: ChatRules) -> Room<Ear> {
    let settings = Settings {
        chat,
        ..Settings::default()
    };
    bare(Layout::parse("0000000000", 0, 0, 2).unwrap(), settings)
}

#[test]
fn a_line_ends_the_typing_and_goes_to_everybody_near() {
    let mut room = corridor(ChatRules {
        distance: 3,
        ..ChatRules::default()
    });
    let (far, far_ear) = enter(&mut room, 1);
    settle(&mut room, far, at(4, 0));
    let (near, near_ear) = enter(&mut room, 2);
    settle(&mut room, near, at(3, 0));
    let (speaker, ear) = enter(&mut room, 3);
    for ear in [&far_ear, &near_ear, &ear] {
        ear.take();
    }

    say(&mut room, speaker, Voice::Talk, "hello  ");
    assert_eq!(ear.take(), ["2 stops typing", "2 says hello"]);
    assert_eq!(near_ear.take(), ["2 stops typing", "2 says hello"]);
    assert_eq!(far_ear.take(), ["2 stops typing"]);

    say(&mut room, speaker, Voice::Shout, "HELLO");
    assert_eq!(far_ear.take(), ["2 stops typing", "2 shouts HELLO"]);
}

#[test]
fn some_hear_and_some_are_heard_all_over_the_room() {
    let mut room = corridor(ChatRules {
        distance: 0,
        ..ChatRules::default()
    });
    let (keeper, with_rights) = enter_as(&mut room, 1, |arrival| arrival.rights = Rights::Given);
    settle(&mut room, keeper, at(9, 0));
    let (visitor, without) = enter(&mut room, 2);
    settle(&mut room, visitor, at(8, 0));
    let (speaker, _) = enter(&mut room, 3);
    let (loud, _) = enter_as(&mut room, 4, |arrival| arrival.presence.carries = true);
    with_rights.take();
    without.take();

    say(&mut room, speaker, Voice::Talk, "far away");
    assert_eq!(with_rights.take(), ["2 stops typing", "2 says far away"]);
    assert_eq!(without.take(), ["2 stops typing"]);

    say(&mut room, loud, Voice::Talk, "nearby");
    assert_eq!(without.take(), ["3 stops typing", "3 says nearby"]);
}

#[test]
fn a_whisper_is_between_two_and_whoever_may_listen_in() {
    let mut room = room();
    let (speaker, ear) = enter(&mut room, 1);
    let (_, target) = enter(&mut room, 2);
    let (_, bystander) = enter(&mut room, 3);
    let (_, staff) = enter_as(&mut room, 4, |arrival| arrival.ears.hears_whispers = true);
    for ear in [&ear, &target, &bystander] {
        ear.take();
    }

    say(&mut room, speaker, Voice::Whisper(2), "psst");
    assert_eq!(ear.take(), ["0 stops typing", "0 whispers psst"]);
    assert_eq!(target.take(), ["0 stops typing", "0 whispers psst"]);
    assert_eq!(bystander.take(), ["0 stops typing"]);
    assert_eq!(
        staff.take(),
        ["0 stops typing", "0 whispers To user 2: psst"]
    );
}

#[test]
fn a_whisper_to_somebody_who_is_not_there_comes_to_nothing() {
    let mut room = room();
    let (speaker, ear) = enter(&mut room, 1);
    say(&mut room, speaker, Voice::Whisper(9), "psst");
    assert_eq!(ear.take(), [""; 0]);
}

#[test]
fn nobody_hears_whom_they_ignore_or_have_blocked() {
    let mut room = room();
    let (speaker, _) = enter(&mut room, 1);
    let (_, ignores) = enter_as(&mut room, 2, |arrival| {
        arrival.ears.ignored = ignoring(&[1]);
    });
    let (_, blocks) = enter_as(&mut room, 3, |arrival| {
        arrival.ears.blocked = ignoring(&[1]);
    });
    ignores.take();

    for voice in [
        Voice::Talk,
        Voice::Shout,
        Voice::Whisper(2),
        Voice::Whisper(3),
    ] {
        say(&mut room, speaker, voice, "hello");
        assert_eq!(ignores.take(), ["0 stops typing"]);
        assert_eq!(blocks.take(), ["0 stops typing"]);
    }
}

#[test]
fn somebody_may_change_whom_they_hear() {
    let mut room = room();
    let (speaker, _) = enter(&mut room, 1);
    let (listener, heard) = enter(&mut room, 2);

    let ears = Ears {
        ignored: ignoring(&[1]),
        ..Ears::default()
    };
    room.apply(Command::Hear(listener, Box::new(ears)));
    say(&mut room, speaker, Voice::Talk, "one");
    room.apply(Command::Hear(listener, Box::default()));
    say(&mut room, speaker, Voice::Talk, "two");
    assert_eq!(
        heard.take(),
        ["0 stops typing", "0 stops typing", "0 says two"]
    );
}

/// Both clients are told: a client that does not know whom it ignores cannot offer to stop.
#[test]
fn whoever_comes_in_is_told_whom_they_ignore_and_so_are_the_others() {
    let mut room = room();
    let (_, one) = enter_as(&mut room, 1, |arrival| {
        arrival.ears.ignored = ignoring(&[2]);
    });
    let (_, blocks) = enter_as(&mut room, 3, |arrival| {
        arrival.ears.blocked = ignoring(&[2]);
    });
    one.take();

    let ear = Ear::default();
    let mut newcomer = arrival(2, 2, &ear);
    newcomer.ears.ignored = ignoring(&[3, 77]);
    room.apply(Command::Enter(Box::new(newcomer)));

    let about = |ear: &Ear| -> Vec<String> {
        let mut heard = ear.take();
        heard.retain(|heard| heard.starts_with("ignoring"));
        heard
    };
    assert_eq!(about(&one), ["ignoring 2: 1"]);
    assert_eq!(about(&ear), ["ignoring 3: 1"]);
    assert_eq!(about(&blocks), [""; 0], "their client knows");
}

#[test]
fn a_room_masks_its_own_words_for_everybody_but_those_above_it() {
    let mut room = corridor(ChatRules {
        banned_words: vec!["Darn".to_owned()],
        ..ChatRules::default()
    });
    let (speaker, ear) = enter(&mut room, 1);
    let (staff, _) = enter_as(&mut room, 2, |arrival| {
        arrival.presence.is_unfiltered = true;
    });
    ear.take();

    say(&mut room, speaker, Voice::Talk, "darn it");
    assert_eq!(ear.take(), ["0 stops typing", "0 says bobba it"]);
    say(&mut room, staff, Voice::Talk, "darn it");
    assert_eq!(ear.take(), ["1 stops typing", "1 says darn it"]);
}

#[test]
fn somebody_reads_the_words_they_have_masked_when_they_say_them_themselves() {
    let mut room = corridor(ChatRules {
        mask: "***".to_owned(),
        ..ChatRules::default()
    });
    let masked = |arrival: &mut Arrival<Ear>| {
        arrival.ears.masked = vec!["cheese".to_owned()];
    };
    let (one, ear) = enter_as(&mut room, 1, masked);
    let (two, _) = enter(&mut room, 2);
    ear.take();

    say(&mut room, two, Voice::Talk, "Cheese!");
    assert_eq!(ear.take(), ["1 stops typing", "1 says ***!"]);
    say(&mut room, one, Voice::Talk, "Cheese!");
    assert_eq!(ear.take(), ["0 stops typing", "0 says Cheese!"]);
}

#[test]
fn a_rank_is_shown_with_the_name_for_as_long_as_the_line() {
    let mut room = room();
    let (staff, ear) = enter_as(&mut room, 1, |arrival| {
        arrival.presence = Presence {
            titled_name: Some("[ADM] user 1".to_owned()),
            ..Presence::default()
        };
    });
    let (_, old) = enter_as(&mut room, 2, |arrival| arrival.ears.draws_old_chat = true);
    ear.take();

    say(&mut room, staff, Voice::Talk, "hello");
    let titled = [
        "0 stops typing",
        "named [ADM] user 1",
        "0 says hello",
        "named user 1",
    ];
    assert_eq!(ear.take(), titled);
    assert_eq!(old.take(), ["0 stops typing", "0 says hello"]);

    say(&mut room, staff, Voice::Whisper(2), "psst");
    let titled = [
        "0 stops typing",
        "named [ADM] user 1",
        "0 whispers psst",
        "named user 1",
    ];
    assert_eq!(old.take(), titled, "a whisper has it all the same");
}

#[test]
fn a_line_nobody_may_hear_wakes_whoever_says_it() {
    let mut room = room();
    let (speaker, ear) = enter(&mut room, 1);
    for _ in 0..=300 {
        tick(&mut room);
    }
    assert_eq!(ear.take(), ["0 sleeps"]);

    room.apply(Command::SayNothing(speaker));
    assert_eq!(ear.take(), ["0 wakes", "0 stops typing"]);
    say(&mut room, speaker, Voice::Talk, "");
    assert_eq!(ear.take(), ["0 stops typing"]);
    say(&mut room, speaker, Voice::Talk, " \t ");
    assert_eq!(ear.take(), ["0 stops typing", "0 says  "]);
}

#[test]
fn everybody_sees_somebody_type() {
    let mut room = room();
    let (typist, _) = enter(&mut room, 1);
    let (_, other) = enter(&mut room, 2);
    room.apply(Command::Type(typist, true));
    room.apply(Command::Type(typist, false));
    assert_eq!(other.take(), ["0 types", "0 stops typing"]);
}

#[test]
fn a_notice_is_for_one() {
    let mut room = room();
    let (visit, ear) = enter(&mut room, 1);
    let (_, other) = enter(&mut room, 2);
    ear.take();
    room.apply(Command::Notify(visit, "careful".to_owned()));
    assert_eq!(ear.take(), ["0 whispers careful"]);
    assert_eq!(other.take(), [""; 0]);
}

/// Somebody facing east, and somebody else north-east of them.
fn side_by_side() -> (Room<Ear>, VisitId, Ear) {
    let mut room = room_with(Settings::default());
    let (listener, heard) = enter(&mut room, 1);
    settle(&mut room, listener, at(2, 1));
    let (speaker, _) = enter(&mut room, 2);
    settle(&mut room, speaker, at(3, 0));
    heard.take();
    (room, speaker, heard)
}

#[test]
fn whoever_hears_somebody_looks_their_way_for_five_seconds() {
    let (mut room, speaker, heard) = side_by_side();
    say(&mut room, speaker, Voice::Talk, "over here");
    heard.take();

    let mut told = Vec::new();
    for cycle in 1..=20 {
        tick(&mut room);
        if !heard.take().is_empty() {
            told.push(cycle);
        }
    }
    assert_eq!(told, [1, 11], "they look, and look ahead again");
}

#[test]
fn a_later_line_keeps_them_looking() {
    let (mut room, speaker, heard) = side_by_side();
    say(&mut room, speaker, Voice::Talk, "over here");
    for _ in 0..5 {
        tick(&mut room);
    }
    say(&mut room, speaker, Voice::Talk, "yes, here");
    heard.take();

    let mut told = Vec::new();
    for cycle in 1..=20 {
        tick(&mut room);
        if !heard.take().is_empty() {
            told.push(cycle);
        }
    }
    assert_eq!(told, [1, 11]);
}

#[test]
fn whoever_walks_or_sleeps_looks_at_nobody() {
    let (mut room, speaker, heard) = side_by_side();
    for _ in 0..=300 {
        tick(&mut room);
    }
    heard.take();
    say(&mut room, speaker, Voice::Talk, "over here");
    heard.take();
    tick(&mut room);
    assert_eq!(heard.take(), [""; 0]);
}

#[test]
fn a_visit_that_is_over_says_nothing() {
    let mut room = room();
    let (_, ear) = enter(&mut room, 1);
    let gone = VisitId::new(99);
    say(&mut room, gone, Voice::Shout, "boo");
    room.apply(Command::SayNothing(gone));
    room.apply(Command::Type(gone, true));
    room.apply(Command::Notify(gone, "boo".to_owned()));
    assert_eq!(ear.take(), [""; 0]);
}
