//! A running hotel, and clients to try it with.

use std::fmt::Debug;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use octane_game::room::bot::Lodger;
use octane_game::room::pet::Lodging;
use octane_game::{BotId, PetId};
use octane_net::{Origins, Proxies};
use octane_protocol::{Header, PacketReader, PacketWriter};
use octane_server::furniture::StoredItem;
use octane_server::returning::ReturnCare;
use octane_server::{Doors, House, RunError, Window, run, sample};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use crate::memory::{Memory, Tables};

const FORWARDED: &str = "X-Forwarded-For";

/// Longer than anything here takes, and short enough to wait for when it does not come.
pub(crate) const PATIENCE: Duration = Duration::from_secs(5);

/// Between asking the same thing and asking it again until the answer is right. What is asked more than eleven times in
/// two seconds is not heard any more.
pub(crate) const BETWEEN_QUESTIONS: Duration = Duration::from_millis(200);

/// How long a client waits that has been shown out before it goes anywhere.
const SETTLING: Duration = Duration::from_millis(100);

const HOTEL_VIEW: u16 = 122;

/// How many lines a client gets through at once.
const LINES_AT_ONCE: usize = 11;
/// How long it is after that before it gets others through.
const BREATH: Duration = Duration::from_millis(2100);

/// A hotel on a port the operating system chose, over a database in memory.
pub(crate) struct World {
    address: SocketAddr,
    /// Where its website comes in.
    site: SocketAddr,
    pub(crate) store: Arc<Memory>,
    shutdown: oneshot::Sender<()>,
    server: JoinHandle<Result<(), RunError>>,
}

impl World {
    /// A hotel with this in its database.
    pub(crate) async fn with(fill: impl FnOnce(&mut Tables)) -> Self {
        Box::pin(Self::open(Self::house(), fill)).await
    }

    /// How a hotel is set that clients of tests can get into.
    pub(crate) fn house() -> House {
        House {
            releases: "TEST".to_owned(),
            // Whoever hangs up is gone at once, other than in most hotels.
            returning: ReturnCare {
                waits_for: 0,
                ..House::default().returning
            },
            ..House::default()
        }
    }

    pub(crate) async fn open(mut house: House, fill: impl FnOnce(&mut Tables)) -> Self {
        // These clients are no browsers, and name no page they come from.
        house.origins = Origins::parse("*");
        // On the heap, as what a hotel goes by is large and would be in every test several times.
        Box::pin(Self::open_to_its_own(house, fill)).await
    }

    /// A hotel only for the pages it says itself.
    pub(crate) async fn open_to_its_own(mut house: House, fill: impl FnOnce(&mut Tables)) -> Self {
        // They come from this very machine, which is where a proxy would be.
        (house.proxies, _) = Proxies::parse(FORWARDED, "");
        let store = Arc::new(Memory::default());
        fill(&mut store.tables.lock().unwrap());

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let rcon = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let site = rcon.local_addr().unwrap();
        let doors = Doors {
            web: listener,
            rcon: Some(rcon),
            window: Window::default(),
        };
        let (shutdown, asked) = oneshot::channel();
        let server = tokio::spawn(run(doors, house, store.clone(), async {
            drop(asked.await);
        }));
        Self {
            address,
            site,
            store,
            shutdown,
            server,
        }
    }

    pub(crate) async fn connect(&self) -> Client {
        self.connect_from(Some("203.0.113.7")).await
    }

    /// A client with this address, as a proxy passes it on. Without one, the proxy does not say.
    pub(crate) async fn connect_from(&self, address: Option<&'static str>) -> Client {
        let mut request = format!("ws://{}", self.address)
            .into_client_request()
            .unwrap();
        if let Some(address) = address {
            request
                .headers_mut()
                .insert(FORWARDED, HeaderValue::from_static(address));
        }
        let (socket, _) = connect_async(request).await.unwrap();
        let mut client = Client {
            socket,
            unread: Vec::new(),
            is_at_front: false,
            lines: 0,
        };
        client
            .say(4000, |body| body.write_string("TEST").unwrap())
            .await;
        client
    }

    /// What comes back when its website sends this. It may be cut off while it is still sending.
    pub(crate) async fn answer(&self, request: &str) -> String {
        let mut site = TcpStream::connect(self.site).await.unwrap();
        site.write_all(request.as_bytes()).await.ok();
        let mut answer = String::new();
        site.read_to_string(&mut answer).await.ok();
        answer
    }

