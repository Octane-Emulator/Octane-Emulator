//! The page as the client reads it, name by name.

use serde::Serialize;

/// All of it.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    /// The whole at a glance.
    pub overview: Overview,
    /// How much memory it took each time somebody looked, the oldest first.
    pub memory_history: Vec<Memory>,
    /// Who is in.
    pub users: Vec<Player>,
    /// The rooms that are open.
    pub rooms: Vec<RoomRow>,
    /// The rooms whose wired is at work. That is not counted here.
    pub wired: [(); 0],
    /// Those where it is most at work.
    pub wired_top_rooms: [(); 0],
    /// The connections to the database.
    pub database_pool: Pool,
    /// The threads that ask it something.
    pub persistence: Clerks,
    /// The threads the rooms are on.
    pub scheduler: Workers,
    /// What the database was asked.
    pub persistence_operations: Operations,
    /// What goes over the connections.
    pub network: Network,
    /// What throws away what is no longer used in Java. Nothing does here.
    pub garbage_collector: Collector,
    /// Whether anything is wrong.
    pub health: Health,
    /// What the emulator does when it is too busy. Nothing is done here.
    pub resilience: Resilience,
    /// Whether it goes on asking who checks for robots.
    pub turnstile_circuit: Circuit,
    /// Whether it goes on trying to send mail.
    pub smtp_circuit: Circuit,
}

/// The whole at a glance.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct Overview {
    pub uptime_seconds: u64,
    pub last_refresh_epoch_ms: i64,
    pub gui_status: Condition,
    pub memory_used_mb: u64,
    pub memory_max_mb: u64,
    pub memory_allocated_mb: u64,
    pub memory_usage_percent: f64,
    pub cpu_load_percent: f64,
    pub active_os_threads: usize,
    pub connected_players: usize,
    pub loaded_rooms: usize,
    pub wired_tickables: usize,
    pub peak_players: usize,
    pub active_web_socket_sessions: usize,
    pub peak_web_socket_sessions: usize,
    pub average_room_cycle_ms: f64,
    pub worst_room_cycle_ms: f64,
    pub worst_room_cycle_room_id: i32,
    pub worst_room_cycle_room_name: String,
    pub delayed_events_pending: usize,
    pub overloaded_wired_rooms: usize,
    pub heavy_wired_rooms: usize,
    pub wired_activity_per_second: f64,
}

/// How much memory it took at some moment.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct Memory {
    pub timestamp: i64,
    pub used_mb: u64,
    pub max_mb: u64,
    pub usage_percent: f64,
}

/// Somebody who is in.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct Player {
    pub id: i32,
    pub username: String,
    pub rank: String,
    pub room_id: i32,
}

/// A room that is open.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct RoomRow {
    pub room_id: i32,
    pub name: String,
    pub players: i32,
    pub items: usize,
    pub tickables: usize,
    pub cpu_ms: f64,
    pub estimated_ram_kb: usize,
    pub thread: String,
}

/// The connections to the database.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct Pool {
    pub active_connections: usize,
    pub idle_connections: usize,
    pub total_connections: usize,
    pub waiting_threads: usize,
    pub max_connections: usize,
}

/// The threads that ask the database something.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct Clerks {
    pub active_tasks: usize,
    pub queue_depth: usize,
    /// There is no end to it, which is 0.
    pub queue_capacity: usize,
    pub high_water_mark: usize,
    pub saturation_count: u64,
    pub total_submission_wait_ms: f64,
    pub accepting: bool,
}

/// The threads the rooms are on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct Workers {
    pub queued_tasks: usize,
    pub active_threads: usize,
    pub pool_size: usize,
    /// How many cycles the rooms that are open have run.
    pub completed_tasks: u64,
    pub running: bool,
}

/// What the database was asked.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct Operations {
    pub submitted: u64,
    pub succeeded: u64,
    pub failed: u64,
    pub rejected: u64,
    pub active: usize,
    pub total_duration_ms: f64,
    pub max_duration_ms: f64,
    pub recent_failures: Vec<Lapse>,
}

/// Something it was asked that came to nothing.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct Lapse {
    pub operation_id: u64,
    pub operation_type: &'static str,
    pub outcome: &'static str,
    pub started_at_epoch_ms: i64,
    pub duration_ms: f64,
    pub error_type: &'static str,
}

