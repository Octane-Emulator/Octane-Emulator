//! What a client is shown of a wired box, what the box is set to when somebody sends the form back, and
//! how that is written down.
//!
//! `tests/golden/wired.txt` goes through one box after the other, and so do `wired_movers.txt` for what moves
//! furniture, `wired_flights.txt` for what moves it in groups, along curves and through the air,
//! `wired_selectors.txt` for what finds something or signals, `wired_people.txt` for what is done with
//! people, `wired_made.txt` for what makes variables and does something with them, `wired_chosen.txt` for
//! what finds something by a variable or leaves the first of it, and `wired_worded.txt` for what has to do
//! with messages and says more about variables, `wired_linked.txt` for what sends something through Links,
//! `wired_shared.txt` for what is about more than one room, or all of it, `wired_tables.txt` for all that has to do
//! with variables that are whole tables, `wired_aliases.txt` for variables that go by another name and for what shows
//! them beside whoever has them, `wired_bots.txt` for what has bots and pets do something and waits for a bot, and
//! `wired_chests.txt` for what gives something out of chests or goes by what is in them. A `:` is followed by what a client is shown of
//! a box, a `=` by the text it is written down as, a `<` by one it is read from, a `>` by a form somebody sends in for it
//! and a `*` by the answer. `again` is another box of the same kind. `lies` is a box in the room, with its square and its
//! text, and `look` has the number of one that a client is shown then, and what has the variable it makes. `near` is
//! another room with its owner and what it is called, and `there` a box in one of those, as the database has it.
//! `guild` is a group, with its owner and what it is called.
//! `wired_games.txt` and `wired_highscores.txt` are for games, `wired_places.txt` for conditions about the time and about
//! where furniture is and how, and `wired_looks.txt` for effects that change how things look and what a room does by
//! itself.
//! `fx` is some furniture that gives people effects, with those for men and for women, those it hands out and its state;
//! `allowed` and `blocked` have the effects that the hotel lets boxes have people wear and those it does not, and `rank` the
//! rank of whoever sets the boxes from then on. `grants` says of a permission whether they hold it.
//! `wired_scenes.txt` is for boxes that show the view of people around and for those about windows, and `window` is
//! furniture with one of those, with its square and what it is set to.
//! `whose` says who has the box from then on, `wired_panels.txt` is about boards beside variables and the box with keys for
//! the web.
//! `holds` says of the variable a box makes whether anything has a number of it, and how many rows the longest table has.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::sync::Arc;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use octane_game::furniture::chest::{Chest, Inside, Seeds};
use octane_game::furniture::wired::sheet::{self, Around, RankedHere};
use octane_game::furniture::wired::{
    Bounty, BoxKind, Check, Condition, Deed, Described, EffectKind, Extra, Fault, FormLimits,
    Holder, Holdings, Lastings, Maker, Neighbour, Offer, Offers, OwnGuild, PersonCheck, PlaceCheck,
    Setup, Tailor, Terms, Trigger, Wardrobe, WebKeys,
};
use octane_game::furniture::{
    Arrangement, Articles, FloorItem, Kind, Mount, Nature, Owner, Service, WallItem, WallPlace,
};
use octane_game::{Definition, Direction, Item, ItemId, Position};
use octane_protocol::{Packet, PacketReader, WriteError};
use octane_server::account::{Account, Grant, Rank};
use octane_server::chat::Editor;
use octane_server::chest::size;
use octane_server::command::Vocabulary;
use octane_server::furniture::window;
use octane_server::knowledge::Texts;
use octane_server::wired::{form, stored};
use octane_server::{House, Settings, sample};
use serde_json::Value;

const GOLDEN: &str = include_str!("../golden/wired.txt");
const MOVERS: &str = include_str!("../golden/wired_movers.txt");
const FLIGHTS: &str = include_str!("../golden/wired_flights.txt");
const SELECTORS: &str = include_str!("../golden/wired_selectors.txt");
const PEOPLE: &str = include_str!("../golden/wired_people.txt");
const VARIABLES: &str = include_str!("../golden/wired_made.txt");
const CHOICES: &str = include_str!("../golden/wired_chosen.txt");
const WORDS: &str = include_str!("../golden/wired_worded.txt");
const LINKS: &str = include_str!("../golden/wired_linked.txt");
const COMMON: &str = include_str!("../golden/wired_shared.txt");
const TABLES: &str = include_str!("../golden/wired_tables.txt");
const ALIASES: &str = include_str!("../golden/wired_aliases.txt");
const BOTS: &str = include_str!("../golden/wired_bots.txt");
const GIFTS: &str = include_str!("../golden/wired_gifts.txt");
const CHESTS: &str = include_str!("../golden/wired_chests.txt");
const CONTRACTS: &str = include_str!("../golden/wired_contracts.txt");
const GAMES: &str = include_str!("../golden/wired_games.txt");
const HIGH_SCORES: &str = include_str!("../golden/wired_highscores.txt");
const PANELS: &str = include_str!("../golden/wired_panels.txt");
const SUPPLIES: &str = include_str!("../golden/wired_supplies.txt");
const PROGRESS: &str = include_str!("../golden/wired_progress.txt");
const PLACES: &str = include_str!("../golden/wired_places.txt");
const LOOKS: &str = include_str!("../golden/wired_looks.txt");
const TIMES: &str = include_str!("../golden/wired_times.txt");
const PERSONS: &str = include_str!("../golden/wired_persons.txt");
const DOINGS: &str = include_str!("../golden/wired_doings.txt");
const LOGS: &str = include_str!("../golden/wired_logs.txt");
const SCENES: &str = include_str!("../golden/wired_scenes.txt");

/// Whoever has the box and whoever looks at it, unless the file says that somebody else has it.
const OWNER: i32 = 2;

/// What another box in the room is set to, for those that count who sends them something.
const SENDER: &str = r#"{"itemIds":[111],"antennaSource":111}"#;

/// Something on the floor: number, article, behaviour, state, square, height and rotation.
type Standing = (i32, i32, &'static str, &'static str, (u16, u16), f64, i32);

/// The furniture in the room the boxes are in.
const FLOOR: [Standing; 25] = [
    (101, 1, "default", "1", (1, 1), 0.0, 2),
    (102, 1, "default", "0", (2, 1), 0.5, 4),
    (103, 2, "default", "0", (3, 1), 0.0, 0),
    (104, 3, "gate", "0", (4, 1), 0.0, 0),
    (105, 4, "multiheight", "2", (5, 1), 0.0, 0),
    (106, 5, "teleport", "0", (6, 1), 0.0, 0),
    (107, 6, "default", "0", (1, 3), 0.0, 0),
    (108, 7, "trophy", "Prova\t1-1-2020\tciao", (2, 3), 0.0, 0),
    (111, 9, "antenna", "0", (4, 3), 0.0, 0),
    (112, 9, "antenna", "0", (5, 3), 0.0, 0),
    (113, 9, "wf_link", "0", (1, 5), 0.0, 0),
    (114, 9, "wf_link", "0", (2, 5), 0.0, 0),
    (160, 15, "game_timer", "0", (1, 2), 0.0, 0),
    (161, 15, "game_upcounter", "0", (2, 2), 0.0, 0),
    (162, 15, "game_upcounter", "0", (3, 2), 0.0, 0),
    (163, 15, "wf_highscore", "0", (1, 4), 0.0, 0),
    (164, 15, "wf_highscore", "0", (2, 4), 0.0, 0),
    (165, 15, "wf_highscore", "0", (3, 4), 0.0, 0),
    (151, 17, "room_invisible_click_tile", "0", (1, 4), 0.0, 0),
    (152, 17, "room_invisible_click_tile", "0", (2, 4), 0.0, 0),
    (166, 11, "crackable", "0", (4, 5), 0.0, 0),
    (167, 11, "wf_room_linker", "0", (5, 5), 0.0, 0),
    (168, 11, "step_link", "internalLink=12;", (6, 5), 0.0, 0),
    (169, 11, "information_terminal", "", (6, 4), 0.0, 0),
    (172, 11, "hopper", "0", (6, 3), 0.0, 0),
];

