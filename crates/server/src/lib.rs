//! The hotel: everything the other crates do, joined into something a client can log in to.
//!
//! - [`server`] puts a [`Hotel`] behind the network and runs it.
//! - [`hotel`] knows who is in and where, and decides what comes of what they ask.
//! - [`session`], [`account`], [`room`], [`furniture`], [`bot`], [`pet`], [`wired`], [`chat`],
//!   [`navigator`], [`friend`], [`achievement`] and [`command`] are what it deals in. Each keeps what belongs to it together: its data, the packets a client is told of it in,
//!   and how it is read from the database.
//! - [`reception`] is where web pages ask for a ticket, before anybody is in, and [`rcon`] where the hotel's own website
//!   has things done.
//! - [`store`] is what is asked of the database, and who goes and asks.
//! - [`house`] is the hotel's own settings, and [`knowledge`] what else it reads before it opens.
//!
//! # Who waits for whom
//!
//! Nobody. The network's tasks, the hotel's thread, the rooms' workers and the database's clerks
//! each own what they work on, and only send each other messages:
//!
//! ```text
//! network ──events──▶ hotel ──commands──▶ rooms
//!    ▲                ▲ │ ▲                │ │
//!    │                │ │ └──visits ended,─┘ │
//!    │                │ │  furniture changed │
//!    │        answers │ ▼ questions          │
//!    │                desk ◀──▶ database     │
//!    └───────────────packets─────────────────┘
//! ```
//!
//! Beside them the [studio](furniture::drawing::Studio) looks into the drawings of furniture the hotel's thread
//! names to it, and notes with each piece which ways it can face.

#![forbid(unsafe_code)]

pub mod account;
pub mod achievement;
pub mod arcade;
pub mod badge;
pub mod bot;
pub mod bundle;
pub mod calendar;
pub mod camera;
pub mod campaign;
pub mod chat;
pub mod chest;
pub mod cinema;
pub mod clothing;
pub mod club;
pub mod collectible;
pub mod command;
pub mod commons;
pub mod composer;
pub mod config;
pub mod contest;
pub mod craft;
pub mod date;
pub mod earnings;
pub mod effect;
pub mod emblem;
pub mod event;
pub mod finery;
pub mod friend;
pub mod front;
pub mod furniture;
pub mod gamedata;
pub mod games;
pub mod gauges;
pub mod goal;
pub mod guide;
pub mod guild;
pub mod habbicon;
pub mod habits;
pub mod handout;
pub mod hotel;
pub mod house;
pub mod housekeeping;
pub mod insignia;
mod inventory;
mod json;
pub mod knowledge;
pub mod lending;
pub mod likeness;
pub mod link;
pub mod livecam;
pub mod looks;
pub mod market;
pub mod mention;
pub mod moderation;
pub mod music;
pub mod naming;
pub mod navigator;
pub mod newcomer;
mod order;
pub mod pages;
pub mod permission;
pub mod pet;
pub mod picnic;
pub mod poll;
pub mod prize;
pub mod problems;
pub mod profile;
pub mod promise;
pub mod purse;
pub mod quest;
pub mod raid;
pub mod rcon;
pub mod reception;
pub mod recycler;
pub mod refit;
pub mod reporting;
pub mod respect;
pub mod returning;
pub mod room;
#[doc(hidden)]
pub mod sample;
pub mod server;
pub mod session;
pub mod shop;
pub mod soundboard;
pub mod standing;
pub mod store;
pub mod stress;
pub mod studio;
pub mod sundry;
pub mod talent;
pub mod task;
pub mod track;
pub mod trade;
pub mod translation;
pub mod treasure;
pub mod upgrade;
pub mod video;
pub mod voucher;
pub mod website;
pub mod wheel;
pub mod whisper;
pub mod wired;

pub use hotel::Hotel;
pub use house::{House, Settings};
pub use knowledge::Knowledge;
pub use server::{Doors, RunError, Window, run};

/// Which release this is, as in `1.04`. Whoever builds it for themselves has what `Cargo.toml` says instead.
///
/// `release.yml` numbers them, and tells it to the compiler in `OCTANE_VERSION`. Cargo knows no versions of two parts.
pub const VERSION: &str = match option_env!("OCTANE_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};
