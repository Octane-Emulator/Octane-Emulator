//! Building at a height of one's own, with tiles that say how high, and exactly somewhere.

use std::sync::Arc;

use polaris_game::furniture::{
    Definition, Drawing, FloorItem, Kind, Mount, Owner, Service, Spot, Stage,
};
use polaris_game::{
    Arrangement, Command, Direction, Entry, ExactSpot, Item, ItemId, Level, Placement, Position,
    Rights, Room, Settings, Tool, VisitId, WiredPass,
};
use polaris_runtime::Room as _;

use super::stage::{Ear, Pages, arrival, at, furnished};

const TILE: ItemId = ItemId::new(5);
const CRATE: ItemId = ItemId::new(6);
const OTHER: ItemId = ItemId::new(7);

pub(super) fn item(kind: &str, id: ItemId, state: &str) -> Item {
    Item {
        id,
        definition: Arc::new(Definition {
            id: 1,
            title: String::new(),
            sprite: 1,
            name: kind.to_owned(),
            mount: Mount::Floor,
            width: 1,
            length: 1,
            height: 1.0,
            heights: Vec::new(),
            allows_stacking: true,
            allows_walking: kind == "tile_walkmagic",
            allows_sitting: false,
            allows_lying: false,
            is_invisible: false,
            states: 1,
            kind: Kind::named(kind),
            service: Service::default(),
            drawing: Drawing::default(),
        }),
        owner: Owner {
            id: 1,
            name: "user 1".into(),
        },
        borrower: None,
        state: state.to_owned(),
        limited: None,
        rented_for: -1,
        allows_underpass: false,
        stage: Stage::default(),
        leads_to: None,
        crest: None,
        colour: None,
        video: None,
        growth: None,
        chest: None,
        scores: None,
        window: None,
    }
}

fn standing(item: Item, position: Position, z: f64) -> FloorItem {
    FloorItem {
        item,
        position,
        rotation: Direction::North,
        z,
    }
}

fn room(items: impl IntoIterator<Item = FloorItem>) -> (Room<Ear>, Pages) {
    furnished(Settings::default(), Arrangement::new(items, [], false))
}

pub(super) fn enter(room: &mut Room<Ear>, user: i32, rights: Rights) -> (VisitId, Ear) {
    let ear = Ear::default();
    let mut arrival = arrival(user, u64::try_from(user).unwrap(), &ear);
    arrival.rights = rights;
    let visit = arrival.visit;
    room.apply(Command::Enter(Box::new(arrival)));
    ear.take();
    (visit, ear)
}

/// What was written down of furniture: which, and in what state.
fn kept(pages: &Pages) -> Vec<String> {
    let entries = pages.take_all().into_iter();
    let words = |entry| match entry {
        Entry::Placed(_, record) | Entry::Changed(record) => {
            format!("{} is {}", record.id, record.state)
        }
        Entry::Refused(_, item) => format!("{item} is kept"),
        other => panic!("nothing else happens here: {other:?}"),
    };
    entries.map(words).collect()
}

/// How high the only piece is that was written down.
fn height(pages: &Pages) -> f64 {
    let [Entry::Placed(_, record) | Entry::Changed(record)] = &pages.take_all()[..] else {
        panic!("one piece is written down")
    };
    let Spot::Floor { z, .. } = record.spot else {
        panic!("it is on the floor")
    };
    z
}

fn put(room: &mut Room<Ear>, visit: VisitId, item: Item, to: Position) {
    let place = Placement::Floor(to, Direction::North);
    room.apply(Command::Place(visit, Box::new(item), place));
}

fn spot(x: u16, y: u16, z: f64) -> ExactSpot {
    ExactSpot {
        square: at(x, y),
        rotation: Direction::North,
        z,
        may_choose_height: true,
    }
}

#[test]
fn what_somebody_puts_down_stands_as_high_as_they_have_picked() {
    let (mut room, pages) = room([standing(item("default", OTHER, "0"), at(2, 1), 0.0)]);
    let (visit, _) = enter(&mut room, 1, Rights::Given);
    put(&mut room, visit, item("default", CRATE, "0"), at(2, 1));
    assert!(
        (height(&pages) - 1.0).abs() < 1e-9,
        "it is on the other one"
    );

    room.apply(Command::Build(visit, Tool::Height(Some(5.25))));
    put(&mut room, visit, item("default", TILE, "0"), at(3, 1));
    assert!((height(&pages) - 5.25).abs() < 1e-9);
    // What is moved lands where it always did.
    room.apply(Command::Move(visit, TILE, at(4, 1), Direction::North));
    assert!((height(&pages) - 0.0).abs() < 1e-9);

    room.apply(Command::Build(visit, Tool::Height(None)));
    room.apply(Command::PutAt(visit, TILE, spot(3, 0, 2.5)));
    assert!((height(&pages) - 2.5).abs() < 1e-9);
}

