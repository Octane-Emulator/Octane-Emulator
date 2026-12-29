//! Furniture as it is changed by staff, in the database and in the client's own files, held to what the emulator
//! told them and what it left behind in both.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use polaris_protocol::{Header, Packet, WriteError};
use polaris_server::furniture::Catalogue;
use polaris_server::gamedata::{self, Gamedata, GamedataCare, Index, Names, Usual, look_up};
use polaris_server::house::Settings;
use polaris_server::knowledge::Lesson;
use polaris_server::refit::records::RefitRecords as _;
use polaris_server::refit::{
    Done, Draft, Import, Imports, Odd, Removal, Search, Task, behaviours, changes, edit,
    is_address, packet, revert, take_apart,
};
use polaris_server::session::{RefitRequest, Request, Window};
use polaris_server::store::Store as _;

use super::Fixture;

const TABLES: [&str; 3] = [
    "SELECT id, sprite_id, public_name, item_name, type, width, length, stack_height, allow_stack, \
     allow_sit, allow_lay, allow_walk, allow_gift, allow_trade, allow_recycle, allow_marketplace_sell, \
     allow_inventory_stack, interaction_type, interaction_modes_count, vending_ids, multiheight, \
     customparams, effect_id_male, effect_id_female, clothing_on_walk FROM items_base ORDER BY id",
    "SELECT id, user_id, classname, action, old_name, new_name, old_description, new_description \
     FROM furnidata_edit_log ORDER BY id",
    "SELECT id, name, setid FROM catalog_clothing ORDER BY id",
];

const NAMES: [&str; 15] = [
    "chair", "chair*1", "chair*2", "sofa", "Lamp", "poster 3", "rug", "gate*1", "hat_x", "coat",
    "é_chair", "big\"one", "bed", "wall_it", "never",
];

fn unhexed(digits: &str) -> Vec<u8> {
    let bytes = (0..digits.len()).step_by(2);
    bytes
        .map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap())
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

fn text(digits: &str) -> String {
    String::from_utf8(unhexed(digits.trim_start_matches('.'))).unwrap()
}

fn readable(line: &str) -> String {
    let digits = |sign: char| sign.is_ascii_hexdigit();
    let parts = line.split(['\t', '|', '.', ',', '=']);
    let shown = parts.map(|part| {
        if part.len() > 3 && part.len().is_multiple_of(2) && part.chars().all(digits) {
            format!("{:?}", String::from_utf8_lossy(&unhexed(part)))
        } else {
            part.to_owned()
        }
    });
    shown.collect::<Vec<_>>().join(" ¦ ")
}

/// A website that says the same to everybody.
fn website(says: Arc<Mutex<(u16, Vec<u8>)>>) -> u16 {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = door.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for guest in door.incoming() {
            let mut guest = guest.unwrap();
            let mut asked = Vec::new();
            while !asked.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                guest.read_exact(&mut byte).unwrap();
                asked.push(byte[0]);
            }
            let (status, body) = says.lock().unwrap().clone();
            let length = body.len();
            write!(
                guest,
                "HTTP/1.1 {status} x\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            guest.write_all(&body).unwrap();
        }
    });
    port
}

struct Workshop {
    hotel: Fixture,
    folder: PathBuf,
    /// The folder as the emulator had it.
    place: String,
    port: u16,
    website: Arc<Mutex<(u16, Vec<u8>)>>,
    care: GamedataCare,
    known: Gamedata,
    names: Arc<Names>,
    usual: Usual,
    index: Index,
    imports: Imports,
    catalogue: Catalogue,
    before: HashMap<(&'static str, usize), BTreeMap<String, String>>,
    told: Vec<String>,
}

impl Workshop {
    fn new(hotel: Fixture) -> Self {
        let folder = std::env::temp_dir().join(format!("polaris-refit-{}", hotel.name));
        let website_says = Arc::new(Mutex::new((200, Vec::new())));
        Self {
            port: website(Arc::clone(&website_says)),
            website: website_says,
            hotel,
            folder,
            place: String::new(),
            care: GamedataCare::read(&Settings::default()),
            known: Gamedata::default(),
            names: Arc::default(),
            usual: Usual::default(),
            index: Index::default(),
            imports: Imports::default(),
            catalogue: Catalogue::default(),
            before: HashMap::new(),
            told: Vec::new(),
        }
    }

    fn ours(&self, text: &str) -> String {
        let folder = self
            .folder
            .join(Path::new(&self.place).file_name().unwrap());
        text.replace(&self.place, folder.to_str().unwrap())
    }

    fn theirs(&self, text: &str) -> String {
        let folder = self
            .folder
            .join(Path::new(&self.place).file_name().unwrap());
        text.replace(folder.to_str().unwrap(), &self.place)
    }

