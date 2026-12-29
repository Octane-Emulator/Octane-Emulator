//! Gates that open for some people and turn the others away, and furniture that shows a group.

use std::sync::Arc;

use polaris_game::furniture::{
    Crest, CrestLook, FloorItem, Kind, Limited, Mount, Owner, Service, packet,
};
use polaris_game::{
    Arrangement, Command, Definition, Direction, Item, ItemId, Keys, Position, Rights, Room,
    Settings, VisitId, WiredPass,
};
use polaris_protocol::PacketReader;
use polaris_runtime::Room as _;

use super::stage::{DOOR, Ear, arrival, at, enter, furnished, tick};

const GATE: ItemId = ItemId::new(7);
/// Where the gate stands: two squares from the door.
const PLACE: Position = Position::new(2, 1);
const GUILD: i32 = 5;

const MEMBER: Keys = Keys {
    is_in_club: true,
    opens_guild_gates: false,
    moves_furniture: false,
    owns_any_room: false,
    has_rights: false,
    rank: 1,
};
const STAFF: Keys = Keys {
    is_in_club: false,
    opens_guild_gates: true,
    moves_furniture: false,
    owns_any_room: false,
    has_rights: false,
    rank: 1,
};

fn crest(badge: &str) -> Arc<Crest> {
    Arc::new(Crest {
        guild: GUILD,
        look: Some(CrestLook {
            badge: badge.to_owned(),
            colours: ("FF0000".to_owned(), "00FF00".to_owned()),
        }),
    })
}

fn thing(kind: &str, id: ItemId, position: Position, service: Service) -> FloorItem {
    let is_of_a_guild = kind.starts_with("guild");
    FloorItem {
        item: Item {
            id,
            definition: Arc::new(Definition {
                id: 1,
                title: String::new(),
                sprite: 1,
                name: kind.to_owned(),
                mount: Mount::Floor,
                width: 1,
                length: 1,
                height: 0.0,
                heights: Vec::new(),
                allows_stacking: false,
                allows_walking: true,
                allows_sitting: false,
                allows_lying: false,
                is_invisible: false,
                states: 2,
                kind: Kind::named(kind),
                service,
                drawing: polaris_game::furniture::Drawing::default(),
            }),
            owner: Owner {
                id: 1,
                name: "user 1".into(),
            },
            borrower: None,
            state: "0".to_owned(),
            limited: None,
            rented_for: -1,
            allows_underpass: false,
            stage: polaris_game::furniture::Stage::default(),
            leads_to: None,
            crest: is_of_a_guild.then(|| crest("b1")),
            colour: None,
            video: None,
            growth: None,
            chest: None,
            scores: None,
            window: None,
        },
        position,
        z: 0.0,
        rotation: Direction::East,
    }
}

fn gate(kind: &str) -> FloorItem {
    thing(kind, GATE, PLACE, Service::default())
}

fn room_with(things: impl IntoIterator<Item = FloorItem>) -> Room<Ear> {
    let settings = Settings {
        idling: None,
        ..Settings::default()
    };
    furnished(settings, Arrangement::new(things, [], false)).0
}

/// Lets somebody in who wears an effect, for whom these gates open.
fn admit(room: &mut Room<Ear>, keys: Keys, groups: &[i32], effect: i32) -> (VisitId, Ear) {
    let ear = Ear::default();
    let mut arrival = arrival(1, 1, &ear);
    arrival.keys = keys;
    arrival.profile.groups = groups.to_vec();
    arrival.effect = effect;
    let visit = arrival.visit;
    room.apply(Command::Enter(Box::new(arrival)));
    ear.take();
    (visit, ear)
}

/// What somebody hears in so many cycles, each on a line.
fn cycles(room: &mut Room<Ear>, ear: &Ear, count: usize) -> Vec<String> {
    let heard = |_| {
        tick(room);
        let heard = ear.take().into_iter();
        let heard: Vec<_> = heard.filter(|l| l != "heights have changed").collect();
        heard.join(" | ")
    };
    (0..count).map(heard).collect()
}

const FIRST_STEP: &str = "0 at 0,1 facing 2 /mv 1,1,0.0/";
const TURNED_AWAY: &str = "0 at 1,1 facing 2 /";