    /// Has the hotel do something for its website. Gives back the number and the text it is answered with.
    pub(crate) async fn order(&self, key: &str, data: serde_json::Value) -> (u8, String) {
        let request = serde_json::json!({"key": key, "data": data});
        let answer = self.answer(&request.to_string()).await;
        let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
        let status = answer["status"].as_u64().unwrap();
        let message = answer["message"].as_str().unwrap();
        (status.try_into().unwrap(), message.to_owned())
    }

    /// Logs somebody in, up to the last thing they are told of that.
    pub(crate) async fn log_in(&self, user: i32) -> Client {
        let mut client = self.let_in(user).await;
        client.until(1937).await;
        client
    }

    /// Logs somebody in, and leaves what they are told once they are.
    pub(crate) async fn let_in(&self, user: i32) -> Client {
        let ticket = format!("a-ticket-for-{user}");
        self.change(|tables| {
            let account = tables
                .tickets
                .entry(ticket.clone())
                .or_insert_with(|| sample::account(user));
            let known = (account.id, account.rank.id);
            tables.come.insert(account.name.clone(), known);
        });
        let mut client = self.connect().await;
        client.offer(&ticket).await;
        client.until(954).await;
        client
    }

    pub(crate) fn change<T>(&self, change: impl FnOnce(&mut Tables) -> T) -> T {
        change(&mut self.store.tables.lock().unwrap())
    }

