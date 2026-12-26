//! A running room, cycle by cycle, as the clients in it see it.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use polaris_game::room::packet;
use polaris_game::room::profile::{Backdrop, Gender, GroupRole, NameStyle, Pose};
use polaris_game::{
    Arrangement, Arrival, Client, Command, Departure, Entry, IdleRules, Layout, Ledger, Position,
    Profile, Rights, Room, Rules, Settings, VisitId,
};
use polaris_protocol::{Packet, PacketReader};
use polaris_runtime::{Next, Room as _, RoomId, ShardConfig, ShardPool, Tick};

/// Something a client was told, in words.
type Heard = Arc<Mutex<Vec<String>>>;

/// A client that writes down what it hears.
#[derive(Debug, Clone, Default)]
struct Ear(Heard);

impl Ear {
    /// What it heard since last asked.
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }

    fn note(&self, what: String) {
        self.0.lock().unwrap().push(what);
    }
}

impl Client for Ear {
    fn send(&self, packet: &Packet) {
        self.note(in_words(packet));
    }

    fn left(self, why: Departure) {
        self.note(format!("left: {why:?}"));
    }
}

struct NoLedger;

impl Ledger for NoLedger {
    fn enter(&self, entry: Entry) {
        panic!("there is no furniture here: {entry:?}");
    }
}

/// Reads a packet the way the client does, as far as the tests ask.
fn in_words(packet: &Packet) -> String {
    let (frame, _) = polaris_protocol::frame::decode(packet.frame())
        .unwrap()
        .unwrap();
    let mut body = PacketReader::new(frame.body);
    match packet.header().get() {
        122 => "hotel view".to_owned(),
        374 => format!("users: {}", body.read_i32().unwrap()),
        1301 => "floor".to_owned(),
        1369 => "things on the walls".to_owned(),
        1778 => "things on the floor".to_owned(),
        2753 => "heights".to_owned(),
        2661 => format!("removed {}", body.read_string().unwrap()),
        1797 => {
            let unit = body.read_i32().unwrap();
            let asleep = body.read_bool().unwrap();
            format!("{unit} {}", if asleep { "sleeps" } else { "wakes" })
        }
        1640 => (0..body.read_i32().unwrap())
            .map(|_| {
                let unit = body.read_i32().unwrap();
                let (x, y) = (body.read_i32().unwrap(), body.read_i32().unwrap());
                body.read_string().unwrap();
                body.read_i32().unwrap();
                let facing = body.read_i32().unwrap();
                // Everybody has rights of some level, if only none; it is not worth repeating.
                let statuses = body.read_string().unwrap().replace("flatctrl 0/", "");
                format!("{unit} at {x},{y} facing {facing} {statuses}")
            })
            .collect::<Vec<_>>()
            .join("; "),
        other => panic!("a packet the tests do not know: {other}"),
    }
}

/// A floor five squares by three, its door in the middle of the left side, facing in.
const MODEL: &str = "00000\r\n00000\r\n00000";
const DOOR: Position = Position::new(0, 1);

fn at(x: u16, y: u16) -> Position {
    Position::new(x, y)
}

/// A room without furniture, and so with nothing to enter in its ledger.
fn bare(layout: Layout, settings: Settings) -> Room<Ear> {
    Room::new(
        RoomId::new(1),
        layout,
        settings,
        Arrangement::default(),
        NoLedger,
    )
}

fn room_with(settings: Settings) -> Room<Ear> {
    let layout = Layout::parse(MODEL, 0, 1, 2).unwrap();
    bare(layout, settings)
}

fn room() -> Room<Ear> {
    room_with(Settings::default())
}

fn profile(id: i32) -> Profile {
    Profile {
        id,
        name: format!("user {id}"),
        motto: String::new(),
        figure: "hd-180-1".to_owned(),
        gender: Gender::Female,
        backdrop: Backdrop::default(),
        pose: Pose::default(),
        name_style: NameStyle::default(),
        favourite_group: None,
        group_role: GroupRole::None,
        achievement_score: 0,
        badge_rank: None,
    }
}

fn arrival(user: i32, visit: u64, client: &Ear) -> Arrival<Ear> {
    Arrival {
        visit: VisitId::new(visit),
        profile: profile(user),
        rights: Rights::None,
        welcome: Vec::new(),
        client: client.clone(),
    }
}

/// Lets a user in, as a visit with the same number, and forgets the greeting.
fn enter(room: &mut Room<Ear>, user: u8) -> (VisitId, Ear) {
    let ear = Ear::default();
    room.apply(Command::Enter(Box::new(arrival(
        i32::from(user),
        u64::from(user),
        &ear,
    ))));
    ear.take();
    (VisitId::new(u64::from(user)), ear)
}

