//! Songs people make, in the database.

use std::fmt::Write as _;

use polaris_protocol::Packet;
use polaris_server::composer::records::{ComposerRecords as _, Composing};
use polaris_server::composer::{ComposerCare, Refusal, lasts, name_of, packet};
use polaris_server::music::{Song, Songs};
use polaris_server::purse::Currency;

use super::Fixture;

fn hex(packet: &Packet) -> String {
    packet.frame().iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

fn text(field: &str) -> String {
    let digits = field.strip_prefix('.').unwrap().as_bytes();
    let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap();
    String::from_utf8(digits.chunks(2).map(byte).collect()).unwrap()
}

/// The hotel as the recording has it.
struct Hotel {
    store: Fixture,
    care: ComposerCare,
    disc: Option<i32>,
    songs: Songs,
}

impl Hotel {
    fn open(store: Fixture) -> Self {
        store.run(
            "INSERT INTO users (id, username, password, account_created, ip_register, ip_current, mail) \
             VALUES (1, 'user-1', '', 0, '', '', ''), (2, 'user-2', '', 0, '', '', '');\n\
             DELETE FROM items_base;\n\
             INSERT INTO items_base (id, item_name) VALUES (2, 'two'), (7, 'seven');",
        );
        Self {
            store,
            care: ComposerCare {
                is_on: true,
                most: 0,
                currency: Currency::CREDITS,
                costs: 0,
                disc: 0,
            },
            disc: None,
            songs: Songs::default(),
        }
    }

    /// Another round begins.
    fn settle(&mut self, row: &[i32]) {
        let &[
            is_on,
            most,
            currency,
            costs,
            disc,
            has_disc,
            second_plays,
            ref purse @ ..,
        ] = row
        else {
            panic!("this is no round");
        };
        self.care = ComposerCare {
            is_on: is_on == 1,
            most,
            currency: Currency::new(currency),
            costs,
            disc,
        };
        let first = (has_disc == 1).then_some(7);
        let second = (second_plays == 1).then_some(2);
        self.disc = match disc {
            2 => second.or(first),
            _ => first.or(second),
        };
        self.songs = Songs::default();
        self.songs.put(Song {
            id: 3,
            code: "hotel".to_owned(),
            name: "Of the hotel".to_owned(),
            author: "Ann".to_owned(),
            notes: "1:0,1:".to_owned(),
            lasts: 2,
        });
        self.store.run(&format!(
            "DELETE FROM users_soundtracks;\n\
             DELETE FROM soundtracks;\n\
             ALTER TABLE users_soundtracks AUTO_INCREMENT = 1;\n\
             ALTER TABLE soundtracks AUTO_INCREMENT = 1;\n\
             INSERT INTO soundtracks (id, code, name, author, track, length) \
             VALUES (3, 'hotel', 'Of the hotel', 'Ann', '1:0,1:', 2);\n\
             DELETE FROM users_currency;\n\
             UPDATE users SET credits = {} WHERE id = 1;\n\
             UPDATE users SET credits = 1000 WHERE id = 2;\n\
             INSERT INTO users_currency (user_id, type, amount) \
             VALUES (1, 5, {}), (1, 0, {}), (2, 5, 1000), (2, 0, 1000);",
            purse[0], purse[1], purse[2]
        ));
    }

    fn do_as_recorded(&mut self, row: &[&str]) -> Result<Vec<String>, Refusal> {
        let number = |column: usize| row[column].parse::<i32>().unwrap();
        let (user, now, id) = (number(1), i64::from(number(2)), number(3));
        let store = &self.store.store;
        if !self.care.is_on {
            return Err(Refusal::Off);
        }
        let mut told = Vec::new();
        let censored = |name: &str| name.replace("bad", "bobba");
        let if_theirs = |is_theirs: bool| is_theirs.then_some(()).ok_or(Refusal::NotTheirs);
        match row[0] {
            "buy" => {
                let name = name_of(&text(row[4]), censored).ok_or(Refusal::Invalid)?;
                let day = chrono_like(now);
                let wish = Composing {
                    user,
                    author: format!("user-{user}"),
                    name,
                    signed: format!("user-{user}\n{day}"),
                    disc: self.disc,
                    price: self.care.price(user),
                    most: self.care.most,
                    now,
                };
                let (song, receipt) = store.compose(&wish).unwrap()?;
                self.songs.put(song);
                for disc in receipt.furniture {
                    told.push(format!("disc:{}:{}", disc.article, disc.state));
                }
            }
            "save" => {
                let name = name_of(&text(row[4]), censored).ok_or(Refusal::Invalid)?;
                let notes = text(row[5]);
                let lasts = lasts(&notes).ok_or(Refusal::Invalid)?;
                let song = self.songs.get(id).cloned().ok_or(Refusal::NotTheirs)?;
                let song = Song {
                    name,
                    notes,
                    lasts,
                    ..song
                };
                if_theirs(store.rework(user, &song, now).unwrap())?;
                self.songs.put(song);
            }
            _ => {
                if_theirs(store.give_up_song(user, id).unwrap())?;
                self.songs.remove(id);
            }
        }
        Ok(told)
    }

    fn songs_of(&self, user: i32) -> String {
        let songs = self.store.store.own_songs(user).unwrap();
        let songs: Vec<&Song> = songs
            .into_iter()
            .filter_map(|song| self.songs.get(song))
            .collect();
        hex(&packet::songs(&self.care, &songs).unwrap())
    }

    fn purse(&self, user: i32) -> String {
        self.store.ask(&format!(
            "SELECT CONCAT_WS(',', credits, \
             (SELECT amount FROM users_currency WHERE user_id = {user} AND type = 5), \
             (SELECT amount FROM users_currency WHERE user_id = {user} AND type = 0)) \
             FROM users WHERE id = {user}"
        ))
    }
}

/// The day, the month and the year, below each other.
fn chrono_like(now: i64) -> String {
    // Counted from 1 March of the year 0, so that a leap day is the last of a year.
    let days = now.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day.div_euclid(1460) + day.div_euclid(36_524) - day.div_euclid(146_096))
        .div_euclid(365);
    let of_year = day - (365 * year + year.div_euclid(4) - year.div_euclid(100));
    let month = (5 * of_year + 2).div_euclid(153);
    let of_month = of_year - (153 * month + 2).div_euclid(5) + 1;
    let (month, later) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    format!("{of_month}\n{month}\n{}", era * 400 + year + later)
}