    /// Waits until this is so in the database.
    pub(crate) async fn wait_for(&self, is_so: impl Fn(&Tables) -> bool) {
        for _ in 0..200 {
            if self.change(|tables| is_so(tables)) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("it is still not so in the database");
    }

    /// Waits until this is what is written down. Clients hear of most things before a clerk has written
    /// them down.
    pub(crate) async fn keeps<T: PartialEq + Debug>(&self, look: impl Fn(&Tables) -> T, right: T) {
        for _ in 0..500 {
            if self.change(|tables| look(tables)) == right {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(self.change(|tables| look(tables)), right);
    }

    /// What was written down, once there is as much of it as this.
    pub(crate) async fn book(&self, entries: usize) -> Vec<String> {
        for _ in 0..500 {
            let book = self.change(|tables| tables.book.clone());
            if book.len() >= entries {
                return book;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!(
            "too little was written down: {:?}",
            self.change(|tables| tables.book.clone())
        );
    }

    /// How many lines of chat are written down, once there are as many as this or it has taken too long.
    /// A line is heard before a clerk has written it down.
    pub(crate) async fn lines_kept(&self, lines: usize) -> usize {
        for _ in 0..500 {
            let kept = self.change(|tables| tables.chatlog.len());
            if kept >= lines {
                return kept;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        self.change(|tables| tables.chatlog.len())
    }

    /// Waits until it is written down that there are this many people in a room.
    pub(crate) async fn people_in(&self, room: i32, people: i32) {
        for _ in 0..500 {
            if self.change(|tables| tables.people.get(&room) == Some(&people)) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("it is not written down that {people} are in {room}");
    }

    /// A copy as it is stored, once it is in this room, or, with 0, in none.
    pub(crate) async fn stored(&self, item: i32, room: i32) -> StoredItem {
        for _ in 0..500 {
            let stored = self.change(|tables| tables.furniture[&item].clone());
            if stored.place.room == room {
                return stored;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("{item} is not written down as in {room}");
    }

    /// A bot as it is stored, once it is in this room, or, with 0, in none, and is as it should be.
    pub(crate) async fn lodged(
        &self,
        bot: i32,
        room: i32,
        is_right: impl Fn(&Lodger) -> bool,
    ) -> Lodger {
        for _ in 0..500 {
            let (at, lodger) = self.change(|tables| tables.bots[&BotId::new(bot)].clone());
            if at == room && is_right(&lodger) {
                return lodger;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("bot {bot} is not written down as it should be in {room}");
    }

    /// A pet as it is stored, once it is in this room, or, with 0, in none, and is as it should be.
    pub(crate) async fn sheltered(
        &self,
        pet: i32,
        room: i32,
        is_right: impl Fn(&Lodging) -> bool,
    ) -> Lodging {
        for _ in 0..500 {
            let (at, lodging) = self.change(|tables| tables.pets[&PetId::new(pet)].clone());
            if at == room && is_right(&lodging) {
                return lodging;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("pet {pet} is not written down as it should be in {room}");
    }

    /// Asks something as a web page does, with these headers besides the usual ones.
    pub(crate) async fn web(
        &self,
        method: &str,
        path: &str,
        headers: &str,
        body: impl AsRef<[u8]>,
    ) -> WebAnswer {
        let body = body.as_ref();
        let mut stream = TcpStream::connect(self.address).await.unwrap();
        let length = body.len();
        let request = format!(
            "{method} {path} HTTP/1.1\r\n{FORWARDED}: 203.0.113.7\r\nConnection: close\r\n\
             Content-Length: {length}\r\n{headers}\r\n"
        );
        // Whoever has read enough may hang up before all of it is there.
        stream.write_all(request.as_bytes()).await.unwrap();
        stream.write_all(body).await.unwrap();
        let mut told = Vec::new();
        let reading = stream.read_to_end(&mut told);
        // Hashing a password takes a while on a machine that is busy with other tests.
        timeout(PATIENCE * 4, reading).await.unwrap().unwrap();
        let told = String::from_utf8_lossy(&told);
        let (head, body) = told.split_once("\r\n\r\n").expect("an answer");
        WebAnswer {
            status: head[9..12].parse().unwrap(),
            head: head.to_owned(),
            // What is no JSON is a text to whoever asks.
            body: match body {
                "" => serde_json::Value::Null,
                body => serde_json::from_str(body).unwrap_or_else(|_| body.into()),
            },
        }
    }

    /// Asks for what anybody may see.
    pub(crate) async fn look_at(&self, path: &str) -> WebAnswer {
        self.web("GET", path, "", "").await
    }

    /// Sends a form.
    pub(crate) async fn send(&self, path: &str, form: &serde_json::Value) -> WebAnswer {
        self.web("POST", path, "", &form.to_string()).await
    }

    /// How the hotel ends that nobody asks to close.
    pub(crate) async fn outcome(self) -> Result<(), RunError> {
        timeout(PATIENCE, self.server).await.unwrap().unwrap()
    }

    /// Asks the hotel to close, and waits until it has.
    pub(crate) async fn close(self) -> Arc<Memory> {
        self.shutdown.send(()).unwrap();
        timeout(PATIENCE, self.server)
            .await
            .expect("the hotel closes")
            .unwrap()
            .expect("the hotel closes as it should");
        self.store
    }
}

/// What a web page is told.
pub(crate) struct WebAnswer {
    pub(crate) status: u16,
    pub(crate) head: String,
    pub(crate) body: serde_json::Value,
}

impl WebAnswer {
    /// What a header says, or nothing.
    pub(crate) fn header(&self, name: &str) -> &str {
        let mut headers = self.head.lines().filter_map(|line| line.split_once(": "));
        headers
            .find(|(header, _)| *header == name)
            .map_or("", |(_, value)| value)
    }
}

/// What a client is told: which packet, and what is in it.
pub(crate) type Told = (u16, Vec<u8>);

/// A client.
pub(crate) struct Client {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    unread: Vec<Told>,
    /// How many lines it has sent since it last took a breath.
    lines: usize,
    /// It has just been shown the hotel's front.
    is_at_front: bool,
}

impl Client {
    pub(crate) async fn say(&mut self, header: u16, write: impl FnOnce(&mut PacketWriter)) {
        let mut packet = PacketWriter::new(Header::new(header));
        write(&mut packet);
        let bytes = packet.finish().unwrap();
        self.socket
            .send(Message::Binary(bytes.into()))
            .await
            .unwrap();
    }

    /// Asks for the same with each of these, all of it in one go.
    pub(crate) async fn say_of_each(&mut self, header: u16, numbers: impl Iterator<Item = i32>) {
        for number in numbers {
            let mut packet = PacketWriter::new(Header::new(header));
            packet.write_i32(number);
            let bytes = packet.finish().unwrap();
            let message = Message::Binary(bytes.into());
            self.socket.feed(message).await.unwrap();
        }
        self.socket.flush().await.unwrap();
    }

    /// Before it sends another line: waits when it has sent as many as anybody may at once, for they
    /// would not all get through.
    pub(crate) async fn breathe(&mut self) {
        if self.lines == LINES_AT_ONCE {
            tokio::time::sleep(BREATH).await;
            self.lines = 0;
        }
        self.lines += 1;
    }

    /// Offers a ticket.
    pub(crate) async fn offer(&mut self, ticket: &str) {
        self.say(2419, |body| {
            body.write_string(ticket).unwrap();
            body.write_i32(0);
        })
        .await;
    }

    pub(crate) async fn ask_for_room(&mut self, room: i32, password: &str) {
        // The room says so before the hotel knows, who thinks a client stutters that asks for the room it is in.
        if std::mem::take(&mut self.is_at_front) {
            tokio::time::sleep(SETTLING).await;
        }
        self.say(2312, |body| {
            body.write_i32(room);
            body.write_string(password).unwrap();
        })
        .await;
    }

    /// Goes to a room, as far as being in it and having read all that comes with that.
    pub(crate) async fn go_to(&mut self, room: i32) {
        self.ask_for_room(room, "").await;
        self.until(1840).await;
        self.say(2300, |_| {}).await;
        self.until(687).await;
    }

    /// Goes to a room and reads all that comes with that, what the hotel says of it as well. That comes a moment after what
    /// the room says, so that whoever only asks for what there is so far may find it among the next things.
    pub(crate) async fn settle_in(&mut self, room: i32) {
        self.go_to(room).await;
        self.until(2671).await;
        self.so_far().await;
    }

    pub(crate) async fn walk(&mut self, x: i32, y: i32) {
        self.say(3320, |body| {
            body.write_i32(x);
            body.write_i32(y);
        })
        .await;
    }

    /// The next thing it is told, or the code its connection was closed with.
    pub(crate) async fn next(&mut self) -> Result<Told, Option<u16>> {
        loop {
            if !self.unread.is_empty() {
                let told = self.unread.remove(0);
                self.is_at_front |= told.0 == HOTEL_VIEW;
                return Ok(told);
            }
            let message = timeout(PATIENCE, self.socket.next())
                .await
                .expect("the client is told something, or cut off");
            match message {
                Some(Ok(Message::Binary(bytes))) => {
                    let mut rest: &[u8] = &bytes;
                    while let Some((&length, more)) = rest.split_first_chunk() {
                        // Not as the hotel reads frames: what a client is told may be longer than what it may say.
                        let length = usize::try_from(u32::from_be_bytes(length)).unwrap();
                        let (frame, after) = more.split_at(length);
                        let (&header, body) = frame.split_first_chunk().unwrap();
                        self.unread
                            .push((u16::from_be_bytes(header), body.to_vec()));
                        rest = after;
                    }
                }
                Some(Ok(Message::Close(close))) => {
                    // Reading on is what sends the hotel its goodbye back, as a browser does.
                    while let Some(Ok(_)) = self.socket.next().await {}
                    return Err(close.map(|close| close.code.into()));
                }
                None | Some(Err(_)) => return Err(None),
                Some(Ok(_)) => {}
            }
        }
    }

    /// Reads on until it is told this, and gives back what is in it.
    pub(crate) async fn until(&mut self, header: u16) -> Vec<u8> {
        let mut before = Vec::new();
        loop {
            match self.next().await {
                Ok((told, body)) if told == header => return body,
                Ok((told, _)) => before.push(told),
                Err(code) => panic!("closed with {code:?} after {before:?}, before {header}"),
            }
        }
    }

    /// Reads on until it is told this, and gives back the headers of what came before.
    pub(crate) async fn before(&mut self, header: u16) -> Vec<u16> {
        let before = self.all_before(header).await;
        before.into_iter().map(|(told, _)| told).collect()
    }

    /// The same, with what was in it.
    pub(crate) async fn all_before(&mut self, header: u16) -> Vec<Told> {
        let mut before = Vec::new();
        loop {
            match self.next().await {
                Ok((told, _)) if told == header => return before,
                Ok(told) => before.push(told),
                Err(code) => panic!("closed with {code:?} after {before:?}, before {header}"),
            }
        }
    }

    /// The headers of the next things it is told.
    pub(crate) async fn hear(&mut self, count: usize) -> Vec<u16> {
        let mut headers = Vec::new();
        while headers.len() < count {
            match self.next().await {
                Ok((header, _)) => headers.push(header),
                Err(code) => panic!("closed with {code:?} after {headers:?}"),
            }
        }
        headers
    }

    /// Reads on until its connection closes: the headers it was told, and the code.
    pub(crate) async fn farewell(&mut self) -> (Vec<u16>, Option<u16>) {
        let mut headers = Vec::new();
        loop {
            match self.next().await {
                Ok((header, _)) => headers.push(header),
                Err(code) => return (headers, code),
            }
        }
    }

    /// The headers it has been told by the time the hotel answers a question asked now. What a room has
    /// yet to say may come after that.
    pub(crate) async fn so_far(&mut self) -> Vec<u16> {
        self.say(295, |body| body.write_i32(1)).await;
        let mut headers = Vec::new();
        loop {
            match self.next().await {
                Ok((10, _)) => return headers,
                Ok((header, _)) => headers.push(header),
                Err(code) => panic!("closed with {code:?} after {headers:?}"),
            }
        }
    }
}

/// The first number in a packet.
pub(crate) fn number(body: &[u8]) -> i32 {
    PacketReader::new(body).read_i32().unwrap()
}
