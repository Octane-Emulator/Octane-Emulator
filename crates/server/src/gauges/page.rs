//! Where the client sees it: `/api/emustats`.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::mpsc::{Receiver, Sender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use polaris_net::{Carried, Traffic, WebReply, WebRequest};
use polaris_persistence::PoolUse;
use polaris_runtime::Pulse;

use super::machine::{Machine, Taken};
use super::report::{
    Backpressure, Check, Circuit, Clerks, Collector, Condition, Dashboard, Health, Lapse, Memory,
    Network, Operations, Overview, Player, Pool, Resilience, RoomRow, Workers,
};
use super::{Busy, Figures, Present, Waits, millis};
use crate::hotel::Message;
use crate::pages::{Page, reply, wrong};
use crate::reception::Enquiry;
use crate::reception::guard::Guard;
use crate::store::{Errands, Store};

const PATH: &str = "/api/emustats";
/// For how long what was found out is good enough for the next to ask.
const FRESH: Duration = Duration::from_secs(1);
/// How often it is remembered how much memory it took.
const POINTS: usize = 90;
/// How long the hotel and its rooms may take to say something.
const PATIENCE: Duration = Duration::from_secs(5);
/// From how much of the memory or of the machine on it is too much.
const TOO_MUCH: f64 = 95.0;

/// About how many bytes a room takes in the emulator, and what is in it.
const ROOM: usize = 10 * 1024;
const ITEM: usize = 512;
const PERSON: usize = 2048;
const SQUARE: usize = 128;

/// What was found out, and for whom.
struct Seen {
    dashboard: Dashboard,
    people: Vec<Present>,
    at: Instant,
}

/// What is remembered from one look to the next.
struct Watcher {
    machine: Machine,
    seen: Option<Seen>,
    memory: VecDeque<Memory>,
    most_people: usize,
    most_clients: usize,
    carried: (Carried, Option<Instant>),
}

/// Tells how the hotel is doing.
pub struct Gauges {
    store: Arc<dyn Store>,
    hotel: Sender<Message>,
    guard: Guard,
    traffic: Arc<Traffic>,
    watcher: Mutex<Watcher>,
}

impl fmt::Debug for Gauges {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Gauges")
    }
}

impl Page for Gauges {
    fn answer(&self, request: &WebRequest) -> Option<WebReply> {
        (request.path == PATH).then(|| {
            let mut told = self.tell(request);
            let kept = "no-store, no-cache, must-revalidate".to_owned();
            told.headers.push(("Cache-Control", kept));
            told
        })
    }
}

impl Gauges {
    /// Of the hotel that takes in these messages, and whose connections are counted there.
    #[must_use]
    pub fn new(
        store: Arc<dyn Store>,
        hotel: Sender<Message>,
        guard: Guard,
        traffic: Arc<Traffic>,
    ) -> Self {
        Self {
            store,
            hotel,
            guard,
            traffic,
            watcher: Mutex::new(Watcher {
                machine: Machine::new(),
                seen: None,
                memory: VecDeque::new(),
                most_people: 0,
                most_clients: 0,
                carried: (Carried::default(), None),
            }),
        }
    }

    fn tell(&self, request: &WebRequest) -> WebReply {
        let is_brief = request.method == "HEAD";
        if !is_brief && request.method != "GET" {
            return wrong(405, "Use GET.");
        }
        let Some(user) = self.guard.asker(request) else {
            return wrong(401, "Unauthorized.");
        };
        let (sender, answer) = sync_channel(1);
        let Some(finds_anybody) = self.ask(Enquiry::Watches(user, sender), &answer).flatten()
        else {
            return wrong(403, "Forbidden.");
        };
        if is_brief {
            return reply(200, &serde_json::json!({}));
        }

        let mut watcher = self.watcher.lock().unwrap_or_else(PoisonError::into_inner);
        let is_fresh = |seen: &Seen| seen.at.elapsed() < FRESH;
        if !watcher.seen.as_ref().is_some_and(is_fresh) {
            let (sender, answer) = sync_channel(1);
            let Some(figures) = self.ask(Enquiry::Figures(sender), &answer) else {
                return wrong(500, "The hotel did not answer.");
            };
            let carried = self.traffic.carried();
            let seen = watcher.look(*figures, self.store.connections(), carried);
            watcher.seen = Some(seen);
        }
        let Some(seen) = &watcher.seen else {
            return wrong(500, "The hotel did not answer.");
        };
        let mut dashboard = seen.dashboard.clone();
        dashboard.users = shown(&seen.people, finds_anybody);
        drop(watcher);
        reply(200, &dashboard)
    }

    fn ask<T>(&self, what: Enquiry, answer: &Receiver<T>) -> Option<T> {
        self.hotel.send(Message::Asked(what)).ok()?;
        answer.recv_timeout(PATIENCE).ok()
    }
}

