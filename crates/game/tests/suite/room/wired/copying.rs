//! The boxes of a room, drawn up and built again elsewhere.

use std::collections::BTreeMap;
use std::sync::Arc;

use polaris_game::furniture::chest::{Chest, Inside, Keeps, Seeds, Size};
use polaris_game::furniture::wired::{
    Blueprint, Bounty, Deed, DrawnBox, DrawnPiece, Extra, Form, Holder, Lasting, Maker, OwnGuild,
    Pick, Setup, Trigger,
};
use polaris_game::furniture::{FloorItem, Item, Kind, Owner};
use polaris_game::{
    Appraisal, Command, Construction, Entry, Fate, ItemId, Material, Position, Rights, Room,
    Supplies, Sway, VisitId, WiredCommand, WiredPass, WiredRules,
};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, Pages, arrival, at, enter};
use super::{Stage, effect, owner, piece, says, toggle, toggles};

/// Where the first stack lies, and where it does in the other room.
const HERE: Position = at_square(4, 0);
const THERE: Position = at_square(3, 1);

const fn at_square(x: u16, y: u16) -> Position {
    Position::new(x, y)
}

/// A piece of this name.
fn called(id: i32, name: &str, behaviour: &str, position: Position, z: f64) -> FloorItem {
    let mut item = piece(id, behaviour, 3, position, z);
    let definition = Arc::make_mut(&mut item.item.definition);
    name.clone_into(&mut definition.name);
    definition.kind = Kind::of(behaviour, name, "");
    item
}

fn of_somebody_else(mut item: FloorItem) -> FloorItem {
    item.item.owner = Owner {
        id: 7,
        name: "user 7".into(),
    };
    item
}

/// A room with this in it, and somebody who may set its boxes.
struct Site {
    room: Room<Ear>,
    pages: Pages,
    visit: VisitId,
    ear: Ear,
}

impl Site {
    fn with(floor: Vec<FloorItem>, setups: Vec<(i32, Setup)>) -> Self {
        Self::open(floor, setups, |_| {})
    }

    /// The same where whoever comes in is let do something else.
    fn open(
        floor: Vec<FloorItem>,
        setups: Vec<(i32, Setup)>,
        change: impl FnOnce(&mut polaris_game::Arrival<Ear>),
    ) -> Self {
        let stage = Stage::by(WiredRules::default(), floor, &[]);
        let setups = setups
            .into_iter()
            .map(|(id, setup)| (ItemId::new(id), setup));
        let mut room = stage.room.with_wired(setups, Arc::default());
        let ear = Ear::default();
        let mut arrival = arrival(owner().id, 1, &ear);
        arrival.rights = Rights::Owner;
        arrival.wired = WiredPass {
            may_look: true,
            may_set: Sway::Everything,
            ..WiredPass::default()
        };
        change(&mut arrival);
        room.apply(Command::Enter(Box::new(arrival)));
        ear.take();
        stage.pages.take_all();
        stage.pages.take_goals();
        Self {
            room,
            pages: stage.pages,
            visit: VisitId::new(1),
            ear,
        }
    }

    fn draw(&mut self) -> Blueprint {
        self.room.apply(WiredCommand::DrawUp(self.visit).into());
        match self.pages.take_all().pop() {
            Some(Entry::DrawnUp(visit, count, Some(drawn))) if visit == self.visit => {
                assert_eq!(count, drawn.boxes.len());
                *drawn
            }
            other => panic!("nothing was drawn up: {other:?}"),
        }
    }

    /// Asks for a blueprint to be built by somebody who has these in no room, and says what comes of that.
    fn plan(&mut self, construction: Construction, has: &[Item]) -> Vec<Entry> {
        let has = has.iter();
        let has = has.map(|item| (item.id, Arc::clone(&item.definition)));
        let construction = Construction {
            spares: has.collect(),
            ..construction
        };
        let command = WiredCommand::Plan(self.visit, Box::new(construction));
        self.room.apply(command.into());
        self.pages.take_all()
    }