    fn move_in(&mut self, number: &str, seed: &str) {
        self.place = format!("/tmp/polaris-refit/h{seed}");
        let _ = std::fs::remove_dir_all(&self.folder);
        let folder = self.ours(&self.place);
        std::fs::create_dir_all(folder).unwrap();
        self.before.retain(|&(what, _), _| what == "table");
        self.index = Index::default();
        self.imports = Imports::default();
        self.told.push(format!("house\t{number}"));
    }

    fn set(&mut self, settings: &str) {
        let mut all = HashMap::new();
        for setting in settings.split(',') {
            let (name, value) = setting.split_once('=').unwrap();
            let web = format!("http://127.0.0.1:{}", self.port);
            all.insert(
                name.to_owned(),
                self.ours(&text(value)).replace("@WEB@", &web),
            );
        }
        self.care = GamedataCare::read(&Settings::new(all));
    }

    fn open(&mut self) {
        self.known = Gamedata::open(&self.care);
        self.names = Arc::clone(&self.known.learned.names);
        self.usual.learn(self.known.learned.ways.clone());
        let clothing = &self.known.learned.clothing;
        self.hotel.store.list_clothing(clothing).unwrap();
        self.catalogue = self.hotel.store.catalogue().unwrap().into_iter().collect();
        self.told.push("open".to_owned());
    }

    fn tell(&mut self, what: &'static str, at: usize, now: BTreeMap<String, String>) {
        let was = self.before.entry((what, at)).or_default();
        let keys: BTreeSet<&String> = was.keys().chain(now.keys()).collect();
        for key in keys {
            if was.get(key) != now.get(key) {
                let is = now
                    .get(key)
                    .map_or_else(|| "-".to_owned(), |now| format!(".{now}"));
                self.told
                    .push(format!("{what}\t{at}\t.{}\t{is}", hex(key.as_bytes())));
            }
        }
        *was = now;
    }

    fn files_in(&self, folder: &Path, root: &Path, all: &mut BTreeMap<String, String>) {
        let mut kept: BTreeMap<String, Vec<(String, u32, String)>> = BTreeMap::new();
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            if path.is_dir() {
                self.files_in(&path, root, all);
                continue;
            }
            let what = std::fs::read(&path).unwrap();
            let what = String::from_utf8(what).unwrap();
            let what = hex(self.theirs(&what).as_bytes());
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned();
            match name.split_once(".bak.") {
                Some((front, back)) if back.contains('-') && !back.contains("hand") => {
                    let end = if back.ends_with("-r") { "r" } else { "n" };
                    let number = back[19..].trim_end_matches("-r").trim_start_matches('-');
                    let kept = kept.entry(format!("{front}.bak.{end}")).or_default();
                    kept.push((back[..19].to_owned(), number.parse().unwrap_or(0), what));
                }
                _ => drop(all.insert(name, what)),
            }
        }
        for (name, mut some) in kept {
            some.sort();
            for (at, (_, _, what)) in some.into_iter().enumerate() {
                all.insert(format!("{name}{at}"), what);
            }
        }
    }

    fn look(&mut self) {
        // The list is filled whenever it is read here, and only when it opens in the emulator.
        self.hotel.store.clothing().unwrap();
        let mut files = BTreeMap::new();
        let root = PathBuf::from(self.ours(&self.place));
        self.files_in(&root, &root, &mut files);
        self.tell("file", 0, files);
        for (at, table) in TABLES.iter().enumerate() {
            let rows = self.hotel.rows(table).into_iter();
            let now = rows.map(|row| (row[0].clone(), hex(row.join("|").as_bytes())));
            let now = now.collect();
            self.tell("table", at, now);
        }
        let known = NAMES.map(|name| {
            let called = self.names.name(name).filter(|_| self.care.gives_names);
            let called = called.map_or_else(|| "-".to_owned(), |name| hex(name.as_bytes()));
            (
                name.to_owned(),
                format!("{}.{called}", self.usual.of(name).unwrap_or(-1)),
            )
        });
        self.tell("known", 0, known.into());
    }

