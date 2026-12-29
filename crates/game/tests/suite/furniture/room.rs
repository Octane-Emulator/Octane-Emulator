//! What a room does with furniture that no recording shows: how much of it there may be, what the
//! hotel is told, and what a newcomer is.

use std::sync::{Arc, Mutex};

use polaris_game::furniture::placing::{Limits, Refusal, Site};
use polaris_game::furniture::{
    Drawing, Facings, FloorItem, Kind, Limited, Mount, Owner, Record, Spot, WallItem, WallPlace,
    packet,
};
use polaris_game::room::profile::{Backdrop, Gender, GroupRole, NameStyle, Pose};
use polaris_game::{
    Arrangement, Arrival, Client, Command, Definition, Departure, Direction, Ears, Entry, Item,
    ItemId, Layout, Ledger, Occupied, Pace, Placement, Position, Presence, Profile, Purpose,
    Rights, Room, Settings, VisitId,
};
use polaris_protocol::{Packet, PacketReader, PacketWriter};
use polaris_runtime::{Room as _, RoomId, Tick};

fn at(x: u16, y: u16) -> Position {
    Position::new(x, y)
}

/// A box one high that takes things on top.
fn crate_() -> Definition {
    Definition {
        id: 1,
        sprite: 10,
        name: "crate".to_owned(),
        title: String::new(),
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
        kind: Kind::named("default"),
        service: polaris_game::furniture::Service::default(),
        drawing: Drawing::default(),
    }
}