    /// The same, and if they mean it the hotel words the forms that are asked for and hands this over.
    fn build(
        &mut self,
        construction: Construction,
        has: &[Item],
        supplies: Supplies,
    ) -> (Material, Vec<Entry>) {
        let mut entries = self.plan(construction, has);
        let asked = entries.pop_if(|entry| matches!(entry, Entry::MaterialAsked(..)));
        let Some(Entry::MaterialAsked(visit, construction, material)) = asked else {
            return (Material::default(), entries);
        };
        assert_eq!(visit, self.visit);
        assert_eq!(entries, [], "nothing is done yet");
        let forms = worded(&construction.blueprint, &material);
        let supplies = Supplies { forms, ..supplies };
        (material, self.supply(*construction, supplies))
    }

    fn supply(&mut self, construction: Construction, supplies: Supplies) -> Vec<Entry> {
        let command = WiredCommand::Build(self.visit, Box::new(construction), Box::new(supplies));
        self.room.apply(command.into());
        self.pages.take_all()
    }
}

/// The forms that are asked for, in a hotel where all of them may be said as they are.
fn worded(blueprint: &Blueprint, material: &Material) -> BTreeMap<usize, Form> {
    let forms = material.forms.iter().map(|&place| {
        let mut form = blueprint.boxes[place].form.clone().unwrap();
        form.keyword.clone_from(&form.text);
        (place, form)
    });
    forms.collect()
}

/// Where the corner comes to be, and what becomes of each box and why.
type Told = ((i32, i32), Vec<(Fate, i32, String)>);

/// The same out of what a room has said, and all that it has said before.
fn told(mut entries: Vec<Entry>) -> (Told, Vec<Entry>) {
    let Some(Entry::Built(_, _, Some(appraisal))) = entries.pop() else {
        panic!("nobody was told what became of it: {entries:?}");
    };
    let Appraisal { corner, findings } = *appraisal;
    let findings = findings.into_iter().map(|found| {
        let item = found.item.map_or(0, ItemId::get);
        let why = found.why.rsplit('.').next().unwrap().to_owned();
        (found.fate, item, why)
    });
    ((corner, findings.collect()), entries)
}

fn meant(blueprint: Blueprint) -> Construction {
    Construction {
        blueprint,
        is_at_their_feet: false,
        takes_from_inventory: true,
        is_meant: true,
        spares: Vec::new(),
    }
}

/// What a box was set to last.
fn set_to(entries: &[Entry], id: i32) -> Option<&Setup> {
    entries.iter().rev().find_map(|entry| match entry {
        Entry::Wired(item, setup) if item.get() == id => Some(&**setup),
        _ => None,
    })
}

/// A box for a word, and one that switches things.
fn stack(ids: [i32; 2], position: Position) -> Vec<FloorItem> {
    vec![
        called(ids[0], "says", "wf_trg_says_something", position, 0.0),
        called(ids[1], "switch", "wf_act_toggle_state", position, 0.5),
    ]
}

fn makes(name: &str) -> Setup {
    Setup::Maker(Maker {
        table: None,
        of: Holder::User,
        name: name.to_owned(),
        has_value: true,
        lasts: Lasting::Visit,
    })
}

#[test]
fn whatever_is_on_a_blueprint_goes_by_its_place() {
    let mut floor = stack([10, 11], HERE);
    floor.extend([
        called(30, "lamp", "default", at(2, 1), 0.0),
        called(31, "rug", "default", at(2, 1), 0.1),
        called(32, "lamp", "default", at(2, 1), 0.2),
        of_somebody_else(called(12, "maker", "wf_var_user", at(4, 1), 0.0)),
        called(13, "keys", "wf_xtra_var_web_api", at(1, 0), 0.0),
    ]);
    let mut site = Site::with(
        floor,
        vec![
            (10, says("go")),
            (11, toggles(&[32, 10, 30, 999])),
            (12, makes("points")),
            (13, Setup::Extra(Extra::WebApi(Box::default()))),
        ],
    );
    let drawn = site.draw();
    assert_eq!(drawn.corner, (4, 0));
    let names: Vec<_> = drawn.boxes.iter().map(|drawn| &*drawn.name).collect();
    assert_eq!(names, ["says", "switch", "maker"], "keys are nobody else's");
    let families = drawn.boxes.iter().map(|drawn| &*drawn.family);
    assert_eq!(
        families.collect::<Vec<_>>(),
        ["TRIGGER", "ACTION", "VARIABLE"]
    );
    assert_eq!(drawn.boxes[2].offset, (0, 1));
    assert_eq!(
        drawn.boxes[1].picks,
        [Pick::Piece(0), Pick::Box(0), Pick::Piece(1)]
    );
    let lamp = |below| {
        Some(DrawnPiece {
            name: "lamp".to_owned(),
            offset: (-2, 1),
            below,
        })
    };
    assert_eq!(drawn.pieces, [lamp(1), lamp(0)]);
    assert_eq!(drawn.boxes[0].form.as_ref().unwrap().text, "go");

    // It is only for whoever may set boxes.
    let (guest, _) = enter(&mut site.room, 2);
    site.pages.take_all();
    site.room.apply(WiredCommand::DrawUp(guest).into());
    assert_eq!(site.pages.take_all(), []);
}