/// The people as they may be shown: those who hide are left out, and where those are who do not want to be followed is
/// not said, unless whoever looks finds anybody.
#[must_use]
pub fn shown(people: &[Present], finds_anybody: bool) -> Vec<Player> {
    let seen = people.iter().filter(|who| finds_anybody || !who.hides);
    seen.map(|who| Player {
        id: who.user,
        username: who.name.clone(),
        rank: who.rank.clone(),
        room_id: if who.is_private && !finds_anybody {
            0
        } else {
            who.room
        },
    })
    .collect()
}

impl Watcher {
    fn look(&mut self, figures: Figures, pool: PoolUse, carried: Carried) -> Seen {
        let at = Instant::now();
        let now = epoch_millis(SystemTime::now());
        let pulses = pulses(&figures.pulses);
        let taken = self.machine.look();
        let share = share(taken.memory, taken.memory_there_is);
        self.memory.push_back(Memory {
            timestamp: now,
            used_mb: megabytes(taken.memory),
            max_mb: megabytes(taken.memory_there_is),
            usage_percent: share,
        });
        if self.memory.len() > POINTS {
            self.memory.pop_front();
        }
        self.most_people = self.most_people.max(figures.people.len());
        self.most_clients = self.most_clients.max(figures.clients);

        let pool = pool_row(pool);
        let workers = Workers {
            queued_tasks: 0,
            active_threads: figures.workers,
            pool_size: figures.workers,
            completed_tasks: pulses.values().map(|pulse| pulse.cycles).sum(),
            running: true,
        };
        let health = health(now, &pool, &workers, figures.routines, (share, taken.load));
        let rooms = room_rows(&figures.rooms, &pulses);
        let mut overview = Overview {
            uptime_seconds: figures.open_for.as_secs(),
            last_refresh_epoch_ms: now,
            gui_status: health.status,
            connected_players: figures.people.len(),
            loaded_rooms: rooms.len(),
            peak_players: self.most_people,
            active_web_socket_sessions: figures.clients,
            peak_web_socket_sessions: self.most_clients,
            ..of_machine(taken, share)
        };
        of_rooms(&mut overview, &rooms);
        let dashboard = Dashboard {
            overview,
            memory_history: self.memory.iter().copied().collect(),
            users: Vec::new(),
            rooms,
            wired: [],
            wired_top_rooms: [],
            database_pool: pool,
            persistence: clerks(&figures.errands),
            scheduler: workers,
            persistence_operations: operations(&figures.errands),
            network: self.network(carried, &figures.waits, at),
            garbage_collector: Collector {
                sampled_at_epoch_ms: now,
                ..Collector::default()
            },
            health,
            resilience: Resilience::default(),
            turnstile_circuit: Circuit::default(),
            smtp_circuit: Circuit::default(),
        };
        Seen {
            dashboard,
            people: figures.people,
            at,
        }
    }

    fn network(&mut self, carried: Carried, waits: &Waits, now: Instant) -> Network {
        let (before, at) = std::mem::replace(&mut self.carried, (carried, Some(now)));
        let since = at.map_or(FRESH, |at| now.saturating_duration_since(at));
        let since = since.max(Duration::from_millis(1)).as_secs_f64();
        let rate = |now: u64, before: u64| {
            let more = u32::try_from(now.saturating_sub(before)).unwrap_or(u32::MAX);
            f64::from(more) / since
        };
        Network {
            incoming_packets_per_second: rate(carried.packets_in, before.packets_in),
            outgoing_packets_per_second: rate(carried.packets_out, before.packets_out),
            incoming_kilobytes_per_second: rate(carried.bytes_in, before.bytes_in) / 1024.0,
            outgoing_kilobytes_per_second: rate(carried.bytes_out, before.bytes_out) / 1024.0,
            total_incoming_packets: carried.packets_in,
            total_outgoing_packets: carried.packets_out,
            dispatch_samples: waits.count(),
            dispatch_average_ms: waits.average(),
            dispatch_p95_ms: waits.most(),
            dispatch_max_ms: waits.longest(),
            packet_backpressure: Backpressure::default(),
            http_backpressure: Backpressure::default(),
        }
    }
}

/// What the rooms say, as far as they do in time.
fn pulses(answers: &Receiver<Vec<Pulse>>) -> HashMap<i32, Pulse> {
    let until = Instant::now() + PATIENCE;
    let mut pulses = HashMap::new();
    while let Ok(told) = answers.recv_timeout(until.saturating_duration_since(Instant::now())) {
        pulses.extend(told.into_iter().map(|pulse| (pulse.room.get(), pulse)));
    }
    pulses
}

fn room_rows(rooms: &[Busy], pulses: &HashMap<i32, Pulse>) -> Vec<RoomRow> {
    let row = |room: &Busy| {
        let pulse = pulses.get(&room.room);
        let load = pulse.map(|pulse| pulse.load).unwrap_or_default();
        let people = usize::try_from(room.players).unwrap_or(0);
        let bytes = [(load.items, ITEM), (people, PERSON), (load.squares, SQUARE)]
            .into_iter()
            .fold(ROOM, |sum, (count, each)| {
                sum.saturating_add(count.saturating_mul(each))
            });
        RoomRow {
            room_id: room.room,
            name: room.name.clone(),
            players: room.players,
            items: load.items,
            tickables: 0,
            cpu_ms: pulse.map_or(0.0, |pulse| millis(pulse.took)),
            estimated_ram_kb: bytes >> 10,
            thread: pulse.map_or_else(
                || "N/A".to_owned(),
                |pulse| format!("room-shard-{}", pulse.worker),
            ),
        }
    };
    rooms.iter().map(row).collect()
}