#[test]
fn what_somebody_puts_down_may_be_walked_under_while_they_say_so() {
    let (mut room, pages) = room([]);
    let (visit, _) = enter(&mut room, 1, Rights::Given);
    let is_open = |pages: &Pages| match &pages.take_all()[..] {
        [Entry::Placed(_, record) | Entry::Changed(record)] => record.allows_underpass,
        other => panic!("one piece is written down: {other:?}"),
    };
    room.apply(Command::Build(visit, Tool::Underpass(true)));
    put(&mut room, visit, item("default", CRATE, "0"), at(2, 1));
    assert!(is_open(&pages));
    room.apply(Command::Build(visit, Tool::Underpass(false)));
    room.apply(Command::Move(visit, CRATE, at(3, 1), Direction::North));
    assert!(is_open(&pages), "moving it does not take that back");
    put(&mut room, visit, item("default", OTHER, "0"), at(2, 1));
    assert!(!is_open(&pages));
    room.apply(Command::Build(visit, Tool::Underpass(true)));
    room.apply(Command::PutAt(visit, OTHER, spot(2, 1, 3.0)));
    assert!(is_open(&pages));
}

#[test]
fn a_tile_says_how_high_and_everybody_sees_it() {
    let tile = standing(item("tile_walkmagic", TILE, "0"), at(2, 1), 0.0);
    let (mut room, pages) = room([tile]);
    let (visit, ear) = enter(&mut room, 1, Rights::Given);
    let (guest, _) = enter(&mut room, 2, Rights::None);
    ear.take();
    room.apply(Command::SetLevel(guest, TILE, Level::Up));
    assert!(ear.take().is_empty() && pages.take_all().is_empty());

    let mut say = |level| {
        room.apply(Command::SetLevel(visit, TILE, level));
        let heard = ear.take();
        let [Entry::Changed(record)] = &pages.take_all()[..] else {
            panic!("one piece is written down")
        };
        (heard, record.state.clone())
    };
    let (heard, state) = say(Level::At(150, Some(true)));
    assert_eq!(state, "150;1");
    assert_eq!(
        heard,
        ["item 5: 150", "heights have changed", "tile 5 is at 150"]
    );
    assert_eq!(say(Level::At(175, None)).1, "175;1", "that stays");
    assert_eq!(say(Level::Up).1, "176;1");
    assert_eq!(say(Level::Down).1, "175;1");
    assert_eq!(say(Level::At(-300, Some(false))).1, "0");
    assert_eq!(say(Level::Down).1, "0");
    assert_eq!(say(Level::At(9_999, None)).1, "8000");
    assert_eq!(say(Level::Up).1, "8000");
}

#[test]
fn a_tile_goes_on_top_of_what_is_under_it() {
    let tile = standing(item("stack_helper", TILE, "0"), at(2, 1), 0.0);
    let below = standing(item("default", OTHER, "0"), at(2, 1), 0.5);
    let (mut room, pages) = room([tile, below]);
    let (visit, _) = enter(&mut room, 1, Rights::Given);
    room.apply(Command::SetLevel(visit, TILE, Level::OnTop(None)));
    assert!((height(&pages) - 1.5).abs() < 1e-9);
    room.apply(Command::SetLevel(visit, OTHER, Level::Up));
    assert_eq!(kept(&pages), [""; 0], "only tiles do that");
}

#[test]
fn whoever_stands_on_a_tile_goes_along_if_it_carries_people() {
    let tile = standing(item("tile_walkmagic", TILE, "0"), at(0, 1), 0.0);
    let (mut room, _) = room([tile]);
    let (visit, ear) = enter(&mut room, 1, Rights::Given);
    room.apply(Command::SetLevel(visit, TILE, Level::At(200, None)));
    let heard = ear.take();
    assert_eq!(heard.len(), 4, "{heard:?}");
    assert!(heard[0].starts_with("0 at 0,1"), "{heard:?}");
}

