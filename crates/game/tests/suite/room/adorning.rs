//! Furniture that shows what people put there: colours, clothes, settings and vows.

use polaris_game::furniture::placing::Limits;
use polaris_game::furniture::{FloorItem, Item, ItemId};
use polaris_game::{
    Adorning, Arrangement, Command, Direction, Entry, Goal, Objection, Order, Position, Rights,
    Room, Settings, VisitId, WiredCommand,
};

use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, settle, tick};

const THING: ItemId = ItemId::new(5);
const DATE: &str = "3-4-2026";

fn room_with(item: Item, settings: Settings) -> (Room<Ear>, Pages) {
    let thing = FloorItem {
        item,
        position: at(2, 1),
        rotation: Direction::North,
        z: 0.0,
    };
    furnished(settings, Arrangement::new([thing], [], false))
}

fn room(kind: &str, state: &str) -> (Room<Ear>, Pages) {
    room_with(item(kind, THING, state), Settings::default())
}

/// Lets somebody in and has them stand somewhere.
fn come(room: &mut Room<Ear>, user: i32, rights: Rights, to: Position) -> (VisitId, Ear) {
    let (visit, ear) = enter(room, user, rights);
    settle(room, visit, to);
    ear.take();
    (visit, ear)
}

/// The states that were written down, and what was not done.
fn kept(pages: &Pages) -> Vec<String> {
    let words = |entry| match entry {
        Entry::Changed(record) => record.state,
        Entry::Objected(visit, why) => format!("{visit:?} {why:?}"),
        Entry::Dressed(_, outfit) => format!("wears {}", outfit.figure),
        Entry::Toned(colour) => format!("photos: {colour:?}"),
        other => panic!("nothing else happens here: {other:?}"),
    };
    pages.take_all().into_iter().map(words).collect()
}

fn vow(accepts: bool) -> Adorning {
    Adorning::Vow {
        accepts,
        date: DATE.to_owned(),
    }
}

fn setting(name: &str, value: &str, is_staff: bool) -> Adorning {
    Adorning::Set {
        values: vec![(name.to_owned(), value.to_owned())],
        may_advertise: is_staff,
        may_link: is_staff,
        hosts: String::new(),
        sign: None,
    }
}

#[test]
fn the_colour_behind_a_room_is_for_those_with_rights() {
    let (mut room, pages) = room("background_toner", "0");
    let (one, _) = enter(&mut room, 1, Rights::Given);
    let (two, ear) = enter(&mut room, 2, Rights::None);
    room.apply(Command::Use(two, THING));
    assert_eq!(
        kept(&pages),
        [format!("{two:?} {:?}", Objection::NotTheirToner)]
    );
    room.apply(Command::Adorn(two, THING, Adorning::Tint([1, 2, 3])));
    assert_eq!(kept(&pages), [""; 0]);

    ear.take();
    room.apply(Command::Use(one, THING));
    room.apply(Command::Adorn(one, THING, Adorning::Tint([1, 2, 259])));
    // The hotel is who takes photos, so it has to know as well.
    let said = [
        "1:126:126:126",
        "photos: [247, 183, 135]",
        "1:1:2:3",
        "photos: [255, 253, 4]",
    ];
    assert_eq!(kept(&pages), said);
    room.apply(Command::Use(one, THING));
    assert_eq!(kept(&pages), ["0:1:2:3", "photos: [0, 0, 0]"]);
    assert_eq!(
        ear.take(),
        [
            "moved 5",
            "heights have changed",
            "moved 5",
            "heights have changed",
            "moved 5",
            "heights have changed"
        ]
    );
}

#[test]
fn whoever_sits_there_enchanted_has_the_colour_behind_a_room_run_through_all_there_are() {
    let (mut room, pages) = room("background_toner", "0");
    let (one, ear) = enter(&mut room, 1, Rights::Given);
    room.apply(Command::Order(one, Order::Wear(1337)));
    room.apply(Command::Use(one, THING));
    assert_eq!(kept(&pages)[0], "1:126:126:126", "they stand");
    room.apply(Command::Order(one, Order::Sit));
    ear.take();
    room.apply(Command::Use(one, THING));
    let changes = |ear: &Ear| {
        let told = ear.take();
        told.iter().filter(|told| *told == "moved 5").count()
    };
    assert_eq!(changes(&ear), 1);
    for _ in 0..500 {
        tick(&mut room);
        assert_eq!(changes(&ear), 1);
    }
    // It goes on without them.
    room.apply(Command::Leave(one));
    let (one, ear) = enter(&mut room, 1, Rights::Given);
    ear.take();
    for _ in 0..500 {
        tick(&mut room);
        assert_eq!(changes(&ear), 1);
    }
    tick(&mut room);
    assert_eq!(changes(&ear), 0, "it is over");
    // Nothing of it was written down.
    assert!(kept(&pages).iter().all(|told| told.starts_with("photos: ")));
    room.apply(Command::PickUp(one, THING));
    let taken = format!("{:?}", pages.take_all());
    assert!(taken.contains("1:232:126:126"), "{taken}");
}

