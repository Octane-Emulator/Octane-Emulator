//! Chests: looking into them, locking them, and who may do what with them.

use std::sync::Arc;

use polaris_game::furniture::chest::{
    Access, Alert, Alerts, Chest, Entry as Line, Inside, Keeps, Lid, Lock, Plan, Preview, Seeds,
    Size, Spot, Stowed, Watch,
};
use polaris_game::furniture::{Drawing, FloorItem, Kind, Mount, Owner, Service, Stage};
use polaris_game::{
    Arrangement, ChestCall, ChestCommand, ChestDeed, ChestQuestion, ChestWish, Command, Definition,
    Direction, Entry, Item, ItemId, Moved, Position, Rights, Room, Settings, Sway, VisitId, Wanted,
    WiredPass,
};
use polaris_runtime::Room as _;

use super::stage::{Ear, Pages, arrival, at, furnished, tick};

/// The chests in the room: two of user 1, and one of user 2.
const COINS: ItemId = ItemId::new(1);
const FURNITURE: ItemId = ItemId::new(2);
const OTHER: ItemId = ItemId::new(3);

/// A chest of somebody with this in it.
pub(super) fn chest(
    id: ItemId,
    keeps: Keeps,
    owner: i32,
    inside: Inside,
    position: Position,
) -> FloorItem {
    let name = match keeps {
        Keeps::Coins => "wf_storage_coins1",
        Keeps::Furniture => "wf_storage_furni1",
    };
    let size = Size {
        keeps,
        is_starter: false,
    };
    FloorItem {
        item: Item {
            id,
            borrower: None,
            definition: Arc::new(Definition {
                id: 9,
                sprite: 9,
                name: name.to_owned(),
                title: name.to_owned(),
                mount: Mount::Floor,
                width: 1,
                length: 1,
                height: 1.0,
                heights: Vec::new(),
                allows_stacking: true,
                allows_walking: false,
                allows_sitting: false,
                allows_lying: false,
                is_invisible: false,
                states: 2,
                kind: Kind::named(name),
                service: Service::default(),
                drawing: Drawing::default(),
            }),
            owner: Owner {
                id: owner,
                name: format!("user {owner}").into(),
            },
            state: "0".to_owned(),
            limited: None,
            rented_for: -1,
            allows_underpass: false,
            stage: Stage::default(),
            leads_to: None,
            crest: None,
            colour: None,
            video: None,
            growth: None,
            chest: Some(Arc::new(Chest::new(
                id,
                size,
                true,
                Seeds::default(),
                inside,
            ))),
            scores: None,
            window: None,
        },
        position,
        rotation: Direction::North,
        z: 0.0,
    }
}

/// Copies of an article, numbered from this on.
pub(super) fn pieces(from: i32, count: i32, article: i32) -> Vec<Stowed> {
    let pieces = (from..from + count).map(|id| Stowed {
        id,
        batch: id.into(),
        article,
        sprite: article,
        ..Stowed::default()
    });
    pieces.collect()
}

pub(super) fn with_coins(coins: i32) -> Inside {
    Inside {
        coins,
        ..Inside::default()
    }
}

pub(super) fn with_pieces(furniture: Vec<Stowed>) -> Inside {
    Inside {
        furniture,
        ..Inside::default()
    }
}

struct Place {
    room: Room<Ear>,
    pages: Pages,
    chests: [Arc<Chest>; 3],
}

impl Place {
    fn new() -> Self {
        let floor = [
            chest(COINS, Keeps::Coins, 1, with_coins(40), at(4, 0)),
            chest(
                FURNITURE,
                Keeps::Furniture,
                1,
                with_pieces(pieces(50, 3, 7)),
                at(4, 1),
            ),
            chest(OTHER, Keeps::Coins, 2, with_coins(5), at(4, 2)),
        ];
        let chests = [0, 1, 2].map(|index| Arc::clone(floor[index].item.chest.as_ref().unwrap()));
        let (room, pages) = furnished(Settings::default(), Arrangement::new(floor, [], false));
        Self {
            room,
            pages,
            chests,
        }
    }

    fn enter(&mut self, user: i32, rights: Rights, wired: WiredPass) -> (VisitId, Ear) {
        let ear = Ear::default();
        let mut arrival = arrival(user, u64::try_from(user).unwrap(), &ear);
        (arrival.rights, arrival.wired) = (rights, wired);
        let visit = arrival.visit;
        self.room.apply(Command::Enter(Box::new(arrival)));
        ear.take();
        (visit, ear)
    }

    fn wish(&mut self, visit: VisitId, chest: ItemId, wish: ChestWish) {
        let command = ChestCommand::Wish(visit, chest, wish);
        self.room.apply(Command::Chests(command));
    }