fn tick(room: &mut Room<Ear>) -> Next {
    room.tick(Tick {
        count: 0,
        skipped: 0,
    })
}

/// Walks somebody off the door and lets them arrive, so that the next can come in on free ground.
fn settle(room: &mut Room<Ear>, visit: VisitId, to: Position) {
    room.apply(Command::Walk(visit, to));
    for _ in 0..8 {
        tick(room);
    }
}

#[test]
fn a_newcomer_is_told_of_the_room_and_everybody_else_of_the_newcomer() {
    let mut room = room();
    let (_, first) = enter(&mut room, 1);
    let second = Ear::default();
    room.apply(Command::Enter(Box::new(arrival(2, 2, &second))));

    assert_eq!(first.take(), ["users: 1", "1 at 0,1 facing 2 /"]);
    assert_eq!(
        second.take(),
        [
            "heights",
            "floor",
            "users: 2",
            "0 at 0,1 facing 2 /; 1 at 0,1 facing 2 /",
            "things on the walls",
            "things on the floor",
        ]
    );
}

/// What is meant for one newcomer comes after the room, and nobody else hears it.
#[test]
fn a_newcomer_is_welcomed_once_the_room_has_been_described() {
    let mut room = room();
    let (_, resident) = enter(&mut room, 1);
    let ear = Ear::default();
    room.apply(Command::Enter(Box::new(Arrival {
        welcome: vec![packet::hotel_view().unwrap()],
        ..arrival(2, 2, &ear)
    })));

    let heard = ear.take();
    assert_eq!(heard.iter().position(|what| what == "hotel view"), Some(4));
    assert!(!resident.take().contains(&"hotel view".to_owned()));
}

/// The others are told what somebody may do in the room, and it does not end when they walk.
#[test]
fn rights_are_seen_by_the_others() {
    let mut room = room();
    let (_, resident) = enter(&mut room, 1);
    room.apply(Command::Enter(Box::new(Arrival {
        rights: Rights::GroupAdmin,
        ..arrival(2, 2, &Ear::default())
    })));
    assert_eq!(
        resident.take(),
        ["users: 1", "1 at 0,1 facing 2 /flatctrl 3/"]
    );

    room.apply(Command::Walk(VisitId::new(2), at(1, 1)));
    tick(&mut room);
    assert_eq!(
        resident.take(),
        ["1 at 0,1 facing 2 /mv 1,1,0.0/flatctrl 3/"]
    );
}

#[test]
fn a_walk_is_a_step_a_cycle_and_then_standing_still() {
    let mut room = room();
    let (visit, ear) = enter(&mut room, 1);
    room.apply(Command::Walk(visit, at(2, 1)));
    assert_eq!(ear.take(), [""; 0], "nothing moves between cycles");

    for _ in 0..4 {
        tick(&mut room);
    }

    assert_eq!(
        ear.take(),
        [
            "0 at 0,1 facing 2 /mv 1,1,0.0/",
            "0 at 1,1 facing 2 /mv 2,1,0.0/",
            "0 at 2,1 facing 2 /"
        ],
        "and nothing more once they have arrived"
    );
}

/// Both step in one cycle, and are told of in one packet, in the order they came in.
#[test]
fn everybody_who_moves_is_in_one_packet() {
    let mut room = room();
    let (first, ear) = enter(&mut room, 1);
    settle(&mut room, first, at(2, 0));
    let (second, _) = enter(&mut room, 2);
    ear.take();

    room.apply(Command::Walk(second, at(1, 1)));
    room.apply(Command::Walk(first, at(3, 0)));
    tick(&mut room);

    assert_eq!(
        ear.take(),
        ["0 at 2,0 facing 2 /mv 3,0,0.0/; 1 at 0,1 facing 2 /mv 1,1,0.0/"]
    );
}

/// A corridor, where nobody can step aside.
fn corridor() -> Room<Ear> {
    let layout = Layout::parse("00000", 0, 0, 2).unwrap();
    bare(layout, Settings::default())
}

/// The first one's step is seen by the second in the same cycle: the square they leave is free.
#[test]
fn somebody_may_step_where_the_one_before_them_just_left() {
    let mut room = corridor();
    let (first, ear) = enter(&mut room, 1);
    settle(&mut room, first, at(1, 0));
    let (second, _) = enter(&mut room, 2);
    ear.take();

    room.apply(Command::Walk(first, at(4, 0)));
    // The first stands in the way by the door, which does not stop a way being found.
    room.apply(Command::Walk(second, at(3, 0)));
    tick(&mut room);

    assert_eq!(
        ear.take(),
        ["0 at 1,0 facing 2 /mv 2,0,0.0/; 1 at 0,0 facing 2 /mv 1,0,0.0/"]
    );
}

