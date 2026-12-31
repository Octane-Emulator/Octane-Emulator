//! Frank, who serves, answers and shows people out.

use octane_game::room::bot::{BotEntry, Lesson, Manners, Trade};
use octane_game::{
    Bot, BotId, Command, Direction, Position, Room, Settings, Sway, ToolWish, VisitId, WiredCommand,
};
use octane_runtime::Room as _;

use super::bots::{bot, enter_owner, of_unit, room_of, say, settings, standing, ticks};
use super::stage::{Ear, arrival, at, enter, settle};

const FRANK: BotId = BotId::new(50);

fn frank(roams: bool) -> Bot {
    Bot {
        trade: Trade::Escort,
        roams,
        ..bot(50)
    }
}

fn mannered() -> Settings {
    let mut settings = settings();
    settings.bots.serving.manners = Manners {
        door_lines: vec!["Out!".to_owned()],
        excuse: "Busy.".to_owned(),
        replies: vec![
            ("life".to_owned(), vec!["Like popcorn.".to_owned()].into()),
            ("tea".to_owned(), vec!["I prefer coffee.".to_owned()].into()),
        ],
        ..Manners::default()
    }
    .into();
    // He does not stroll away during a test.
    settings.bots.stroll = Some(0);
    settings
}

fn with_frank(roams: bool, position: Position) -> (Room<Ear>, super::stage::Pages) {
    room_of(mannered(), vec![standing(frank(roams), position)])
}

#[test]
fn frank_answers_what_he_knows() {
    let (mut room, _) = with_frank(false, at(3, 1));
    let (visit, ear) = enter(&mut room, 2);
    settle(&mut room, visit, at(2, 1));
    ear.take();
    say(&mut room, visit, "What is LIFE?");
    say(&mut room, visit, "some tea, please");
    let said = of_unit(ear.take(), "0");
    assert_eq!(said, ["0 says Like popcorn.", "0 says I prefer coffee."]);
}

#[test]
fn frank_is_busy_for_a_moment_whatever_is_said() {
    let (mut room, _) = with_frank(false, at(3, 1));
    let (visit, ear) = enter(&mut room, 2);
    settle(&mut room, visit, at(2, 1));
    ear.take();
    say(&mut room, visit, "hello");
    assert_eq!(of_unit(ear.take(), "0"), [""; 0]);
    say(&mut room, visit, "life");
    say(&mut room, visit, "life!");
    let told = of_unit(ear.take(), "0");
    assert_eq!(told, ["0 whispers Busy."], "he says so once");
    ticks(&mut room, 2);
    ear.take();
    say(&mut room, visit, &"life ".repeat(60));
    assert_eq!(of_unit(ear.take(), "0"), [""; 0], "that is too long");
    say(&mut room, visit, "life");
    assert_eq!(of_unit(ear.take(), "0"), ["0 says Like popcorn."]);
}

#[test]
fn frank_brings_something_and_goes_back() {
    let mut settings = mannered();
    settings.bots.serving.manners = Manners::default().into();
    let (mut room, pages) = room_of(settings, vec![standing(frank(true), at(4, 1))]);
    let (visit, ear) = enter(&mut room, 2);
    settle(&mut room, visit, at(1, 1));
    ear.take();
    say(&mut room, visit, "tea");
    ticks(&mut room, 20);
    let heard = ear.take();
    let served = heard
        .iter()
        .position(|h| h == "0 says Here is your tea user 2");
    let home = heard.iter().rposition(|h| h == "0 at 4,1 facing 2 /");
    assert!(served.is_some() && home > served, "{heard:?}");
    assert!(
        heard
            .iter()
            .any(|h| h.contains("0 at 3,1 facing 2 /mv 4,1")),
        "on foot: {heard:?}"
    );
    let home = Box::new(standing(frank(true), at(4, 1)));
    assert_eq!(pages.take(), [BotEntry::Changed(home)]);
    say(&mut room, visit, "tea");
    assert_eq!(ear.take().last().unwrap(), "0 holds 27", "he is free again");
}