/// The packs of sounds that are in it: the number of each, what it is called, and its square.
const PACKS: [(i32, &str, (u16, u16)); 2] =
    [(170, "sound_set_3", (5, 4)), (171, "Sound_Set_80", (4, 4))];

/// What the furniture that was picked for a box is written down as.
const PICKS: [&str; 15] = [
    "furniIds",
    "furni",
    "chestIds",
    "typeItemIds",
    "referencePicks",
    "itemIds",
    "items",
    "pickedFurniIds",
    "targetItemIds",
    "selectedFurniIds",
    "destinationSelectedFurniIds",
    "referenceSelectedFurniIds",
    "selectedItemIds",
    "referenceSelectedItemIds",
    "pickedBoxIds",
];

/// The boxes in the room that make variables, and what they are set to.
const MAKERS: [(i32, &str, &str); 5] = [
    (
        130,
        "wf_var_user",
        r#"{"variableName":"punti","hasValue":true,"availability":10}"#,
    ),
    (
        131,
        "wf_var_furni",
        r#"{"variableName":"oro","hasValue":true,"availability":10}"#,
    ),
    (
        132,
        "wf_var_room",
        r#"{"variableName":"mobile","availability":1}"#,
    ),
    (
        133,
        "wf_var_context",
        r#"{"variableName":"giro","hasValue":true}"#,
    ),
    (
        134,
        "wf_var_user",
        r#"{"variableName":"visto","hasValue":false,"availability":0}"#,
    ),
];

/// What rooms are listed under there in which something is on.
pub(crate) const EVENTS: &str =
    "1,Hottest Events,false;2,Parties & Music,true;5,Trading,true;11,Group Events,true";

/// The boxes for which the emulator has what was picked in no order.
const IN_NO_ORDER: [&str; 5] = [
    "owns_furni",
    "in_range",
    "same_height",
    "adjacent_state",
    "pickup_furni",
];

pub(crate) fn is_in_no_order(behaviour: &str) -> bool {
    IN_NO_ORDER.iter().any(|name| behaviour.contains(name))
}

/// People no box can be about: the whole room, where the client has no such choice. Some boxes keep the
/// number all the same, and are about whoever set them off.
const STRAY_USERS: &str = r#""userSource":900"#;

/// The boxes that keep it.
fn keeps_stray_users(behaviour: &str) -> bool {
    let does = [
        "wf_act_walk_to_furni",
        "wf_act_sit",
        "wf_act_lay",
        "wf_act_make_fast_walk",
        "wf_act_move_user_tiles",
        "wf_act_unfreeze",
        "wf_act_furni_to_user",
        "wf_act_user_to_furni",
        "wf_act_add_tag",
        "wf_act_remove_tag",
        "wf_cnd_habbo_has_rank",
        "wf_cnd_not_habbo_has_rank",
        "wf_cnd_user_level",
        "wf_act_mute_triggerer",
        "wf_act_say_command",
        "wf_act_click_conf",
        "wf_act_alert_habbo",
        "wf_act_set_speech_visibility",
    ];
    behaviour.contains("group") || does.contains(&behaviour)
}

/// What hangs in it.
const WALLS: [(i32, &str, &str); 2] = [
    (109, "1", ":w=3,5 l=12,30 l"),
    (110, "0", ":w=3,6 l=12,30 l"),
];

