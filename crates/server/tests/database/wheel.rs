//! The wheel of fortune, beside what the emulator's own classes left in the same database.

use std::fmt::Write as _;

use polaris_game::furniture::ItemId;
use polaris_protocol::{Header, Packet, PacketWriter};
use polaris_server::badge;
use polaris_server::furniture::Catalogue;
use polaris_server::furniture::packet::{BADGE, items_are_new, out_of_date, things_are_new};
use polaris_server::purse::{Booking, Currency, MoneyCare, Purse, packet as money};
use polaris_server::session::{Request, WheelRequest};
use polaris_server::shop::{Receipt, notice};
use polaris_server::store::Store as _;
use polaris_server::wheel::{
    Balance, GIVER, Gift, Slice, Spin, Wheel, WheelCare, Winner, day, packet,
};

use super::Fixture;

/// What is looked at after each step, in the order of the recording.
const ROWS: [&str; 9] = [
    "SELECT CONCAT_WS('|', user_id, free_spins, extra_spins, last_reset) AS r FROM wheel_user_state ORDER BY user_id",
    "SELECT CONCAT_WS('|', id, credits) AS r FROM users WHERE id IN (31, 32, 33) ORDER BY id",
    "SELECT CONCAT_WS('|', user_id, type, amount) AS r FROM users_currency WHERE user_id IN (31, 32, 33) ORDER BY user_id, type",
    "SELECT CONCAT_WS('|', LEFT(operation_id, CHAR_LENGTH(operation_id) - 36), user_id, actor_id, operation, reason, currency_type, amount, balance_before, balance_after, COALESCE(item_id, '-'), context) AS r FROM logs_economy ORDER BY id DESC LIMIT 3",
    "SELECT CONCAT_WS('|', id, user_id, slot_id, badge_code) AS r FROM users_badges ORDER BY id DESC LIMIT 3",
    "SELECT CONCAT_WS('|', id, user_id, item_id, extra_data, limited_data) AS r FROM items ORDER BY id DESC LIMIT 4",
    "SELECT CONCAT_WS('|', id, user_id, username, look, prize_label, won_at) AS r FROM wheel_recent_wins ORDER BY id DESC LIMIT 2",
    "SELECT CONCAT_WS('|', COUNT(*), MIN(id)) AS r FROM wheel_recent_wins",
    "SELECT CONCAT_WS('|', id, type, value, amount, points_type, weight, label, enabled, sort_order) AS r FROM wheel_prizes ORDER BY id",
];

