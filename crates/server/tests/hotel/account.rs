//! What somebody changes about their account on a web page, and what they do when they forgot their password.

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio::time::timeout;

use crate::reception::{credentials, hotel, hotel_with, house_with, remembered, text};
use crate::world::{PATIENCE, WebAnswer, World};

const LOGIN: &str = "/api/auth/login";
const REMEMBER: &str = "/api/auth/remember";
const FORGOT: &str = "/api/auth/forgot-password";
const RESET: &str = "/api/auth/reset-password";
const PASSWORD: &str = "/api/auth/change-password";
const MAIL: &str = "/api/auth/change-email";
const NAME: &str = "/api/auth/change-username";

/// Sends a form as somebody who shows this.
async fn send_as(world: &World, pass: &str, path: &str, form: &Value) -> WebAnswer {
    let head = format!("Authorization: Bearer {pass}\r\n");
    world.web("POST", path, &head, &form.to_string()).await
}

async fn pass(world: &World) -> String {
    let done = world.send(LOGIN, &credentials()).await;
    text(&done.body, "accessToken").to_owned()
}

fn is_told(answer: &WebAnswer, status: u16, error: &str) {
    let told = (answer.status, text(&answer.body, "error"));
    assert_eq!(told, (status, error));
}

fn new_password(current: &str, new: &str, again: &str) -> Value {
    json!({"currentPassword": current, "newPassword": new, "confirmPassword": again})
}

/// A mail server that takes everything, and what it has been given.
async fn mail_server() -> (u16, UnboundedReceiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (letters, received) = unbounded_channel();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let (reader, mut writer) = stream.split();
            let mut lines = BufReader::new(reader).lines();
            let mut letter = String::new();
            let mut is_writing = false;
            writer.write_all(b"220 here\r\n").await.unwrap();
            while let Ok(Some(line)) = lines.next_line().await {
                letter.push_str(&line);
                letter.push('\n');
                if is_writing && line != "." {
                    continue;
                }
                is_writing = line == "DATA";
                let is_leaving = line == "QUIT";
                let answer = if is_writing { "354 go on" } else { "250 fine" };
                writer
                    .write_all(format!("{answer}\r\n").as_bytes())
                    .await
                    .unwrap();
                if line == "." {
                    letters.send(std::mem::take(&mut letter)).unwrap();
                }
                if is_leaving {
                    break;
                }
            }
        }
    });
    (port, received)
}

/// A hotel that sends its mail there, with links to `https://hotel`.
async fn hotel_with_mail(port: u16) -> World {
    hotel_with(&[
        ("smtp.host", "127.0.0.1"),
        ("smtp.port", &port.to_string()),
        ("smtp.from_address", "no-reply@example.com"),
        ("password.reset.url", "https://hotel/?reset_token=%token%"),
    ])
    .await
}