fn item(id: i32, owner: i32, definition: Definition) -> Item {
    Item {
        id: ItemId::new(id),
        definition: Arc::new(definition),
        owner: Owner {
            id: owner,
            name: format!("user {owner}").into(),
        },
        borrower: None,
        state: "0".to_owned(),
        limited: None,
        rented_for: -1,
        allows_underpass: false,
        stage: polaris_game::furniture::Stage::default(),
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

/// Counts how often it was sent each packet.
#[derive(Debug, Clone, Default)]
struct Ear(Arc<Mutex<Vec<u16>>>);

impl Ear {
    fn take(&self) -> Vec<u16> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

impl Client for Ear {
    fn send(&self, packet: &Packet) {
        self.0.lock().unwrap().push(packet.header().get());
    }

    fn left(self, _why: Departure) {}
}

#[derive(Debug, Clone, Default)]
struct Pages(Arc<Mutex<Vec<Entry>>>);

impl Pages {
    fn take(&self) -> Vec<Entry> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

impl Ledger for Pages {
    fn enter(&self, entry: Entry) {
        // What counts for somebody has tests of its own.
        if !matches!(entry, Entry::Feat(_) | Entry::Strove(..)) {
            self.0.lock().unwrap().push(entry);
        }
    }
}

fn room_with(arrangement: Arrangement, furniture: Limits) -> (Room<Ear>, Pages) {
    let pages = Pages::default();
    let room = Room::new(
        RoomId::new(1),
        Layout::parse("0000\r0000\r0000", 0, 0, 2).unwrap(),
        Settings {
            furniture,
            ..Settings::default()
        },
        arrangement,
        pages.clone(),
    );
    (room, pages)
}

fn enter(room: &mut Room<Ear>, user: u8, rights: Rights) -> (VisitId, Ear) {
    let (visit, ear) = (VisitId::new(u64::from(user)), Ear::default());
    room.apply(Command::Enter(Box::new(Arrival {
        by: None,
        sent: None,
        visit,
        profile: Profile {
            id: i32::from(user),
            name: format!("user {user}"),
            motto: String::new(),
            figure: String::new(),
            gender: Gender::Male,
            backdrop: Backdrop::default(),
            pose: Pose::default(),
            name_style: NameStyle::default(),
            favourite_group: None,
            group_role: GroupRole::None,
            groups: Vec::new(),
            achievement_score: 0,
            badge_rank: None,
            tags: Vec::new(),
        },
        rights,
        presence: Presence::default(),
        ears: Ears::default(),
        words: polaris_game::room::pet::Words::default(),
        keys: polaris_game::Keys::default(),
        wired: polaris_game::WiredPass::default(),
        understands: polaris_game::Understanding::default(),
        pocket: Arc::default(),
        headway: polaris_game::Headway::default(),
        muted_until: 0,
        silenced_until: 0,
        effect: 0,
        effect_for: 0,
        pace: Pace::Walk,
        welcome: Vec::new(),
        afterword: Vec::new(),
        poll: None,
        client: ear.clone(),
    })));
    (visit, ear)
}

#[test]
fn what_is_put_down_is_entered_in_the_ledger() {
    let (mut room, pages) = room_with(Arrangement::default(), Limits::default());
    let (visit, _) = enter(&mut room, 1, Rights::Owner);

    room.apply(Command::Place(
        visit,
        Box::new(item(7, 1, crate_())),
        Placement::Floor(at(2, 1), Direction::East),
    ));

    let placed = Record {
        id: ItemId::new(7),
        owner: 1,
        spot: Spot::Floor {
            position: at(2, 1),
            rotation: Direction::East,
            z: 0.0,
        },
        state: "0".to_owned(),
        allows_underpass: false,
    };
    assert_eq!(pages.take(), [Entry::Placed(visit, placed)]);
}

#[test]
fn what_is_put_down_faces_a_way_it_can() {
    let ways = [Direction::East, Direction::South];
    let drawn = Definition {
        drawing: Drawing::of(Facings::new(ways, None)),
        ..crate_()
    };
    let (mut room, pages) = room_with(Arrangement::default(), Limits::default());
    let (owner, _) = enter(&mut room, 1, Rights::Owner);
    let mut faces = |command| {
        room.apply(command);
        let entries = pages.take();
        let spots = entries.iter().filter_map(|entry| match entry {
            Entry::Placed(_, record) | Entry::Changed(record) => match record.spot {
                Spot::Floor { rotation, .. } => Some(rotation),
                Spot::Wall(_) => None,
            },
            _ => None,
        });
        spots.collect::<Vec<_>>()
    };

    let chair = item(5, 1, drawn);
    let id = chair.id;
    let there = Placement::Floor(at(2, 1), Direction::West);
    let put_down = Command::Place(owner, Box::new(chair), there);
    assert_eq!(faces(put_down), [Direction::East], "the first it can");
    let moved = faces(Command::Move(owner, id, at(2, 1), Direction::South));
    assert_eq!(moved, [Direction::South]);
    // What cannot be turned so is turned to the first again.
    let moved = faces(Command::Move(owner, id, at(2, 1), Direction::NorthEast));
    assert_eq!(moved, [Direction::East]);
}

#[test]
fn what_cannot_be_put_down_goes_back() {
    let (mut room, pages) = room_with(Arrangement::default(), Limits::default());
    let (visit, ear) = enter(&mut room, 1, Rights::None);
    ear.take();
    let theirs = Box::new(item(7, 1, crate_()));

    room.apply(Command::Place(
        visit,
        theirs.clone(),
        Placement::Floor(at(2, 1), Direction::North),
    ));
    assert_eq!(ear.take(), [1992]);
    assert_eq!(pages.take(), [Entry::Refused(visit, theirs.id)]);

    // Somebody who has left meanwhile gets it back as well, and is told nothing.
    let gone = VisitId::new(99);
    room.apply(Command::Place(
        gone,
        theirs.clone(),
        Placement::Floor(at(2, 1), Direction::North),
    ));
    assert_eq!(pages.take(), [Entry::Refused(gone, theirs.id)]);
}

#[test]
fn a_full_room_takes_no_more() {
    let there = Arrangement::new([standing(item(1, 1, crate_()), at(1, 1), 0.0)], [], false);
    let full = Limits {
        total: 1,
        ..Limits::default()
    };
    let (mut room, pages) = room_with(there, full);
    let (visit, _) = enter(&mut room, 1, Rights::Owner);
    let picture = Definition {
        mount: Mount::Wall,
        ..crate_()
    };
    let wall = WallPlace::parse(":w=1,1 l=1,1 l").unwrap();

    for (id, definition, place) in [
        (2, crate_(), Placement::Floor(at(2, 1), Direction::North)),
        (3, picture, Placement::Wall(wall)),
    ] {
        let item = item(id, 1, definition);
        let id = item.id;
        room.apply(Command::Place(visit, Box::new(item), place));
        assert_eq!(pages.take(), [Entry::Refused(visit, id)]);
    }

    // What is there already may still be moved.
    room.apply(Command::Move(
        visit,
        ItemId::new(1),
        at(2, 1),
        Direction::North,
    ));
    assert!(matches!(pages.take().as_slice(), [Entry::Changed(_)]));
}

#[test]
fn people_pick_up_what_is_theirs_and_owners_what_is_anybodys() {
    let there = Arrangement::new(
        [1, 2, 3].map(|owner| standing(item(owner, owner, crate_()), at(1, 1), 0.0)),
        [],
        false,
    );
    let (mut room, pages) = room_with(there, Limits::default());
    let (owner, _) = enter(&mut room, 1, Rights::Owner);
    let (guest, _) = enter(&mut room, 2, Rights::GroupMember);
    let whose = |entries: Vec<Entry>| -> Vec<(VisitId, i32)> {
        entries
            .into_iter()
            .map(|entry| match entry {
                Entry::PickedUp(by, item) => (by, item.owner.id),
                other => panic!("nobody did this: {other:?}"),
            })
            .collect()
    };

    room.apply(Command::PickUp(guest, ItemId::new(3)));
    assert_eq!(whose(pages.take()), []);
    room.apply(Command::PickUp(guest, ItemId::new(2)));
    assert_eq!(whose(pages.take()), [(guest, 2)]);
    room.apply(Command::PickUp(owner, ItemId::new(3)));
    assert_eq!(whose(pages.take()), [(owner, 3)]);

    // It is gone, and is not picked up twice.
    room.apply(Command::PickUp(owner, ItemId::new(3)));
    assert_eq!(whose(pages.take()), []);
}

#[test]
fn people_give_up_only_what_is_theirs_and_will_do() {
    let there = Arrangement::new(
        [1, 2].map(|owner| standing(item(owner, owner, crate_()), at(1, 1), 0.0)),
        [],
        false,
    );
    let (mut room, pages) = room_with(there, Limits::default());
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    ear.take();

    let give_up =
        |item, will_do| Command::GiveUp(visit, ItemId::new(item), Purpose::new(move |_| will_do));
    room.apply(give_up(2, true));
    room.apply(give_up(1, false));
    assert_eq!(pages.take(), []);
    room.apply(give_up(1, true));
    assert!(matches!(pages.take().as_slice(), [Entry::GivenUp(by, item)]
        if *by == visit && item.id == ItemId::new(1)));
    assert_eq!(ear.take(), [2703, 558], "it is gone for everybody");
}

fn gift(id: i32, name: &str) -> FloorItem {
    let mut gift = item(
        id,
        1,
        Definition {
            name: name.to_owned(),
            kind: Kind::named("gift"),
            service: polaris_game::furniture::Service::default(),
            ..crate_()
        },
    );
    "1\t9\t3\t10\t1\tfor you\tBea\thd-180-1\t0".clone_into(&mut gift.state);
    standing(gift, at(1, 1), 0.0)
}

fn run(room: &mut Room<Ear>, cycles: u32) {
    for _ in 0..cycles {
        room.tick(Tick {
            count: 0,
            skipped: 0,
        });
    }
}

#[test]
fn a_wrapped_gift_bursts_before_it_is_open() {
    let there = Arrangement::new([gift(5, "present_wrap*1")], [], false);
    let (mut room, pages) = room_with(there, Limits::default());
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    let (other, _) = enter(&mut room, 2, Rights::Given);
    let id = ItemId::new(5);
    ear.take();

    room.apply(Command::Unwrap(other, id));
    assert_eq!(ear.take(), [0_u16; 0], "it is not theirs");
    room.apply(Command::Unwrap(visit, id));
    assert_eq!(ear.take(), [3776, 558], "it bursts");
    room.apply(Command::Unwrap(visit, id));
    room.apply(Command::PickUp(visit, id));
    room.apply(Command::PickAll(visit));
    run(&mut room, 1);
    assert_eq!(ear.take(), [0_u16; 0]);
    assert_eq!(pages.take(), []);

    run(&mut room, 1);
    assert!(matches!(pages.take().as_slice(), [Entry::Unwrapped(gift)] if gift.id == id));
    room.apply(Command::Unwrap(visit, id));
    run(&mut room, 9);
    assert_eq!(ear.take(), [0_u16; 0], "the box is still there");
    run(&mut room, 1);
    assert_eq!(ear.take(), [2703, 558], "and now it is not");
    assert_eq!(pages.take(), []);
}

#[test]
fn any_other_gift_is_open_at_once() {
    let there = Arrangement::new([gift(5, "present_gen1")], [], false);
    let (mut room, pages) = room_with(there, Limits::default());
    let (visit, ear) = enter(&mut room, 1, Rights::None);
    ear.take();
    room.apply(Command::Unwrap(visit, ItemId::new(5)));
    assert_eq!(pages.take(), [], "they may not do anything here");
    room.apply(Command::Entitle(
        visit,
        Rights::Given,
        polaris_game::WiredPass::default(),
    ));
    ear.take();
    room.apply(Command::Unwrap(visit, ItemId::new(5)));
    assert!(matches!(pages.take().as_slice(), [Entry::Unwrapped(_)]));
    assert_eq!(ear.take(), [2703, 558]);
}

#[test]
fn a_gift_nobody_can_read_stays_closed() {
    let mut broken = gift(5, "present_gen1");
    "x\t9\t3\t10\t1\tm".clone_into(&mut broken.item.state);
    let (mut room, pages) = room_with(Arrangement::new([broken], [], false), Limits::default());
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    ear.take();
    room.apply(Command::Unwrap(visit, ItemId::new(5)));
    assert_eq!((ear.take().len(), pages.take().len()), (0, 0));
}

#[test]
fn a_room_knows_who_goes_by_a_number() {
    let (mut room, pages) = room_with(Arrangement::default(), Limits::default());
    let (one, _) = enter(&mut room, 1, Rights::Owner);
    let (two, _) = enter(&mut room, 2, Rights::None);
    room.apply(Command::Meet(one, 1));
    let entries = pages.take();
    let [Entry::Met(by, Some(other))] = entries.as_slice() else {
        panic!("they are both there: {entries:?}");
    };
    assert_eq!((by.visit, by.rights), (one, Rights::Owner));
    assert_eq!(
        (other.visit, other.unit, other.rights),
        (two, 1, Rights::None)
    );

    room.apply(Command::Meet(two, 9));
    assert!(matches!(pages.take().as_slice(), [Entry::Met(by, None)] if by.visit == two));
    room.apply(Command::Meet(two, 1));
    assert_eq!(pages.take(), [], "nobody meets themselves");
}

#[test]
fn a_room_sees_who_trades() {
    let (mut room, _) = room_with(Arrangement::default(), Limits::default());
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    ear.take();
    room.apply(Command::Trade(visit, true));
    assert_eq!(ear.take(), [1640]);
    room.apply(Command::Trade(visit, false));
    assert_eq!(ear.take(), [1640]);
}

/// A room of things on the floor and on a wall, some of them user 1's and some of them user 2's, and
/// a note of either.
fn cluttered() -> Arrangement {
    let on_wall = |kind| Definition {
        mount: Mount::Wall,
        kind: Kind::named(kind),
        service: polaris_game::furniture::Service::default(),
        ..crate_()
    };
    let hanging = |id, owner, kind| WallItem {
        item: item(id, owner, on_wall(kind)),
        place: WallPlace::parse(":w=1,1 l=1,1 l").unwrap(),
    };
    Arrangement::new(
        [
            standing(item(1, 1, crate_()), at(1, 1), 0.0),
            standing(item(2, 2, crate_()), at(1, 1), 1.0),
            standing(item(3, 2, crate_()), at(2, 1), 0.0),
        ],
        [
            hanging(4, 1, "default"),
            hanging(5, 2, "default"),
            hanging(6, 1, "postit"),
            hanging(7, 2, "postit"),
        ],
        false,
    )
}

/// What was taken out in one go, by its owner and numbers.
fn cleared(pages: &Pages) -> Vec<(i32, Vec<i32>)> {
    let taken = |entry| match entry {
        Entry::Cleared(items) => {
            let owner = items[0].owner.id;
            assert!(items.iter().all(|item| item.owner.id == owner));
            (owner, items.iter().map(|item| item.id.get()).collect())
        }
        other => panic!("not what was asked: {other:?}"),
    };
    pages.take().into_iter().map(taken).collect()
}

#[test]
fn clearing_ones_own_room_sends_everything_home_but_the_notes() {
    let (mut room, pages) = room_with(cluttered(), Limits::default());
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    ear.take();

    room.apply(Command::PickAll(visit));
    assert_eq!(cleared(&pages), [(1, vec![1, 4]), (2, vec![2, 3, 5])]);
    // One packet for each owner's things on the floor and one for those on the walls, and the floor
    // that is free now once.
    assert_eq!(ear.take(), [1451, 2204, 1451, 2204, 558]);

    room.apply(Command::PickAll(visit));
    assert_eq!(cleared(&pages), []);
    assert_eq!(ear.take(), [0; 0], "there is nothing left to say");
}

#[test]
fn a_guest_clears_out_only_what_is_theirs() {
    let (mut room, pages) = room_with(cluttered(), Limits::default());
    let (visit, _) = enter(&mut room, 2, Rights::Given);
    room.apply(Command::EjectAll(visit));
    assert_eq!(cleared(&pages), [], "it is not their room");
    room.apply(Command::PickAll(visit));
    assert_eq!(cleared(&pages), [(2, vec![2, 3, 5])]);
}

#[test]
fn what_somebody_put_down_goes_back_to_them_but_the_notes() {
    let (mut room, pages) = room_with(cluttered(), Limits::default());
    room.apply(Command::ReturnTo(1));
    assert_eq!(cleared(&pages), [(1, vec![1, 4])]);
    room.apply(Command::ReturnTo(1));
    assert_eq!(cleared(&pages), []);
}

#[test]
fn everything_goes_back_to_whoever_owns_it_but_the_notes() {
    let (mut room, pages) = room_with(cluttered(), Limits::default());
    room.apply(Command::ReturnAll);
    assert_eq!(cleared(&pages), [(1, vec![1, 4]), (2, vec![2, 3, 5])]);
}

#[test]
fn owners_and_group_admins_send_home_what_is_not_their_own() {
    for rights in [Rights::Owner, Rights::GroupAdmin] {
        let (mut room, pages) = room_with(cluttered(), Limits::default());
        let (visit, _) = enter(&mut room, 1, rights);
        room.apply(Command::EjectAll(visit));
        assert_eq!(cleared(&pages), [(2, vec![2, 3, 5])]);
    }
}

#[test]
fn a_newcomer_to_a_room_full_of_things_is_told_of_them_bit_by_bit() {
    let there = Arrangement::new(
        (1..=501).map(|id| standing(item(id, 1, crate_()), at(1, 1), 0.0)),
        [],
        false,
    );
    let (mut room, _) = room_with(there, Limits::default());
    let (_, ear) = enter(&mut room, 1, Rights::Owner);

    let told = ear.take();
    assert_eq!(told.iter().filter(|&&header| header == 1369).count(), 1);
    assert_eq!(told.iter().filter(|&&header| header == 1778).count(), 3);
}

#[test]
fn a_rug_goes_under_people_where_the_hotel_lets_it() {
    let layout = Layout::parse("000", 0, 0, 2).unwrap();
    let arrangement = Arrangement::default();
    let mut others = Occupied::for_floor(3, 1);
    others.insert(at(1, 0));
    let rug = Definition {
        allows_walking: true,
        ..crate_()
    };
    let put = |definition: Definition, under_people: bool| {
        Site {
            layout: &layout,
            arrangement: &arrangement,
            others: &others,
            limits: Limits {
                under_people,
                ..Limits::default()
            },
            passage: None,
        }
        .place(&item(1, 1, definition), at(1, 0), Direction::North)
    };

    assert_eq!(put(rug.clone(), false), Err(Refusal::NoSpace));
    assert_eq!(put(rug, true), Ok(0.0));
    assert_eq!(put(crate_(), true), Err(Refusal::NoSpace));
}

#[test]
fn the_state_of_a_limited_piece_says_which_one_it_is() {
    let mut piece = item(1, 1, crate_());
    piece.limited = Some(Limited { number: 3, of: 50 });

    let mut packet = PacketWriter::with_capacity(polaris_protocol::Header::new(1), 32);
    packet::state(&mut packet, &piece).unwrap();
    let packet = Packet::seal(packet).unwrap();
    let (frame, _) = polaris_protocol::frame::decode(packet.frame())
        .unwrap()
        .unwrap();
    let mut body = PacketReader::new(frame.body);

    assert_eq!(body.read_i32().unwrap(), 256);
    assert_eq!(body.read_string().unwrap(), "0");
    assert_eq!(body.read_i32().unwrap(), 3);
    assert_eq!(body.read_i32().unwrap(), 50);
}

#[test]
fn a_place_on_a_wall_is_read_strictly() {
    for good in [":w=3,2 l=9,63 l", ":w=-1,0 l=0,-12 r"] {
        assert_eq!(WallPlace::parse(good).unwrap().as_str(), good);
    }
    for bad in [
        "",
        "w=3,2 l=9,63 l",
        ":w=3,2 l=9,63 x",
        ":w=3,2 l=9,63",
        ":w=3000,2 l=9,63 l",
        ":w=3,2 l=9,63 l ",
        ":w=3;2 l=9,63 l",
    ] {
        assert!(WallPlace::parse(bad).is_none(), "{bad:?}");
    }
}

/// What is there already is only looked at again once something about its square changes, as in the
/// reference implementation.
#[test]
fn one_walks_under_something_high_once_its_square_is_looked_at_again() {
    let layout = Layout::parse("0000\r0000", 0, 0, 2).unwrap();
    let mut tile = *layout.tile(at(2, 1)).unwrap();
    let roof = standing(item(1, 1, crate_()), at(2, 1), 5.0);
    let mut arrangement = Arrangement::new([roof], [], false);
    arrangement.settle(&mut tile);
    assert!(!tile.is_walkable());

    arrangement.allow_underpass(true);
    assert!(!tile.is_walkable());
    arrangement.settle(&mut tile);
    assert!(tile.is_walkable());
}
