//! A page that encrypts what it asks, over a real connection.

use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use polaris_server::whisper::{OwnKey, PageKey};
use serde_json::{Value, json};

use crate::reception::{credentials, hotel, text};

#[tokio::test]
async fn a_page_logs_in_with_what_nobody_else_can_read() {
    let world = hotel().await;
    // The page has a key of its own, and asks for that of the hotel.
    let page = OwnKey::of("the page").unwrap();
    let asked = json!({ "key": page.public() });
    let told = world.send("/nitro-sec/bootstrap", &asked).await;
    assert_eq!(told.status, 200);
    let hotels = PageKey::read(text(&told.body, "key")).unwrap();
    let key = page.with_page(&hotels).unwrap();

    let form = credentials().to_string();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let whole = json!({
        "ts": u64::try_from(now.as_millis()).unwrap(),
        "nonce": "something-nobody-has-said",
        "method": "POST",
        "path": "/api/auth/login",
        "body": STANDARD.encode(form),
    });
    let sealed = key.close(whole.to_string().as_bytes()).unwrap();
    let sealed = to_hex(&sealed);
    let headers = format!("X-Nitro-Api: 1\r\nX-Nitro-Key: {}\r\n", page.public());
    let ask = || world.web("POST", "/api/auth/login", &headers, &sealed);
    let told = ask().await;
    assert_eq!(told.status, 200, "{:?}", told.body);
    assert!(told.head.contains("X-Nitro-Sec: 1\r\n"), "{}", told.head);
    let told = key.open(&of_hex(told.body.as_str().unwrap())).unwrap();
    let told: Value = serde_json::from_slice(&told).unwrap();
    assert_ne!(text(&told, "ssoTicket"), "");

    let again = ask().await;
    assert_eq!(
        (again.status, again.body.as_str().unwrap()),
        (400, "Secure request replay detected.")
    );
}

fn to_hex(bytes: &[u8]) -> String {
    let halves = bytes.iter().flat_map(|byte| [byte >> 4, byte & 15]);
    halves
        .filter_map(|half| char::from_digit(half.into(), 16))
        .collect()
}

fn of_hex(text: &str) -> Vec<u8> {
    let (twos, _) = text.as_bytes().as_chunks::<2>();
    twos.iter()
        .map(|two| u8::from_str_radix(std::str::from_utf8(two).unwrap(), 16).unwrap())
        .collect()
}
