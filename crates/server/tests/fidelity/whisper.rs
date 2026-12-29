//! Requests that are encrypted one by one, held to what the emulator's own handlers make of them.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use polaris_net::{Answers, WebReply, WebRequest};
use polaris_server::Settings;
use polaris_server::whisper::{OwnKey, PageKey, SharedKey, Whisper, WhisperCare};
use serde_json::Value;

const SECRET: &str = "a secret of the hotel";
const NOW: i64 = 1_800_000_000_000;

/// Whoever answers what is passed on, and remembers what that was.
#[derive(Debug, Default)]
struct Ear(Mutex<Option<Vec<u8>>>);

impl Answers for Ear {
    fn answer(&self, request: &WebRequest) -> WebReply {
        *self.0.lock().unwrap() = Some(request.body.clone());
        WebReply {
            status: 201,
            headers: vec![
                ("Content-Type", "application/json".to_owned()),
                ("Set-Cookie", "a=b".to_owned()),
            ],
            body: b"told".to_vec(),
        }
    }

    fn busy(&self) -> WebReply {
        unreachable!()
    }
}

fn golden() -> Vec<Value> {
    let path = std::env::var("POLARIS_WHISPER_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/whisper.txt").to_owned()
    });
    let golden = fs::read_to_string(path).unwrap();
    golden
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn care(settings: &str) -> WhisperCare {
    let all = format!("nitro.secure.master_key={SECRET}\n{settings}");
    let settings = all.lines().map(|line| {
        let (name, value) = line.trim().split_once('=').unwrap();
        (name.to_owned(), value.to_owned())
    });
    WhisperCare::new(&Settings::new(settings.collect::<HashMap<_, _>>()))
}

fn hex(bytes: &[u8]) -> String {
    let halves = bytes.iter().flat_map(|byte| [byte >> 4, byte & 15]);
    halves
        .filter_map(|half| char::from_digit(half.into(), 16))
        .collect()
}

fn bytes(hex: &str) -> Vec<u8> {
    let (twos, _) = hex.as_bytes().as_chunks::<2>();
    twos.iter()
        .map(|two| u8::from_str_radix(std::str::from_utf8(two).unwrap(), 16).unwrap())
        .collect()
}

fn text<'a>(line: &'a Value, name: &str) -> &'a str {
    line.get(name).and_then(Value::as_str).unwrap_or_default()
}

fn is(line: &Value, name: &str) -> bool {
    line.get(name).and_then(Value::as_bool).unwrap()
}

/// The text with the times in it that the recording left open.
fn at_last(text: &str) -> String {
    let mut parts = text.split("NOW");
    let mut whole = parts.next().unwrap().to_owned();
    for part in parts {
        // How far off it is, if that is said.
        let digits = part.strip_prefix(['-', '+']).map_or(0, |rest| {
            rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len() + 1
        });
        let (shift, rest) = part.split_at(digits);
        let shift: i64 = shift.parse().unwrap_or(0);
        whole.push_str(&(NOW + shift).to_string());
        whole.push_str(rest);
    }
    whole
}

/// What was told, in the words of the recording.
fn told(reply: &WebReply, key: &SharedKey) -> (u16, String, BTreeMap<String, String>) {
    let mut body = String::from_utf8(reply.body.clone()).unwrap();
    let headers: BTreeMap<String, String> = reply
        .headers
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.clone()))
        .collect();
    if headers.contains_key("X-Nitro-Sec") {
        let plain = key.open(&bytes(&body)).unwrap();
        body = format!("sealed {}", String::from_utf8(plain).unwrap());
    }
    (reply.status, body, headers)
}

fn recorded(line: &Value) -> (u16, String, BTreeMap<String, String>) {
    let status = line.get("status").and_then(Value::as_u64).unwrap();
    let headers = serde_json::from_value(line.get("headers").unwrap().clone()).unwrap();
    (
        status.try_into().unwrap(),
        text(line, "text").to_owned(),
        headers,
    )
}

/// The key a page of the recording has with the hotel.
fn shared(page: &str) -> SharedKey {
    let page = PageKey::read(page).unwrap();
    OwnKey::of(SECRET).unwrap().with_page(&page).unwrap()
}

fn page_of(lines: &[Value]) -> SharedKey {
    let page = lines.iter().find(|line| text(line, "what") == "page");
    shared(text(page.unwrap(), "key"))
}

#[test]
#[ignore = "whisper.txt is made, and is still to be put into tests/golden by hand"]
fn keys_follow_from_a_secret_and_from_that_of_a_page_as_in_the_emulator() {
    let mut seen = 0;
    for line in golden() {
        match text(&line, "what") {
            "secret" => {
                let key = OwnKey::of(text(&line, "secret")).unwrap();
                assert_eq!(key.public(), text(&line, "public"), "{line}");
                assert_eq!(key.mark(), text(&line, "mark"));
            }
            "shared" => {
                let page = text(&line, "key");
                let key = shared(page);
                assert_eq!(key.mark(), text(&line, "mark"), "{line}");
                let plain = key.open(&bytes(text(&line, "closed"))).unwrap();
                assert_eq!(plain, page.as_bytes());
            }
            _ => continue,
        }
        seen += 1;
    }
    assert_eq!(seen, 360);
}