fn text(written: &str) -> String {
    let digits = written.strip_prefix('.').unwrap();
    let bytes = (0..digits.len()).step_by(2);
    let bytes = bytes.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

fn hex(packet: &Packet) -> String {
    packet.frame().iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

/// A packet about several new pieces, with those in order: the emulator says them by chance.
fn in_order(told: &str) -> String {
    let Some(ids) = told.get(8..).and_then(|rest| rest.strip_prefix("0837")) else {
        return told.to_owned();
    };
    let (head, ids) = ids.split_at(24);
    let mut ids: Vec<&str> = (0..ids.len())
        .step_by(8)
        .map(|at| &ids[at..at + 8])
        .collect();
    ids.sort_unstable();
    format!("{}0837{head}{}", &told[..8], ids.concat())
}

/// All rows of this in one text, in the order they are looked up in.
fn in_one(rows: &str) -> String {
    let Some((rows, order)) = rows.split_once(" ORDER BY ") else {
        return rows.to_owned();
    };
    let (order, most) = order.split_once(" LIMIT ").unwrap_or((order, "1000"));
    let rows = rows.replace(
        " AS r ",
        &format!(" AS r, ROW_NUMBER() OVER (ORDER BY {order}) AS n "),
    );
    format!(
        "SELECT COALESCE(GROUP_CONCAT(r ORDER BY n SEPARATOR ';'), '') FROM ({rows}) AS a WHERE n <= {most}"
    )
}

struct Person {
    id: i32,
    name: String,
    figure: String,
    is_locked: bool,
}

/// The hotel, as far as the wheel is concerned.
struct Stage {
    hotel: Fixture,
    care: WheelCare,
    people: Vec<Person>,
    wheel: Option<Wheel>,
    catalogue: Catalogue,
    seen: [String; ROWS.len()],
}

impl Stage {
    fn purse(&self, user: i32) -> Purse {
        let rows = format!(
            "SELECT CONCAT('-1=', credits, (SELECT COALESCE(GROUP_CONCAT(' ', type, '=', amount SEPARATOR ''), '') \
             FROM users_currency WHERE user_id = {user})) FROM users WHERE id = {user}"
        );
        let much = self.hotel.ask(&rows);
        Purse::new(much.split(' ').map(|one| {
            let (number, amount) = one.split_once('=').unwrap();
            (
                Currency::new(number.parse().unwrap()),
                amount.parse().unwrap(),
            )
        }))
    }

    fn told(&self, balance: Balance) -> Packet {
        let slices = &self.wheel.as_ref().unwrap().slices;
        packet::wheel(balance, &self.care, slices, &self.catalogue).unwrap()
    }

    fn winners(&self) -> Packet {
        packet::winners(self.wheel.as_ref().unwrap().winners.iter()).unwrap()
    }

    fn balance(&self, user: i32, now: i64) -> Balance {
        let free = self.care.free;
        self.hotel
            .store
            .wheel_balance(user, day(now), free)
            .unwrap()
    }

    /// What somebody is told who has got this, as the hotel tells them.
    fn handed(&self, user: i32, receipt: Receipt) -> Vec<Packet> {
        let mut told = Vec::new();
        for (currency, amount, _) in receipt.paid {
            let purse = self.purse(user);
            told.push(if currency == Currency::CREDITS {
                money::credits(&purse).unwrap()
            } else if currency == Currency::DUCKETS {
                let care = MoneyCare {
                    shown: ["0", "5", "101"].map(str::to_owned).into(),
                    ..MoneyCare::default()
                };
                money::all(&purse, &care).unwrap().unwrap()
            } else {
                money::changed(&purse, currency, amount).unwrap()
            });
        }
        let items = receipt.furniture.iter().map(|item| ItemId::new(item.id));
        if items.len() > 0 {
            told.push(items_are_new(items).unwrap());
            told.push(out_of_date().unwrap());
        }
        for badge in &receipt.badges {
            told.push(badge::packet::from(badge, GIVER).unwrap());
            told.push(things_are_new(&[(BADGE, vec![badge.id])]).unwrap());
            told.push(notice::badge_notice(&badge.code, "").unwrap());
        }
        told
    }

    /// Somebody spins, and it stops where it did in the emulator.
    fn spin(&mut self, user: i32, now: i64, right: &str) -> Vec<Packet> {
        let wheel = self.wheel.as_mut().unwrap();
        let stop = right.find("0000000624ba").map(|at| {
            let number = &right[at + 12..at + 20];
            i32::from_str_radix(number, 16).unwrap()
        });
        let can_turn = wheel.turn(|_| 0).cloned();
        let Some(slice) = can_turn else {
            assert_eq!(stop, None);
            return vec![self.told(self.balance(user, now))];
        };
        let find = |id| wheel.slices.iter().find(|slice| slice.id == id).cloned();
        let slice: Slice = stop.map_or(slice, |id| find(id).unwrap());
        let spin = Spin {
            user,
            day: day(now),
            free: self.care.free,
            gift: slice.gift(user, &self.catalogue),
            now,
        };
        let (balance, receipt) = self.hotel.store.spin_wheel(&spin).unwrap();
        let Some(receipt) = receipt else {
            return vec![self.told(balance)];
        };
        let person = self.people.iter().find(|person| person.id == user).unwrap();
        let winner = Winner {
            name: person.name.clone(),
            figure: person.figure.clone(),
            label: slice.label.clone(),
        };
        self.hotel.store.note_winner(user, &winner, now).unwrap();
        wheel.won(winner);
        let mut told = self.handed(user, receipt);
        told.push(packet::stopped(slice.id).unwrap());
        told.push(self.told(balance));
        told.push(self.winners());
        told
    }

    fn buy(&self, user: i32, now: i64) -> (bool, Vec<Packet>) {
        let (costs, currency) = (self.care.costs, self.care.currency);
        let is_rich = costs > 0 && self.purse(user).amount(currency) >= costs;
        let person = self.people.iter().find(|person| person.id == user).unwrap();
        if !is_rich || person.is_locked {
            let balance = self.balance(user, now);
            let hears = is_rich && balance.extra < 10_000;
            return (hears, vec![self.told(balance)]);
        }
        let reason = if currency == Currency::CREDITS {
            "economy.api.credits"
        } else {
            "economy.api.currency"
        };
        let booking = Booking::grant(user, currency, -costs, reason);
        let bought = self
            .hotel
            .store
            .buy_spin(&booking, day(now), self.care.free);
        let (balance, paid) = bought.unwrap();
        let mut told = Vec::new();
        if paid.is_some() {
            let purse = self.purse(user);
            told.push(if currency == Currency::CREDITS {
                money::credits(&purse).unwrap()
            } else {
                money::changed(&purse, currency, -costs).unwrap()
            });
        }
        told.push(self.told(balance));
        (false, told)
    }

    fn done(&mut self, line: &[&str]) -> String {
        let [what, user, now, body, right] = line else {
            panic!("{line:?}")
        };
        if self.wheel.is_none() {
            self.wheel = Some(self.hotel.store.wheel().unwrap());
            let articles = self.hotel.store.catalogue().unwrap();
            self.catalogue = articles.into_iter().collect();
        }
        let (user, now) = (user.parse().unwrap(), now.parse().unwrap());
        let mut hears_of_lock = false;
        let told = match (*what, request(what, body)) {
            ("open", WheelRequest::Open) => {
                vec![self.told(self.balance(user, now)), self.winners()]
            }
            ("spin", WheelRequest::Spin) => self.spin(user, now, right),
            ("buy", WheelRequest::Buy) => {
                let (hears, told) = self.buy(user, now);
                hears_of_lock = hears;
                told
            }
            ("slices", WheelRequest::Slices) => {
                vec![packet::slices(&self.wheel.as_ref().unwrap().slices).unwrap()]
            }
            ("put", WheelRequest::Put(None)) => Vec::new(),
            ("put", WheelRequest::Put(Some(slices))) => {
                let slices = self.hotel.store.put_slices(&slices).unwrap();
                let list = packet::slices(&slices).unwrap();
                self.wheel.as_mut().unwrap().slices = slices;
                vec![list, self.told(self.balance(user, now))]
            }
            other => panic!("{other:?}"),
        };
        let lock = hears_of_lock.then(|| "alert".to_owned());
        let told: Vec<String> = lock.into_iter().chain(told.iter().map(hex)).collect();
        if told.is_empty() {
            "-".to_owned()
        } else {
            told.join(",")
        }
    }

    /// Whether everything in the database is as it is in the emulator's by now.
    fn compare(&self, after: &str) {
        let rows: Vec<String> = ROWS
            .iter()
            .map(|rows| format!("({})", in_one(rows)))
            .collect();
        let all = self
            .hotel
            .ask(&format!("SELECT CONCAT_WS('\t', {})", rows.join(", ")));
        for (rows, right) in all.split('\t').zip(&self.seen) {
            assert_eq!(rows, right, "{after}");
        }
    }
}

fn request(what: &str, parts: &str) -> WheelRequest {
    let header = match what {
        "open" => 9301,
        "spin" => 9302,
        "buy" => 9303,
        "slices" => 9304,
        _ => 9305,
    };
    let mut body = PacketWriter::new(Header::new(header));
    for part in parts.split(',').filter(|part| *part != "-") {
        match part.parse() {
            Ok(number) => body.write_i32(number),
            Err(_) => body.write_string(&text(part)).unwrap(),
        }
    }
    let packet = Packet::seal(body).unwrap();
    match Request::read(Header::new(header), &packet.frame()[6..]) {
        Ok(Some(Request::Wheel(request))) => request,
        other => panic!("{other:?}"),
    }
}

#[test]
#[ignore = "wheel.txt is made, and is still to be put into tests/golden by hand"]
fn the_wheel_gives_what_it_gives_in_the_emulator() {
    let Some(hotel) = Fixture::new() else { return };
    let path = std::env::var("POLARIS_WHEEL_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/wheel.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut stage = Stage {
        hotel,
        care: WheelCare::default(),
        people: Vec::new(),
        wheel: None,
        catalogue: Catalogue::default(),
        seen: Default::default(),
    };
    let (mut steps, mut last) = (0, String::new());
    for whole in golden.lines().filter(|line| !line.starts_with('#')) {
        let line: Vec<&str> = whole.split('\t').collect();
        if line[0] == "rows" {
            stage.seen[line[1].parse::<usize>().unwrap()] = text(line[2]);
            continue;
        }
        if !last.is_empty() {
            stage.compare(&last);
            last.clear();
        }
        let number = |at: usize| line[at].parse::<i32>().unwrap();
        match line[0] {
            "hotel" => (stage.people, stage.wheel) = (Vec::new(), None),
            "sql" => stage.hotel.run(line[1]),
            "care" => {
                stage.care = WheelCare {
                    is_on: true,
                    free: number(1),
                    costs: number(2),
                    currency: Currency::new(number(3)),
                }
            }
            "user" => stage.people.push(Person {
                id: number(1),
                name: line[2].to_owned(),
                figure: line[3].to_owned(),
                is_locked: line[5] == "1",
            }),
            _ => {
                let told = stage.done(&line);
                let right: Vec<String> = line[4].split(',').map(in_order).collect();
                assert_eq!(told, right.join(","), "{whole}");
                last = whole.to_owned();
                steps += 1;
            }
        }
    }
    stage.compare(&last);
    assert_eq!(steps, 2400);
}

#[test]
fn what_cannot_be_given_is_not_spun_for() {
    let Some(hotel) = Fixture::new() else { return };
    let store = &hotel.store;
    let first = store.wheel_balance(77, 5, 2).unwrap();
    assert_eq!((first.free, first.extra), (2, 0));
    // There is no such article, which the hotel would have seen before.
    let slice = Slice {
        kind: "badge".to_owned(),
        value: "x".repeat(300),
        ..Slice::default()
    };
    let gift = slice.gift(77, &Catalogue::default());
    let spin = |gift| Spin {
        user: 77,
        day: 5,
        free: 2,
        gift,
        now: 0,
    };
    assert!(store.spin_wheel(&spin(gift)).is_err());
    assert_eq!(store.wheel_balance(77, 5, 2).unwrap(), first);
    let (left, receipt) = store.spin_wheel(&spin(Gift::Spins(3))).unwrap();
    assert_eq!((left.free, left.extra, receipt.is_some()), (1, 3, true));
    let next = store.wheel_balance(77, 6, 2).unwrap();
    assert_eq!((next.free, next.extra), (2, 3), "a new day");
}

#[test]
fn many_can_spin_at_the_same_time() {
    let Some(hotel) = Fixture::new() else { return };
    let store = &hotel.store;
    std::thread::scope(|scope| {
        for user in 500..508 {
            scope.spawn(move || {
                for turn in 0..10 {
                    let spin = Spin {
                        user,
                        day: 5,
                        free: 1,
                        gift: Gift::Spins(1),
                        now: turn,
                    };
                    let (_, receipt) = store.spin_wheel(&spin).unwrap();
                    assert!(receipt.is_some());
                    store.note_winner(user, &Winner::default(), turn).unwrap();
                }
            });
        }
    });
    let kept = hotel.ask("SELECT COUNT(*) FROM wheel_recent_wins");
    assert_eq!(kept, "50");
}
