//! What boxes have people do, wear, hear and see, and where they have furniture go.

use polaris_game::furniture::wired::{
    Advert, Approach, Broadcast, Deed, Errand, FurniSource, Holder, Jingle, Media, Message, Picks,
    SendOff, Setup, SoundPack, Treat, UserSource,
};
use polaris_game::furniture::{FloorItem, Kind};
use polaris_game::{
    Command, Disc, Dispatch, Entrance, Entry, Exit, ItemId, Jukebox, OtherRoom, Outfit, Provision,
    Rights, VisitId, WiredCommand, WiredRules,
};
use polaris_protocol::{Header, Packet, PacketWriter};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, arrival, at, enter, settle, tick};
use super::facts::fact;
use super::{CARPET, FURNITURE, LAMP, Stage, effect, news, picked, piece, says, toggles};

const USERS: UserSource = UserSource::Trigger;

fn treats(treat: Treat) -> Setup {
    effect(Deed::Treat(Box::new(treat)))
}

fn media(media: Media) -> Setup {
    effect(Deed::Media(Box::new(media)))
}

/// Something of a name and a kind, with this state.
fn named(id: i32, name: &str, kind: &str, state: &str, x: u16) -> FloorItem {
    let mut item = piece(id, kind, 2, at(x, 0), 0.0);
    let mut definition = (*item.item.definition).clone();
    name.clone_into(&mut definition.name);
    definition.kind = Kind::named(kind);
    item.item.definition = std::sync::Arc::new(definition);
    state.clone_into(&mut item.item.state);
    item
}

/// A room with something in it where somebody can say `go`, and `on` for another stack.
fn hall(floor: Vec<FloorItem>, first: &[Setup], second: &[Setup]) -> (Stage, VisitId, Ear) {
    let first: Vec<Setup> = [says("go")].iter().chain(first).cloned().collect();
    let second: Vec<Setup> = [says("on")].iter().chain(second).cloned().collect();
    let mut stage = Stage::around(floor, &[&first, &second]);
    let (visit, ear) = enter(&mut stage.room, 2);
    (stage, visit, ear)
}

fn say(stage: &mut Stage, visit: VisitId, word: &str, ear: &Ear) -> Vec<String> {
    stage.say(visit, word);
    let mut heard = news(ear);
    heard.retain(|line| !line.contains('=') && !line.contains(" says "));
    heard
}

fn hands(text: &str) -> Setup {
    treats(Treat::Hold(Message {
        text: text.to_owned(),
        ..Message::default()
    }))
}

#[test]
fn somebody_is_handed_what_a_number_says() {
    let first = [hands("7")];
    let second = [hands(" 8"), hands("nine"), hands("-3")];
    let (mut stage, visit, ear) = hall(Vec::new(), &first, &second);
    assert_eq!(say(&mut stage, visit, "go", &ear), ["0 holds 7"]);
    // What is no number is nothing, and nothing is less than empty hands.
    assert_eq!(say(&mut stage, visit, "on", &ear), ["0 holds 0"]);
}

fn dresses(figure: &str) -> Setup {
    treats(Treat::Dress {
        figure: figure.to_owned(),
        users: USERS,
    })
}

#[test]
fn whoever_is_dressed_by_boxes_has_their_own_look_back_when_they_leave() {
    let first = [dresses("hd-180-2"), dresses("no look")];
    let second = [dresses("hd-180-3")];
    let (mut stage, visit, ear) = hall(Vec::new(), &first, &second);
    let told = say(&mut stage, visit, "go", &ear);
    assert_eq!(told, ["0 looks like hd-180-2"]);
    say(&mut stage, visit, "on", &ear);
    stage.room.apply(Command::Leave(visit));
    let kitted = |figure: &str, is_own| {
        let outfit = Outfit {
            figure: figure.to_owned(),
            is_own,
            is_worn: true,
        };
        Entry::Kitted(visit, outfit)
    };
    let entered = [
        kitted("hd-180-2", false),
        kitted("hd-180-3", false),
        kitted("hd-180-1", true),
    ];
    assert_eq!(stage.pages.take_all(), entered);
}

#[test]
fn whoever_chooses_a_look_themselves_keeps_that() {
    let (mut stage, visit, ear) = hall(Vec::new(), &[dresses("hd-180-2")], &[]);
    say(&mut stage, visit, "go", &ear);
    let gender = polaris_game::room::profile::Gender::Female;
    let own = Command::Appear(visit, "hd-180-9".to_owned(), gender);
    stage.room.apply(own);
    stage.pages.take_all();
    stage.room.apply(Command::Leave(visit));
    assert_eq!(stage.pages.take_all(), []);
}