    /// What the hotel is to see to, and whether they may, or what is written down of which chest.
    fn kept(&self) -> Vec<String> {
        let entries = self.pages.take_all().into_iter();
        let entries = entries.map(|entry| match entry {
            Entry::Chest(visit, call) => {
                let ChestCall {
                    chest,
                    owner,
                    deed,
                    is_allowed,
                } = *call;
                let what = match deed {
                    ChestDeed::Fill => "fill".to_owned(),
                    ChestDeed::Take(_) => "take".to_owned(),
                    ChestDeed::Enlarge(levels) => format!("enlarge by {levels}"),
                };
                format!("{visit:?}: {what} {} of {owner}, {is_allowed}", chest.id)
            }
            Entry::ChestSet(chest) => format!("{} is set", chest.id),
            other => panic!("nothing else happens here: {other:?}"),
        });
        entries.collect()
    }
}

/// What a client has heard but for heights, which are told again with whatever is seen anew.
fn heard(ear: &Ear) -> Vec<String> {
    let mut heard = ear.take();
    heard.retain(|heard| heard != "heights have changed");
    heard
}

const NOTHING: WiredPass = WiredPass {
    may_look: false,
    may_set: Sway::Nothing,
    is_unkickable: false,
    bounty: polaris_game::furniture::wired::Bounty::Nothing,
    is_testing: false,
    tries_out: false,
    owns_all: false,
};

fn builder() -> WiredPass {
    WiredPass {
        may_look: true,
        may_set: Sway::Everything,
        ..NOTHING
    }
}

fn plan() -> Plan {
    Plan {
        name: "gold".to_owned(),
        description: String::new(),
        access: Access {
            everybody_looks: false,
            everybody_gives: false,
        },
        lid: 1,
        preview: Preview::of(3, 2),
        answers_wired: false,
    }
}

fn arranges(plan: Plan) -> ChestWish {
    ChestWish::Arrange(Box::new(plan), None)
}

#[test]
fn a_chest_is_open_while_somebody_looks_into_it() {
    let mut place = Place::new();
    let (one, ear) = place.enter(1, Rights::None, NOTHING);
    let (two, other) = place.enter(2, Rights::None, NOTHING);
    heard(&ear);
    place.wish(two, FURNITURE, ChestWish::Look);
    assert_eq!(heard(&ear), ["chest 2: 1 with 3"]);
    assert_eq!(heard(&other), ["chest 2: 1 with 3", "3 pieces in 2"]);
    place.wish(one, FURNITURE, ChestWish::Look);
    assert_eq!(heard(&ear), ["3 pieces in 2"], "it is open already");
    place.wish(one, FURNITURE, ChestWish::Leave);
    assert_eq!(heard(&other), [""; 0], "somebody else still looks into it");
    place.room.apply(Command::Leave(two));
    let told = heard(&ear);
    assert!(told.contains(&"chest 2: 0 with 3".to_owned()), "{told:?}");

    // One for coins says how full it is.
    place.wish(one, COINS, ChestWish::Look);
    assert_eq!(heard(&ear), ["chest 1: 2 with 40", "40 coins in 1"]);
}

#[test]
fn nobody_is_told_of_a_look_into_a_chest_that_is_always_open() {
    let mut place = Place::new();
    place.chests[1].inside_mut().care.lid = Lid::Open;
    let command = ChestCommand::Show(FURNITURE);
    place.room.apply(Command::Chests(command));
    let (one, ear) = place.enter(1, Rights::None, NOTHING);
    place.wish(one, FURNITURE, ChestWish::Look);
    assert_eq!(heard(&ear), ["3 pieces in 2"]);
}

#[test]
fn a_chest_is_put_down_only_by_whoever_may_have_boxes_there() {
    for name in ["wf_storage_coins1", "wf_storage_furni_starter"] {
        assert!(Kind::named(name).needs_rights, "{name}");
    }
}

#[test]
fn whoever_looks_into_a_chest_is_told_what_moves() {
    let mut place = Place::new();
    let (one, ear) = place.enter(1, Rights::None, NOTHING);
    let (_, other) = place.enter(2, Rights::None, NOTHING);
    place.wish(one, FURNITURE, ChestWish::Look);
    heard(&ear);
    heard(&other);

    place.chests[1].take(1, |_| true);
    let moved = Moved {
        out: vec![50],
        into: Vec::new(),
    };
    let command = ChestCommand::Moved(FURNITURE, moved);
    place.room.apply(Command::Chests(command));
    assert_eq!(heard(&ear), ["[50] out of 2, 0 in", "chest 2: 1 with 2"]);
    assert_eq!(heard(&other), ["chest 2: 1 with 2"]);
}