#[test]
#[ignore = "composing.txt is made, and is still to be put into tests/golden by hand"]
fn songs_are_made_as_the_emulator_makes_them() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    let path = std::env::var("POLARIS_COMPOSING_GOLDEN")
        .unwrap_or_else(|_| "tests/golden/composing.txt".to_owned());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut hotel = Hotel::open(hotel);
    let mut seen = 0;
    for (number, line) in golden.lines().enumerate().skip(1) {
        let row: Vec<&str> = line.split('\t').collect();
        match row[0] {
            "hotel" => {
                let numbers = row[1..].iter().map(|number| number.parse().unwrap());
                hotel.settle(&numbers.collect::<Vec<i32>>());
                continue;
            }
            "notes" => {
                let lasts = lasts(&text(row[1])).unwrap_or(-1).to_string();
                assert_eq!(lasts, row[2], "line {}: {}", number + 1, text(row[1]));
            }
            "kept" => {
                let kept = hotel.store.ask_long(
                    "SELECT COALESCE(GROUP_CONCAT(CONCAT_WS(',', o.id, o.user_id, o.soundtrack_id, o.created_at, \
                     o.updated_at, s.code, s.author, s.length) ORDER BY o.id SEPARATOR ';'), '') \
                     FROM users_soundtracks o LEFT JOIN soundtracks s ON s.id = o.soundtrack_id",
                );
                assert_eq!(kept, row[1], "line {}", number + 1);
            }
            _ => {
                let user = row[1].parse().unwrap();
                let done = hotel.do_as_recorded(&row);
                let (answer, told) = match done {
                    Ok(told) => (hotel.songs_of(user), told.join(";")),
                    Err(why) => (hex(&packet::refused(why).unwrap()), String::new()),
                };
                let right = row[7].split(':').collect::<Vec<_>>();
                let right = match right[..] {
                    [disc, article, state] => format!("{disc}:{article}:{}", text(state)),
                    _ => String::new(),
                };
                assert_eq!(
                    (answer.as_str(), told, hotel.purse(user).as_str()),
                    (row[6], right, row[8]),
                    "line {}",
                    number + 1
                );
            }
        }
        seen += 1;
    }
    assert_eq!(seen, 1500 + 1200 + 40);
}
