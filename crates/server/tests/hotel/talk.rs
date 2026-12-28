//! Having a line translated, over a connection.

use polaris_protocol::PacketReader;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

use crate::people::rooms;
use crate::world::World;

#[tokio::test]
async fn a_line_is_translated_while_the_hotel_goes_on() {
    let google = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut house = World::house();
    house.translation.address = format!("http://{}/x", google.local_addr().unwrap());
    let world = World::open(house, rooms).await;
    let mut client = world.log_in(1).await;
    client
        .say(10033, |body| {
            body.write_i32(7);
            body.write_string("hello").unwrap();
            body.write_string("nl").unwrap();
        })
        .await;
    let (mut asked, _) = google.accept().await.unwrap();
    // Google thinks about it, and meanwhile somebody hears which languages there are.
    client
        .say(10032, |body| body.write_string("en").unwrap())
        .await;
    client.until(5106).await;
    let mut question = [0; 1024];
    assert!(asked.read(&mut question).await.unwrap() > 0);
    let body = r#"[[["hallo","hello"]],null,"en"]"#;
    let answer = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    asked.write_all(answer.as_bytes()).await.unwrap();
    let told = client.until(5107).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(
        (body.read_i32().unwrap(), body.read_bool().unwrap()),
        (7, true)
    );
    let words: Vec<_> = (0..5)
        .map(|_| body.read_string().unwrap().into_owned())
        .collect();
    assert_eq!(words, ["", "hello", "hallo", "en", "nl"]);
}