#[test]
fn a_chest_that_is_shut_opens_for_its_owner_and_whoever_builds() {
    let mut place = Place::new();
    let (one, ear) = place.enter(1, Rights::None, NOTHING);
    place.wish(one, COINS, arranges(plan()));
    // It is open for good now, which everybody sees.
    let told = ["chest 1: 2 with 40", "1 is arranged, alerts: false"];
    assert_eq!(heard(&ear), told);
    assert_eq!(place.kept(), ["1 is set"]);
    assert_eq!(place.chests[0].inside().care.preview, Preview::default());

    let (two, other) = place.enter(2, Rights::Owner, NOTHING);
    let shut = "not set: wiredfurni.error.can_not_open_chest";
    place.room.apply(Command::Use(two, COINS));
    place.wish(two, COINS, ChestWish::Look);
    place.wish(two, COINS, ChestWish::Read);
    assert_eq!(heard(&other), [shut, shut]);
    let (three, other) = place.enter(3, Rights::None, builder());
    place.room.apply(Command::Use(three, COINS));
    place.wish(three, COINS, ChestWish::Read);
    assert_eq!(heard(&other), ["1 opens", "0 lines about 1"]);
}

#[test]
fn only_the_owner_of_a_chest_arranges_it() {
    let mut place = Place::new();
    let (two, ear) = place.enter(2, Rights::Owner, builder());
    for wish in [
        arranges(plan()),
        ChestWish::Alert(Alerts::new([true; 5], Watch::Always)),
    ] {
        place.wish(two, COINS, wish);
    }
    assert_eq!((heard(&ear), place.kept()), (Vec::new(), Vec::new()));
    place.wish(two, COINS, ChestWish::Enlarge(1));
    place.wish(two, ItemId::new(99), ChestWish::Enlarge(1));
    place.wish(two, ItemId::new(99), ChestWish::Fill);
    let told = [
        "1 becomes larger: 7",
        "99 becomes larger: 4",
        "chest refused: 12",
    ];
    assert_eq!(heard(&ear), told);

    // What is wrong with its name keeps all the rest from it, and so does a lid there is not.
    let bad = ChestWish::Arrange(Box::new(plan()), Some("bad.name"));
    place.wish(two, OTHER, bad);
    let no_lid = Plan { lid: 4, ..plan() };
    place.wish(two, OTHER, arranges(no_lid));
    assert_eq!(heard(&ear), ["not set: bad.name"]);
    assert_eq!(place.chests[2].inside().care.name, "");
    place.wish(
        two,
        OTHER,
        ChestWish::Alert(Alerts::new([true; 5], Watch::Always)),
    );
    assert!(place.chests[2].inside().care.alerts.has(Alert::Full));
}

#[test]
fn a_chest_for_wired_is_locked_first_and_stays_one() {
    let mut place = Place::new();
    let (one, ear) = place.enter(1, Rights::None, NOTHING);
    let for_wired = Plan {
        answers_wired: true,
        lid: 3,
        ..plan()
    };
    place.wish(one, COINS, arranges(for_wired));
    assert_eq!(heard(&ear)[0], "chest 1: 0 with 40, locked");
    place.wish(one, COINS, arranges(plan()));
    assert_eq!(heard(&ear), [""; 0]);
    assert!(place.chests[0].answers_wired() && place.chests[0].is_steered());
    assert_eq!(place.chests[0].inside().care.lid, Lid::ByWired);
}

/// Whether somebody may put something into the chest for coins, and take it out.
fn may(place: &mut Place, visit: VisitId) -> [bool; 2] {
    place.wish(visit, COINS, ChestWish::Fill);
    place.wish(visit, COINS, ChestWish::Take(Wanted::Everything));
    let kept = place.kept();
    [0, 1].map(|index| kept[index].ends_with("true"))
}

#[test]
fn who_may_put_something_in_and_take_it_out() {
    let mut place = Place::new();
    let (one, _) = place.enter(1, Rights::None, NOTHING);
    let (two, _) = place.enter(2, Rights::None, NOTHING);
    let (three, _) = place.enter(3, Rights::None, builder());
    assert_eq!(may(&mut place, one), [true, true]);
    assert_eq!(may(&mut place, two), [false, false]);
    // Whoever may set boxes may give something, but it is its owner's.
    assert_eq!(may(&mut place, three), [true, false]);

    let set = |place: &Place, change: fn(&mut Inside)| change(&mut place.chests[0].inside_mut());
    set(&place, |inside| inside.care.answers_wired = true);
    assert_eq!(may(&mut place, three), [true, true]);
    assert_eq!(may(&mut place, two), [false, false]);
    set(&place, |inside| {
        inside.care.lock.is_locked = true;
        inside.care.access.everybody_gives = true;
    });
    assert_eq!(may(&mut place, three), [true, false]);
    assert_eq!(may(&mut place, two), [true, false]);
    assert_eq!(may(&mut place, one), [true, true]);
}