#[tokio::test]
async fn somebody_who_forgot_their_password_is_mailed_a_link_for_another() {
    let (port, mut letters) = mail_server().await;
    let world = hotel_with_mail(port).await;
    let before = remembered(&world, false).await;
    let asked = json!({"email": " user-7@example.com "});
    let done = world.send(FORGOT, &asked).await;
    assert_eq!(done.status, 200);
    assert!(text(&done.body, "message").starts_with("Email sent! "));

    let letter = timeout(PATIENCE, letters.recv()).await.unwrap().unwrap();
    for part in [
        "RCPT TO:<user-7@example.com>\n",
        "From: \"Octane Hotel\" <no-reply@example.com>\n",
        "Subject: Reset your Habbo password\n",
        "\nHi user-7,\n",
    ] {
        assert!(letter.contains(part), "no {part} in {letter}");
    }
    let (_, token) = letter.split_once("https://hotel/?reset_token=").unwrap();
    let token = token.lines().next().unwrap();

    let form = |token: &str, new: &str, again: &str| json!({"token": token, "newPassword": new, "confirmPassword": again});
    let bad = "This reset link is invalid or has expired. Request a new one.";
    let refused = world.send(RESET, &form("too short", "a", "b")).await;
    is_told(&refused, 400, bad);
    assert_eq!(refused.body["code"], "reset_link_invalid");
    let short = world.send(RESET, &form(token, "seven77", "seven77")).await;
    is_told(&short, 400, "Password must be at least 8 characters.");
    let other = world
        .send(RESET, &form(token, "eight888", "eight889"))
        .await;
    is_told(&other, 400, "New passwords do not match.");
    let wrong = form("aaaaaaaaaaaaaaaaaaaaaaaa", "eight888", "eight888");
    is_told(&world.send(RESET, &wrong).await, 400, bad);

    let long = "8".repeat(73);
    let long = world.send(RESET, &form(token, &long, &long)).await;
    is_told(&long, 400, "Password too long.");
    // Whoever has found out the old one may be in.
    let mut other = world.log_in(7).await;
    let good = form(token, "eight888", "eight888");
    let done = world.send(RESET, &good).await;
    assert_eq!(done.status, 200, "{}", done.body);
    let (told, _): (Vec<u16>, _) = other.farewell().await;
    assert_eq!(told.last(), Some(&4000), "they are shown out");
    is_told(&world.send(RESET, &good).await, 400, bad);
    assert_eq!(world.send(LOGIN, &credentials()).await.status, 401);
    let new = json!({"username": "user-7", "password": "eight888"});
    assert_eq!(world.send(LOGIN, &new).await.status, 200);
    let last = json!({"rememberToken": text(&before.body, "rememberToken")});
    assert_eq!(world.send(REMEMBER, &last).await.status, 401);
}

#[tokio::test]
async fn nobody_learns_who_has_an_account_and_nobody_is_flooded() {
    let (port, mut letters) = mail_server().await;
    let world = hotel_with_mail(port).await;
    let wrong = world.send(FORGOT, &json!({"email": "user-7"})).await;
    is_told(&wrong, 400, "Invalid email address.");
    let mut told = Vec::new();
    for who in ["nobody", "user-7", "user-7"] {
        let asked = json!({"email": format!("{who}@example.com")});
        told.push(world.send(FORGOT, &asked).await.body);
    }
    assert!(told.iter().all(|said| *said == told[0]));
    // Letters go in turn: one more would have come before that of somebody else.
    world.change(|tables| tables.reception.enrol(8, "secret-8"));
    let asked = json!({"email": "user-8@example.com"});
    world.send(FORGOT, &asked).await;
    for whom in ["Hi user-7,", "Hi user-8,"] {
        let letter = timeout(PATIENCE, letters.recv()).await.unwrap().unwrap();
        assert!(letter.contains(whom), "{letter}");
    }
}

#[tokio::test]
async fn an_old_link_is_no_good() {
    let world = hotel().await;
    let token = "aaaaaaaaaaaaaaaaaaaaaaaa";
    let old = (token.to_owned(), 1_000_000);
    world.change(|tables| tables.reception.resets.insert(7, old));
    let form = json!({"token": token, "newPassword": "eight888", "confirmPassword": "eight888"});
    let refused = world.send(RESET, &form).await;
    assert_eq!(refused.body["code"], "reset_link_invalid");
}

#[tokio::test]
async fn only_somebody_who_is_let_in_changes_anything() {
    let world = hotel().await;
    for path in [PASSWORD, MAIL, NAME] {
        let refused = send_as(&world, "nothing", path, &json!({})).await;
        is_told(&refused, 401, "Not authenticated.");
    }
}