/// Two on the door, and one of them going: the other still stands there.
#[test]
fn one_leaving_a_shared_square_does_not_free_it() {
    let mut room = corridor();
    let (first, _) = enter(&mut room, 1);
    settle(&mut room, first, at(4, 0));
    let (second, _) = enter(&mut room, 2);
    let (_, ear) = enter(&mut room, 3);
    room.apply(Command::Leave(second));

    // The way to the door is open; the door itself is not.
    room.apply(Command::Walk(first, at(0, 0)));
    for _ in 0..8 {
        tick(&mut room);
    }

    let heard = ear.take();
    assert!(
        heard.iter().all(|line| !line.contains("mv 0,0")),
        "nobody steps onto the taken door: {heard:?}"
    );
}

#[test]
fn whoever_leaves_is_in_nobodys_way() {
    let mut room = corridor();
    let (first, _) = enter(&mut room, 1);
    settle(&mut room, first, at(3, 0));
    let (second, ear) = enter(&mut room, 2);
    room.apply(Command::Leave(first));
    settle(&mut room, second, at(4, 0));

    assert_eq!(ear.take().last().unwrap(), "1 at 4,0 facing 2 /");
}

#[test]
fn a_square_that_is_no_floor_leaves_them_going_where_they_were() {
    let layout = Layout::parse("0000x", 0, 0, 2).unwrap();
    let mut room = bare(layout, Settings::default());
    let (one, ear) = enter(&mut room, 1);

    room.apply(Command::Walk(one, at(3, 0)));
    tick(&mut room);
    room.apply(Command::Walk(one, at(9, 9)));
    tick(&mut room);
    assert_eq!(ear.take().last().unwrap(), "0 at 1,0 facing 2 /mv 2,0,0.0/");

    // A hole in the floor is no place to go to either.
    room.apply(Command::Walk(one, at(4, 0)));
    tick(&mut room);
    assert_eq!(ear.take().last().unwrap(), "0 at 2,0 facing 2 /mv 3,0,0.0/");
}

#[test]
fn a_hole_in_the_floor_calls_off_a_walk_that_has_not_begun() {
    let layout = Layout::parse("0000x", 0, 0, 2).unwrap();
    let mut room = bare(layout, Settings::default());
    let (one, ear) = enter(&mut room, 1);

    room.apply(Command::Walk(one, at(3, 0)));
    room.apply(Command::Walk(one, at(4, 0)));
    tick(&mut room);

    assert_eq!(ear.take(), Vec::<String>::new());
}

#[test]
fn clicks_over_the_limit_are_answered_at_the_next_cycle() {
    let mut room = room();
    let (visit, ear) = enter(&mut room, 1);
    for _ in 0..7 {
        room.apply(Command::Walk(visit, at(1, 1)));
    }
    room.apply(Command::Walk(visit, at(0, 2)));
    tick(&mut room);

    assert_eq!(ear.take(), ["0 at 0,1 facing 4 /mv 0,2,0.0/"]);
}

#[test]
fn stepping_onto_the_door_leaves_the_room_a_cycle_later() {
    let mut room = room();
    let (leaver, leavers) = enter(&mut room, 1);
    settle(&mut room, leaver, at(1, 0));
    let (stayer, stayers) = enter(&mut room, 2);
    settle(&mut room, stayer, at(4, 1));
    leavers.take();
    stayers.take();

    room.apply(Command::Walk(leaver, DOOR));
    tick(&mut room);
    let step = "0 at 1,0 facing 5 /mv 0,1,0.0/";
    assert_eq!(leavers.take(), [step]);
    // They have half a second to change their mind in, and it does not help.
    room.apply(Command::Walk(leaver, at(3, 1)));
    tick(&mut room);

    assert_eq!(leavers.take(), ["hotel view", "left: Door"]);
    assert_eq!(stayers.take(), [step, "removed 0"]);
}

#[test]
fn a_room_may_keep_its_people_in() {
    let mut room = room_with(Settings {
        leave_by_door: false,
        ..Settings::default()
    });
    let (visit, ear) = enter(&mut room, 1);
    settle(&mut room, visit, at(1, 1));
    settle(&mut room, visit, DOOR);

    assert!(!ear.take().contains(&"left: Door".to_owned()));
}

