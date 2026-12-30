//! The shop as it is changed by many people, one after the other, held to what the emulator told them, what it
//! left in the same database, and what its own shop was afterwards.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::io::Read as _;

use base64::Engine as _;
use octane_protocol::Header;
use octane_server::furniture::Catalogue;
use octane_server::house::{House, Settings};
use octane_server::session::{Request, Window};
use octane_server::shop::{Offer, Shop, ShopCare, StoredOffer, Wing};
use octane_server::store::Store as _;
use octane_server::studio::{
    Actor, Answer, Restock, Wish, considered, packet, records::StudioRecords as _,
};
use sha2::Digest as _;

use super::Fixture;

const TABLES: [&str; 8] = [
    "SELECT id, parent_id, caption_save, caption, page_layout, icon_color, icon_image, min_rank, \
     order_num, visible, enabled, club_only, catalog_mode, vip_only, page_headline, page_teaser, \
     page_special, page_text1, page_text2, page_text_details, page_text_teaser, room_id, includes \
     FROM catalog_pages ORDER BY id",
    "SELECT id, parent_id, caption, page_layout, icon_color, icon_image, order_num, visible, \
     enabled, page_headline, page_teaser, page_special, page_text1, page_text2, page_text_details, \
     page_text_teaser FROM catalog_pages_bc ORDER BY id",
    "SELECT id, item_ids, page_id, catalog_name, cost_credits, cost_points, points_type, amount, \
     limited_stack, limited_sells, order_number, offer_id, song_id, extradata, have_offer, club_only \
     FROM catalog_items ORDER BY id",
    "SELECT id, item_ids, page_id, catalog_name, order_number, extradata FROM catalog_items_bc ORDER \
     BY id",
    "SELECT id, revision, actor_id, operation_id, request_fingerprint, summary, source, changes_json \
     FROM catalog_manager_history ORDER BY id",
    "SELECT singleton_id, revision FROM catalog_manager_state",
    "SELECT CONCAT(entity_type, catalog_type), next_id FROM catalog_id_sequences ORDER BY 1",
    "SELECT CONCAT(catalog_item_id, '-', number), user_id FROM catalog_items_limited \
     ORDER BY catalog_item_id, number",
];