#[tokio::test]
async fn somebody_changes_their_password_and_only_that_page_stays() {
    let world = hotel().await;
    let other = remembered(&world, false).await;
    let pass = pass(&world).await;
    for (form, status, error) in [
        (
            new_password("secret-7", "", "x"),
            400,
            "All fields are required.",
        ),
        (
            new_password("secret-7", "eight888", "eight889"),
            400,
            "New passwords do not match.",
        ),
        (
            new_password("secret-7", "seven77", "seven77"),
            400,
            "Password must be at least 8 characters.",
        ),
        (
            new_password("secret-7", "secret-7", "secret-7"),
            400,
            "New password must be different from the current password.",
        ),
        (
            new_password("secret-8", "eight888", "eight888"),
            401,
            "Current password is incorrect.",
        ),
    ] {
        is_told(
            &send_as(&world, &pass, PASSWORD, &form).await,
            status,
            error,
        );
    }

    let form = new_password("secret-7", "eight888", "eight888");
    let done = send_as(&world, &pass, PASSWORD, &form).await;
    assert_eq!(done.status, 200, "{}", done.body);
    assert_eq!(
        text(&done.body, "message"),
        "Password updated successfully."
    );
    assert_eq!(send_as(&world, &pass, PASSWORD, &form).await.status, 401);
    let last = json!({"rememberToken": text(&other.body, "rememberToken")});
    assert_eq!(world.send(REMEMBER, &last).await.status, 401);
    let fresh = text(&done.body, "accessToken");
    let form = new_password("eight888", "nine99999", "nine99999");
    assert_eq!(send_as(&world, fresh, PASSWORD, &form).await.status, 200);
}

#[tokio::test]
async fn guesses_at_a_password_are_counted_on_the_account() {
    let settings = [
        ("login.ratelimit.max_attempts", "100"),
        ("login.ratelimit.account.max_attempts", "2"),
    ];
    let world = hotel_with(&settings).await;
    let pass = pass(&world).await;
    let mut form = json!({"currentPassword": "wrong", "newEmail": "new@example.com"});
    for _ in 0..2 {
        let refused = send_as(&world, &pass, MAIL, &form).await;
        is_told(&refused, 401, "Current password is incorrect.");
    }
    form["currentPassword"] = "secret-7".into();
    let refused = send_as(&world, &pass, MAIL, &form).await;
    is_told(&refused, 429, "Too many attempts. Try again later.");
}

#[tokio::test]
async fn somebody_gets_their_mail_elsewhere() {
    let world = hotel().await;
    world.change(|tables| tables.reception.enrol(8, "secret-8"));
    let pass = pass(&world).await;
    let form = |mail: &str| json!({"currentPassword": "secret-7", "newEmail": mail});
    for (mail, status, error) in [
        (" ", 400, "All fields are required."),
        ("nowhere", 400, "Invalid email address."),
        (
            "USER-7@example.com",
            400,
            "New email must be different from the current email.",
        ),
        (
            "user-8@example.com",
            409,
            "That email address is already in use.",
        ),
    ] {
        is_told(
            &send_as(&world, &pass, MAIL, &form(mail)).await,
            status,
            error,
        );
    }
    let done = send_as(&world, &pass, MAIL, &form(" new@example.com ")).await;
    assert_eq!(
        (done.status, text(&done.body, "email")),
        (200, "new@example.com")
    );
    let kept = world.change(|tables| tables.reception.holder(7).mail.clone());
    assert_eq!(kept, "new@example.com");
}

