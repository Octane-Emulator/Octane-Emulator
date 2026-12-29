//! Sees what it takes to tell many clients what goes on in one full room, over real sockets.
//!
//! ```bash
//! cargo run --release -p polaris-net --example crowd -- 1500
//! ```
//!
//! One program is the hotel, and another that it starts is all of the clients. Twice a second each client is sent what
//! somebody in a room with 1500 people is who all walk and often talk: some hundreds of small packets, and a large one.
//! It says how long it takes the thread of the room to hand that over, how long until each client has it, how much of the
//! machine the hotel takes for it, and how many clients it has given up on.

#![allow(
    clippy::indexing_slicing,
    clippy::integer_division,
    clippy::print_stdout,
    clippy::unwrap_used,
    reason = "somebody reads it, and it may as well stop"
)]

use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use polaris_net::{ConnectionEvent, Origins, ServerConfig, serve};
use polaris_protocol::{Header, Packet, PacketWriter};
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};

/// How many small packets a client is sent twice a second, how long each is, and how long the large one.
const SMALL: usize = 372;
const SMALL_BYTES: usize = 60;
const LARGE_BYTES: usize = 70_000;

/// How many times.
const TIMES: u32 = 30;

const CYCLE: Duration = Duration::from_millis(500);

fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap()
}

/// How many bytes a packet with so many in it is on the socket.
const fn framed(bytes: usize) -> usize {
    let packet = bytes + 6;
    match packet {
        0..126 => packet + 2,
        126..65_536 => packet + 4,
        _ => packet + 10,
    }
}

fn packet(bytes: usize) -> Packet {
    let mut writer = PacketWriter::new(Header::new(1));
    writer.write_raw(&vec![0; bytes]);
    Packet::seal(writer).unwrap()
}

/// How long something took, each time.
fn told(what: &str, mut took: Vec<Duration>) {
    if took.is_empty() {
        return println!("  {what:<44} never");
    }
    took.sort_unstable();
    let at = |hundredths: usize| took[(took.len() - 1) * hundredths / 100];
    println!(
        "  {what:<44} half {:>9.2?}   99% {:>9.2?}   worst {:>9.2?}",
        at(50),
        at(99),
        at(100)
    );
}

/// How long the processors have worked for this program.
fn worked() -> Duration {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let fields = stat.rsplit(')').next().unwrap_or_default();
    let ticks = fields.split_whitespace().skip(11).take(2);
    Duration::from_millis(
        ticks
            .filter_map(|ticks| ticks.parse::<u64>().ok())
            .sum::<u64>()
            * 10,
    )
}

/// All of the clients. They read, and note when they have everything.
async fn clients(port: u16, count: usize) {
    let mut open = Vec::new();
    for _ in 0..count {
        let stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let url = format!("ws://127.0.0.1:{port}");
        let (socket, _) = tokio_tungstenite::client_async(url, stream).await.unwrap();
        open.push(socket.into_inner());
    }
    let (starts, started) = tokio::sync::watch::channel(Duration::ZERO);
    let mut reading = Vec::new();
    for mut stream in open {
        let started = started.clone();
        reading.push(tokio::spawn(async move {
            let whole = SMALL * framed(SMALL_BYTES) + framed(LARGE_BYTES);
            let (mut buffer, mut read, mut took) = (vec![0; 65_536], 0, Vec::new());
            while let Ok(more @ 1..) = stream.read(&mut buffer).await {
                read += more;
                while read >= whole {
                    read -= whole;
                    let begun = *started.borrow() + CYCLE * u32::try_from(took.len()).unwrap();
                    took.push(now().saturating_sub(begun));
                }
                if took.len() == TIMES as usize {
                    break;
                }
            }
            took
        }));
    }
    let first = now() + CYCLE;
    starts.send_replace(first);
    println!("{}", first.as_micros());
    let mut took = Vec::new();
    let mut fell_out = 0;
    for client in reading {
        let of_one = client.await.unwrap();
        fell_out += usize::from(of_one.len() < TIMES as usize);
        took.extend(of_one);
    }
    told("until a client has all of it", took);
    println!("  {fell_out} of {count} clients were given up on");
}

async fn hotel(count: usize) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sender, events) = channel();
    let config = ServerConfig {
        origins: Origins::parse("*"),
        ..ServerConfig::default()
    };
    tokio::spawn(serve(listener, config, sender, std::future::pending()));
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["clients", &port.to_string(), &count.to_string()])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = std::io::BufReader::new(child.stdout.take().unwrap());
    let room = std::thread::spawn(move || {
        use std::io::{BufRead as _, Read as _};
        let mut open = Vec::new();
        while open.len() < count {
            if let ConnectionEvent::Opened { outbound, .. } = events.recv().unwrap() {
                open.push(outbound);
            }
        }
        let mut first = String::new();
        said.read_line(&mut first).unwrap();
        let first = Duration::from_micros(first.trim().parse().unwrap());
        let (small, large) = (packet(SMALL_BYTES), packet(LARGE_BYTES));
        let mut took = Vec::new();
        std::thread::sleep(first.saturating_sub(now()));
        let (worked_before, begun_all) = (worked(), Instant::now());
        for time in 0..TIMES {
            std::thread::sleep((first + CYCLE * time).saturating_sub(now()));
            let begun = Instant::now();
            for _ in 0..SMALL {
                for client in &open {
                    let _ = client.send(&small);
                }
            }
            for client in &open {
                let _ = client.send(&large);
            }
            took.push(begun.elapsed());
        }
        let mut rest = String::new();
        said.read_to_string(&mut rest).unwrap();
        let share = worked().saturating_sub(worked_before).as_secs_f64()
            / begun_all.elapsed().as_secs_f64();
        told("until the room has handed it over", took);
        print!("{rest}");
        println!("  the hotel keeps {share:.2} processors busy");
    });
    tokio::task::spawn_blocking(move || room.join().unwrap())
        .await
        .unwrap();
    child.wait().unwrap();
}

fn main() {
    let asked: Vec<String> = std::env::args().skip(1).collect();
    let mut runtime = tokio::runtime::Builder::new_multi_thread();
    let runtime = runtime.enable_all().build().unwrap();
    match asked.as_slice() {
        [who, port, count] if who == "clients" => {
            runtime.block_on(clients(port.parse().unwrap(), count.parse().unwrap()));
        }
        [count] => runtime.block_on(hotel(count.parse().unwrap())),
        _ => runtime.block_on(hotel(1_500)),
    }
    runtime.shutdown_background();
}