#[test]
fn there_can_be_too_many_boxes_for_one() {
    let boxes = |count: i32| {
        let boxes = (0..count).map(|index| {
            let position = at(u16::try_from(index % 3).unwrap() + 2, 0);
            called(100 + index, "says", "wf_trg_says_something", position, 0.0)
        });
        Site::with(boxes.collect(), Vec::new())
    };
    let mut site = boxes(300);
    let drawn = site.draw();
    assert!(drawn.boxes.iter().all(|drawn| drawn.is_fresh));
    let mut site = boxes(301);
    site.room.apply(WiredCommand::DrawUp(site.visit).into());
    let nothing = [Entry::DrawnUp(site.visit, 301, None)];
    assert_eq!(site.pages.take_all(), nothing);
}

/// The blueprint of a stack that switches two lamps on one square and the trigger, and a variable of the same room.
fn drawn() -> Blueprint {
    let mut floor = stack([10, 11], HERE);
    floor.extend([
        called(30, "lamp", "default", at(3, 1), 0.0),
        called(32, "lamp", "default", at(3, 1), 0.2),
    ]);
    let setups = vec![(10, says("go")), (11, toggles(&[32, 10, 30]))];
    Site::with(floor, setups).draw()
}

#[test]
fn own_boxes_that_lie_where_they_belong_are_set() {
    let mut floor = stack([510, 511], THERE);
    floor.extend([
        // As far from the corner as in the first room.
        called(530, "lamp", "default", at(2, 2), 0.0),
        called(531, "lamp", "default", at(2, 2), 0.2),
        of_somebody_else(called(512, "switch", "wf_act_toggle_state", THERE, 0.2)),
    ]);
    let mut site = Site::with(floor, vec![(512, toggles(&[]))]);
    let blueprint = Blueprint {
        corner: (3, 1),
        ..drawn()
    };
    let construction = Construction {
        is_meant: false,
        ..meant(blueprint)
    };
    let (asked, entries) = told(site.plan(construction.clone(), &[]));
    let set = (Fate::Set, 510, String::new());
    let expected = ((3, 1), vec![set, (Fate::Set, 511, String::new())]);
    assert_eq!(asked, expected);
    assert_eq!(entries, [], "nobody means it yet");

    let construction = Construction {
        is_meant: true,
        ..construction
    };
    let (asked, entries) = site.build(construction, &[], Supplies::default());
    assert_eq!(asked.forms, [0, 1]);
    let (built, entries) = told(entries);
    assert_eq!(built, expected);
    let Some(Setup::Trigger(Trigger::Says(word))) = set_to(&entries, 510) else {
        panic!("it waits for nothing");
    };
    assert_eq!(word.key, "go");
    let switched = effect(toggle(&[531, 510, 530]));
    assert_eq!(set_to(&entries, 511), Some(&switched));
    assert_eq!(set_to(&entries, 512), None, "it is not theirs");
    assert!(
        !site.ear.take().iter().any(|heard| heard.contains("saved")),
        "they are told of all of it at once"
    );
}