#[test]
fn frank_shows_somebody_out_and_is_back_at_once() {
    let (mut room, pages) = with_frank(true, at(3, 1));
    let (visit, ear) = enter(&mut room, 2);
    let (other, witness) = enter(&mut room, 3);
    settle(&mut room, other, at(4, 2));
    settle(&mut room, visit, at(2, 1));
    ear.take();
    witness.take();
    say(&mut room, visit, "Please show me the door!");
    assert_eq!(of_unit(witness.take(), "0"), ["0 says Out!"]);
    ticks(&mut room, 20);
    let heard = witness.take();
    let gone = heard.iter().position(|h| h == "removed 1");
    let home = heard
        .iter()
        .rposition(|h| h.contains("0 at 3,1 facing 2 /"));
    assert!(gone.is_some() && home > gone, "{heard:?}");
    assert!(heard.iter().any(|h| h.contains("0 at 0,1")), "{heard:?}");
    let kept = pages.take();
    assert!(
        kept.iter()
            .any(|entry| matches!(entry, BotEntry::Changed(lodger) if lodger.position == at(3, 1))),
        "{kept:?}"
    );
}

#[test]
fn frank_who_stays_where_he_is_shows_people_out_from_there() {
    let (mut room, _) = with_frank(false, at(3, 1));
    let (visit, _) = enter(&mut room, 2);
    let (_, witness) = enter(&mut room, 3);
    settle(&mut room, visit, at(2, 1));
    say(&mut room, visit, "kick me");
    ticks(&mut room, 2);
    witness.take();
    ticks(&mut room, 6);
    assert!(witness.take().contains(&"removed 1".to_owned()));
}

#[test]
fn frank_can_be_taught_nothing_but_to_turn() {
    let (mut room, pages) = with_frank(true, at(3, 1));
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    pages.take();
    let teach = |lesson| Command::Teach(owner, FRANK, Box::new(lesson));
    room.apply(teach(Lesson::Dance));
    room.apply(teach(Lesson::Name("Hank".to_owned())));
    assert_eq!(ear.take(), [""; 0]);
    assert_eq!(pages.take(), []);
    room.apply(teach(Lesson::Turn));
    assert_eq!(ear.take(), ["0 at 3,1 facing 4 /"]);
}

/// The emulator has him walk back to where he was first put.
#[test]
fn frank_stays_where_somebody_has_moved_him() {
    let (mut room, _) = with_frank(true, at(3, 1));
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    say(&mut room, owner, "hello");
    ticks(&mut room, 6);
    let to = Command::MoveBot(owner, FRANK, at(4, 0), Direction::South);
    room.apply(to);
    ear.take();
    say(&mut room, owner, "hello");
    ticks(&mut room, 20);
    let heard = of_unit(ear.take(), "0");
    assert!(!heard.iter().any(|h| h.contains("mv")), "{heard:?}");
}

/// The emulator has him go back to where he was first put.
#[test]
fn frank_stays_where_somebody_has_moved_him_in_the_creator_tools() {
    let (mut room, _) = with_frank(true, at(3, 1));
    let (owner, ear) = (VisitId::new(1), Ear::default());
    let mut builder = arrival(1, 1, &ear);
    builder.wired.may_set = Sway::Everything;
    room.apply(Command::Enter(Box::new(builder)));
    settle(&mut room, owner, at(1, 1));
    say(&mut room, owner, "hello");
    ticks(&mut room, 6);
    let mut heard_after = |to: (i32, i32), way| {
        let shift = ToolWish::Shift { unit: 0, to, way };
        room.apply(WiredCommand::Tool(owner, shift).into());
        ticks(&mut room, 6);
        ear.take();
        say(&mut room, owner, "hello");
        ticks(&mut room, 20);
        of_unit(ear.take(), "0")
    };
    assert_eq!(heard_after((4, 0), 4), [""; 0], "he was moved");
    assert_eq!(heard_after((4, 0), 2), [""; 0], "he was turned");
}