#[test]
fn windows_open_for_whoever_a_box_is_about() {
    let opens = |link: &str| {
        treats(Treat::Open {
            link: link.to_owned(),
            users: USERS,
        })
    };
    let boxes = [opens("inventory/open"), opens("")];
    let (mut stage, visit, ear) = hall(Vec::new(), &boxes, &[]);
    let (_, other) = enter(&mut stage.room, 3);
    ear.take();
    assert_eq!(say(&mut stage, visit, "go", &ear), ["opens inventory/open"]);
    assert!(!news(&other).iter().any(|line| line.contains("opens")));
}

fn sends(room: &str, furniture: &[i32]) -> Setup {
    treats(Treat::SendOff(SendOff {
        room: room.to_owned(),
        picks: picked(furniture),
        users: USERS,
    }))
}

#[test]
fn the_hotel_is_asked_where_people_go() {
    let floor = || {
        vec![
            named(5, "door", "teleport", "0", 1),
            named(6, "terminal", "information_terminal", "internalLink=77", 2),
            named(7, "door", "teleport", "0", 3),
            named(8, "hopper", "hopper", "0", 4),
        ]
    };
    let sent = |by: Option<i32>, or_to: Option<(i32, bool)>| {
        let dispatch = Dispatch {
            visits: vec![VisitId::new(2)],
            by: by.map(ItemId::new),
            or_to: or_to.map(|(room, is_by_link)| OtherRoom { room, is_by_link }),
        };
        vec![Entry::Provided(Provision::SendOff(dispatch))]
    };
    let cases = [
        (sends("9", &[]), sent(None, Some((9, false)))),
        (sends("9", &[6, 5]), sent(None, Some((77, true)))),
        (sends("9", &[5, 7]), sent(Some(5), Some((9, false)))),
        (sends("", &[7, 5, 6]), sent(Some(7), Some((77, true)))),
        (sends("", &[7]), sent(Some(7), None)),
        (sends("", &[]), Vec::new()),
        // It leads to any other like it, and so nowhere in particular.
        (sends("", &[8, 5]), sent(Some(5), None)),
        (sends("9", &[8]), sent(None, Some((9, false)))),
        (sends("", &[8]), Vec::new()),
    ];
    for (setup, asked) in cases {
        let (mut stage, visit, ear) = hall(floor(), &[setup], &[]);
        say(&mut stage, visit, "go", &ear);
        assert_eq!(stage.pages.take_all(), asked);
    }
}

/// How often somebody has heard something until it comes, and what that was.
fn waits_for(stage: &mut Stage, ear: &Ear, what: &str) -> (usize, String) {
    for count in 1..10 {
        tick(&mut stage.room);
        if let Some(line) = ear.take().into_iter().rfind(|line| line.contains(what)) {
            return (count, line);
        }
    }
    panic!("nobody hears of {what}");
}

#[test]
fn whoever_goes_glows_until_they_are_gone() {
    let (mut stage, visit, ear) = hall(Vec::new(), &[], &[]);
    let mut packet = PacketWriter::new(Header::new(2023));
    packet.write_string("somewhere").unwrap();
    let away = Exit::Away(Packet::seal(packet).unwrap());
    tick(&mut stage.room);
    ear.take();
    stage.room.apply(WiredCommand::SendOff(visit, away).into());
    assert_eq!(news(&ear), ["0 wears 234"]);
    let (count, line) = waits_for(&mut stage, &ear, "opens");
    assert_eq!((count, &*line), (2, "opens somewhere"));
    // They have not gone, and so do not glow for ever.
    let (count, line) = waits_for(&mut stage, &ear, "wears");
    assert_eq!((count, &*line), (5, "0 wears 0"));
}

#[test]
fn whoever_goes_to_a_teleporter_in_the_same_room_stands_where_it_does() {
    let mut door = named(5, "door", "teleport", "0", 3);
    door.rotation = polaris_game::Direction::South;
    let (mut stage, visit, ear) = hall(vec![door], &[], &[]);
    ear.take();
    let exit = Exit::Here(ItemId::new(5));
    stage.room.apply(WiredCommand::SendOff(visit, exit).into());
    let (_, line) = waits_for(&mut stage, &ear, "at 3,0");
    assert_eq!(line, "0 at 3,0 facing 4 /");
}