#[test]
fn whoever_is_not_in_the_club_is_turned_away_and_told_why() {
    let mut room = room_with([gate("club_gate")]);
    let (visit, ear) = admit(&mut room, STAFF, &[GUILD], 114);
    room.apply(Command::Walk(visit, at(4, 1)));
    let heard = cycles(&mut room, &ear, 4);
    assert_eq!(
        heard,
        [
            FIRST_STEP,
            &format!("notice 3 | {TURNED_AWAY}"),
            // Whoever stops hears once more that they have.
            TURNED_AWAY,
            ""
        ]
    );

    // They find no way around it, but may be sent elsewhere.
    room.apply(Command::HandKeys(visit, MEMBER, Vec::new()));
    room.apply(Command::Walk(visit, PLACE));
    let heard = cycles(&mut room, &ear, 1);
    assert_eq!(heard, ["item 7 is 1 | 0 at 1,1 facing 2 /mv 2,1,0.0/"]);
}

#[test]
fn a_gate_shuts_a_while_after_somebody_has_gone_through() {
    for (kind, after) in [("club_gate", 2), ("guild_gate", 1)] {
        let mut room = room_with([gate(kind)]);
        let (visit, ear) = admit(&mut room, MEMBER, &[3, GUILD], 0);
        room.apply(Command::Walk(visit, at(4, 1)));
        let heard = cycles(&mut room, &ear, 7);
        let opened = heard.iter().position(|line| line.contains("item 7 is 1"));
        let shut = heard.iter().position(|line| line.contains("moved 7"));
        assert_eq!((opened, shut), (Some(1), Some(2 + after)), "{kind}");
    }
}

#[test]
fn a_gate_stays_open_for_whoever_stands_in_it_and_shuts_behind_who_leaves() {
    let mut room = room_with([gate("club_gate")]);
    let (visit, ear) = admit(&mut room, MEMBER, &[], 0);
    room.apply(Command::Walk(visit, PLACE));
    let heard = cycles(&mut room, &ear, 9).concat();
    assert!(heard.contains("item 7 is 1") && !heard.contains("moved 7"));

    let (_, other) = enter(&mut room, 2);
    room.apply(Command::Leave(visit));
    let heard = cycles(&mut room, &other, 3).join("/");
    assert!(heard.contains("moved 7"), "{heard}");
}

#[test]
fn a_gate_of_a_group_opens_for_its_members_and_for_staff() {
    let ends_at = |keys, groups: &[i32]| {
        let mut room = room_with([gate("guild_gate")]);
        let (visit, ear) = admit(&mut room, keys, groups, 0);
        room.apply(Command::Walk(visit, PLACE));
        let heard = cycles(&mut room, &ear, 4).join("/");
        assert!(!heard.contains("notice"), "it says nothing");
        heard.contains("item 7 is 1")
    };
    assert!(ends_at(Keys::default(), &[GUILD]));
    assert!(ends_at(STAFF, &[]));
    assert!(!ends_at(MEMBER, &[GUILD + 1]));
}

#[test]
fn a_gate_for_costumes_goes_by_what_somebody_wears() {
    let opens = |costumes: Option<Vec<i32>>, effect| {
        let service = Service {
            costumes,
            ..Service::default()
        };
        let mut room = room_with([thing("effect_gate", GATE, PLACE, service)]);
        let (visit, ear) = admit(&mut room, MEMBER, &[], effect);
        room.apply(Command::Walk(visit, PLACE));
        cycles(&mut room, &ear, 4).concat().contains("item 7 is 1")
    };
    assert!(opens(None, 114) && !opens(None, 0) && !opens(None, 40));
    assert!(opens(Some(vec![40]), 40) && !opens(Some(vec![40]), 114));
}

#[test]
fn an_effect_that_goes_with_what_somebody_stands_on_opens_no_gate() {
    let pool = Service {
        effect_on_men: 29,
        effect_on_women: 29,
        ..Service::default()
    };
    let costume = Service {
        costumes: Some(vec![29]),
        ..Service::default()
    };
    let mut room = room_with([
        thing("default", ItemId::new(8), at(1, 1), pool),
        thing("effect_gate", GATE, PLACE, costume),
    ]);
    let (visit, ear) = admit(&mut room, Keys::default(), &[], 0);
    room.apply(Command::Walk(visit, PLACE));
    let heard = cycles(&mut room, &ear, 3);
    // It has let go of them, though they are still on it.
    assert_eq!(
        heard,
        [
            &format!("0 wears 29 | {FIRST_STEP}"),
            &format!("0 wears 0 | {TURNED_AWAY}"),
            TURNED_AWAY
        ]
    );
}

