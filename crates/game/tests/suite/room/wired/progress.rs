//! Boxes that get people further with what the whole hotel counts, and those about groups.

use std::sync::Arc;

use polaris_game::furniture::wired::{
    Boon, BoonKind, Bounty, BoxKind, Deed, EffectKind, Enrolling, EnrollingKind, Enrolment, Extra,
    Family, Form, Gift, Holder, Maker, Operand, OwnGuild, Progress, ProgressKind, Setup, Subject,
    UserSource, Variable,
};
use polaris_game::{
    Advancement, Command, Entry, Gain, ItemId, Rights, Sway, VisitId, WiredCommand, WiredPass,
    WiredRules,
};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, arrival, enter};
use super::{Stage, effect, news, piece, says};

const USERS: UserSource = UserSource::Trigger;

fn gets(progress: Progress) -> Setup {
    effect(Deed::Progress(Box::new(progress)))
}

fn number(number: i32) -> Operand {
    Operand {
        number,
        ..Operand::default()
    }
}

fn achieves(name: &str) -> Setup {
    gets(Progress::Achieve {
        name: name.to_owned(),
        users: USERS,
    })
}

fn advances(name: &str, is_raised: bool, amount: Operand) -> Setup {
    gets(Progress::Advance {
        name: name.to_owned(),
        is_raised,
        amount,
        users: USERS,
    })
}

fn names(names: &[&str]) -> Setup {
    let names = names.iter().map(|name| (*name).to_owned());
    Setup::Extra(Extra::Achievements(names.collect()))
}

/// What people were to get further with since last asked, and how many each time.
fn gains(stage: &Stage) -> Vec<(usize, Gain)> {
    let entries = stage.pages.take_all().into_iter();
    let gains = entries.filter_map(|entry| match entry {
        Entry::Advanced(advancement) => {
            let Advancement { who, what } = *advancement;
            Some((who.len(), what))
        }
        _ => None,
    });
    gains.collect()
}

#[test]
fn an_achievement_is_given_whatever_the_room_says() {
    let mut stage = Stage::with(&[&[says("go"), achieves("Login")]]);
    let (visit, _) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    assert_eq!(gains(&stage), [(1, Gain::Step("Login".to_owned()))]);
}

#[test]
fn people_only_advance_with_what_an_extra_of_the_room_names() {
    let mut stage = Stage::with(&[
        &[says("go"), advances("Login", false, number(5))],
        &[says("go"), advances("Tag", true, number(7))],
        &[says("go"), advances("Tag", true, number(0))],
        &[names(&["Tag", "Dance"])],
    ]);
    let (visit, _) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    let gain = Gain::Achievement {
        name: "Tag".to_owned(),
        amount: 7,
        is_raised: true,
    };
    assert_eq!(gains(&stage), [(1, gain)]);
}

#[test]
fn how_much_can_be_what_a_variable_is() {
    let points = Setup::Maker(Maker::new(Holder::Room, "points".to_owned(), true, 1));
    let by = |number| Operand {
        is_variable: true,
        number,
        what: Subject {
            variable: Some(Variable::Made(ItemId::new(30))),
            holder: Holder::Room,
            ..Subject::default()
        },
        ..Operand::default()
    };
    let track = gets(Progress::Track {
        track: "season".to_owned(),
        task: "games".to_owned(),
        is_added: true,
        amount: by(9),
        users: USERS,
    });
    let raises = effect(Deed::Change {
        what: by(0).what,
        operation: polaris_game::furniture::wired::Operation::Add,
        by: number(2),
    });
    let mut stage = Stage::with(&[&[says("go"), track], &[says("more"), raises], &[points]]);
    let (visit, _) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    assert_eq!(gains(&stage), [], "it is nothing yet");
    stage.say(visit, "more");
    stage.pages.take_all();
    stage.say(visit, "go");
    let gain = Gain::Task {
        track: "season".to_owned(),
        task: "games".to_owned(),
        times: 2,
        is_added: true,
    };
    assert_eq!(gains(&stage), [(1, gain)]);
}