fn item(id: i32, article: i32, behaviour: &str, state: &str, mount: Mount) -> Item {
    Item {
        borrower: None,
        id: ItemId::new(id),
        definition: Arc::new(Definition {
            id: article,
            mount,
            sprite: 70,
            kind: Kind::of(behaviour, "", ""),
            service: Service::default(),
            ..(*sample::article(article).definition).clone()
        }),
        owner: Owner {
            id: OWNER,
            name: "Prova".into(),
        },
        state: state.to_owned(),
        limited: None,
        rented_for: -1,
        allows_underpass: false,
        stage: octane_game::furniture::Stage::default(),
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

fn floor_item(item: Item, (x, y): (u16, u16), z: f64, rotation: i32) -> FloorItem {
    FloorItem {
        item,
        position: Position::new(x, y),
        rotation: Direction::from_rotation(rotation),
        z,
    }
}

/// A box in the room: its number, its behaviour, its square and its text.
type Box = (i32, &'static str, (u16, u16), &'static str);

/// The boxes in the room of a file, or the usual ones if it says nothing of them.
fn boxes(golden: &'static str) -> Vec<Box> {
    let lies = golden.lines().filter_map(|line| line.strip_prefix("lies "));
    let lies = lies.map(|line| {
        let words: Vec<&str> = line.splitn(5, ' ').collect();
        let square = (words[2].parse().unwrap(), words[3].parse().unwrap());
        (words[0].parse().unwrap(), words[1], square, words[4])
    });
    let lies: Vec<Box> = lies.collect();
    if lies.is_empty() {
        MAKERS
            .map(|(id, behaviour, text)| (id, behaviour, (7, 7), text))
            .into()
    } else {
        lies
    }
}

/// The chests in the room of a file: the number of each, its behaviour, its square, whose it is and whether wired may do
/// something with it.
fn chests(golden: &'static str) -> impl Iterator<Item = FloorItem> {
    let chests = golden
        .lines()
        .filter_map(|line| line.strip_prefix("chest "));
    chests.map(|line| {
        let words: Vec<&str> = line.split(' ').collect();
        let [id, x, y, owner] = [0, 2, 3, 4].map(|index| words[index].parse().unwrap());
        let mut item = item(id, 9, words[1], "0", Mount::Floor);
        item.owner.id = owner;
        let Nature::Chest(keeps) = item.definition.kind.nature else {
            panic!("this is no chest: {line}");
        };
        let mut inside = Inside::default();
        inside.care.answers_wired = words[5] == "1";
        item.chest = Some(Arc::new(Chest::new(
            item.id,
            size(keeps, words[1]),
            true,
            Seeds::default(),
            inside,
        )));
        let square = [x, y].map(|at| u16::try_from(at).unwrap());
        floor_item(item, square.into(), 0.0, 0)
    })
}

/// The windows in the room of a file: the number of each, its behaviour, its square and its text.
fn windows(golden: &'static str) -> impl Iterator<Item = FloorItem> {
    let windows = golden
        .lines()
        .filter_map(|line| line.strip_prefix("window "));
    windows.map(|line| {
        let words: Vec<&str> = line.splitn(5, ' ').collect();
        let mut item = item(words[0].parse().unwrap(), 18, words[1], "0", Mount::Floor);
        let Nature::Window(kind) = item.definition.kind.nature else {
            panic!("this is no window: {line}");
        };
        item.window = Some(Arc::new(window::read(kind, words[4])));
        let square = [words[2], words[3]].map(|at| at.parse().unwrap());
        floor_item(item, square.into(), 0.0, 0)
    })
}

/// What furniture there is in the hotel of a file, as far as boxes there are about any: the number of each article, and
/// whether it is for the floor or for walls.
pub(crate) fn articles(golden: &'static str) -> Articles {
    let articles = golden
        .lines()
        .filter_map(|line| line.strip_prefix("article "));
    let articles = articles.map(|line| {
        let (article, mount) = line.split_once(' ').unwrap();
        let mount = if mount == "I" {
            Mount::Wall
        } else {
            Mount::Floor
        };
        let made = item(0, article.parse().unwrap(), "default", "0", mount);
        made.definition
    });
    articles.collect()
}

/// The furniture in the room of a file that gives people effects.
fn dressers(golden: &'static str) -> impl Iterator<Item = FloorItem> {
    let dressers = golden.lines().filter_map(|line| line.strip_prefix("fx "));
    dressers.map(|line| {
        let words: Vec<&str> = line.splitn(7, ' ').collect();
        let [id, x, men, women] = [0, 2, 3, 4].map(|index| words[index].parse().unwrap());
        let mut item = item(id, 16, "default", words[6], Mount::Floor);
        item.definition = Arc::new(Definition {
            kind: Kind::of(words[1], "", ""),
            service: Service {
                hands_out: Service::hands_out(words[5]),
                effect_on_men: men,
                effect_on_women: women,
                ..Service::default()
            },
            ..(*item.definition).clone()
        });
        floor_item(item, (x.try_into().unwrap(), 2), 0.0, 0)
    })
}

/// The effects that boxes can have people wear in the hotel of a file.
pub(crate) fn wardrobe(golden: &'static str) -> Wardrobe {
    let listed = |name: &str| {
        let mut lists = golden.lines().filter_map(|line| line.strip_prefix(name));
        Wardrobe::listed(lists.next().unwrap_or_default())
    };
    Wardrobe {
        offered: listed("allowed "),
        barred: listed("blocked ").into_iter().collect(),
    }
}

/// What the other rooms of the owner offer, by what those are called.
pub(crate) fn neighbours(golden: &'static str) -> Vec<Neighbour> {
    let rooms = golden.lines().filter_map(|line| line.strip_prefix("near "));
    let rooms = rooms.map(|line| {
        let words: Vec<&str> = line.splitn(3, ' ').collect();
        let title = crate::Fields(words[2].split('\t')).unescaped();
        (title, words[0], words[1])
    });
    let mut rooms: Vec<_> = rooms.filter(|(.., owner)| *owner == "2").collect();
    rooms.sort_unstable();
    let neighbours = rooms.into_iter().map(|(title, room, _)| {
        let there = golden.lines().filter_map(|line| {
            let line = line.strip_prefix("there ")?.strip_prefix(room)?;
            let words: Vec<&str> = line.trim_start().splitn(5, ' ').collect();
            Some((words[0].parse().unwrap(), words[1], (1, 1), words[4]))
        });
        let there: Vec<Box> = there.collect();
        let arrangement = arrangement(&there);
        let setups: BTreeMap<ItemId, Setup> = there
            .iter()
            .filter_map(|&(id, behaviour, _, text)| {
                let kind = BoxKind::named(behaviour).unwrap();
                Some((ItemId::new(id), stored::read(kind, text, &arrangement)?))
            })
            .collect();
        let boxes = setups.keys().copied();
        let room = (room.parse().unwrap(), 2);
        let offer = Offer::of(room, boxes, &arrangement, |id| setups.get(&id));
        Neighbour::new(&title, offer)
    });
    neighbours.collect()
}

/// The groups of whoever has the boxes.
pub(crate) fn guilds(golden: &'static str) -> Vec<OwnGuild> {
    let guilds = golden
        .lines()
        .filter_map(|line| line.strip_prefix("guild "));
    let guilds = guilds.map(|line| line.splitn(3, ' ').collect::<Vec<_>>());
    let guilds = guilds.filter(|words| words[1] == "2");
    let guilds = guilds.map(|words| OwnGuild {
        id: words[0].parse().unwrap(),
        name: words[2].to_owned(),
    });
    guilds.collect()
}

pub(crate) fn arrangement(boxes: &[Box]) -> Arrangement {
    let floor = FLOOR.map(|(id, article, behaviour, state, square, z, rotation)| {
        floor_item(
            item(id, article, behaviour, state, Mount::Floor),
            square,
            z,
            rotation,
        )
    });
    let boxes = boxes.iter().map(|&(id, behaviour, square, _)| {
        floor_item(item(id, 10, behaviour, "0", Mount::Floor), square, 0.0, 0)
    });
    let packs = PACKS.map(|(id, name, square)| {
        let mut pack = item(id, 11, "default", "0", Mount::Floor);
        name.clone_into(&mut Arc::make_mut(&mut pack.definition).name);
        floor_item(pack, square, 0.0, 0)
    });
    let walls = WALLS.map(|(id, state, place)| WallItem {
        item: item(id, 8, "default", state, Mount::Wall),
        place: WallPlace::parse(place).unwrap(),
    });
    Arrangement::new(floor.into_iter().chain(packs).chain(boxes), walls, false)
}

/// Whoever fills in the forms: they may do anything.
fn author() -> Account {
    let grants = ["acc_superwired", "acc_anychatcolor"];
    let grants = grants.map(|grant| (grant.to_owned(), Grant::Held));
    Account {
        rank: Rank {
            permissions: grants.into(),
            ..Rank::default()
        },
        ..sample::account(2)
    }
}

/// One box, on its way through the file.
struct Bench {
    house: House,
    editor: Editor,
    author: Account,
    arrangement: Arrangement,
    /// What the other boxes in the room are set to.
    boxes: HashMap<ItemId, Setup>,
    /// What the other rooms of the owner offer.
    neighbours: Vec<Neighbour>,
    /// What furniture there is in the hotel.
    articles: Articles,
    /// The groups of whoever has the box.
    guilds: Vec<OwnGuild>,
    behaviour: &'static str,
    shown: FloorItem,
    setup: Setup,
    is_fresh: bool,
    /// What the room has read of others, which is nothing.
    offers: Offers,
    limits: FormLimits,
    /// What whoever sets the box may have it give people.
    bounty: Bounty,
    /// What boxes can have people wear, and what only some of them may.
    wardrobe: Wardrobe,
    reserved: BTreeMap<i32, i32>,
    rank: i32,
    /// What there is of the variable the box makes.
    holdings: Holdings,
    /// The number of it that something has been given, if there was one to it then.
    number: Option<i32>,
    /// Whether what became of it last is not what became of the emulator's: see [`Bench::read`] and
    /// [`Bench::save`].
    is_apart: bool,
    /// Whether the emulator shows something on the form that means nothing to the box.
    shows_more: bool,
    answer: String,
    /// Where the two are not the same.
    faults: Vec<String>,
}

impl Bench {
    /// One for a file, with nothing on it yet.
    fn new(golden: &'static str) -> Self {
        // The hotel the file is from has room for longer goodbyes than most.
        let settings = [
            ("hotel.wired.message.max_length", "512"),
            ("navigator.eventcategories", EVENTS),
        ];
        let settings = settings.map(|(name, value)| (name.to_owned(), value.to_owned()));
        let house = House::new(&Settings::new(settings.into()));
        let lies = boxes(golden);
        let mut arrangement = arrangement(&lies);
        for item in chests(golden)
            .chain(dressers(golden))
            .chain(windows(golden))
        {
            arrangement.put(item);
        }
        let boxes = lies.into_iter().map(|(id, behaviour, _, text)| {
            let kind = BoxKind::named(behaviour).unwrap();
            let setup = stored::read(kind, text, &arrangement);
            assert!(setup.is_some() || text.is_empty(), "{behaviour}: {text}");
            (ItemId::new(id), setup.unwrap_or_else(|| Setup::fresh(kind)))
        });
        let any = item(500, 20, "default", "0", Mount::Floor);
        Self {
            editor: Editor::new(&house.chat, Vec::new(), Vec::new()),
            limits: house.wired.limits,
            bounty: Bounty::Everything,
            wardrobe: wardrobe(golden),
            reserved: [(102, 5), (136, 5), (178, 5)].into(),
            rank: 0,
            house,
            author: author(),
            boxes: boxes.collect(),
            neighbours: neighbours(golden),
            articles: articles(golden),
            guilds: guilds(golden),
            arrangement,
            behaviour: "",
            shown: floor_item(any, (3, 3), 0.0, 0),
            setup: Setup::fresh(BoxKind::named("wf_trg_enter_room").unwrap()),
            is_fresh: true,
            offers: Offers::default(),
            holdings: Holdings::default(),
            number: None,
            is_apart: false,
            shows_more: false,
            answer: String::new(),
            faults: Vec::new(),
        }
    }

    /// Something has a variable of the box, or some do that is a table and has so many rows at most. In the hotel the
    /// file is from it is always given the same number, if there is one to it by then.
    fn hold(&mut self, has_numbers: bool, rows: usize) {
        let has_number = |maker: &Maker| maker.of == Holder::Room || maker.has_value;
        self.number = self.setup.made().filter(|made| has_number(made)).map(|_| 7);
        self.holdings = Holdings { has_numbers, rows };
    }

    /// Compares what the box is written down as.
    fn compare_text(&mut self, line: usize, theirs: String) {
        let ours = stored::write(&self.setup);
        let has_it_twice = has_a_piece_twice(&theirs) && !has_a_piece_twice(&ours);
        let is_a_set = is_in_no_order(self.behaviour);
        let ours = in_order(&ours, is_a_set);
        let is_stray = keeps_stray_users(self.behaviour) && theirs.contains(STRAY_USERS);
        let theirs = if is_stray {
            theirs.replace(STRAY_USERS, r#""userSource":0"#)
        } else {
            theirs
        };
        // It remembers what is not there for those about chests, and for some others, and shows it.
        let remembers = [
            "roll_dice",
            "opacity_is",
            "chest",
            "give_currency",
            "give_furni",
            "contract",
            "act_init_transaction",
            "act_cancel_transaction",
            "_cine_",
            "_ui_",
            "_open_ui",
            "_close_ui",
        ];
        let remembers = remembers.iter().any(|name| self.behaviour.contains(name));
        let has_strays = remembers && theirs.contains("999");
        let theirs = if has_strays {
            theirs
                .replace(",999", "")
                .replace("999,", "")
                .replace("[999]", "[]")
        } else {
            theirs
        };
        // It keeps what is on the form of an effect about a group and has nothing to do with that.
        let is_padded = self.behaviour.ends_with("_group") && {
            let bare = [r#""text":"""#, r#""itemIds":[]"#, r#""itemIds2":[]"#];
            !bare.iter().all(|bare| theirs.contains(bare))
        };
        // It forgets that it was set before anybody could say who is to stop.
        let theirs = if self.behaviour.contains("cancel") && !ours.contains("matchCriteria") {
            theirs.replace(r#""matchCriteria":0,"#, "")
        } else {
            theirs
        };
        // Those about a gender or about rights were made out of the box for badges, and remember one that means nothing.
        let theirs = match badge_in(&theirs) {
            Some(badge) if self.is_plain() => {
                self.compare(
                    line,
                    &ours,
                    &in_order(&theirs.replace(&badge, r#""badge":"""#), is_a_set),
                );
                self.is_apart = true;
                return;
            }
            _ => theirs,
        };
        let theirs = self.without_what_means_nothing(&in_order(&theirs, is_a_set));
        // Who has a box that says of nobody who has set it is only known where it goes off.
        let ours = if self.behaviour.ends_with("say_command") && !self.is_fresh {
            ours.replace(r#""configuredByUserId":0"#, r#""configuredByUserId":2"#)
        } else {
            ours
        };
        if !is_padded {
            self.compare(line, &ours, &theirs);
        }
        // The emulator shows such a box with what is not there, or there twice.
        self.is_apart = is_stray
            || has_it_twice
            || has_strays
            || is_padded
            || std::mem::take(&mut self.shows_more);
    }

    /// The text of a box of the newer sort without what was typed or picked for it if it has no use for that. The
    /// emulator keeps it, and shows it again.
    fn without_what_means_nothing(&mut self, theirs: &str) -> String {
        let has_text = self.behaviour.ends_with("membership");
        if !has_text && !self.behaviour.ends_with("speech_visibility") {
            return theirs.to_owned();
        }
        let mut fields: serde_json::Map<String, Value> = serde_json::from_str(theirs).unwrap();
        fields.insert("itemIds".to_owned(), Value::Array(Vec::new()));
        if !has_text {
            fields.remove("text");
        }
        let without = Value::Object(fields).to_string();
        self.shows_more = without != theirs;
        without
    }

    fn kind(&self) -> BoxKind {
        self.setup.kind()
    }

    /// Whether it asks for a gender or for rights.
    fn is_plain(&self) -> bool {
        ["habbo_is", "has_rights"]
            .iter()
            .any(|name| self.behaviour.contains(name))
    }

    /// The variables that the other boxes in the room make.
    fn known(&self) -> Vec<Described<'_>> {
        let boxes = self.boxes.keys().copied();
        Described::all(boxes, &self.arrangement, &self.offers, |id| {
            self.boxes.get(&id)
        })
    }

    /// One of them.
    fn variable(&self, id: ItemId, of: Holder) -> Option<Described<'_>> {
        Described::one((id, of), &self.arrangement, &self.offers, |id| {
            self.boxes.get(&id)
        })
    }

    /// What a client is shown of the box. There is another beside it that hears what people say, and one
    /// somewhere else that sends a signal.
    fn sheet(&self) -> Result<Packet, WriteError> {
        let named = |name: &str| BoxKind::named(name).unwrap();
        let hears = Setup::fresh(named("wf_trg_says_something"));
        let sends = stored::read(named("wf_act_send_signal"), SENDER, &self.arrangement).unwrap();
        // One that sends a message lies by itself, and so do those that hand people something or speak on their view.
        let is_alone = [
            "wf_act_send_message",
            "wf_act_give_effect",
            "wf_act_give_handitem",
            "wf_act_cine_speech",
        ];
        let beside = (!is_alone.contains(&self.behaviour)).then_some(&hears);
        let around = Around::of(&self.setup, beside, [&hears, &sends]);
        let around = around.among(&self.neighbours).with_guilds(&self.guilds);
        let buttons = self.boxes.iter().filter_map(|(&id, setup)| match setup {
            Setup::Extra(Extra::Button(button)) => Some((id, &**button)),
            _ => None,
        });
        let mut buttons: Vec<_> = buttons.collect();
        buttons.sort_unstable_by_key(|(id, _)| *id);
        let around = around.showing(buttons);
        let around = around.offering(&self.wardrobe);
        let around = around.knowing(self.known(), self.limits.tables);
        // What has the variable of a box in the hotel the file is from: one piece of furniture, one of the people, or
        // the room.
        let held = match self.behaviour {
            "wf_var_furni" => Some((101, self.number)),
            "wf_var_user" => Some((2, self.number)),
            "wf_var_room" => Some((0, self.number)),
            _ => None,
        };
        let held = held.filter(|_| self.holdings.has_numbers);
        let around = around.had_by(held.into_iter().collect());
        let around = around
            .ranking(self.ranked(self.shown.item.id, &self.setup))
            .shown_to(OWNER);
        sheet::sheet(
            &self.shown,
            &self.setup,
            self.is_fresh,
            &around,
            &self.arrangement,
        )
    }

    /// What a board can rank people by, and which of those in the room it is. The box that is looked at comes after all
    /// others.
    fn ranked(&self, id: ItemId, setup: &Setup) -> RankedHere {
        let is_shown = |setup: &Setup| matches!(setup, Setup::Extra(Extra::Leaderboard(Some(_))));
        let before = self.boxes.iter().filter(|(other, _)| **other < id);
        let before = before.filter(|(_, setup)| is_shown(setup)).count();
        let number = i32::from(is_shown(setup)) * (i32::try_from(before).unwrap() + 1);
        RankedHere::beside((id, number), &self.arrangement, &self.offers, |id| {
            self.boxes.get(&id)
        })
    }

    /// Whose the box is has changed, or what it is set to. Keys are good for one box of one owner.
    fn bind(&mut self) {
        if let Setup::Extra(Extra::WebApi(keys)) = &self.setup {
            let keys = WebKeys::clone(keys);
            let item = &self.shown.item;
            let keys = keys.bound_to(item.id, item.owner.id);
            self.setup = Setup::Extra(Extra::WebApi(std::boxed::Box::new(keys)));
        }
    }

    /// What a client is shown of another box in the room, `has` being what has the variable it makes.
    fn look_at(&self, id: ItemId, has: &str) -> Packet {
        let shown = self.arrangement.floor_item(id).unwrap();
        let beside = self.arrangement.at(shown.position);
        let beside = beside.filter_map(|item| self.boxes.get(&item.item.id));
        let holders = has.split(',').filter_map(|held| held.split_once('='));
        let holders = holders.map(|(id, number)| (id.parse().unwrap(), number.parse().ok()));
        let around = Around::of(&self.boxes[&id], beside, self.boxes.values());
        let around = around.had_by(holders.collect()).among(&self.neighbours);
        let around = around.knowing(self.known(), self.limits.tables);
        let around = around.ranking(self.ranked(id, &self.boxes[&id]));
        sheet::sheet(shown, &self.boxes[&id], false, &around, &self.arrangement).unwrap()
    }

    fn another(&mut self) {
        self.setup = Setup::fresh(self.kind());
        self.is_fresh = true;
        self.is_apart = false;
    }

    /// A text that cannot be read is as if nobody had set the box here. The emulator does any of several
    /// things, and with a delay that is none keeps it for some of the boxes.
    fn read(&mut self, text: &str) {
        let setup = stored::read(self.kind(), text, &self.arrangement);
        let keeps_negative_delay = [
            "wf_act_kick_user",
            "wf_act_move_rotate",
            "wf_act_chase",
            "wf_act_flee",
            "wf_act_move_furni_to",
            "wf_act_rel_mov",
            "wf_act_furni_to_user",
            "wf_act_user_to_furni",
        ];
        // These forget it, if it is one to the thousandth of a second.
        let forgets_short_delay = [
            "wf_act_play_youtube_sound",
            "wf_act_set_room_ad",
            "wf_act_teleport_to_room",
            "wf_act_give_handitem",
        ];
        let gives = matches!(
            self.kind(),
            BoxKind::Effect(EffectKind::Grant(_) | EffectKind::Raffle | EffectKind::Progress(_))
        );
        // Those of an old text it keeps as well, however long they are.
        let keeps_any_delay = [
            "wf_act_join_team",
            "wf_act_sit",
            "wf_act_lay",
            "wf_act_make_fast_walk",
            "wf_act_furni_to_user",
            "wf_act_user_to_furni",
            "wf_act_furni_to_furni",
        ];
        let is_patrol = self.behaviour == "wf_act_move_to_dir";
        let is_group = self.behaviour.contains("group");
        // One of the newer sort keeps whatever is written there but a delay below nothing, and a delay that is too long.
        let is_official = ["user_effect", "user_has_effect"]
            .iter()
            .any(|name| self.behaviour.contains(name));
        self.is_apart = setup.is_none()
            || (is_official
                && ["999", "[101]", "[900]", "-50", "4000"]
                    .iter()
                    .any(|odd| text.contains(odd) && !text.contains(r#"Sources":[101]"#)))
            || (self.behaviour.ends_with("give_effect") && text.contains("-50"))
            || (self.behaviour.ends_with("_tag") && text.contains(r#""delay":4000"#))
            || (["say_command", "mute_triggerer", "click_conf"]
                .iter()
                .any(|name| self.behaviour.ends_with(name))
                && text.contains(r#""delay":4000"#))
            // These keep any number for a source, and then go by what set them off.
            || (is_group && (text.contains("Source\":77") || text.contains("Sources\":[77]")))
            || (self.behaviour.ends_with("_achievement") && text.contains("Source\":77"))
            || ((gives || keeps_negative_delay.contains(&self.behaviour))
                && text.contains(r#""delay":-4"#))
            || (keeps_any_delay.contains(&self.behaviour)
                && (text == "-3" || text.starts_with("4000\t")))
            || (forgets_short_delay.contains(&self.behaviour) && text.contains(r#""delay":-50"#))
            // It keeps what is no direction and no detour.
            || (is_patrol && text.starts_with("1\t0\t9"))
            || (is_patrol && text.starts_with('{') && !text.contains("start_direction"))
            // It forgets that it was to write what a number is called where that has no name. Here it is
            // remembered until there is one.
            || (text.contains(r#""displayType":2"#)
                && [130, 132, 182].iter().any(|id| text.contains(&format!("custom:{id}"))))
            // It writes down the name of a variable that no box can make.
            || text.contains("custom:x");
        let setup = setup.unwrap_or_else(|| Setup::fresh(self.kind()));
        self.setup = setup.clone().within(&self.limits);
        // It gives as much as an old text says, however much that is.
        self.is_apart |= !text.starts_with('{') && self.setup != setup;
        self.is_fresh = false;
        self.bind();
    }

    /// A form that is refused changes nothing here. The emulator has changed some of the box by the time
    /// it refuses it.
    fn save(&mut self, body: &str) {
        let body = bytes(body);
        self.is_apart = false;
        let family = self.kind().family();
        let form = form::read(&mut PacketReader::new(&body), family);
        let delay = form.as_ref().map_or(0, |form| form.delay);
        let sources = form.as_ref().map(|form| form.furni_sources.clone());
        let read = form.ok_or(Fault::Malformed(family)).and_then(|mut form| {
            let care = &self.house.wired;
            care.word(&mut form, &self.author, &self.editor, 100, 0);
            let dictated = Vocabulary::new(&Texts::default());
            let dictated = dictated.dictated(&form.text, Some(&self.author.rank));
            form.commander = dictated.map(|_| self.author.id);
            let lookup = |id, of| self.variable(id, of);
            let terms = Terms::new(self.limits, true).knowing(&lookup);
            let terms = terms.giving(self.bounty);
            let terms = terms.dressing(Tailor {
                wardrobe: Some(&self.wardrobe),
                reserved: Some(&self.reserved),
                rank: self.rank,
            });
            let terms = terms.owned_by(self.shown.item.owner.id).asked_by(OWNER);
            let own = self.shown.item.id;
            let boxes = self.boxes.iter().map(|(&id, setup)| (id, setup));
            let terms = terms.beside(own, boxes.chain([(own, &self.setup)]));
            let stacked = self.arrangement.at(self.shown.position);
            let stacked = stacked.filter_map(|item| self.boxes.get(&item.item.id));
            let terms = terms.stacked_with(stacked).holding(self.holdings);
            let terms = terms.among(&self.neighbours).with_guilds(&self.guilds);
            let terms = terms.furnished_from(self.articles.clone());
            form.read(&self.setup, &self.arrangement, &terms)
        });
        let answer = match read {
            Ok(setup) => {
                // The emulator keeps a delay that is none for some of the boxes, and waits for nothing.
                let is_kept = ["give_var", "remove_var", "change_var_val"];
                let is_kept = is_kept.iter().any(|name| self.behaviour.ends_with(name));
                self.is_apart = (is_kept && delay < 0)
                    || has_stray_number(&setup, &String::from_utf8_lossy(&body))
                    || has_stray_options(&setup, &String::from_utf8_lossy(&body))
                    || has_stray_source(&setup, &sources.unwrap_or_default());
                // That each step counts is more than the emulator can have a box say.
                self.setup = match setup {
                    Setup::Trigger(Trigger::StepsOn(picks)) => {
                        Setup::Trigger(Trigger::WalksOn(picks))
                    }
                    setup => setup,
                };
                self.is_fresh = false;
                Some(sheet::saved())
            }
            Err(fault) => {
                self.is_apart = true;
                sheet::refused(&fault)
            }
        };
        self.answer = answer.map_or_else(|| "-".to_owned(), |answer| line_of(&answer.unwrap()));
    }

    /// Compares what a client is shown. The emulator has the furniture whose looks it has recorded in
    /// no order, and it is put in one.
    fn compare_sheet(&mut self, line: usize, ours: &str, theirs: &str) {
        let has_recorded = ["match_snap", "match_to_sshot", "move_to_dir", "owns_furni"];
        if self.behaviour.contains("triggerer_match") && !self.is_fresh {
            // The emulator forgets to say where the people come from, and the form is set to something else by that.
            let users = match &self.setup {
                Setup::Condition(Condition {
                    check: Check::Person(check),
                    ..
                }) => match &**check {
                    PersonCheck::Among(likeness) => {
                        [likeness.users.number(), likeness.among.number()]
                    }
                    _ => panic!("this is about something else"),
                },
                _ => panic!("this is no condition"),
            };
            let code = if self.behaviour.contains("not_") {
                27
            } else {
                26
            };
            let said = format!("{:08x}{:08x}{:08x}{code:08x}", 2, users[0], users[1]);
            assert!(ours.contains(&said), "{ours}");
            let ours = ours.replace(&said, &format!("{:08x}{code:08x}", 0));
            self.compare(line, &ours, theirs);
        } else if ours.contains(EFFECTS) && !self.behaviour.contains("_cine_") {
            self.compare(line, &effects_in_order(ours), &effects_in_order(theirs));
        } else if is_in_no_order(self.behaviour)
            || has_recorded
                .iter()
                .any(|name| self.behaviour.contains(name))
        {
            self.compare(
                line,
                &with_picks_in_order(ours),
                &with_picks_in_order(theirs),
            );
        } else {
            self.compare(line, ours, theirs);
        }
    }

    fn compare(&mut self, line: usize, ours: &str, theirs: &str) {
        if ours != theirs {
            let mut fault = String::new();
            let name = self.behaviour;
            write!(
                fault,
                "{name}, line {line}\nours   {ours}\ntheirs {theirs}\n"
            )
            .unwrap();
            self.faults.push(fault);
        }
    }
}

/// What a box is written down as, without what makes no difference: the order of furniture that was
/// recorded, a piece that is there twice, a text that is not there at all, and which way something goes that
/// goes nowhere.
pub(crate) fn in_order(text: &str, is_a_set: bool) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut fields: serde_json::Map<String, Value> = serde_json::from_str(text).unwrap();
    for recorded in ["settings", "items"] {
        if let Some(Value::Array(settings)) = fields.get_mut(recorded) {
            settings.sort_by_key(|was| was["item_id"].as_i64());
        }
    }
    if let Some(Value::Array(items)) = fields.get_mut("items") {
        // In the hotel the file is from, what hangs on the walls is on a square as well.
        let is_wall = |was: &Value| WALLS.iter().any(|(id, _, _)| was["item_id"] == *id);
        for was in items.iter_mut().filter(|was| is_wall(was)) {
            was["x"] = Value::Null;
            was["y"] = Value::Null;
        }
        // A piece that was recorded without its state has one here that is empty.
        for was in items.iter_mut().filter_map(Value::as_object_mut) {
            was.retain(|_, value| *value != Value::String(String::new()));
        }
    }
    for picks in PICKS {
        if let Some(Value::Array(ids)) = fields.get_mut(picks) {
            keep_once(ids);
            if is_a_set {
                ids.sort_by_key(Value::as_i64);
            }
        }
    }
    if let Some(Value::Array(squares)) = fields.get_mut("tileOffsets") {
        // What is no square is none here either.
        squares.retain(|square| square.as_array().is_some_and(|square| square.len() == 2));
    }
    settle_antennas(&mut fields);
    if fields.contains_key("filterExisting") {
        // A selector waits for nothing, whatever is written there.
        fields.insert("delay".to_owned(), Value::from(0));
    }
    for (distance, way) in [
        ("horizontalDistance", "horizontalDirection"),
        ("verticalDistance", "verticalDirection"),
    ] {
        if fields.get(distance).is_some_and(|distance| *distance == 0) {
            fields.remove(way);
        }
    }
    // Neither is a variable that nobody has chosen, by either way of saying that.
    let is_none = |value: &Value| {
        value
            .as_str()
            .is_some_and(|name| ["", "n"].contains(&name.trim()))
    };
    fields.retain(|name, value| !(name.starts_with("variableId") && is_none(value)));
    fields.retain(|_, value| *value != Value::String(String::new()));
    Value::Object(fields).to_string()
}

/// The number of an antenna by itself is as good as that antenna picked, and that of one that is not there
/// is as good as none.
fn settle_antennas(fields: &mut serde_json::Map<String, Value>) {
    let number = |id: &Value| id.as_i64().filter(|&id| id > 1);
    let antenna = fields.get("antennaSource").and_then(number);
    let is_picked = |ids: &Value| ids.as_array().is_some_and(|ids| !ids.is_empty());
    let (Some(antenna), false) = (antenna, fields.get("itemIds").is_some_and(is_picked)) else {
        return;
    };
    if FLOOR.iter().any(|&(id, ..)| i64::from(id) == antenna) {
        fields.insert("itemIds".to_owned(), Value::from(vec![antenna]));
    } else {
        fields.insert("antennaSource".to_owned(), Value::from(0));
    }
}

/// Whether the emulator keeps what was typed for a number in a table that is written in another way, or is none at all
/// and a variable goes in its place.
fn has_stray_number(setup: &Setup, body: &str) -> bool {
    let typed = body.split_once(r#""referenceConstant":""#);
    let typed = typed.and_then(|(_, rest)| rest.split_once('"'));
    let has_numbers = match setup {
        Setup::Condition(own) => matches!(own.check, Check::Compares { .. }),
        Setup::Effect(own) => matches!(own.deed, Deed::Change { .. }),
        _ => false,
    };
    let is_plain = |typed: &str| {
        let typed = typed.trim();
        typed.is_empty()
            || typed
                .parse()
                .is_ok_and(|number: i64| number.to_string() == typed)
    };
    has_numbers && typed.is_some_and(|(typed, _)| !is_plain(typed))
}

/// Whether the emulator keeps a source of furniture there is none of, and goes by what set it off then.
fn has_stray_source(setup: &Setup, sources: &[i32]) -> bool {
    let is_kept = matches!(
        setup,
        Setup::Condition(own) if matches!(own.check, Check::Place(PlaceCheck::Seen { .. }))
    );
    is_kept
        && sources
            .first()
            .is_some_and(|source| ![0, 100, 200, 201].contains(source))
}

/// Whether the emulator remembers, until its next start, what has to become of a table that a trigger is not about, for it
/// goes by boxes that were picked.
fn has_stray_options(setup: &Setup, body: &str) -> bool {
    let is_by_picks = matches!(setup, Setup::Trigger(Trigger::Varied(watch)) if watch.is_by_picks);
    is_by_picks && body.contains(r#""options""#)
}

/// Whether a box is written down with a piece that is there twice.
fn has_a_piece_twice(text: &str) -> bool {
    let fields: Option<Value> = serde_json::from_str(text).ok();
    PICKS.iter().any(|picks| {
        let ids = fields.as_ref().and_then(|fields| fields.get(picks));
        let mut ids = ids.and_then(Value::as_array).cloned().unwrap_or_default();
        let count = ids.len();
        keep_once(&mut ids);
        ids.len() < count
    })
}

fn keep_once(ids: &mut Vec<Value>) {
    let mut seen = Vec::new();
    ids.retain(|id| {
        let is_new = !seen.contains(id);
        seen.push(id.clone());
        is_new
    });
}

/// A sheet with the furniture on it sorted: how many pieces can be picked comes first, and then how many
/// there are.
fn with_picks_in_order(sheet: &str) -> String {
    let (header, body) = sheet.split_once(' ').unwrap();
    let (count, rest) = body[8..].split_at(8);
    let count = usize::from_str_radix(count, 16).unwrap();
    let (picks, rest) = rest.split_at(8 * count);
    let mut picks: Vec<&str> = (0..count).map(|at| &picks[8 * at..8 * at + 8]).collect();
    picks.sort_unstable();
    format!("{header} {} {count} {picks:?} {rest}", &body[..8])
}

/// What comes before the effects that people can be had to wear.
const EFFECTS: &str = "000000010000000d";

/// A sheet with those sorted. The emulator goes through the furniture that has some in no order.
fn effects_in_order(sheet: &str) -> String {
    let (before, after) = sheet.rsplit_once(EFFECTS).unwrap();
    let (count, after) = after.split_at(8);
    let (effects, after) = after.split_at(8 * usize::from_str_radix(count, 16).unwrap());
    let effects = effects.as_bytes().chunks(8);
    let mut effects: Vec<&str> = effects
        .map(|one| std::str::from_utf8(one).unwrap())
        .collect();
    effects.sort_unstable();
    format!("{before} {effects:?} {after}")
}

/// The badge in a text, with its name, if there is any.
fn badge_in(text: &str) -> Option<String> {
    let fields: Option<Value> = serde_json::from_str(text).ok();
    let badge = fields?.get("badge")?.as_str()?.to_owned();
    let start = text.find(r#""badge":""#).filter(|_| !badge.is_empty())?;
    let end = text.find(r#"","userSource""#)?;
    Some(text[start..=end].to_owned())
}

/// A packet as the file has it: its number, and the rest of it.
fn line_of(packet: &Packet) -> String {
    let frame = crate::hex(packet);
    let header = u16::from_str_radix(&frame[8..12], 16).unwrap();
    format!("{header} {}", &frame[12..])
}

fn bytes(hex: &str) -> Vec<u8> {
    let byte = |index: usize| u8::from_str_radix(&hex[2 * index..2 * index + 2], 16).unwrap();
    (0..hex.len().div_euclid(2)).map(byte).collect()
}

#[test]
fn boxes_are_shown_and_written_down_the_same() {
    replay(GOLDEN);
}

#[test]
fn boxes_that_move_furniture_are_too() {
    replay(MOVERS);
}

#[test]
fn boxes_that_move_it_in_groups_and_through_the_air_are_too() {
    replay(FLIGHTS);
}

#[test]
fn boxes_that_find_something_and_signal_are_too() {
    replay(SELECTORS);
}

#[test]
fn boxes_about_what_is_done_with_people_are_too() {
    replay(PEOPLE);
}

#[test]
fn boxes_that_make_variables_and_do_something_with_them_are_too() {
    replay(VARIABLES);
}

#[test]
fn boxes_that_choose_by_a_variable_are_too() {
    replay(CHOICES);
}

#[test]
fn boxes_about_messages_and_more_of_variables_are_too() {
    replay(WORDS);
}

#[test]
fn boxes_about_tables_are_too() {
    replay(TABLES);
}

#[test]
fn boxes_about_other_names_and_gauges_are_too() {
    replay(ALIASES);
}

#[test]
fn boxes_about_bots_and_pets_are_too() {
    replay(BOTS);
}

#[test]
fn boxes_that_give_people_something_are_too() {
    replay(GIFTS);
}

#[test]
fn boxes_about_chests_are_too() {
    replay(CHESTS);
}

#[test]
fn contracts_and_boxes_about_them_are_too() {
    replay(CONTRACTS);
}

#[test]
fn boxes_about_games_are_too() {
    replay(GAMES);
}

#[test]
fn boxes_about_boards_for_the_best_scores_are_too() {
    replay(HIGH_SCORES);
}

#[test]
fn boxes_that_get_people_further_in_the_hotel_are_too() {
    replay(PROGRESS);
}

#[test]
fn boxes_about_the_time_and_where_furniture_is_are_too() {
    replay(PLACES);
}

#[test]
fn boxes_about_how_things_look_and_what_a_room_does_by_itself_are_too() {
    replay(LOOKS);
}

#[test]
fn conditions_know_what_time_it_is_just_as_well() {
    let hotel = TimeZone::get("Europe/Amsterdam").unwrap();
    let nothing = arrangement(&[]);
    let lines = TIMES.lines().filter(|line| !line.starts_with('#'));
    let mut count = 0;
    for line in lines {
        let words: Vec<&str> = line.splitn(4, ' ').collect();
        let [at, is_met, behaviour, text] = *words else {
            panic!("what is this: {line}");
        };
        let at = Timestamp::from_millisecond(at.parse().unwrap()).unwrap();
        let kind = BoxKind::named(behaviour).unwrap();
        let Some(Setup::Condition(condition)) = stored::read(kind, text, &nothing) else {
            panic!("this is no condition: {line}");
        };
        let Check::Timing(timing) = &condition.check else {
            panic!("this is not about the time: {line}");
        };
        assert_eq!(timing.holds(at, &hotel), is_met == "1", "{line}");
        count += 1;
    }
    assert!(count > 500, "only {count}");
}

#[test]
fn boxes_about_who_people_are_and_what_they_wear_are_too() {
    replay(PERSONS);
}

#[test]
fn boxes_about_what_people_do_and_what_they_are_told_are_too() {
    replay(DOINGS);
}

#[test]
fn boxes_that_write_something_down_or_look_whether_furniture_fits_are_too() {
    replay(LOGS);
}

#[test]
fn boards_beside_variables_and_the_box_for_the_web_are_too() {
    replay(PANELS);
}

fn replay(golden: &'static str) {
    let mut bench = Bench::new(golden);
    let mut looked = None;
    for (index, line) in golden.lines().enumerate() {
        let line_number = index + 1;
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        match word {
            "#" | "lies" | "near" | "there" | "chest" | "article" | "guild" | "fx" | "allowed"
            | "blocked" | "window" => {}
            "rank" => bench.rank = rest.parse().unwrap(),
            "grants" => {
                let (permission, is_held) = rest.split_once(' ').unwrap();
                if is_held == "1" {
                    let permissions = &mut bench.author.rank.permissions;
                    permissions.insert(permission.to_owned(), Grant::Held);
                }
            }
            "look" => {
                let (id, has) = rest.split_once(' ').unwrap();
                looked = Some(bench.look_at(ItemId::new(id.parse().unwrap()), has));
            }
            "box" => {
                let (behaviour, id) = rest.split_once(' ').unwrap();
                bench.behaviour = behaviour;
                bench.shown.item.id = ItemId::new(id.parse().unwrap());
                bench.setup = Setup::fresh(BoxKind::named(behaviour).unwrap());
                bench.is_fresh = true;
                bench.is_apart = false;
                bench.limits = bench.house.wired.limits;
                bench.shown.item.owner.id = OWNER;
                bench.bind();
            }
            "again" => {
                bench.another();
            }
            // Somebody else has the box now.
            "whose" => {
                bench.shown.item.owner.id = rest.parse().unwrap();
                bench.bind();
            }
            // The same in a room that remembers all it may.
            "full" => {
                bench.another();
                bench.limits.lasting = Lastings {
                    furni: 1,
                    users: 1,
                    room: 0,
                };
            }
            "may" => {
                bench.bounty = match rest {
                    "1" => Bounty::Everything,
                    _ => Bounty::Nothing,
                };
            }
            "holds" => {
                let (has_numbers, rows) = rest.split_once(' ').unwrap();
                bench.hold(has_numbers == "1", rows.parse().unwrap());
            }
            "=" | ":" if rest == "!" || bench.is_apart => {}
            ":" => {
                let ours = looked.take().unwrap_or_else(|| bench.sheet().unwrap());
                bench.compare_sheet(line_number, &line_of(&ours), rest);
            }
            "=" => {
                let theirs = crate::Fields(rest.split('\t')).unescaped();
                bench.compare_text(line_number, theirs);
            }
            "<" => {
                bench.holdings = Holdings::default();
                bench.read(&crate::Fields(rest.split('\t')).unescaped());
            }
            ">" => bench.save(rest),
            "*" => {
                let ours = bench.answer.clone();
                // Whoever has typed prizes that are none is told twice there, the second time that something is wrong.
                let theirs = rest.split(" ; ").next().unwrap();
                bench.compare(line_number, &ours, theirs);
            }
            _ => panic!("what is this: {line}"),
        }
    }
    assert!(
        bench.faults.is_empty(),
        "{} faults\n{}",
        bench.faults.len(),
        bench
            .faults
            .iter()
            .take(400)
            .fold(String::new(), |all, fault| all + fault + "\n")
    );
}

#[test]
fn boxes_that_send_something_through_links_are_too() {
    replay(LINKS);
}

#[test]
fn boxes_about_more_than_one_room_are_too() {
    replay(COMMON);
}

#[test]
fn a_box_that_switches_the_dimmer_is_shown_the_same() {
    // The file has none of these. This is what the emulator's own classes write for one.
    let setup = |delay| {
        let kind = BoxKind::named("wf_act_toggle_moodlight").unwrap();
        stored::read(kind, delay, &arrangement(&[])).unwrap()
    };
    for (written, theirs) in [
        (
            r#"{"delay":0}"#,
            "1434 0000000500000000000000000000004600000203000000000001000000000000000000000000000000000000\
             0001000000000000000000000000000000000000000000000000000000000000",
        ),
        (
            r#"{"delay":7}"#,
            "1434 0000000500000000000000000000004600000203000000000001000000070000000000000000000000000000\
             0001000000070000000000000000000000000000000000000000000000000000",
        ),
    ] {
        let setup = setup(written);
        let shown = item(515, 70, "wf_act_toggle_moodlight", "0", Mount::Floor);
        let shown = floor_item(shown, (3, 3), 0.0, 0);
        let says = Setup::fresh(BoxKind::named("wf_trg_says_something").unwrap());
        let around = Around::of(&setup, [&says], [&says]);
        let ours = sheet::sheet(&shown, &setup, false, &around, &arrangement(&[]));
        assert_eq!(line_of(&ours.unwrap()), theirs);
        assert_eq!(stored::write(&setup), written);
    }
}

#[test]
fn boxes_that_provide_something_are_too() {
    replay(SUPPLIES);
}

#[test]
fn boxes_that_show_views_around_and_windows_are_too() {
    replay(SCENES);
}