#[test]
fn looking_turns_somebody_who_stands_still() {
    let mut room = room();
    let (visit, ear) = enter(&mut room, 1);
    settle(&mut room, visit, at(2, 1));
    ear.take();

    room.apply(Command::Look(visit, at(2, 2)));
    tick(&mut room);
    assert_eq!(ear.take(), ["0 at 2,1 facing 4 /"]);

    // Not off the floor, and not while walking.
    room.apply(Command::Look(visit, at(2, 9)));
    tick(&mut room);
    assert_eq!(ear.take(), [""; 0]);
    room.apply(Command::Walk(visit, at(3, 1)));
    room.apply(Command::Look(visit, at(2, 0)));
    tick(&mut room);
    assert_eq!(ear.take(), ["0 at 2,1 facing 2 /mv 3,1,0.0/"]);
}

/// Asleep after two cycles, out after four.
fn drowsy() -> Room<Ear> {
    room_with(Settings {
        idling: Some(IdleRules {
            sleep_after: 1,
            leave_after: 4,
        }),
        ..Settings::default()
    })
}

#[test]
fn whoever_does_nothing_falls_asleep_and_is_then_shown_out() {
    let mut room = drowsy();
    let (_, ear) = enter(&mut room, 1);
    tick(&mut room);
    assert_eq!(ear.take(), [""; 0]);
    tick(&mut room);
    assert_eq!(ear.take(), ["0 sleeps"]);
    tick(&mut room);
    assert_eq!(ear.take(), [""; 0], "told once");

    tick(&mut room);
    assert_eq!(ear.take(), ["hotel view", "left: Idle"]);
}

#[test]
fn the_owner_may_sleep_for_as_long_as_they_like() {
    let mut room = drowsy();
    let ear = Ear::default();
    room.apply(Command::Enter(Box::new(Arrival {
        rights: Rights::Owner,
        ..arrival(1, 1, &ear)
    })));
    ear.take();
    for _ in 0..50 {
        tick(&mut room);
    }
    assert_eq!(ear.take(), ["0 sleeps"]);
}

#[test]
fn walking_wakes_and_looking_does_not() {
    let mut room = drowsy();
    let (visit, ear) = enter(&mut room, 1);
    tick(&mut room);
    tick(&mut room);
    ear.take();

    room.apply(Command::Look(visit, at(0, 0)));
    room.apply(Command::Walk(visit, DOOR));
    tick(&mut room);
    assert_eq!(ear.take(), [""; 0], "nor does clicking their own square");
    room.apply(Command::Walk(visit, at(1, 1)));
    assert_eq!(ear.take(), ["0 wakes"]);
    tick(&mut room);
    assert_eq!(ear.take(), ["0 at 0,1 facing 2 /mv 1,1,0.0/"]);
}

#[test]
fn whoever_keeps_walking_stays_awake() {
    let mut room = drowsy();
    let (visit, ear) = enter(&mut room, 1);
    room.apply(Command::Walk(visit, at(4, 1)));
    for _ in 0..4 {
        tick(&mut room);
    }
    let heard = ear.take();
    assert_eq!(heard.len(), 4, "four steps and nothing else: {heard:?}");

    // Even where the server fell behind, and they were taken to have slept through it.
    room.apply(Command::Walk(visit, at(2, 1)));
    room.tick(Tick {
        count: 0,
        skipped: 1,
    });
    let heard = ear.take();
    assert_eq!(heard.first().unwrap(), "0 sleeps");
    assert_eq!(heard.get(1).unwrap(), "0 wakes");
}

#[test]
fn somebody_asleep_is_shown_so_to_a_newcomer() {
    let mut room = drowsy();
    enter(&mut room, 1);
    tick(&mut room);
    tick(&mut room);
    let newcomer = Ear::default();
    room.apply(Command::Enter(Box::new(arrival(2, 2, &newcomer))));

    assert!(newcomer.take().contains(&"0 sleeps".to_owned()));
}

#[test]
fn a_room_without_idle_rules_lets_everybody_be() {
    let mut room = room_with(Settings {
        idling: None,
        ..Settings::default()
    });
    let (_, ear) = enter(&mut room, 1);
    for _ in 0..2000 {
        tick(&mut room);
    }
    assert_eq!(ear.take(), [""; 0]);
}

/// Dropped cycles are time that went by: nobody gets to stay longer because the server was busy.
#[test]
fn dropped_cycles_count_towards_falling_asleep() {
    let mut room = drowsy();
    let (_, ear) = enter(&mut room, 1);
    room.tick(Tick {
        count: 0,
        skipped: 1,
    });
    assert_eq!(ear.take(), ["0 sleeps"]);
}