/// The request as the recording broke it.
fn broken(line: &Value, key: &SharedKey, clear: &str) -> String {
    let sent = hex(&key.close(clear.as_bytes()).unwrap());
    match text(line, "broken") {
        "odd" => format!("{sent}a"),
        "short" => sent.get(..24).unwrap().to_owned(),
        "changed" => {
            let (rest, last) = sent.split_at(sent.len() - 1);
            format!("{rest}{}", if last == "0" { "1" } else { "0" })
        }
        "cut" => sent.get(..40).unwrap().to_owned(),
        "none" => String::new(),
        "upper" => sent.to_uppercase(),
        "gaps" => format!(" \n{sent}\r\n"),
        "letters" => format!("xy{sent}"),
        _ => sent,
    }
}

#[test]
#[ignore = "whisper.txt is made, and is still to be put into tests/golden by hand"]
fn requests_are_read_or_refused_as_the_emulator_does() {
    let lines = golden();
    let key = page_of(&lines);
    let ear = Arc::new(Ear::default());
    let mut whisper = Whisper::new(ear.clone(), care("")).unwrap();
    let mut seen = 0;
    for line in lines.iter().filter(|line| text(line, "what") == "ask") {
        let flag = |name| i32::from(is(line, name));
        whisper = whisper.with(care(&format!(
            "nitro.secure.api.enabled={}\nnitro.secure.api.required={}\n\
             nitro.secure.api.requests_per_minute=0\nnitro.secure.api.max_payload_bytes={}",
            flag("on"),
            flag("needed"),
            line.get("most").unwrap(),
        )));
        let clear = at_last(text(line, "clear"));
        let sent = broken(line, &key, &clear);
        let mut request = WebRequest::new(
            text(line, "method"),
            text(line, "uri"),
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            sent.clone().into_bytes(),
        )
        .with_header("x-nitro-key", text(line, "key"));
        if is(line, "marked") {
            request = request.with_header("x-nitro-api", "1");
        }
        let reply = whisper.hear(&request, NOW);
        let mut expected = recorded(line);
        if ["Illegal base64", "Input byte"].map(|why| expected.1.starts_with(why)) != [false; 2] {
            // What was wrong with it is of no use to a page.
            "Illegal base64 character".clone_into(&mut expected.1);
        }
        assert_eq!(told(&reply, &key), expected, "{line}");
        let heard = ear.0.lock().unwrap().take();
        let heard = heard.map(|heard| {
            if heard == sent.as_bytes() {
                "as sent".to_owned()
            } else if heard == clear.as_bytes() {
                "clear".to_owned()
            } else {
                hex(&heard)
            }
        });
        let expected = line.get("heard").map(|heard| heard.as_str().unwrap());
        assert_eq!(heard.as_deref(), expected, "{line}");
        seen += 1;
    }
    assert_eq!(seen, 3_000);
}

/// A folder of its own, which is gone afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("polaris-whisper-{}", std::process::id()));
        fs::create_dir_all(path.join("config/more")).unwrap();
        fs::create_dir_all(path.join("gamedata")).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

#[test]
#[ignore = "whisper.txt is made, and is still to be put into tests/golden by hand"]
fn files_are_handed_out_as_the_emulator_does() {
    let lines = golden();
    let key = page_of(&lines);
    let folder = Folder::new();
    let mut seen = 0;
    for line in &lines {
        match text(line, "what") {
            "file" => folder.write(text(line, "name"), text(line, "text")),
            "fetch" => {
                let care = care(&format!(
                    "nitro.secure.config.root={0}/config\nnitro.secure.gamedata.root={0}/gamedata\n\
                     nitro.secure.config.max_file_bytes=300\nnitro.secure.session_ttl_sec={1}",
                    folder.path().display(),
                    text(line, "ttl"),
                ));
                let whisper = Whisper::new(Arc::new(Ear::default()), care).unwrap();
                let request = WebRequest::new(
                    text(line, "method"),
                    text(line, "uri"),
                    IpAddr::V4(Ipv4Addr::LOCALHOST),
                    text(line, "body").as_bytes().to_vec(),
                )
                .with_header("x-nitro-key", text(line, "key"));
                let reply = told(&whisper.hear(&request, NOW), &key);
                assert_eq!(reply, recorded(line), "{line}");
                seen += 1;
            }
            _ => {}
        }
    }
    assert!(seen > 200, "{seen}");
}
