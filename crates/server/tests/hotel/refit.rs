//! Changing furniture from within the hotel, over connections.

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::sample;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World};

const RESULT: u16 = 10044;
const RENAMED: u16 = 10047;
const EDIT: u16 = 10046;

const FILE: &str = r#"{"roomitemtypes":{"furnitype":[
{"id":1001,"classname":"box-1","name":"First box","description":"It is square."},
{"id":1002,"classname":"box-2","name":"Second box","description":""}
]},"wallitemtypes":{"furnitype":[]}}"#;

/// A folder of a test, with the client's file in it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("polaris-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("FurnitureData.json"), FILE).unwrap();
        Self(folder)
    }

    fn file(&self) -> PathBuf {
        self.0.join("FurnitureData.json")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn staff(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = (1..=3).map(sample::article).collect();
    with(tables, 1, |account| {
        grant(account, "acc_catalogfurni");
    });
}

async fn hotel(file: &Path) -> World {
    let mut house = World::house();
    house.gamedata.path = file.to_str().unwrap().to_owned();
    house.gamedata.settles_in = Duration::from_millis(50);
    house.gamedata.quiet = Duration::ZERO;
    World::open(house, staff).await
}

async fn ask(client: &mut Client, header: u16, piece: i32) {
    client.say(header, |body| body.write_i32(piece)).await;
}

async fn edit(client: &mut Client, piece: i32, draft: &str) {
    let write = |body: &mut polaris_protocol::PacketWriter| {
        body.write_i32(piece);
        body.write_string(draft).unwrap();
    };
    client.say(EDIT, write).await;
}

/// Whether it was done, what is said of it, and with which piece.
async fn result(client: &mut Client) -> (bool, String, i32) {
    let told = client.until(RESULT).await;
    let mut body = PacketReader::new(&told);
    let (is_done, said) = (body.read_bool().unwrap(), body.read_string().unwrap());
    (is_done, said.into_owned(), body.read_i32().unwrap())
}

async fn renamed(client: &mut Client) -> (String, String) {
    let told = client.until(RENAMED).await;
    let mut body = PacketReader::new(&told);
    let (sort, count) = (body.read_i32().unwrap(), body.read_i32().unwrap());
    assert_eq!((sort, count), (0, 1), "one piece is called otherwise");
    assert_eq!(body.read_string().unwrap(), "S");
    body.read_i32().unwrap();
    let mut text = || body.read_string().unwrap().into_owned();
    (text(), text())
}

#[tokio::test]
async fn nobody_changes_furniture_who_may_not() {
    let folder = Folder::new("refit-not");
    let world = hotel(&folder.file()).await;
    let mut client = world.log_in(2).await;
    for header in [10041, 10042, 10045, 10048, 10049] {
        ask(&mut client, header, 1).await;
        assert_eq!(result(&mut client).await.1, "No permission");
    }
    edit(&mut client, 1, r#"{"name":"Mine"}"#).await;
    assert_eq!(result(&mut client).await.1, "No permission");
    assert_eq!(std::fs::read_to_string(folder.file()).unwrap(), FILE);
}

#[tokio::test]
async fn everybody_hears_what_a_piece_is_called_now() {
    let folder = Folder::new("refit-name");
    let world = hotel(&folder.file()).await;
    let mut guest = world.log_in(2).await;
    let mut staff = world.log_in(1).await;
    edit(&mut staff, 1, r#"{"name":"Red box"}"#).await;
    let new = ("box-1".to_owned(), "Red box".to_owned());
    assert_eq!(renamed(&mut guest).await, new);
    assert_eq!(renamed(&mut staff).await, new);
    let done = (true, "Furnidata updated".to_owned(), 1);
    assert_eq!(result(&mut staff).await, done);
    let file = std::fs::read_to_string(folder.file()).unwrap();
    assert_eq!(file, FILE.replace("First box", "Red box"));

    // Not again at once.
    edit(&mut staff, 1, r#"{"name":"Blue box"}"#).await;
    assert_eq!(result(&mut staff).await.1, "Too many requests");

    // But it can be taken back.
    ask(&mut staff, 10048, 1).await;
    assert_eq!(renamed(&mut guest).await.1, "First box");
    assert_eq!(
        result(&mut staff).await,
        (true, "Furnidata reverted".to_owned(), 1)
    );
    assert_eq!(std::fs::read_to_string(folder.file()).unwrap(), FILE);
    let tables = world.store.tables.lock().unwrap();
    let actions: Vec<_> = tables
        .refits
        .iter()
        .map(|note| (note.user, note.action))
        .collect();
    assert_eq!(actions, [(1, "edit"), (1, "revert")]);
}

#[tokio::test]
async fn what_somebody_else_does_with_the_file_is_noticed() {
    let folder = Folder::new("refit-watch");
    let world = hotel(&folder.file()).await;
    let mut guest = world.log_in(2).await;
    std::fs::write(folder.file(), FILE.replace("Second", "Another")).unwrap();
    let new = ("box-2".to_owned(), "Another box".to_owned());
    assert_eq!(renamed(&mut guest).await, new);
}

#[tokio::test]
async fn a_piece_is_found_by_what_clients_call_it() {
    let folder = Folder::new("refit-find");
    let world = hotel(&folder.file()).await;
    let mut staff = world.log_in(1).await;
    let write = |body: &mut polaris_protocol::PacketWriter| {
        body.write_string("second").unwrap();
        body.write_string("").unwrap();
        body.write_i32(1);
        body.write_string("").unwrap();
        body.write_string("").unwrap();
    };
    staff.say(10040, write).await;
    let told = staff.until(10040).await;
    let mut body = PacketReader::new(&told);
    assert_eq!((body.read_i32().unwrap(), body.read_i32().unwrap()), (1, 2));

    // And everything about it is told, with its piece of the file.
    ask(&mut staff, 10042, 1002).await;
    let told = staff.until(10041).await;
    let told = String::from_utf8_lossy(&told).into_owned();
    assert!(told.contains(r#""name":"Second box""#), "{told}");
    ask(&mut staff, 10041, 9).await;
    assert_eq!(
        result(&mut staff).await,
        (false, "Item not found: 9".to_owned(), -1)
    );
}

#[tokio::test]
async fn the_hotel_goes_by_what_the_database_says_from_then_on() {
    let folder = Folder::new("refit-base");
    let world = World::open(
        {
            let mut house = World::house();
            house.gamedata.path = folder.file().to_str().unwrap().to_owned();
            house
        },
        |tables| {
            staff(tables);
            tables.furniture.insert(5, sample::stored(5, 1));
        },
    )
    .await;
    let mut staff = world.log_in(1).await;
    let write = |body: &mut polaris_protocol::PacketWriter| {
        body.write_i32(3);
        body.write_string(r#"{"width":2}"#).unwrap();
    };
    staff.say(10044, write).await;
    assert_eq!(
        result(&mut staff).await,
        (true, "Item updated".to_owned(), 3)
    );
    ask(&mut staff, 10045, 3).await;
    assert_eq!(
        result(&mut staff).await,
        (true, "Item deleted".to_owned(), -1)
    );
    // The hotel does not know it any more, so there is no telling where it would go in the file.
    edit(&mut staff, 3, r#"{"name":"Gone"}"#).await;
    assert_eq!(result(&mut staff).await.1, "Item not found");
    let article = world.store.tables.lock().unwrap().furniture[&5].article;
    ask(&mut staff, 10045, article).await;
    let why = "Cannot delete: 1 instances exist in the game";
    assert_eq!(result(&mut staff).await.1, why);
}

#[tokio::test]
async fn names_come_from_the_real_hotel() {
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/x", door.local_addr().unwrap());
    let folder = Folder::new("refit-import");
    let mut house = World::house();
    house.gamedata.path = folder.file().to_str().unwrap().to_owned();
    house.gamedata.import = address;
    let world = World::open(house, staff).await;
    std::thread::spawn(move || {
        let (mut guest, _) = door.accept().unwrap();
        assert!(guest.read(&mut [0; 2048]).unwrap() > 0);
        let length = FILE.len();
        let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n{FILE}");
        guest.write_all(head.as_bytes()).unwrap();
    });
    let mut staff = world.log_in(1).await;
    for (piece, name, is_found) in [(1, "First box", true), (3, "", false)] {
        // It is fetched once for both.
        ask(&mut staff, 10049, piece).await;
        let told = staff.until(10049).await;
        let mut body = PacketReader::new(&told);
        assert_eq!(body.read_bool().unwrap(), is_found);
        assert_eq!(body.read_string().unwrap(), name);
    }
}