fn unhexed(digits: &str) -> Vec<u8> {
    let bytes = (0..digits.len()).step_by(2);
    let bytes = bytes.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    bytes.collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

/// A long text is known by its mark.
fn brief(text: &str) -> String {
    if text.encode_utf16().count() < 400 || std::env::var("LONG").is_ok() {
        return format!(".{}", hex(text.as_bytes()));
    }
    format!("#{}", hex(&sha2::Sha256::digest(text)[..12]))
}

fn readable(text: &str) -> String {
    let digits = |sign: char| sign.is_ascii_hexdigit();
    let parts = text.split(['\t', '|', '.']);
    let shown = parts.map(|part| {
        if part.len() > 3 && part.len().is_multiple_of(2) && part.chars().all(digits) {
            String::from_utf8_lossy(&unhexed(part)).into_owned()
        } else {
            part.to_owned()
        }
    });
    shown.collect::<Vec<_>>().join(" ¦ ")
}

fn unpacked(pieces: &str) -> String {
    let mut text = String::new();
    if !pieces.is_empty() {
        let bytes = base64::engine::general_purpose::STANDARD.decode(pieces);
        let bytes = bytes.unwrap();
        let mut from = flate2::read::GzDecoder::new(&bytes[..]);
        from.read_to_string(&mut text).unwrap();
    }
    text
}

/// A packet without its length, with what is packed in it unpacked, as that is packed differently.
fn shown(frame: &[u8]) -> String {
    let frame = &frame[4..];
    for mark in ["GZIP_BASE64_JSON", "GZIP_BASE64_UTF8"] {
        let at = frame.windows(16).position(|part| part == mark.as_bytes());
        let Some(at) = at else {
            continue;
        };
        let mut body = octane_protocol::PacketReader::new(&frame[at + 16..]);
        let count = body.read_i32().unwrap();
        let pieces: String = (0..count).map(|_| body.read_string().unwrap()).collect();
        let inside = brief(&unpacked(&pieces));
        let is_any = count.min(1);
        let rest = hex(body.peek_rest());
        return format!("{}|{is_any}{inside}|{rest}", hex(&frame[..at]));
    }
    let mut frame = frame.to_vec();
    if let Some(at) = frame.windows(7).position(|part| part == b"legacy-") {
        let from = at + 7;
        let to = frame[from..].iter().position(|&sign| sign == b'-').unwrap();
        frame[from + to + 1..from + to + 37].fill(b'?');
    }
    hex(&frame)
}

struct Hall {
    hotel: Fixture,
    catalogue: Catalogue,
    care: ShopCare,
    shop: Shop,
    known: HashMap<(&'static str, usize), BTreeMap<String, String>>,
    told: Vec<String>,
}

impl Hall {
    fn new(hotel: Fixture) -> Self {
        Self {
            hotel,
            catalogue: Catalogue::default(),
            care: ShopCare::default(),
            shop: Shop::default(),
            known: HashMap::new(),
            told: Vec::new(),
        }
    }

    fn reload(&mut self) {
        let store = &self.hotel.store;
        self.catalogue = store.catalogue().unwrap().into_iter().collect();
        self.care = House::new(&Settings::new(store.settings().unwrap())).shop;
        let mut assortment = store.assortment().unwrap();
        // The emulator does not sell what has no end but says that some were sold. Here it is sold, on purpose.
        let is_left_out = |offer: &StoredOffer| offer.edition == 0 && offer.sold > 0;
        assortment.offers.retain(|offer| !is_left_out(offer));
        self.shop = Shop::new(assortment, &self.catalogue, &self.care);
        self.told.push("reload".to_owned());
    }

    fn tell(&mut self, what: &'static str, at: usize, now: BTreeMap<String, String>) {
        let was = self.known.entry((what, at)).or_default();
        let keys: BTreeSet<&String> = was.keys().chain(now.keys()).collect();
        for key in keys {
            if was.get(key) != now.get(key) {
                let is = now
                    .get(key)
                    .map_or_else(|| "-".to_owned(), |now| brief(now));
                self.told
                    .push(format!("{what}\t{at}\t.{}\t{is}", hex(key.as_bytes())));
            }
        }
        *was = now;
    }

    fn look(&mut self) {
        for (at, table) in TABLES.iter().enumerate() {
            let rows = self.hotel.rows(table).into_iter();
            let now = rows.map(|row| (row[0].clone(), row.join("|"))).collect();
            self.tell("table", at, now);
        }
    }

    fn walk(&mut self) {
        let mut left = BTreeMap::new();
        for (side, wing) in [Wing::Normal, Wing::Builders].into_iter().enumerate() {
            let (mut pages, mut offers) = (BTreeMap::new(), BTreeMap::new());
            for id in 1..700 {
                if let Some(page) = self.shop.page(wing, id) {
                    let mut sold = page.offers.clone();
                    sold.sort_unstable();
                    for &offer in &sold {
                        let offer = self.shop.offer(wing, offer).unwrap();
                        offers.insert(offer.record.id.to_string(), described(offer));
                    }
                    let (sees, opens) = (page.record.is_visible, page.record.is_enabled);
                    let text = format!("{sees}|{opens}|{sold:?}|{:?}", page.finds);
                    pages.insert(id.to_string(), text);
                }
            }
            for id in 1..700 {
                if wing == Wing::Normal
                    && offers.contains_key(&id.to_string())
                    && self.shop.has_edition(id)
                {
                    left.insert(id.to_string(), self.shop.left_of(id).to_string());
                }
            }
            self.tell("shelf", side * 2, pages);
            self.tell("shelf", side * 2 + 1, offers);
        }
        self.tell("shelf", 4, left);
    }

    fn ask(&mut self, who: &str, may: &str, header: u16, body: &[u8]) -> String {
        let (answer, restock) = self.answer(who, may, header, body);
        for change in restock {
            self.shop.reshelve(change, &self.catalogue, &self.care);
        }
        let packet = answer.and_then(|answer| packet::answer(&answer).unwrap());
        packet.map_or_else(|| "-".to_owned(), |packet| shown(packet.frame()))
    }

    fn answer(
        &self,
        who: &str,
        may: &str,
        header: u16,
        body: &[u8],
    ) -> (Option<Answer>, Vec<Restock>) {
        let request = Request::read(Header::new(header), body);
        let Ok(Some(Request::Window(Window::Studio(request)))) = request else {
            panic!("nobody reads {header}")
        };
        if may == "0" {
            return (Some(Wish::forbidden()), Vec::new());
        }
        let is_article = |id| self.catalogue.article(id).is_some();
        let job = match request.0.and_then(|wish| considered(wish, is_article)) {
            None => return (None, Vec::new()),
            Some(Err(answer)) => return (Some(answer), Vec::new()),
            Some(Ok(job)) => job,
        };
        let actor = Actor {
            id: who.parse().unwrap(),
            name: if who == "31" { "Ann" } else { "Bob \"é\"" }.to_owned(),
        };
        let done = self.hotel.store.see_to_shop(&actor, &job);
        done.map_or_else(
            |error| panic!("{error}"),
            |done| (Some(done.answer), done.restock),
        )
    }
}

fn described(offer: &Offer) -> String {
    let record = &offer.record;
    let mut parts: Vec<String> = offer
        .articles
        .iter()
        .map(|&article| format!("{article}:{}", offer.amount_of(article)))
        .collect();
    parts.sort_unstable();
    if parts.is_empty() {
        parts.push(String::new());
    }
    [
        record.page.to_string(),
        record.name.clone(),
        record.credits.to_string(),
        record.points.to_string(),
        record.currency.to_string(),
        record.amount.to_string(),
        record.edition.to_string(),
        record.details.clone(),
        record.is_for_the_club.to_string(),
        record.is_cheaper_by_the_dozen.to_string(),
        record.finds.to_string(),
        record.position.to_string(),
        format!("[{}]", parts.join(", ")),
    ]
    .join("|")
}

#[test]
fn the_shop_is_changed_as_the_emulator_changes_it() {
    let Some(hotel) = Fixture::new() else { return };
    let path = std::env::var("OCTANE_STUDIO_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/studio.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut hall = Hall::new(hotel);
    let mut expected: Vec<&str> = Vec::new();
    let mut asked = String::new();
    let (mut count, mut wrong) = (0, 0);
    let compare = |hall: &mut Hall, expected: &mut Vec<&str>, asked: &str, wrong: &mut i32| {
        let (mut told, mut meant) = (std::mem::take(&mut hall.told), std::mem::take(expected));
        told.sort_unstable();
        meant.sort_unstable();
        if told != meant {
            *wrong += 1;
            eprintln!("---- {}", readable(asked));
            for line in meant
                .iter()
                .filter(|&&line| !told.iter().any(|told| told == line))
            {
                eprintln!("  emulator: {}", readable(line));
            }
            for line in told.iter().filter(|line| !meant.contains(&line.as_str())) {
                eprintln!("  octane : {}", readable(line));
            }
            assert!(*wrong < 12, "enough is wrong");
        }
    };
    for line in golden.lines() {
        let row: Vec<&str> = line.split('\t').collect();
        if matches!(row[0], "table" | "shelf") {
            expected.push(line);
            continue;
        }
        compare(&mut hall, &mut expected, &asked, &mut wrong);
        line.clone_into(&mut asked);
        count += 1;
        expected.push(line);
        match row[..] {
            ["sql", statement] => {
                let statement = String::from_utf8(unhexed(&statement[1..])).unwrap();
                hall.hotel.run(&statement);
                hall.told.push(line.to_owned());
                if hall.known.len() > 8 {
                    hall.look();
                }
            }
            ["reload"] => {
                hall.reload();
                hall.look();
                hall.walk();
            }
            ["ask", who, may, header, body, _] => {
                let answer = hall.ask(who, may, header.parse().unwrap(), &unhexed(body));
                hall.told
                    .push(format!("ask\t{who}\t{may}\t{header}\t{body}\t{answer}"));
                hall.look();
                hall.walk();
            }
            _ => panic!("nothing is known of {line}"),
        }
    }
    compare(&mut hall, &mut expected, &asked, &mut wrong);
    assert!(count > 100, "there are {count}");
    assert_eq!(wrong, 0, "so many of {count} were different");
}