#[test]
fn whoever_was_sent_comes_in_glowing_and_as_they_were_sent() {
    let comes = |sent: Entrance| {
        let mut door = named(5, "door", "teleport", "0", 3);
        door.rotation = polaris_game::Direction::South;
        let mut stage = Stage::around(vec![door], &[]);
        let ear = Ear::default();
        let mut coming = arrival(2, 2, &ear);
        coming.sent = Some(sent);
        stage.room.apply(Command::Enter(Box::new(coming)));
        let mut heard = ear.take();
        heard.retain(|line| line.contains("wears 234") || line.contains(" facing "));
        let (count, _) = waits_for(&mut stage, &ear, "0 wears 0");
        assert_eq!(count, 3);
        heard
    };
    let there = |place: &str| [format!("0 at {place} /"), "0 wears 234".to_owned()];
    let teleporter = Entrance::Teleporter(ItemId::new(5));
    assert_eq!(comes(teleporter), there("3,0 facing 4"));
    let gone = Entrance::Teleporter(ItemId::new(6));
    for by_the_door in [gone, Entrance::Link, Entrance::Door] {
        assert_eq!(comes(by_the_door), there("0,1 facing 2"));
    }
}

fn plays(jingle: Jingle) -> Setup {
    media(Media::Jingle(jingle))
}

#[test]
fn a_sound_of_a_pack_in_the_room_is_heard() {
    let two = Jingle {
        pack: 2,
        ..Jingle::default()
    };
    let mut third = two.clone();
    third.number.number = 3;
    let mut by_furniture = third.clone();
    by_furniture.is_by_furniture = true;
    by_furniture.packs = picked(&[LAMP, 6]);
    by_furniture.is_for_some = true;
    let mut by_state = third.clone();
    by_state.number.is_variable = true;
    by_state.number.what = fact(Holder::Furni, "@state");
    by_state.number.what.furni = picked(&[LAMP]);
    let mut lamp = piece(LAMP, "default", 3, FURNITURE, 0.0);
    lamp.item.state = "5".to_owned();
    let floor = vec![
        lamp,
        named(5, "Sound_Set_2", "default", "0", 1),
        named(6, "sound_set_80", "default", "0", 2),
    ];
    let first = [plays(third), plays(by_furniture)];
    let (mut stage, visit, ear) = hall(floor, &first, &[plays(by_state)]);
    let (_, other) = enter(&mut stage.room, 3);
    ear.take();
    let told = say(&mut stage, visit, "go", &ear);
    assert_eq!(told, ["sound 12 in 1", "sound 739 in 1"]);
    let mut others = news(&other);
    others.retain(|line| line.contains("sound"));
    assert_eq!(others, ["sound 12 in 1"]);
    assert_eq!(say(&mut stage, visit, "on", &ear), ["sound 14 in 1"]);
}

#[test]
fn a_song_in_the_jukebox_has_its_packs_in_the_room() {
    let of = |pack| {
        plays(Jingle {
            pack,
            ..Jingle::default()
        })
    };
    let jukebox = named(5, "jukebox", "jukebox", "0", 1);
    let (mut stage, visit, ear) = hall(vec![jukebox], &[of(2)], &[of(3)]);
    let disc = Disc {
        item: named(6, "disc", "musicdisc", "", 1).item,
        song: 1,
        lasts: 9,
        packs: SoundPack::in_song("1:12,4;0,3:2:5,9"),
    };
    stage.room = stage.room.with_music(Some(Jukebox {
        item: ItemId::new(5),
        discs: vec![disc],
        played: None,
    }));
    assert_eq!(say(&mut stage, visit, "go", &ear), ["sound 10 in 1"]);
    let helper = enter_helper(&mut stage);
    say(&mut stage, visit, "on", &ear);
    let failed = "wired fails: trax_pack_not_in_room".to_owned();
    assert!(news(&helper).contains(&failed));
}

/// Lets somebody in who has rights.
fn enter_helper(stage: &mut Stage) -> Ear {
    let ear = Ear::default();
    let mut coming = arrival(4, 4, &ear);
    coming.rights = Rights::Given;
    stage.room.apply(Command::Enter(Box::new(coming)));
    ear.take();
    ear
}

#[test]
fn whoever_has_rights_hears_now_and_then_that_a_box_cannot_do_its_part() {
    let walks = effect(Deed::Approach(Box::new(Approach::People {
        picks: picked(&[LAMP]),
        users: USERS,
    })));
    let boxes = [plays(Jingle::default()), walks];
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.0);
    let (mut stage, visit, ear) = hall(vec![lamp], &boxes, &[]);
    settle(&mut stage.room, visit, at(1, 2));
    let helper = enter_helper(&mut stage);
    ear.take();
    assert_eq!(say(&mut stage, visit, "go", &ear), Vec::<String>::new());
    let fails = |ear: &Ear| {
        let mut heard = news(ear);
        heard.retain(|line| line.contains("fails"));
        heard
    };
    let both = [
        "wired fails: trax_pack_not_in_room",
        "wired fails: camera_not_controlled",
    ];
    assert_eq!(fails(&helper), both);
    for _ in 0..39 {
        tick(&mut stage.room);
        say(&mut stage, visit, "go", &ear);
    }
    assert_eq!(fails(&helper), Vec::<String>::new());
    tick(&mut stage.room);
    say(&mut stage, visit, "go", &ear);
    assert_eq!(fails(&helper), both);
}