/// What goes over the connections.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct Network {
    pub incoming_packets_per_second: f64,
    pub outgoing_packets_per_second: f64,
    pub incoming_kilobytes_per_second: f64,
    pub outgoing_kilobytes_per_second: f64,
    pub total_incoming_packets: u64,
    pub total_outgoing_packets: u64,
    pub dispatch_samples: u32,
    pub dispatch_average_ms: f64,
    #[serde(rename = "dispatchP95Ms")]
    pub dispatch_p95_ms: f64,
    pub dispatch_max_ms: f64,
    pub packet_backpressure: Backpressure,
    pub http_backpressure: Backpressure,
}

/// How often the emulator holds clients up because it is too busy. Nothing does that here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct Backpressure {
    pub mode: &'static str,
    pub capacity: u32,
    pub low_watermark: u32,
    pub in_flight: u32,
    pub high_watermark: u32,
    pub would_throttle: u32,
    pub rejections: u32,
    pub waiting_connections: u32,
    pub affected_connections: u32,
    pub active_pauses: u32,
    pub pause_events: u32,
    pub resumes: u32,
    pub timeout_disconnects: u32,
    pub overflow_disconnects: u32,
    pub http_rejections: u32,
    pub dispatch_failures: u32,
    pub total_pause_millis: u32,
    pub longest_pause_millis: u32,
}

impl Default for Backpressure {
    fn default() -> Self {
        Self {
            mode: "inactive",
            capacity: 0,
            low_watermark: 0,
            in_flight: 0,
            high_watermark: 0,
            would_throttle: 0,
            rejections: 0,
            waiting_connections: 0,
            affected_connections: 0,
            active_pauses: 0,
            pause_events: 0,
            resumes: 0,
            timeout_disconnects: 0,
            overflow_disconnects: 0,
            http_rejections: 0,
            dispatch_failures: 0,
            total_pause_millis: 0,
            longest_pause_millis: 0,
        }
    }
}

/// What throws away what is no longer used in Java.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct Collector {
    pub total_collections: u32,
    pub total_collection_time_ms: u32,
    pub collections_since_last_sample: u32,
    pub last_observed_pause_ms: u32,
    pub sampled_at_epoch_ms: i64,
}

/// What the emulator does when it is too busy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct Resilience {
    pub controller: Controller,
    pub last_pressure: &'static str,
    pub sampling_failures: u32,
}

/// What it has done about that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct Controller {
    pub mode: &'static str,
    pub state: &'static str,
    pub transitions: u32,
    pub would_defer: u32,
    pub would_reject: u32,
    pub deferred: u32,
    pub rejected: u32,
}

impl Default for Resilience {
    fn default() -> Self {
        Self {
            controller: Controller {
                mode: "OBSERVE",
                state: "NORMAL",
                transitions: 0,
                would_defer: 0,
                would_reject: 0,
                deferred: 0,
                rejected: 0,
            },
            last_pressure: "HEALTHY",
            sampling_failures: 0,
        }
    }
}

/// Whether the emulator goes on asking somebody outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "they are the client's names, and say it")]
pub struct Circuit {
    pub state: &'static str,
    pub attempted: u32,
    pub failures: u32,
    pub would_short_circuit: u32,
    pub short_circuited: u32,
    pub fallbacks: u32,
}

impl Default for Circuit {
    fn default() -> Self {
        Self {
            state: "CLOSED",
            attempted: 0,
            failures: 0,
            would_short_circuit: 0,
            short_circuited: 0,
            fallbacks: 0,
        }
    }
}

/// How something is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Condition {
    /// Well.
    #[default]
    Healthy,
    /// Not as it should.
    Degraded,
    /// Not at all.
    Unhealthy,
}

/// How one part of the hotel is doing.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Check {
    /// Which part.
    pub component: &'static str,
    /// How it is.
    pub status: Condition,
    /// Whether the hotel cannot do without.
    pub critical: bool,
    /// What there is to say about it.
    pub detail: String,
}

/// Whether anything is wrong.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    /// How the whole is.
    pub status: Condition,
    /// When that was looked at.
    pub checked_at_epoch_ms: i64,
    /// How each part is.
    pub checks: Vec<Check>,
    /// What is wrong.
    pub reasons: Vec<String>,
}

impl Health {
    /// How the whole is, given each of its parts.
    #[must_use]
    pub fn of(at: i64, checks: Vec<Check>) -> Self {
        let mut status = Condition::Healthy;
        let mut reasons = Vec::new();
        for check in &checks {
            if check.status == Condition::Healthy {
                continue;
            }
            reasons.push(format!("{}: {}", check.component, check.detail));
            if check.status == Condition::Unhealthy && check.critical {
                status = Condition::Unhealthy;
            } else if status == Condition::Healthy {
                status = Condition::Degraded;
            }
        }
        Self {
            status,
            checked_at_epoch_ms: at,
            checks,
            reasons,
        }
    }
}