    fn put(&self, name: &str, what: &str) {
        let file = Path::new(&self.ours(&self.place)).join(text(name));
        if what == "-" {
            let _ = std::fs::remove_file(file);
            return;
        }
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, self.ours(&text(what))).unwrap();
    }

    fn learn(&mut self, lesson: Option<Lesson>) {
        if let Some(Lesson::Furniture(warehouse)) = lesson {
            self.catalogue = warehouse.catalogue;
        }
    }

    fn task(&self, who: i32, item: i32) -> Task {
        let piece = self.catalogue.article(item).map(|article| {
            let definition = &article.definition;
            gamedata::Piece {
                sprite: definition.sprite,
                classname: definition.name.clone(),
                title: article.title.clone(),
                mount: definition.mount,
                width: definition.width.into(),
                length: definition.length.into(),
                details: article.details.clone(),
                is_walked_on: definition.allows_walking,
                is_sat_on: definition.allows_sitting,
                is_lain_on: definition.allows_lying,
            }
        });
        let source = self.known.source.clone();
        Task {
            user: who,
            item,
            piece,
            writer: source.map(|source| self.care.writer(source)),
            tier: self.care.tier.clone(),
            names: self.care.gives_names.then(|| Arc::clone(&self.names)),
        }
    }

    fn done(&mut self, item: i32, done: Result<Done, String>) -> Vec<Packet> {
        let done = match done {
            Ok(done) => done,
            Err(why) => return refused(&why),
        };
        let renamed = done.learned.names.since(&self.names);
        self.names = done.learned.names;
        self.usual.learn(done.learned.ways);
        self.learn(done.lesson);
        let mut told = Vec::new();
        if done.is_all_new || renamed.len() > self.care.most_told {
            told.push(gamedata::packet::all_is_new().unwrap());
        } else if !renamed.is_empty() {
            told.push(gamedata::packet::renamed(&renamed).unwrap());
        }
        told.push(packet::result(true, &done.said, Some(item)).unwrap());
        told
    }

    fn details(&self, piece: i32) -> Vec<Packet> {
        let Some(dossier) = self.hotel.store.piece_dossier(piece).unwrap() else {
            return refused(&format!("Item not found: {piece}"));
        };
        let source = gamedata::find(&self.care, &self.known.downloads);
        let mut lookup = look_up(&source, &self.index, piece, Some(&dossier.piece.name));
        lookup.how = self.theirs(&lookup.how);
        vec![packet::dossier(&dossier, &lookup).unwrap()]
    }

    fn answer(&mut self, who: i32, is_quick: bool, request: RefitRequest) -> Vec<Packet> {
        let store = &self.hotel.store;
        match request {
            RefitRequest::Search {
                text,
                sort,
                page,
                order,
            } => {
                let page = page.max(1);
                let mut search = Search::new(&text, sort, page, order);
                search.called = self.names.like(&search.text);
                let (pieces, total) = store.search_furniture(&search).unwrap();
                told(packet::found(&pieces, total, page))
            }
            RefitRequest::Behaviours => told(packet::behaviours(behaviours())),
            RefitRequest::BySprite(sprite) if sprite <= 0 => refused("Invalid sprite ID"),
            RefitRequest::BySprite(sprite) => match store.piece_with_sprite(sprite).unwrap() {
                Some(piece) => self.details(piece),
                None => refused(&format!("No item found with sprite_id: {sprite}")),
            },
            RefitRequest::Edit(..) if is_quick => refused("Too many requests"),
            RefitRequest::Edit(piece, text) => match Draft::read(piece, &text) {
                Ok(draft) => {
                    let task = self.task(who, piece);
                    let done = edit(&self.hotel.store, &task, &draft);
                    self.done(piece, done)
                }
                Err(Odd::Told(why)) => refused(&why),
                Err(Odd::Unheard) => Vec::new(),
            },
            RefitRequest::Details(piece)
            | RefitRequest::Change(piece, _)
            | RefitRequest::Remove(piece)
            | RefitRequest::Revert(piece)
            | RefitRequest::Import(piece)
                if piece <= 0 =>
            {
                refused("Invalid item ID")
            }
            RefitRequest::Details(piece) => self.details(piece),
            RefitRequest::Change(piece, text) => match changes(&text, behaviours()) {
                Ok(changes) => match store.refit_piece(piece, &changes) {
                    Ok(true) => {
                        self.catalogue = store.catalogue().unwrap().into_iter().collect();
                        told(packet::result(true, "Item updated", Some(piece)))
                    }
                    Ok(false) => refused(&format!("Item not found: {piece}")),
                    Err(_) => Vec::new(),
                },
                Err(Odd::Told(why)) => refused(&why),
                Err(Odd::Unheard) => Vec::new(),
            },
            RefitRequest::Remove(piece) => {
                let (removal, lesson) = take_apart(store, piece).unwrap();
                self.learn(lesson);
                match removal {
                    Removal::Gone => told(packet::result(true, "Item deleted", None)),
                    Removal::NotFound => refused(&format!("Item not found: {piece}")),
                    Removal::InUse(copies) => refused(&format!(
                        "Cannot delete: {copies} instances exist in the game"
                    )),
                    Removal::Offered(offers) => refused(&format!(
                        "Cannot delete: item is referenced by {offers} catalog entries"
                    )),
                }
            }
            RefitRequest::Revert(piece) => {
                let done = revert(store, &self.task(who, piece));
                self.done(piece, done)
            }
            RefitRequest::Import(piece) => {
                let Some(name) = store.classname(piece).unwrap() else {
                    return refused("Item not found");
                };
                if !is_address(&self.care.import) {
                    return refused("Import source not configured");
                }
                match self
                    .imports
                    .find(&self.care.import, self.care.import_keeps, &name)
                {
                    Import::Found(called, about) => {
                        told(packet::imported(Some((&called, &about)), &name))
                    }
                    Import::NotFound => told(packet::imported(None, &name)),
                    Import::Nothing => refused("Could not fetch Habbo furnidata"),
                    Import::Odd => Vec::new(),
                }
            }
        }
    }
}