#[test]
fn a_track_begins_anew() {
    let resets = gets(Progress::Reset {
        track: "season".to_owned(),
        users: USERS,
    });
    let fame = effect(Deed::Grant(Gift {
        what: Boon::Fame(5),
        users: USERS,
    }));
    let mut stage = Stage::with(&[&[says("go"), resets, fame]]);
    let (visit, _) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    let entries = stage.pages.take_all();
    let granted = Entry::Granted(visit, Boon::Fame(5));
    assert!(entries.contains(&granted), "{entries:?}");
    let gain = Entry::Advanced(Box::new(Advancement {
        who: vec![visit],
        what: Gain::Reset("season".to_owned()),
    }));
    assert!(entries.contains(&gain), "{entries:?}");
}

/// A room in which the hotel lets wired get people further with these.
fn allowing(allowed: &[&str], stacks: &[&[Setup]]) -> Stage {
    let allowed = allowed.iter().map(|name| (*name).to_owned());
    let rules = WiredRules {
        achievements: Arc::new(allowed.collect()),
        ..WiredRules::default()
    };
    Stage::by(rules, Vec::new(), stacks)
}

/// Lets the owner in, who may have boxes give people things, with all they hear.
fn enter_giver(stage: &mut Stage) -> (VisitId, Ear) {
    let ear = Ear::default();
    let mut arrival = arrival(1, 1, &ear);
    arrival.rights = Rights::Owner;
    arrival.wired = WiredPass {
        may_look: true,
        may_set: Sway::Everything,
        bounty: Bounty::Gifts,
        ..WiredPass::default()
    };
    stage.room.apply(Command::Enter(Box::new(arrival)));
    (VisitId::new(1), ear)
}

fn sets(visit: VisitId, id: i32, family: Family, form: Form) -> Command<Ear> {
    let form = Some(Box::new(form));
    WiredCommand::SetBox(visit, ItemId::new(id), family, form).into()
}

#[test]
fn clients_know_what_people_can_get_further_with_here() {
    let mut stage = allowing(
        &["Tag", "Swim"],
        &[
            &[achieves("Login"), achieves(" "), achieves("Tag")],
            &[names(&["Tag", "Dance", "Swim"])],
        ],
    );
    let (visit, ear) = enter_giver(&mut stage);
    let heard = ear.take();
    assert!(
        heard.contains(&"wired here: Login, Tag, Swim".to_owned()),
        "{heard:?}"
    );

    let form = Form {
        text: "Dance".to_owned(),
        ..Form::default()
    };
    stage.room.apply(sets(visit, 20, Family::Extra, form));
    assert_eq!(news(&ear), ["wired here: Login, Tag", "set"]);

    stage.room.apply(Command::PickUp(visit, ItemId::new(10)));
    let heard = news(&ear);
    let told = heard.iter().position(|line| line == "wired here: Tag");
    let gone = heard.iter().position(|line| line == "picked up 10");
    assert!(told.is_some() && told < gone, "{heard:?}");

    let mut enabler = piece(77, "wf_xtra_achievement_enabler", 1, super::at(1, 1), 0.0);
    enabler.item.id = ItemId::new(77);
    let placement = polaris_game::Placement::Floor(super::at(1, 1), polaris_game::Direction::North);
    let item = Box::new(enabler.item);
    stage.room.apply(Command::Place(visit, item, placement));
    let heard = news(&ear);
    assert_eq!(heard.first().map(String::as_str), Some("wired here: Tag"));
}

#[test]
fn only_whoever_may_give_things_sets_such_a_box() {
    let mut stage = Stage::with(&[&[achieves("Login"), names(&[])]]);
    let (visit, ear) = stage.enter_owner();
    let form = || Form {
        text: "Tag".to_owned(),
        ..Form::default()
    };
    stage.room.apply(sets(visit, 10, Family::Effect, form()));
    stage.room.apply(sets(visit, 11, Family::Extra, form()));
    let refused = "not set: There was an error while saving that effect";
    assert_eq!(news(&ear), [refused; 2]);
}