#[test]
fn a_mannequin_is_dressed_named_and_undressed_again() {
    let (mut room, pages) = room("mannequin", "0");
    let (one, _) = enter(&mut room, 1, Rights::Owner);
    let (two, ear) = enter(&mut room, 2, Rights::None);
    room.apply(Command::Use(two, THING));
    room.apply(Command::Adorn(two, THING, Adorning::Dress));
    assert_eq!(kept(&pages), [""; 0], "it wears nothing, and is not theirs");

    // They have nothing on but a head.
    room.apply(Command::Adorn(one, THING, Adorning::Dress));
    room.apply(Command::Adorn(
        one,
        THING,
        Adorning::Name("Bare".to_owned()),
    ));
    assert_eq!(kept(&pages), ["f::My look", "f::Bare"]);
    ear.take();

    let (mut room, pages) = self::room("mannequin", "F:ch-1-2.hd-9:Red");
    let (two, ear) = enter(&mut room, 2, Rights::None);
    room.apply(Command::Use(two, THING));
    assert_eq!(kept(&pages), ["wears hd-180-1.ch-1-2"]);
    assert_eq!(ear.take(), ["0 looks like hd-180-1.ch-1-2"]);

    let (mut room, pages) = self::room("mannequin", "m:ch-1-2:Red");
    let (two, _) = enter(&mut room, 2, Rights::None);
    room.apply(Command::Use(two, THING));
    assert_eq!(kept(&pages), [""; 0], "it is not for them");
}

#[test]
fn two_people_lock_something_together() {
    let (mut room, pages) = room("love_lock", "0");
    let (one, ear) = come(&mut room, 1, Rights::None, at(1, 0));
    let (two, other_ear) = come(&mut room, 2, Rights::None, at(3, 0));
    ear.take();
    room.apply(Command::Use(one, THING));
    assert_eq!(ear.take(), ["lock 5? first: true"]);
    // Nobody is there yet to have said yes to.
    room.apply(Command::Adorn(one, THING, vow(true)));
    room.apply(Command::Use(two, THING));
    assert_eq!(ear.take(), ["lock 5? first: true"]);
    assert_eq!(other_ear.take(), ["lock 5? first: false"]);

    room.apply(Command::Adorn(two, THING, vow(true)));
    assert_eq!(ear.take(), ["5 is agreed"]);
    assert_eq!(kept(&pages), [""; 0]);
    room.apply(Command::Adorn(one, THING, vow(true)));
    let names = "1\tuser 1\tuser 2\thd-180-1\thd-180-1\t3-4-2026";
    assert_eq!(kept(&pages), [names]);
    let locked = [1, 2].map(|user| (user, Goal::CloseLoveLock));
    assert!(pages.take_goals().ends_with(&locked));
    let told = ["item 5: 1", "heights have changed", "5 is done"];
    assert_eq!(ear.take(), told);
    assert_eq!(other_ear.take(), told);

    // It is for good.
    room.apply(Command::Use(one, THING));
    assert_eq!(ear.take(), [""; 0]);
}

#[test]
fn whoever_says_no_or_walks_away_leaves_it_open() {
    let (mut room, pages) = room("love_lock", "0");
    let (one, ear) = come(&mut room, 1, Rights::None, at(1, 0));
    let (two, other_ear) = come(&mut room, 2, Rights::None, at(3, 0));
    ear.take();
    room.apply(Command::Use(one, THING));
    room.apply(Command::Use(two, THING));
    ear.take();
    room.apply(Command::Adorn(two, THING, vow(false)));
    assert_eq!(ear.take(), ["5 is done"]);
    room.apply(Command::Adorn(one, THING, vow(true)));

    // Whoever is too far away at the end has locked nothing.
    room.apply(Command::Use(one, THING));
    room.apply(Command::Use(two, THING));
    room.apply(Command::Adorn(one, THING, vow(true)));
    settle(&mut room, two, at(4, 0));
    ear.take();
    other_ear.take();
    room.apply(Command::Adorn(two, THING, vow(true)));
    assert_eq!((ear.take(), other_ear.take()), (Vec::new(), Vec::new()));
    room.apply(Command::Use(two, THING));
    assert_eq!(other_ear.take(), [""; 0], "they are not beside it");

    // Once the first is gone, the next to come is the first.
    room.apply(Command::Use(one, THING));
    room.apply(Command::Leave(one));
    settle(&mut room, two, at(3, 0));
    other_ear.take();
    room.apply(Command::Use(two, THING));
    assert_eq!(other_ear.take(), ["lock 5? first: true"]);
    assert_eq!(kept(&pages), [""; 0]);
}

