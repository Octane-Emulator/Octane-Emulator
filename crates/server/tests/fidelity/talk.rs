//! Translations and videos in rooms, held to what the emulator's own classes do.

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use polaris_protocol::PacketReader;
use polaris_server::cinema::packet::{may_show, showing, watchers};
use polaris_server::cinema::{Cinema, Showing};
use polaris_server::translation::packet::{languages, translated};
use polaris_server::translation::{Translation, TranslationCare, Translator};

use super::hex;

fn plain(row: &str) -> String {
    String::from_utf8(STANDARD.decode(row).unwrap()).unwrap()
}

/// Somebody who says what they are told to, and what they were asked.
struct Google {
    address: String,
    says: Sender<(u16, String)>,
    asked: Receiver<String>,
}

impl Google {
    fn open() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!(
            "http://{}/translate_a/single",
            listener.local_addr().unwrap()
        );
        let ((says, said), (asks, asked)) = (channel::<(u16, String)>(), channel());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let first = lines.next().unwrap().unwrap();
                while lines.next().is_some_and(|line| !line.unwrap().is_empty()) {}
                asks.send(first.split(' ').nth(1).unwrap().to_owned())
                    .unwrap();
                let (code, body) = said.recv().unwrap();
                let head = format!(
                    "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(body.as_bytes()).unwrap();
            }
        });
        Self {
            address,
            says,
            asked,
        }
    }
}

struct Stage {
    google: Google,
    translator: Translator,
}

impl Stage {
    fn translator(address: &str, is_on: bool) -> Translator {
        Translator::new(TranslationCare {
            is_on,
            patience: Duration::from_secs(5),
            address: address.to_owned(),
        })
    }

    fn translate(&mut self, row: &[&str], place: &str) {
        let is_on = row[1] == "1";
        let mut other = (!is_on).then(|| Self::translator(&self.google.address, false));
        let translator = other.as_mut().unwrap_or(&mut self.translator);
        let (reply, answer) = channel();
        translator.translate(plain(row[5]), &plain(row[6]), move |translation| {
            reply.send(translation).unwrap();
        });
        if row[7] != "-" {
            let asked = self.google.asked.recv_timeout(Duration::from_secs(9));
            assert_eq!(asked.unwrap(), row[7], "{place}");
            let code = row[2].parse().unwrap();
            self.google.says.send((code, plain(row[3]))).unwrap();
        }
        let answer = answer.recv_timeout(Duration::from_secs(9)).unwrap();
        let answer = translated(row[4].parse().unwrap(), &answer).unwrap();
        assert_eq!(hex(&answer), row[8], "{place}");
    }
}

fn bytes(row: &str) -> Vec<u8> {
    let half = |at: usize| u8::from_str_radix(&row[at..at + 2], 16).unwrap();
    (0..row.len()).step_by(2).map(half).collect()
}

/// Has somebody in a room do something with its videos, as a client asks for it.
fn attend(room: &mut (Cinema, bool), row: &[&str]) -> Vec<String> {
    let (cinema, is_open) = room;
    let user: i32 = row[1].parse().unwrap();
    let place: i32 = row[2].parse().unwrap();
    let name = format!("user{user}");
    let mut told = Vec::new();
    if row[0] == "leave" {
        let (was_theirs, was_watching) = cinema.leave(user, &name);
        told.extend(was_theirs.then(|| showing(&Showing::default())));
        told.extend(was_watching.then(|| watchers(&cinema.watchers())));
        return told.into_iter().map(|told| hex(&told.unwrap())).collect();
    }
    let body = bytes(row[3]);
    let mut body = PacketReader::new(&body);
    match row[0] {
        "watch" => {
            if cinema.watch(user, body.read_i32().unwrap() == 1) {
                told.push(watchers(&cinema.watchers()));
            }
        }
        "settings" if place == 0 => {
            *is_open = body.read_i32().unwrap() == 1;
            told.push(may_show(*is_open));
            if !*is_open && cinema.showing().is_on() {
                cinema.show(&Showing::default());
                told.push(showing(&Showing::default()));
            }
        }
        "play" if place < 4 && *is_open => {
            let video = body.read_string().unwrap().into_owned();
            let count = usize::try_from(body.read_i32().unwrap()).unwrap_or(0);
            let next = (0..count).map(|_| body.read_string().unwrap().into_owned());
            let put_on = Showing::new(&video, &name, &next.collect::<Vec<_>>());
            cinema.show(&put_on);
            told.push(showing(&put_on));
        }
        _ => {}
    }
    told.into_iter().map(|told| hex(&told.unwrap())).collect()
}

#[test]
#[ignore = "talk.txt is made, and is still to be put into tests/golden by hand"]
fn translations_and_videos_are_as_in_the_emulator() {
    let path = std::env::var("POLARIS_TALK_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/talk.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let google = Google::open();
    let mut stage = Stage {
        translator: Stage::translator(&google.address, true),
        google,
    };
    let mut room = (Cinema::default(), false);
    let mut seen = 0;
    for (number, line) in golden.lines().enumerate().skip(1) {
        let row: Vec<&str> = line.split('\t').collect();
        let place = format!("line {} ({})", number + 1, row[0]);
        match row[0] {
            "new" => stage.translator = Stage::translator(&stage.google.address, true),
            "text" => stage.translate(&row, &place),
            "languages" => assert_eq!(hex(&languages().unwrap()), row[1]),
            "busy" => {
                let refused = Translation {
                    refusal: "Translation is busy, try again shortly.".to_owned(),
                    text: "x".to_owned(),
                    translated: "x".to_owned(),
                    from: String::new(),
                    to: "nl".to_owned(),
                };
                assert_eq!(hex(&translated(1, &refused).unwrap()), row[1]);
            }
            "room" => room = (Cinema::default(), row[1] == "1"),
            _ => {
                let told = attend(&mut room, &row).join(";");
                assert_eq!(told, *row.last().unwrap(), "{place}");
            }
        }
        seen += 1;
    }
    assert!(seen > 3700, "{seen}");
}