#[test]
fn leaving_is_told_to_those_who_stay() {
    let mut room = room();
    let (first, leavers) = enter(&mut room, 1);
    let (_, stayers) = enter(&mut room, 2);
    leavers.take();
    room.apply(Command::Leave(first));

    assert_eq!(leavers.take(), ["left: Asked"], "they know where they go");
    assert_eq!(stayers.take(), ["removed 0"]);
    // Whatever they still ask for comes too late.
    room.apply(Command::Walk(first, at(3, 1)));
    room.apply(Command::Leave(first));
    tick(&mut room);
    assert_eq!(stayers.take(), [""; 0]);
}

/// The same user from another connection. What the old one still sends, its goodbye above all, must
/// not touch the new visit.
#[test]
fn a_user_is_in_a_room_only_once() {
    let mut room = room();
    let (_, old) = enter(&mut room, 1);
    let new = Ear::default();
    room.apply(Command::Enter(Box::new(arrival(1, 77, &new))));

    assert_eq!(old.take(), ["left: Replaced"]);
    let greeting = new.take();
    assert!(greeting.contains(&"users: 1".to_owned()), "{greeting:?}");
    assert!(
        greeting.iter().any(|line| line.starts_with("1 at ")),
        "a unit's number is never used again: {greeting:?}"
    );

    room.apply(Command::Leave(VisitId::new(1)));
    room.apply(Command::Walk(VisitId::new(77), at(1, 1)));
    tick(&mut room);
    assert_eq!(new.take(), ["1 at 0,1 facing 2 /mv 1,1,0.0/"]);
}

#[test]
fn somebody_who_cannot_be_described_does_not_come_in() {
    let mut room = room();
    let (_, inside) = enter(&mut room, 1);
    let ear = Ear::default();
    let mut unpresentable = arrival(2, 2, &ear);
    unpresentable.profile.motto = "x".repeat(70_000);
    room.apply(Command::Enter(Box::new(unpresentable)));

    assert_eq!(ear.take(), ["left: Unpresentable"]);
    assert_eq!(inside.take(), [""; 0]);
}

#[test]
fn an_empty_room_closes_after_half_a_minute() {
    let mut room = room();
    for _ in 0..60 {
        assert_eq!(tick(&mut room), Next::Run);
    }
    let (visit, _) = enter(&mut room, 1);
    assert_eq!(tick(&mut room), Next::Run, "somebody came in just in time");
    room.apply(Command::Leave(visit));
    for _ in 0..60 {
        assert_eq!(tick(&mut room), Next::Run);
    }
    assert_eq!(tick(&mut room), Next::Close);
}

#[test]
fn people_may_share_a_square_where_the_room_lets_them() {
    let layout = Layout::parse("000", 0, 0, 2).unwrap();
    let settings = Settings {
        walking: Rules {
            allow_walkthrough: true,
            ..Rules::default()
        },
        ..Settings::default()
    };
    let mut room = bare(layout, settings);
    let (first, _) = enter(&mut room, 1);
    settle(&mut room, first, at(1, 0));
    let (second, ear) = enter(&mut room, 2);
    room.apply(Command::Walk(second, at(2, 0)));
    tick(&mut room);

    assert_eq!(ear.take(), ["1 at 0,0 facing 2 /mv 1,0,0.0/"]);
}

/// The room where it belongs: owned by a shard and cycled by its clock.
#[test]
fn a_room_runs_on_a_shard() {
    let pool = ShardPool::spawn(ShardConfig {
        workers: 1,
        period: Duration::from_millis(10),
        ..ShardConfig::default()
    })
    .unwrap();
    let id = RoomId::new(1);
    let ear = Ear::default();
    pool.insert(room()).unwrap();
    pool.send(id, Command::Enter(Box::new(arrival(1, 1, &ear))))
        .unwrap();
    pool.send(id, Command::Walk(VisitId::new(1), at(2, 1)))
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(5);
    let arrived = "0 at 2,1 facing 2 /".to_owned();
    while !ear.0.lock().unwrap().contains(&arrived) {
        assert!(Instant::now() < deadline, "never arrived: {:?}", ear.take());
        std::thread::sleep(Duration::from_millis(2));
    }

    // The room goes, and its hold on the client with it: that is how a session notices.
    pool.remove(id).unwrap();
    assert_eq!(pool.shutdown(), 0);
    assert_eq!(Arc::strong_count(&ear.0), 1);
}