#[test]
fn a_hotel_may_have_an_owner_present_at_a_lock() {
    let settings = Settings {
        furniture: Limits {
            locks_need_owner: true,
            ..Limits::default()
        },
        ..Settings::default()
    };
    let (mut room, pages) = room_with(item("love_lock", THING, "0"), settings);
    let (two, _) = come(&mut room, 2, Rights::None, at(1, 0));
    let (three, ear) = come(&mut room, 3, Rights::None, at(3, 0));
    room.apply(Command::Use(two, THING));
    ear.take();
    room.apply(Command::Use(three, THING));
    let refused = [format!("{three:?} {:?}", Objection::OwnerIsMissing)];
    assert_eq!(kept(&pages), refused);
    assert_eq!(ear.take(), [""; 0]);
    let (one, owner) = come(&mut room, 1, Rights::None, at(2, 0));
    room.apply(Command::Use(one, THING));
    assert_eq!(owner.take(), ["lock 5? first: false"]);
}

#[test]
fn settings_are_for_those_who_may() {
    let (mut room, pages) = room("ads_bg", "0");
    let (one, _) = enter(&mut room, 1, Rights::Owner);
    let (two, _) = enter(&mut room, 2, Rights::None);
    let set = |room: &mut Room<Ear>, visit, value, is_staff| {
        let setting = setting("clickUrl", value, is_staff);
        room.apply(Command::Adorn(visit, THING, setting));
    };
    set(&mut room, two, "http://a.nl", true);
    assert_eq!(kept(&pages), [""; 0]);
    set(&mut room, one, "http://a.nl", false);
    set(&mut room, one, "a.nl", true);
    set(&mut room, one, "http://a.nl", true);
    assert_eq!(
        kept(&pages),
        [
            format!("{one:?} {:?}", Objection::MayNotAdvertise),
            format!("{one:?} {:?}", Objection::IsNoAdvert),
            "clickUrl=http://a.nl;offsetX=0;scale=100;offsetZ=0;offsetY=0;imageUrl=;".to_owned(),
        ]
    );

    let (mut room, pages) = self::room("step_link", "0");
    let (one, _) = enter(&mut room, 1, Rights::Owner);
    for is_staff in [false, true] {
        let setting = setting("internalLink", "7", is_staff);
        room.apply(Command::Adorn(one, THING, setting));
    }
    assert_eq!(kept(&pages), ["internalLink=7;"]);
}

#[test]
fn a_vote_is_opened_and_closed_by_those_with_rights() {
    let (mut room, pages) = room("vote_counter", "0,7");
    let (one, _) = enter(&mut room, 1, Rights::Given);
    let (two, _) = enter(&mut room, 2, Rights::None);
    for visit in [two, one, one] {
        room.apply(Command::Use(visit, THING));
    }
    assert_eq!(kept(&pages), ["1,7", "0,0"]);
}

#[test]
fn what_people_have_left_on_furniture_stays_when_a_room_is_put_back_to_how_it_was() {
    let put_back = |mut room: Room<Ear>, pages: &Pages| {
        let was = kept(pages);
        assert_eq!(was.len(), 1, "{was:?}");
        room.apply(WiredCommand::RollBack.into());
        kept(pages)
    };
    let (mut trophy, pages) = room("trophy", "");
    let (one, _) = enter(&mut trophy, 1, Rights::Owner);
    trophy.apply(Command::Engrave(one, THING, "well done".to_owned()));
    assert_eq!(put_back(trophy, &pages), [""; 0]);

    let (mut lock, pages) = room("love_lock", "0");
    let (one, _) = come(&mut lock, 1, Rights::None, at(1, 0));
    let (two, _) = come(&mut lock, 2, Rights::None, at(3, 0));
    for visit in [one, two] {
        lock.apply(Command::Use(visit, THING));
    }
    for visit in [two, one] {
        lock.apply(Command::Adorn(visit, THING, vow(true)));
    }
    assert_eq!(put_back(lock, &pages), [""; 0]);

    let (mut votes, pages) = room("vote_counter", "0,7");
    let (one, _) = enter(&mut votes, 1, Rights::Owner);
    votes.apply(Command::Use(one, THING));
    assert_eq!(put_back(votes, &pages), [""; 0]);

    // How something looks does not.
    let (mut mannequin, pages) = room("mannequin", "m:ch-1-2:Red");
    let (one, _) = enter(&mut mannequin, 1, Rights::Owner);
    let name = Adorning::Name("Blue".to_owned());
    mannequin.apply(Command::Adorn(one, THING, name));
    assert_eq!(put_back(mannequin, &pages), ["m:ch-1-2:Red"]);
}

#[test]
fn what_makes_rooms_opens_a_window() {
    let (mut room, _) = room("room_o_matic", "0");
    let (_, other) = enter(&mut room, 1, Rights::Owner);
    let (two, ear) = enter(&mut room, 2, Rights::None);
    other.take();
    room.apply(Command::Use(two, THING));
    assert_eq!(ear.take(), ["make a room"]);
    assert_eq!(other.take(), [""; 0]);
}