#[test]
fn what_is_missing_comes_out_of_the_inventory() {
    let mut site = Site::with(
        vec![called(510, "says", "wf_trg_says_something", THERE, 0.0)],
        Vec::new(),
    );
    let blueprint = Blueprint {
        corner: (3, 1),
        ..drawn()
    };
    let held = |id, name: &str, behaviour: &str| called(id, name, behaviour, at(0, 0), 0.0).item;
    let held = [
        held(601, "switch", "default"),
        held(602, "switch", "wf_act_toggle_state"),
        held(603, "switch", "wf_act_toggle_state"),
    ];
    let without = Construction {
        takes_from_inventory: false,
        ..meant(blueprint.clone())
    };
    let (built, _) = told(site.build(without, &held, Supplies::default()).1);
    let missing = (Fate::Missing, 0, String::new());
    assert_eq!(built.1[1], missing, "unless they do not want that");

    let mut entries = site.plan(meant(blueprint.clone()), &held);
    let Some(Entry::MaterialAsked(_, construction, material)) = entries.pop() else {
        panic!("it takes nothing: {entries:?}");
    };
    let one = Material {
        boxes: vec![ItemId::new(602)],
        forms: vec![0, 1],
        ..Material::default()
    };
    assert_eq!(material, one, "what is no box does not do");

    // Another came with it, which nobody needs.
    let supplies = Supplies {
        boxes: held[1..].to_vec(),
        forms: worded(&blueprint, &material),
        ..Supplies::default()
    };
    site.ear.take();
    let (built, entries) = told(site.supply(*construction, supplies));
    assert_eq!(built.1[1], (Fate::Put, 602, String::new()));
    let placed = entries.iter().find_map(|entry| match entry {
        Entry::Placed(_, record) => Some(record.id.get()),
        _ => None,
    });
    assert_eq!(placed, Some(602));
    assert!(entries.contains(&Entry::Refused(site.visit, ItemId::new(603))));
    assert_eq!(set_to(&entries, 602), Some(&toggles(&[510])));
    assert_eq!(
        site.pages.take_goals(),
        [],
        "that is no furniture for a quest"
    );
    let heard = site.ear.take();
    assert!(
        !heard.iter().any(|heard| heard.contains("open")),
        "{heard:?}"
    );
}

#[test]
fn nobody_puts_anything_where_they_may_not() {
    let blueprint = Blueprint {
        corner: (3, 1),
        ..drawn()
    };
    let held = [called(602, "switch", "wf_act_toggle_state", at(0, 0), 0.0).item];
    let mut guest = Site::open(Vec::new(), Vec::new(), |arrival| {
        arrival.rights = Rights::None;
        arrival.wired.may_set = Sway::Most;
    });
    let blocked = (Fate::Blocked, 0, "rights".to_owned());
    let (built, _) = told(guest.plan(meant(blueprint.clone()), &held));
    assert_eq!(built.1[1], blocked);

    let mut tester = Site::open(Vec::new(), Vec::new(), |arrival| {
        arrival.wired.is_testing = true;
    });
    let (built, _) = told(tester.plan(meant(blueprint.clone()), &held));
    assert_eq!(built.1[1], blocked, "they only try the room out");

    // Nor is there floor everywhere, or room for everything.
    let mut site = Site::with(Vec::new(), Vec::new());
    let outside = Blueprint {
        corner: (-1, 90),
        ..blueprint.clone()
    };
    let (built, _) = told(site.plan(meant(outside), &held));
    let no_floor = |(fate, _, why): &(Fate, i32, String)| *fate == Fate::Blocked && why == "tile";
    assert!(built.1.iter().all(no_floor), "{built:?}");

    // What they have put elsewhere in the meantime does not come.
    let mut entries = site.plan(meant(blueprint.clone()), &held);
    let Some(Entry::MaterialAsked(_, construction, _)) = entries.pop() else {
        panic!("it takes nothing: {entries:?}");
    };
    let (built, _) = told(site.supply(*construction, Supplies::default()));
    assert_eq!(built.1[1], (Fate::Blocked, 602, "rights".to_owned()));

    // They had rights when they asked.
    let entries = site.plan(meant(blueprint.clone()), &held);
    assert!(matches!(entries.last(), Some(Entry::MaterialAsked(..))));
    let pass = WiredPass {
        may_look: true,
        ..WiredPass::default()
    };
    let visit = site.visit;
    site.room.apply(Command::Entitle(visit, Rights::None, pass));
    site.pages.take_all();
    let supplies = Supplies {
        boxes: held.to_vec(),
        ..Supplies::default()
    };
    let mut entries = site.supply(meant(blueprint), supplies);
    assert!(matches!(entries.pop(), Some(Entry::Built(_, _, None))));
    let back = [Entry::Refused(visit, ItemId::new(602))];
    assert_eq!(entries, back, "and they have it back");
}