#[test]
fn what_is_put_exactly_somewhere_slides_there() {
    let (mut room, pages) = room([standing(item("default", CRATE, "0"), at(2, 1), 0.0)]);
    let (visit, ear) = enter(&mut room, 1, Rights::Given);
    room.apply(Command::PutAt(visit, CRATE, spot(3, 1, 1.5)));
    assert_eq!(
        ear.take(),
        ["heights have changed", "6 slides to 3,1 at 1.5 in 500"]
    );
    pages.take_all();
    // Raised where it is it goes by itself, as if it were on a roller.
    room.apply(Command::PutAt(visit, CRATE, spot(3, 1, 2.0)));
    assert_eq!(
        ear.take(),
        [
            "heights have changed",
            "6 rolls from 3,1 at 1.5 to 3,1 at 2.0"
        ]
    );
    assert!((height(&pages) - 2.0).abs() < 1e-9);
    // It cannot go through the ceiling.
    for z in [80.5, -1.0] {
        room.apply(Command::PutAt(visit, CRATE, spot(3, 1, z)));
        assert_eq!(ear.take(), ["refused", "moved 6"]);
        room.apply(Command::PutAt(visit, CRATE, spot(2, 1, z)));
        assert_eq!(ear.take(), ["refused", "moved 6"]);
    }
    room.apply(Command::PutAt(visit, CRATE, spot(9, 9, 1.0)));
    assert_eq!(ear.take(), [""; 0], "there is no such square");
    assert_eq!(kept(&pages), [""; 0]);
}

#[test]
fn what_stands_on_something_that_is_raised_goes_along() {
    let (mut room, pages) = room([
        standing(item("default", CRATE, "0"), at(2, 1), 0.0),
        standing(item("default", OTHER, "0"), at(2, 1), 1.0),
    ]);
    let (visit, ear) = enter(&mut room, 1, Rights::Given);
    room.apply(Command::PutAt(visit, CRATE, spot(2, 1, 2.0)));
    let heard = ear.take();
    let slides = "6 slides to 2,1 at 2.0 in 500, 7 slides to 2,1 at 3.0 in 500";
    assert_eq!(heard.last().unwrap(), slides);
    assert_eq!(pages.take_all().len(), 2);
}

#[test]
fn whoever_may_not_choose_a_height_has_it_stand_on_top() {
    let (mut room, pages) = room([
        standing(item("default", CRATE, "0"), at(2, 1), 0.0),
        standing(item("default", OTHER, "0"), at(3, 1), 0.0),
    ]);
    let (visit, ear) = enter(&mut room, 1, Rights::Given);
    let modest = |spot| ExactSpot {
        may_choose_height: false,
        ..spot
    };
    room.apply(Command::PutAt(visit, CRATE, modest(spot(2, 1, 9.0))));
    assert_eq!(ear.take(), ["moved 6"], "nothing would change");
    room.apply(Command::PutAt(visit, CRATE, modest(spot(3, 1, 9.0))));
    assert!((height(&pages) - 1.0).abs() < 1e-9);

    let pass = WiredPass {
        may_set: polaris_game::Sway::Everything,
        ..WiredPass::default()
    };
    room.apply(Command::Entitle(visit, Rights::Given, pass));
    room.apply(Command::PutAt(visit, CRATE, modest(spot(3, 1, 9.0))));
    assert!((height(&pages) - 9.0).abs() < 1e-9);

    let (guest, theirs) = enter(&mut room, 2, Rights::None);
    room.apply(Command::PutAt(guest, CRATE, spot(2, 1, 1.0)));
    assert_eq!(theirs.take(), ["refused", "moved 6"]);
}

#[test]
fn furniture_that_has_changed_takes_other_squares_at_once() {
    let mut chair = standing(item("default", ItemId::new(9), "0"), at(2, 2), 0.0);
    let mut arrangement = Arrangement::new([chair.clone()], [], false);
    assert!(arrangement.top(at(3, 2), None).is_none());
    let mut wider = (*chair.item.definition).clone();
    wider.width = 2;
    wider.kind = Kind::named("dice");
    chair.item.redefine(&Arc::new(wider));
    arrangement.put(chair);
    let there = arrangement.top(at(3, 2), None).unwrap();
    // It goes on behaving as it did.
    assert_eq!(there.item.definition.kind, Kind::named("default"));
}