fn told(packet: Result<Packet, WriteError>) -> Vec<Packet> {
    vec![packet.unwrap()]
}

fn refused(why: &str) -> Vec<Packet> {
    told(packet::result(false, why, None))
}

/// Compares what was told with what the emulator said, and says whether it is the same.
fn is_same(told: Vec<String>, mut meant: Vec<&str>, asked: &str) -> bool {
    let mut told = told;
    told.sort_unstable();
    meant.sort_unstable();
    if told == meant {
        return true;
    }
    eprintln!("---- {}", readable(asked));
    for line in meant
        .iter()
        .filter(|&&line| !told.iter().any(|told| told == line))
    {
        eprintln!("  emulator: {}", readable(line));
    }
    for line in told.iter().filter(|line| !meant.contains(&line.as_str())) {
        eprintln!("  polaris : {}", readable(line));
    }
    false
}

#[test]
#[ignore = "refit.txt is made, and is still to be put into tests/golden by hand"]
fn furniture_is_changed_as_the_emulator_changes_it() {
    let Some(hotel) = Fixture::new() else { return };
    let path = std::env::var("POLARIS_REFIT_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/refit.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut workshop = Workshop::new(hotel);
    let is_old = std::env::var("POLARIS_TEST_DB_SCHEMA").is_ok_and(|schema| schema == "old");
    let mut expected: Vec<&str> = Vec::new();
    let (mut asked, mut line_before) = ("", "");
    let (mut count, mut wrong) = (0, 0);
    let mut seed = "0";
    for line in golden.lines().chain(["end"]) {
        let row: Vec<&str> = line.split('\t').collect();
        if matches!(row[0], "file" | "table" | "known") {
            expected.push(line);
            continue;
        }
        let told = std::mem::take(&mut workshop.told);
        if !is_same(told, std::mem::take(&mut expected), asked) {
            wrong += 1;
            assert!(wrong < 8, "enough is wrong");
        }
        // What is different after somebody asked is of that.
        asked = if line == "look" { line_before } else { line };
        line_before = line;
        count += 1;
        if !matches!(row[0], "end" | "seed") {
            expected.push(line);
        }
        match row[..] {
            ["seed", number] => seed = number,
            ["sql", statement] => {
                workshop.hotel.run(&format!("{};", text(statement)));
                workshop.told.push(line.to_owned());
            }
            ["house", number] => workshop.move_in(number, seed),
            ["put", name, what] => {
                workshop.put(name, what);
                workshop.told.push(line.to_owned());
            }
            ["settings", settings] => {
                workshop.set(settings);
                workshop.told.push(line.to_owned());
            }
            ["web", status, says] => {
                *workshop.website.lock().unwrap() = (status.parse().unwrap(), unhexed(&says[1..]));
                workshop.told.push(line.to_owned());
            }
            ["open"] => workshop.open(),
            ["look"] => {
                workshop.told.push(line.to_owned());
                workshop.look();
            }
            // The old structure has the sorts of furniture in an order of its own.
            ["ask", _, _, _, "10040", body, _] if is_old && body.contains("000474797065") => {
                workshop.told.push(line.to_owned());
            }
            ["ask", who, may, quick, header, body, _] => {
                let header = Header::new(header.parse().unwrap());
                let request = Request::read(header, &unhexed(body));
                let Ok(Some(Request::Window(Window::Refit(request)))) = request else {
                    panic!("nobody reads {}", readable(line))
                };
                let packets = if may == "1" {
                    workshop.answer(who.parse().unwrap(), quick == "1", request)
                } else {
                    refused("No permission")
                };
                let mut said: Vec<String> = packets
                    .iter()
                    .map(|packet| hex(&packet.frame()[4..]))
                    .collect();
                if said.is_empty() {
                    said.push("-".to_owned());
                }
                let front = line.rsplit_once('\t').unwrap().0;
                workshop.told.push(format!("{front}\t{}", said.join(",")));
                std::thread::sleep(Duration::from_millis(1));
            }
            ["end"] => {}
            _ => panic!("nothing is known of {line}"),
        }
    }
    let _ = std::fs::remove_dir_all(&workshop.folder);
    assert!(count > 100, "there are {count}");
    assert_eq!(wrong, 0, "so many of {count} were different");
}