#[tokio::test]
async fn somebody_takes_another_name_and_has_to_come_in_again() {
    let world = hotel().await;
    world.change(|tables| tables.reception.enrol(8, "secret-8"));
    let entered = world.send(LOGIN, &credentials()).await;
    let mut client = world.connect().await;
    client.offer(text(&entered.body, "ssoTicket")).await;
    client.until(1937).await;
    let pass = text(&entered.body, "accessToken");

    let form = |name: &str| json!({"currentPassword": "secret-7", "newUsername": name});
    let long = "a".repeat(26);
    for (name, status, error) in [
        ("", 400, "All fields are required."),
        (&*long, 400, "Username can be at most 25 characters."),
        (
            "a b",
            400,
            "Username must be 3-25 characters (letters, numbers, . _ -).",
        ),
        (
            "user-7",
            400,
            "New username must be different from the current username.",
        ),
        ("admin", 409, "That username is not allowed."),
        ("USER-8", 409, "That username is already taken."),
    ] {
        is_told(
            &send_as(&world, pass, NAME, &form(name)).await,
            status,
            error,
        );
    }

    let done = send_as(&world, pass, NAME, &form("Ada")).await;
    let renamed = json!({
        "message": "Username updated. Please log in again with your new name.",
        "username": "Ada",
        "relogin": true,
    });
    assert_eq!((done.status, done.body), (200, renamed));
    let (told, _) = client.farewell().await;
    assert_eq!(told.last(), Some(&4000));
    assert_eq!(send_as(&world, pass, NAME, &form("Eve")).await.status, 401);

    let again = json!({"username": "ada", "password": "secret-7"});
    let entered = world.send(LOGIN, &again).await;
    let pass = text(&entered.body, "accessToken");
    let soon = send_as(&world, pass, NAME, &form("Eve")).await;
    assert_eq!(soon.status, 429);
    let told = text(&soon.body, "error");
    assert!(
        told == "You can rename again in 30 days." || told == "You can rename again in 29 days.",
        "{told}"
    );
}

#[tokio::test]
async fn a_link_goes_to_the_page_that_asked_when_it_is_the_hotels_own() {
    let (port, mut letters) = mail_server().await;
    let mut house = house_with(&[
        ("smtp.host", "127.0.0.1"),
        ("smtp.port", &port.to_string()),
        ("smtp.from_address", "no-reply@example.com"),
    ]);
    house.origins = octane_net::Origins::parse("https://play.hotel");
    let fill = |tables: &mut crate::memory::Tables| tables.reception.enrol(7, "secret-7");
    let world = World::open_to_its_own(house, fill).await;
    let asked = json!({"email": "user-7@example.com"}).to_string();
    let origin = "Origin: https://play.hotel\r\n";
    assert_eq!(world.web("POST", FORGOT, origin, &asked).await.status, 200);
    let letter = timeout(PATIENCE, letters.recv()).await.unwrap().unwrap();
    assert!(
        letter.contains("\nhttps://play.hotel/?reset_token="),
        "{letter}"
    );
}

/// The first byte somebody says to a server that answers with nonsense. It is 22 when it begins TLS.
async fn first_byte(listener: TcpListener) -> u8 {
    let (mut stream, _) = timeout(PATIENCE, listener.accept()).await.unwrap().unwrap();
    let first = timeout(PATIENCE, stream.read_u8()).await.unwrap().unwrap();
    stream.write_all(b"nonsense").await.unwrap();
    first
}

#[tokio::test]
async fn a_mail_server_that_is_to_be_private_is_never_spoken_to_openly() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let world = hotel_with(&[
        ("smtp.host", "127.0.0.1"),
        ("smtp.port", &port),
        ("smtp.use_ssl", "1"),
        ("smtp.from_address", "no-reply@example.com"),
    ])
    .await;
    let asked = json!({"email": "user-7@example.com"});
    assert_eq!(world.send(FORGOT, &asked).await.status, 200);
    assert_eq!(first_byte(listener).await, 22);
}

#[tokio::test]
async fn turnstile_is_never_spoken_to_openly() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut house = house_with(&[
        ("login.turnstile.enabled", "1"),
        ("login.turnstile.secretkey", "x"),
    ]);
    house.reception.turnstile.address = format!("https://127.0.0.1:{port}/");
    let world = World::open(house, |tables| tables.reception.enrol(7, "secret-7")).await;
    let mut form = credentials();
    form["turnstileToken"] = "a token".into();
    let (first, refused) = tokio::join!(first_byte(listener), world.send(LOGIN, &form));
    assert_eq!(first, 22);
    is_told(&refused, 403, "Security check failed.");
}
