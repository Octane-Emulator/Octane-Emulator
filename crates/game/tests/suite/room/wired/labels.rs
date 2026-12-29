//! What is written on furniture that is there to be read.

use polaris_game::furniture::wired::{Extra, Label, Setup};
use polaris_game::{Command, Entry, ItemId, Rights, Sway, VisitId, WiredCommand, WiredPass};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, enter};
use super::{Stage, news, says};

/// The labels that are there, one for everybody and one for whoever may look into boxes.
const OPEN: i32 = 10;
const HIDDEN: i32 = 11;

const BLUE: i32 = 4_278_912;
const GREEN: i32 = 4_157_508;

fn label(text: &str, is_for_all: bool) -> Setup {
    Setup::Extra(Extra::Label(Label {
        text: text.to_owned(),
        is_for_all,
        ..Label::default()
    }))
}

fn room() -> Stage {
    let labels = [label("for all", true), label("for a few", false)];
    Stage::around(Vec::new(), &[&labels, &[says("go")]])
}

fn write(stage: &mut Stage, visit: VisitId, id: i32, text: &str) {
    let writes = WiredCommand::WriteLabel(visit, ItemId::new(id), text.to_owned());
    stage.room.apply(writes.into());
}

fn set(stage: &mut Stage, visit: VisitId, id: i32, looks: (i32, i32), stays_open: bool) {
    let sets = WiredCommand::SetLabel(visit, ItemId::new(id), looks, stays_open);
    stage.room.apply(sets.into());
}

/// Lets somebody in, and gives back what they hear then of labels.
fn heard_by(stage: &mut Stage, may_look: bool) -> (VisitId, Ear, Vec<String>) {
    let ear = Ear::default();
    let mut coming = super::super::stage::arrival(3, 3, &ear);
    coming.wired = WiredPass {
        may_look,
        may_set: Sway::Nothing,
        ..WiredPass::default()
    };
    stage.room.apply(Command::Enter(Box::new(coming)));
    let heard = of_labels(&ear);
    (VisitId::new(3), ear, heard)
}

fn of_labels(ear: &Ear) -> Vec<String> {
    let mut heard = news(ear);
    heard.retain(|line| line.starts_with("labels"));
    heard
}

const NOTHING: [&str; 0] = [];

#[test]
fn whoever_comes_in_is_told_of_the_labels_they_may_read() {
    let mut stage = room();
    let (visit, ear, heard) = heard_by(&mut stage, false);
    assert_eq!(heard, [format!("labels: 10:for all/{BLUE}/0/false")]);
    // Whenever it is said what they may do they are told again, even if that is what they might already.
    let pass = WiredPass {
        may_look: true,
        ..WiredPass::default()
    };
    let both = format!("labels: 10:for all/{BLUE}/0/false 11:for a few/{BLUE}/1/false");
    for _ in 0..2 {
        stage
            .room
            .apply(Command::Entitle(visit, Rights::Given, pass));
        assert_eq!(of_labels(&ear), std::slice::from_ref(&both));
    }
    stage.room.apply(Command::Leave(visit));
    let (_, _, heard) = heard_by(&mut stage, true);
    assert_eq!(heard, [both]);
}

#[test]
fn a_label_that_changes_is_told_to_everybody_who_may_read_it() {
    let mut stage = room();
    let (owner, own) = stage.enter_owner();
    let (visit, ear) = enter(&mut stage.room, 2);
    write(&mut stage, visit, OPEN, "mine");
    assert_eq!(of_labels(&own), NOTHING, "it is not theirs to write on");
    stage.pages.take_all();

    write(&mut stage, owner, OPEN, "a\r\nb\tc");
    let changed = [format!("labels now: 10:a\nb c/{BLUE}/0/false without []")];
    assert_eq!(of_labels(&own), changed);
    assert_eq!(of_labels(&ear), changed);
    let entries = stage.pages.take_all();
    let is_written = |entry: &Entry| match entry {
        Entry::Wired(id, setup) => {
            id.get() == OPEN
                && matches!(&**setup, Setup::Extra(Extra::Label(own)) if own.text == "a\nb c")
        }
        _ => false,
    };
    assert!(
        matches!(&entries[..], [entry] if is_written(entry)),
        "{entries:?}"
    );

    // Somebody who may not read it has it no more.
    set(&mut stage, owner, OPEN, (GREEN, 1), true);
    let few = [format!("labels now: 10:a\nb c/{GREEN}/1/false without []")];
    assert_eq!(of_labels(&own), few);
    assert_eq!(of_labels(&ear), ["labels now: without [10]"]);
    set(&mut stage, owner, HIDDEN, (7, 0), true);
    let all = [format!("labels now: 11:for a few/{BLUE}/0/true without []")];
    assert_eq!(of_labels(&ear), all);
}

#[test]
fn a_label_that_is_taken_away_says_nothing_any_more() {
    let mut stage = room();
    let (owner, own) = stage.enter_owner();
    let (_, ear) = enter(&mut stage.room, 2);
    of_labels(&ear);
    stage.room.apply(Command::PickUp(owner, ItemId::new(OPEN)));
    assert_eq!(of_labels(&own), ["labels now: without [10]"]);
    assert_eq!(of_labels(&ear), ["labels now: without [10]"]);
    // What is no label is not written on.
    write(&mut stage, owner, 20, "go");
    set(&mut stage, owner, 20, (GREEN, 0), true);
    assert_eq!(of_labels(&own), NOTHING);
}

#[test]
fn nothing_happens_when_a_label_is_clicked() {
    let mut stage = room();
    let (owner, own) = stage.enter_owner();
    news(&own);
    stage.room.apply(Command::Use(owner, ItemId::new(OPEN)));
    stage.room.apply(Command::Click(owner, ItemId::new(OPEN)));
    assert_eq!(news(&own), NOTHING);
}