#[test]
fn the_hotel_is_told_what_is_to_be_seen_and_said_of_the_room() {
    let shows = |video: &str, is_on| {
        media(Media::Broadcast(Broadcast {
            video: video.to_owned(),
            is_on,
        }))
    };
    let advert = |title: &str| Advert {
        title: title.to_owned(),
        text: String::new(),
        category: 3,
    };
    let first = [shows("abc", true), shows("abc", false), shows("", true)];
    let second = [
        media(Media::Advert(advert("Party"))),
        media(Media::Advert(advert(""))),
    ];
    let (mut stage, visit, ear) = hall(Vec::new(), &first, &second);
    say(&mut stage, visit, "go", &ear);
    say(&mut stage, visit, "on", &ear);
    let asked = [
        Provision::Broadcast(Some("abc".to_owned())),
        Provision::Broadcast(None),
        Provision::Broadcast(None),
        Provision::Advertise(advert("Party")),
    ];
    assert_eq!(stage.pages.take_all(), asked.map(Entry::Provided));
}

fn moves_towards(errand: Errand) -> Setup {
    effect(Deed::Approach(Box::new(Approach::Furniture(errand))))
}

#[test]
fn furniture_goes_towards_somebody_and_onto_other_furniture() {
    let to_people = Errand {
        picks: picked(&[LAMP]),
        to_people: true,
        squares: 2,
        ..Errand::default()
    };
    let onto = Errand {
        picks: picked(&[LAMP, 77]),
        onto: Picks {
            source: FurniSource::SecondPicks,
            items: vec![ItemId::new(CARPET)],
        },
        squares: 100,
        ..Errand::default()
    };
    let lamp = piece(LAMP, "default", 3, at(4, 2), 0.0);
    let carpet = piece(CARPET, "default", 1, at(2, 0), 0.0);
    let (first, second) = ([moves_towards(to_people)], [moves_towards(onto)]);
    let (mut stage, visit, ear) = hall(vec![lamp, carpet], &first, &second);
    settle(&mut stage.room, visit, at(0, 2));
    ear.take();
    let told = say(&mut stage, visit, "go", &ear);
    assert_eq!(told, ["1 slides to 2,2 at 0.0 in 500"]);
    tick(&mut stage.room);
    ear.take();
    // It stops beside them.
    let told = say(&mut stage, visit, "go", &ear);
    assert_eq!(told, ["1 slides to 1,2 at 0.0 in 500"]);
    tick(&mut stage.room);
    ear.take();
    assert_eq!(say(&mut stage, visit, "go", &ear), Vec::<String>::new());
    tick(&mut stage.room);
    ear.take();
    let told = say(&mut stage, visit, "on", &ear);
    assert_eq!(told, ["1 slides to 2,0 at 0.1 in 500"]);
}

#[test]
fn hidden_boxes_do_not_light_up_and_are_not_seen_by_whoever_comes_in() {
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.0);
    let boxes = [says("go"), toggles(&[LAMP])];
    let rules = WiredRules {
        hides_boxes: true,
        ..WiredRules::default()
    };
    let mut stage = Stage::by(rules, vec![lamp], &[&boxes]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    let told = |ear: &Ear| {
        let mut heard = news(ear);
        heard.retain(|line| line.contains('='));
        heard
    };
    assert_eq!(told(&ear), ["1=1"]);
    stage.room.apply(Command::HideWired(false));
    for _ in 0..3 {
        tick(&mut stage.room);
    }
    ear.take();
    stage.say(visit, "go");
    assert_eq!(told(&ear), ["1=2 10=1 11=1"]);
}

#[test]
fn a_switch_is_on_or_off_whatever_its_article_says() {
    let switch = piece(LAMP, "conf_dice_disable", 1, FURNITURE, 0.0);
    let (mut stage, visit, ear) = hall(vec![switch], &[toggles(&[LAMP])], &[]);
    for state in ["1=1", "1=0"] {
        stage.say(visit, "go");
        let heard = news(&ear);
        assert!(heard.iter().any(|line| line.contains(state)), "{heard:?}");
        tick(&mut stage.room);
        tick(&mut stage.room);
        ear.take();
    }
}