fn enrols(guild: i32, what: Enrolment) -> Setup {
    effect(Deed::Enrol(Enrolling {
        guild,
        users: USERS,
        what,
    }))
}

#[test]
fn a_box_about_a_group_is_its_owners_alone() {
    let mut stage = Stage::with(&[&[says("go"), enrols(4, Enrolment::Invited)]]);
    let ear = Ear::default();
    let mut other = arrival(3, 3, &ear);
    other.wired = WiredPass {
        may_look: true,
        may_set: Sway::Most,
        ..WiredPass::default()
    };
    stage.room.apply(Command::Enter(Box::new(other)));
    ear.take();
    let (stranger, item) = (VisitId::new(3), ItemId::new(11));
    stage.pages.take_all();
    let form = || Form {
        numbers: vec![4],
        ..Form::default()
    };
    stage
        .room
        .apply(WiredCommand::OpenBox(stranger, item).into());
    stage.room.apply(sets(stranger, 11, Family::Effect, form()));
    let refused = "not set: wiredfurni.error.owner_only";
    assert_eq!(news(&ear), [refused; 2]);
    assert_eq!(stage.pages.take_all(), []);

    let (owner, own) = stage.enter_owner();
    stage.pages.take_all();
    stage.room.apply(WiredCommand::OpenBox(owner, item).into());
    stage.room.apply(sets(owner, 11, Family::Effect, form()));
    let asked = Some((Family::Effect, Box::new(form())));
    let expected = [
        Entry::GuildsAsked(owner, item, 1, None),
        Entry::GuildsAsked(owner, item, 1, asked.clone()),
    ];
    assert_eq!(stage.pages.take_all(), expected);
    assert_eq!(news(&own), Vec::<String>::new());

    let guilds = |id| -> Arc<[OwnGuild]> {
        let name = "Foxes".to_owned();
        Arc::new([OwnGuild { id, name }])
    };
    let answers = |form, id| WiredCommand::ConsultGuilds(owner, item, form, guilds(id)).into();
    stage.room.apply(answers(asked.clone(), 5));
    stage.room.apply(answers(asked, 4));
    let refused = "not set: wiredfurni.error.group_not_owned";
    assert_eq!(news(&own), [refused, "set"]);
}

#[test]
fn people_are_asked_to_join_by_the_owner_of_the_box() {
    let out = Enrolment::Removed { withdraws: 1 };
    let mut stage = Stage::with(&[&[says("go"), enrols(4, out), enrols(0, out)]]);
    let (visit, _) = enter(&mut stage.room, 2);
    stage.pages.take_all();
    stage.say(visit, "go");
    let enrolling = Enrolling {
        guild: 4,
        users: USERS,
        what: out,
    };
    let entries = stage.pages.take_all();
    assert_eq!(entries, [Entry::Enrolled(1, vec![visit], enrolling)]);
}

#[test]
fn the_boxes_are_known_by_their_names() {
    let kinds = [
        ("wf_act_give_achievement", ProgressKind::Achieve),
        ("wf_act_progress_achievement", ProgressKind::Advance),
        ("wf_act_progress_reward_track", ProgressKind::Track),
        ("wf_act_reset_reward_track", ProgressKind::Reset),
    ];
    for (name, kind) in kinds {
        let kind = BoxKind::Effect(EffectKind::Progress(kind));
        assert_eq!(BoxKind::named(name), Some(kind), "{name}");
    }
    let guilds = [
        ("wf_act_invite_group", EnrollingKind::Invite),
        ("wf_act_remove_group", EnrollingKind::Remove),
    ];
    for (name, kind) in guilds {
        let kind = BoxKind::Effect(EffectKind::Enrol(kind));
        assert_eq!(BoxKind::named(name), Some(kind), "{name}");
    }
    let fame = BoxKind::Effect(EffectKind::Grant(BoonKind::Fame));
    assert_eq!(
        BoxKind::named("wf_act_give_hotelview_hof_points"),
        Some(fame)
    );
}