#[test]
fn a_gate_for_the_club_is_only_used_by_who_is_in_it() {
    let mut room = room_with([gate("club_gate")]);
    let (visit, ear) = admit(&mut room, Keys::default(), &[], 0);
    room.apply(Command::Entitle(visit, Rights::Given, WiredPass::default()));
    ear.take();
    room.apply(Command::Use(visit, GATE));
    assert_eq!(ear.take(), ["notice 3"]);

    room.apply(Command::HandKeys(visit, MEMBER, Vec::new()));
    room.apply(Command::Use(visit, GATE));
    assert_eq!(ear.take(), ["item 7 is 1", "heights have changed"]);
}

#[test]
fn a_gate_of_a_group_that_is_moved_shuts() {
    let mut room = room_with([gate("guild_gate")]);
    let (visit, ear) = admit(&mut room, Keys::default(), &[GUILD], 0);
    room.apply(Command::Entitle(visit, Rights::Given, WiredPass::default()));
    room.apply(Command::Walk(visit, PLACE));
    cycles(&mut room, &ear, 4);
    room.apply(Command::Walk(visit, DOOR));
    tick(&mut room);
    ear.take();
    room.apply(Command::Move(visit, GATE, at(4, 2), Direction::East));
    assert!(ear.take().contains(&"item 7 is 0".to_owned()));
}

#[test]
fn a_tile_for_the_club_takes_nobody_else() {
    for (keys, is_taken) in [(MEMBER, true), (Keys::default(), false)] {
        let mut one = thing("club_teleporttile", GATE, PLACE, Service::default());
        let mut other = thing(
            "club_teleporttile",
            ItemId::new(8),
            at(4, 0),
            Service::default(),
        );
        one.item.leads_to = Some(ItemId::new(8));
        other.item.leads_to = Some(GATE);
        let mut room = room_with([one, other]);
        let (visit, ear) = admit(&mut room, keys, &[], 0);
        room.apply(Command::Walk(visit, PLACE));
        let heard = cycles(&mut room, &ear, 8).join("/");
        assert_eq!(heard.contains("0 at 4,0"), is_taken, "{heard}");
    }
}

/// What a client is told of the state of something: its form, and what follows.
fn told(item: &FloorItem) -> (i32, Vec<String>) {
    let packet = packet::item_states(&[item]).unwrap();
    let (frame, _) = polaris_protocol::frame::decode(packet.frame())
        .unwrap()
        .unwrap();
    let mut body = PacketReader::new(frame.body);
    let [_, _, form] = std::array::from_fn(|_| body.read_i32().unwrap());
    let count = body.read_i32().unwrap();
    let texts = (0..count).map(|_| body.read_string().unwrap().into_owned());
    let texts = texts.collect();
    let rest = std::iter::from_fn(|| body.read_i32().ok()).count();
    assert_eq!(rest, if item.item.limited.is_some() { 2 } else { 0 });
    (form, texts)
}

#[test]
fn furniture_of_a_group_shows_its_badge_and_colours() {
    let mut chair = gate("guild_furni");
    let texts = ["0", "5", "b1", "FF0000", "00FF00"].map(str::to_owned);
    assert_eq!(told(&chair), (2, texts.to_vec()));
    chair.item.limited = Some(Limited { number: 1, of: 9 });
    assert_eq!(told(&chair), (258, texts.to_vec()));
}

#[test]
fn a_group_that_looks_different_is_seen_at_once_or_later() {
    let mut room = room_with([
        gate("guild_furni"),
        thing("default", ItemId::new(8), at(4, 0), Service::default()),
    ]);
    let (_, ear) = enter(&mut room, 1);
    room.apply(Command::Dress(crest("b2"), false));
    assert_eq!(ear.take(), [] as [&str; 0]);
    room.apply(Command::Dress(crest("b3"), true));
    assert_eq!(ear.take(), ["moved 7", "heights have changed"]);
}
