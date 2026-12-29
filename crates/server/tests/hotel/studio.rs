//! Changing the shop while people are in it.

use polaris_protocol::{PacketReader, PacketWriter};
use polaris_server::sample;
use polaris_server::shop::{Assortment, StoredPage};
use polaris_server::studio::{PageDraft, PageRecord, Side};

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World};

const PAGE: u16 = 804;
const TOLD: u16 = 10059;
const WHAT_PAGE: u16 = 10063;
const SESSION: u16 = 10067;
const HISTORY: u16 = 10071;
const UNDONE: u16 = 10072;

const PERMISSION: &str = "acc_catalogfurni";

/// Two pages, and a chair that is not sold yet. User 1 may change the shop.
fn shop(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = vec![sample::article(1)];
    let page = |id: i32| StoredPage {
        id,
        parent: -1,
        name: format!("page {id}"),
        layout: "default_3x3".to_owned(),
        min_rank: 1,
        is_visible: true,
        is_enabled: true,
        ..StoredPage::default()
    };
    tables.assortment = Assortment {
        pages: vec![page(1), page(2)],
        ..Assortment::default()
    };
    let studio = &mut tables.studio;
    studio.revision = 4;
    studio.references.articles = [1].into();
    studio.references.currencies = [0, 5].into();
    for id in [1, 2] {
        let draft = PageDraft {
            parent: -1,
            name: Some(format!("page {id}")),
            caption: Some(format!("Page {id}")),
            layout: Some("default_3x3".to_owned()),
            min_rank: 1,
            is_visible: true,
            is_enabled: true,
            mode: Some("NORMAL".to_owned()),
            ..PageDraft::default()
        };
        let record = PageRecord {
            side: Side::Normal,
            id,
            draft,
        };
        studio.pages.insert((Side::Normal, id), record);
    }
    with(tables, 1, |account| grant(account, PERMISSION));
}

/// What everything that changes the shop comes with.
fn envelope(body: &mut PacketWriter, revision: i32, operation: &str) {
    body.write_i32(1);
    body.write_i32(revision);
    for text in ["", "Trying it", operation] {
        body.write_string(text).unwrap();
    }
}

async fn sell(client: &mut Client, contents: &str, revision: i32, operation: &str) {
    client
        .say(10054, |body| {
            body.write_i32(2);
            body.write_string(contents).unwrap();
            body.write_string("A chair").unwrap();
            for number in [3, 0, 0, 1, 0] {
                body.write_i32(number);
            }
            body.write_string("").unwrap();
            body.write_bool(true);
            for number in [77, 0, 1, 0] {
                body.write_i32(number);
            }
            body.write_string("NORMAL").unwrap();
            envelope(body, revision, operation);
        })
        .await;
}

/// How it went, in words.
async fn told_of(client: &mut Client) -> (bool, String) {
    let told = client.until(TOLD).await;
    let mut body = PacketReader::new(&told);
    let is_done = body.read_bool().unwrap();
    (is_done, body.read_string().unwrap().into_owned())
}

async fn open(client: &mut Client, page: i32) {
    client
        .say(412, |body| {
            body.write_i32(page);
            body.write_i32(-1);
            body.write_string("NORMAL").unwrap();
        })
        .await;
}

/// Whether what somebody is told has a text in it.
fn says(told: &[u8], text: &str) -> bool {
    told.windows(text.len()).any(|part| part == text.as_bytes())
}

#[tokio::test]
async fn what_is_put_in_the_shop_is_for_sale_at_once() {
    let world = World::with(shop).await;
    let (mut one, mut two) = (world.log_in(1).await, world.log_in(2).await);
    open(&mut two, 2).await;
    assert!(!says(&two.until(PAGE).await, "A chair"));

    sell(&mut one, "1:2", 4, "first").await;
    let expected = "Offer created live: 1 at revision 5".to_owned();
    assert_eq!(told_of(&mut one).await, (true, expected.clone()));

    open(&mut two, 2).await;
    assert!(says(&two.until(PAGE).await, "A chair"));

    // Said again under the same name, it is not done again.
    sell(&mut one, "1:2", 4, "first").await;
    assert_eq!(told_of(&mut one).await, (true, expected));
    assert_eq!(world.store.tables.lock().unwrap().studio.offers.len(), 1);

    // And it can be taken back.
    one.say(10072, |body| {
        body.write_string("").unwrap();
        for number in [1, 5, 1] {
            body.write_i32(number);
        }
    })
    .await;
    assert!(says(&one.until(UNDONE).await, "Change undone"));
    open(&mut two, 2).await;
    assert!(!says(&two.until(PAGE).await, "A chair"));

    one.say(10071, |body| {
        for number in [1, 0, 10] {
            body.write_i32(number);
        }
    })
    .await;
    let history = one.until(HISTORY).await;
    assert!(says(&history, "Undo operation #1"));
    assert!(says(&history, "Trying it"));
}

#[tokio::test]
async fn whoever_was_second_is_told_so() {
    let world = World::with(shop).await;
    let mut one = world.log_in(1).await;
    sell(&mut one, "1", 3, "").await;
    let why = "Catalog draft 1 is no longer at revision 3".to_owned();
    assert_eq!(told_of(&mut one).await, (false, why));
    sell(&mut one, "9", 4, "").await;
    let why = "Base item not found: 9".to_owned();
    assert_eq!(told_of(&mut one).await, (false, why));
    let tables = world.store.tables.lock().unwrap();
    assert_eq!((tables.studio.asked, tables.studio.revision), (1, 4));
}

#[tokio::test]
async fn a_page_that_is_shut_opens_for_nobody() {
    let world = World::with(shop).await;
    let (mut one, mut two) = (world.log_in(1).await, world.log_in(2).await);
    one.say(10064, |body| {
        body.write_i32(2);
        body.write_bool(false);
        body.write_string("NORMAL").unwrap();
        envelope(body, 4, "");
    })
    .await;
    let done = "Page enabled state saved live at revision 5".to_owned();
    assert_eq!(told_of(&mut one).await, (true, done));
    open(&mut two, 2).await;
    open(&mut two, 1).await;
    let told = two.until(PAGE).await;
    assert_eq!(PacketReader::new(&told).read_i32(), Ok(1));
}

#[tokio::test]
async fn nobody_else_may_look_behind_the_counter() {
    let world = World::with(shop).await;
    let (mut one, mut two) = (world.log_in(1).await, world.log_in(2).await);
    two.say(10067, |_| {}).await;
    let why = (false, "No permission".to_owned());
    assert_eq!(told_of(&mut two).await, why);
    assert_eq!(world.store.tables.lock().unwrap().studio.asked, 0);

    one.say(10067, |_| {}).await;
    assert!(says(&one.until(SESSION).await, "GZIP_BASE64_JSON"));
    one.say(10063, |body| {
        body.write_i32(2);
        body.write_string("NORMAL").unwrap();
    })
    .await;
    assert!(says(&one.until(WHAT_PAGE).await, "Page 2"));
}