/// A blueprint of one box, whose form says this.
fn one(name: &str, family: &str, form: Form) -> Blueprint {
    Blueprint {
        corner: (3, 1),
        boxes: vec![DrawnBox {
            name: name.to_owned(),
            family: family.to_owned(),
            form: Some(form),
            ..DrawnBox::default()
        }],
        pieces: Vec::new(),
    }
}

/// What becomes of a box of theirs of some behaviour that is to be set this way, and what they lack for it first.
fn attempt(
    behaviour: &str,
    family: &str,
    form: Form,
    guilds: &[OwnGuild],
    bounty: Bounty,
) -> (Material, (Fate, i32, String)) {
    let floor = vec![called(510, "box", behaviour, THERE, 0.0)];
    let mut site = Site::open(floor, Vec::new(), |arrival| arrival.wired.bounty = bounty);
    let supplies = Supplies {
        guilds: guilds.to_vec(),
        ..Supplies::default()
    };
    let (asked, entries) = site.build(meant(one("box", family, form)), &[], supplies);
    let (mut built, _) = told(entries);
    (asked, built.1.remove(0))
}

#[test]
fn a_code_gives_nobody_what_they_could_not_have_by_hand() {
    let refused = |why: &str| (Fate::Refused, 510, why.to_owned());
    let prize = || Form {
        text: "100".to_owned(),
        ..Form::default()
    };
    let gives = |bounty| attempt("wf_act_give_credits", "ACTION", prize(), &[], bounty).1;
    let (fate, ..) = gives(Bounty::Nothing);
    assert_eq!(fate, Fate::Refused);
    assert_eq!(gives(Bounty::Everything), (Fate::Set, 510, String::new()));

    // Groups are only for whoever has them.
    let group = || Form {
        numbers: vec![5],
        ..Form::default()
    };
    let own = [OwnGuild {
        id: 5,
        name: "ours".to_owned(),
    }];
    let kind = "wf_act_invite_group";
    let (asked, built) = attempt(kind, "ACTION", group(), &[], Bounty::Nothing);
    assert!(asked.asks_for_guilds && !asked.asks_around);
    assert_eq!(built, refused("group_not_owned"));
    let (_, built) = attempt(kind, "ACTION", group(), &own, Bounty::Nothing);
    assert_eq!(built, (Fate::Set, 510, String::new()));

    // So are variables of other rooms.
    let other = Form {
        text: "points".to_owned(),
        variables: vec!["user:41".to_owned()],
        numbers: vec![0],
        ..Form::default()
    };
    let (asked, built) = attempt("wf_var_reference", "VARIABLE", other, &[], Bounty::Nothing);
    assert!(asked.asks_around && !asked.asks_for_guilds);
    assert_eq!(built, (Fate::Refused, 510, "missing_variable".to_owned()));

    // Nobody has the box with keys set, nor one of another family than it is.
    let keys = attempt(
        "wf_xtra_var_web_api",
        "ADDON",
        Form::default(),
        &[],
        Bounty::Nothing,
    );
    assert_eq!(keys.1, (Fate::Missing, 0, String::new()));
    let other = attempt(
        "wf_trg_enter_room",
        "ACTION",
        Form::default(),
        &[],
        Bounty::Nothing,
    );
    assert_eq!(other.1, (Fate::NotCopied, 0, "invalid".to_owned()));
}

#[test]
fn keys_do_not_come_out_of_an_inventory_by_a_code() {
    let mut site = Site::with(Vec::new(), Vec::new());
    let held = [called(601, "box", "wf_xtra_var_web_api", at(0, 0), 0.0).item];
    let (built, _) = told(site.plan(meant(one("box", "ADDON", Form::default())), &held));
    assert_eq!(built.1, [(Fate::NotCopied, 0, "unsupported".to_owned())]);
}