#[test]
fn chests_are_locked_and_unlocked() {
    let mut place = Place::new();
    let (one, ear) = place.enter(1, Rights::None, builder());
    let (two, _) = place.enter(2, Rights::Owner, NOTHING);
    heard(&ear);
    let locks = |is_locked| Lock {
        is_locked,
        locks_itself: true,
    };
    place.wish(one, COINS, ChestWish::Lock(locks(false), 6_000));
    assert_eq!(heard(&ear), [""; 0], "there is no room for so much");
    place.wish(one, COINS, ChestWish::Lock(locks(false), 30));
    assert_eq!(heard(&ear), ["chest 1: 0 with 40"]);
    assert_eq!(place.chests[0].capacity(), 30);

    // Whoever has the room can only lock what is not theirs.
    place.wish(two, COINS, ChestWish::Lock(locks(true), 10));
    assert_eq!(heard(&ear), ["chest 1: 0 with 40, locked"]);
    assert_eq!(place.chests[0].capacity(), 30);
    place.wish(two, COINS, ChestWish::Lock(locks(false), 10));
    assert_eq!(heard(&ear), [""; 0]);

    let mut all = |command| place.room.apply(Command::Chests(command));
    all(ChestCommand::UnlockAll(one, true));
    assert_eq!(heard(&ear), [""; 0], "it is not their room");
    all(ChestCommand::UnlockAll(one, false));
    assert_eq!(heard(&ear), ["chest 1: 0 with 40"]);
    all(ChestCommand::LockAll(one, false));
    let told = ["chest 1: 0 with 40, locked", "chest 2: 0 with 3, locked"];
    assert_eq!(heard(&ear), told);
    all(ChestCommand::LockAll(one, true));
    assert_eq!(heard(&ear), [""; 0], "it is not their room");
    all(ChestCommand::LockAll(two, true));
    assert_eq!(heard(&ear), ["chest 3: 0 with 5, locked"]);
}

#[test]
fn a_chest_locks_when_its_owner_leaves() {
    let mut place = Place::new();
    let (one, _) = place.enter(1, Rights::None, NOTHING);
    let (_, ear) = place.enter(3, Rights::None, NOTHING);
    let lock = Lock {
        is_locked: false,
        locks_itself: true,
    };
    place.wish(one, FURNITURE, ChestWish::Lock(lock, 1_000));
    heard(&ear);
    place.kept();
    place.room.apply(Command::Leave(one));
    tick(&mut place.room);
    let told = heard(&ear);
    let locked = "chest 2: 0 with 3, locked".to_owned();
    assert!(told.contains(&locked), "{told:?}");
    assert_eq!(place.kept(), ["2 is set"]);
}

#[test]
fn a_chest_that_is_put_down_is_out_and_locked_if_wired_has_a_use_for_it() {
    let mut place = Place::new();
    let (one, _) = place.enter(1, Rights::Owner, NOTHING);
    let stands = Some(Spot {
        room: 1,
        owner: 1,
        name: "user 1".into(),
    });
    assert_eq!(place.chests[0].stands(), stands);
    place.chests[0].inside_mut().care.answers_wired = true;
    place.wish(one, COINS, ChestWish::Look);
    place.room.apply(Command::PickUp(one, COINS));
    let entries = place.pages.take_all();
    let [Entry::PickedUp(_, item)] = &entries[..] else {
        panic!("it is picked up: {entries:?}");
    };
    {
        let inside = place.chests[0].inside();
        assert_eq!((&inside.stands, inside.is_looked_into), (&None, false));
    }
    let spot = Command::Place(
        one,
        item.clone(),
        polaris_game::Placement::Floor(at(3, 0), Direction::North),
    );
    place.room.apply(spot);
    assert_eq!(place.chests[0].stands(), stands);
    assert!(place.chests[0].is_locked());
}

#[test]
fn what_was_done_is_told_to_whom_it_concerns() {
    let mut place = Place::new();
    place.chests[0].note(Line {
        at: 0,
        name: "Ada".to_owned(),
        amount: 3,
    });
    let (one, ear) = place.enter(1, Rights::None, NOTHING);
    place.wish(one, COINS, ChestWish::Read);
    assert_eq!(heard(&ear), ["1 lines about 1"]);
    let question = ChestQuestion::Details(4);
    place
        .room
        .apply(Command::Chests(ChestCommand::Ask(one, question)));
    let asked = place.pages.take_all();
    let [Entry::ChestsAsked(visit, what, insight)] = &asked[..] else {
        panic!("somebody asks: {asked:?}");
    };
    assert_eq!((*visit, *what), (one, question));
    assert!(!insight.is_whole);
    assert_eq!(insight.theirs, [COINS, FURNITURE]);
}