fn of_machine(taken: Taken, share: f64) -> Overview {
    Overview {
        memory_used_mb: megabytes(taken.memory),
        memory_max_mb: megabytes(taken.memory_there_is),
        memory_allocated_mb: megabytes(taken.memory),
        memory_usage_percent: share,
        cpu_load_percent: taken.load,
        active_os_threads: taken.threads,
        ..Overview::default()
    }
}

/// What the rooms come to together. Of those that are as slow it is the last that is named.
fn of_rooms(overview: &mut Overview, rooms: &[RoomRow]) {
    "-".clone_into(&mut overview.worst_room_cycle_room_name);
    for room in rooms {
        if room.cpu_ms >= overview.worst_room_cycle_ms {
            overview.worst_room_cycle_ms = room.cpu_ms;
            overview.worst_room_cycle_room_id = room.room_id;
            overview.worst_room_cycle_room_name.clone_from(&room.name);
        }
    }
    let count = f64::from(u32::try_from(rooms.len()).unwrap_or(u32::MAX));
    if count > 0.0 {
        overview.average_room_cycle_ms = rooms.iter().map(|room| room.cpu_ms).sum::<f64>() / count;
    }
}

fn pool_row(pool: PoolUse) -> Pool {
    Pool {
        active_connections: pool.active,
        idle_connections: pool.open.saturating_sub(pool.active),
        total_connections: pool.open,
        waiting_threads: pool.waiting,
        max_connections: pool.maximum,
    }
}

fn clerks(errands: &Errands) -> Clerks {
    Clerks {
        active_tasks: errands.running,
        queue_depth: errands.waiting,
        queue_capacity: 0,
        high_water_mark: errands.most_waiting,
        saturation_count: 0,
        total_submission_wait_ms: 0.0,
        accepting: true,
    }
}

fn operations(errands: &Errands) -> Operations {
    let failures = errands.failures.iter().map(|failure| Lapse {
        operation_id: failure.number,
        operation_type: failure.what,
        outcome: "FAILED",
        started_at_epoch_ms: epoch_millis(failure.at),
        duration_ms: millis(failure.took),
        error_type: failure.problem,
    });
    Operations {
        submitted: errands.given,
        succeeded: errands.done,
        failed: errands.failed,
        rejected: 0,
        active: errands.running.saturating_add(errands.waiting),
        total_duration_ms: millis(errands.took),
        max_duration_ms: millis(errands.longest),
        recent_failures: failures.collect(),
    }
}

/// How each part of the hotel is doing. It answers, so some of it goes without saying.
fn health(
    now: i64,
    pool: &Pool,
    workers: &Workers,
    routines: usize,
    (memory, load): (f64, f64),
) -> Health {
    let well = |component, critical, detail: String| Check {
        component,
        status: Condition::Healthy,
        critical,
        detail,
    };
    let is_short = pool.max_connections > 0
        && pool.active_connections >= pool.max_connections
        && pool.waiting_threads > 0;
    let database = if is_short {
        Check {
            status: Condition::Degraded,
            ..well(
                "database",
                true,
                format!("{} threads waiting for a connection", pool.waiting_threads),
            )
        }
    } else {
        let (active, most) = (pool.active_connections, pool.max_connections);
        well(
            "database",
            true,
            format!("{active}/{most} connections active"),
        )
    };
    let machine = format!("memory {}%, cpu {}%", tenths(memory), tenths(load));
    let mut machine = well("jvm", false, machine);
    if memory >= TOO_MUCH || load >= TOO_MUCH {
        machine.status = Condition::Degraded;
    }
    let (active, queued) = (workers.active_threads, workers.queued_tasks);
    let checks = vec![
        well("runtime", true, "ready".to_owned()),
        database,
        well("tcp", true, "listener active".to_owned()),
        well("websocket", false, "listener active".to_owned()),
        well(
            "executor",
            true,
            format!("{active} active, {queued} queued"),
        ),
        well(
            "schedulers",
            false,
            format!("{routines} configured schedulers active"),
        ),
        machine,
    ];
    Health::of(now, checks)
}

/// A number with one decimal, half of the next being one more, as Java has it.
fn tenths(number: f64) -> String {
    format!("{:.1}", (number * 10.0).round() / 10.0)
}

fn megabytes(bytes: u64) -> u64 {
    bytes >> 20
}

/// How much of the memory that is, in hundredths.
pub(crate) fn share(used: u64, there_is: u64) -> f64 {
    let pages = |bytes: u64| f64::from(u32::try_from(bytes >> 12).unwrap_or(u32::MAX));
    if there_is == 0 {
        return 0.0;
    }
    pages(used) * 100.0 / pages(there_is)
}

fn epoch_millis(at: SystemTime) -> i64 {
    let since = at.duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}