#[test]
fn a_form_from_elsewhere_is_cut_to_what_holds_here() {
    let waits = |delay| Form {
        delay,
        ..Form::default()
    };
    for (delay, here) in [(3000, 120), (-4, 0), (-130, -150), (-70_000, -60_000)] {
        let floor = vec![called(510, "box", "wf_act_reset_timers", THERE, 0.0)];
        let mut site = Site::with(floor, Vec::new());
        let waits = meant(one("box", "ACTION", waits(delay)));
        let (_, entries) = told(site.build(waits, &[], Supplies::default()).1);
        let Some(Setup::Effect(effect)) = set_to(&entries, 510) else {
            panic!("it is not set: {delay}");
        };
        assert_eq!(effect.delay.number(), here);
        assert_eq!(effect.deed, Deed::ResetTimers);
    }
    let long = Form {
        text: "x".repeat(1_025),
        ..Form::default()
    };
    let kind = "wf_trg_enter_room";
    let (asked, built) = attempt(kind, "TRIGGER", long, &[], Bounty::Nothing);
    assert_eq!(built, (Fate::Refused, 510, "invalid".to_owned()));
    assert_eq!(asked, Material::default(), "nobody looks through all of it");
    // How long it is counts once the boxes on it have numbers. None has a longer one than this here.
    let named = |rest: usize| Form {
        text: format!("custom:#0001{}", "x".repeat(rest)),
        ..Form::default()
    };
    let (asked, built) = attempt(kind, "TRIGGER", named(1_016), &[], Bounty::Nothing);
    assert_eq!((asked.forms, built.0), (vec![0], Fate::Set));
    let (asked, _) = attempt(kind, "TRIGGER", named(1_017), &[], Bounty::Nothing);
    assert_eq!(asked, Material::default());
}

#[test]
fn only_the_forms_of_boxes_that_are_to_be_set_are_worded() {
    let blueprint = Blueprint {
        corner: (3, 1),
        ..drawn()
    };
    // There is none for the second, and whoever only asks what would become of it has nobody do anything.
    let floor = || vec![called(510, "says", "wf_trg_says_something", THERE, 0.0)];
    let mut site = Site::with(floor(), Vec::new());
    let asks = Construction {
        is_meant: false,
        ..meant(blueprint.clone())
    };
    let missing = (Fate::Missing, 0, String::new());
    let (built, before) = told(site.plan(asks, &[]));
    assert_eq!((&built.1[1], before), (&missing, Vec::new()));
    let mut entries = site.plan(meant(blueprint.clone()), &[]);
    let Some(Entry::MaterialAsked(_, construction, material)) = entries.pop() else {
        panic!("nothing is worded: {entries:?}");
    };
    assert_eq!(material.forms, [0]);

    // A box that has come since is not set to what nobody has worded.
    let mut floor = floor();
    floor.push(called(511, "switch", "wf_act_toggle_state", THERE, 0.5));
    let mut site = Site::with(floor, Vec::new());
    let supplies = Supplies {
        forms: worded(&blueprint, &material),
        ..Supplies::default()
    };
    let (built, entries) = told(site.supply(*construction, supplies));
    let set = (Fate::Set, 510, String::new());
    assert_eq!(built.1, [set, (Fate::Refused, 511, "refused".to_owned())]);
    assert_eq!(set_to(&entries, 511), None);
}

#[test]
fn chests_are_where_they_were_and_nobody_learns_what_is_in_them() {
    let chest = |id, position| {
        let mut item = called(id, "chest", "wf_storage_coins1", position, 0.0);
        let inside = Inside {
            coins: 70,
            ..Inside::default()
        };
        let size = Size {
            keeps: Keeps::Coins,
            is_starter: false,
        };
        let chest = Chest::new(ItemId::new(id), size, true, Seeds::default(), inside);
        item.item.chest = Some(Arc::new(chest));
        item
    };
    let mut site = Site::with(vec![chest(10, HERE)], Vec::new());
    let mut drawn = site.draw();
    let only = DrawnBox {
        name: "chest".to_owned(),
        family: "ADDON".to_owned(),
        is_fresh: true,
        form: Some(Form::default()),
        ..DrawnBox::default()
    };
    assert_eq!(drawn.boxes, [only]);

    drawn.corner = (3, 1);
    let mut site = Site::with(vec![chest(510, THERE)], Vec::new());
    let (built, entries) = told(site.plan(meant(drawn), &[]));
    assert_eq!(built.1, [(Fate::LeftAlone, 510, String::new())]);
    assert_eq!(entries, []);
}

#[test]
fn boxes_can_be_built_from_where_somebody_stands() {
    let mut site = Site::with(Vec::new(), Vec::new());
    let construction = Construction {
        is_at_their_feet: true,
        is_meant: false,
        ..meant(drawn())
    };
    let ((corner, _), _) = told(site.plan(construction, &[]));
    assert_eq!(corner, (0, 1), "they are at the door");
}
