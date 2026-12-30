//! The program itself, started as a service or a script starts it: with nobody to press a key.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

/// The program with this file, and nothing of whoever runs the tests.
fn program(file: &str) -> Command {
    let mut program = Command::new(env!("CARGO_BIN_EXE_octane"));
    for name in ["HOST", "PORT", "USER", "PASSWORD", "NAME"] {
        program.env_remove(format!("OCTANE_DB_{name}"));
        program.env_remove(format!("POLARIS_DB_{name}"));
    }
    program
        .env("OCTANE_CONFIG", file)
        .env_remove("OCTANE_BIND")
        .env_remove("POLARIS_BIND")
        .env_remove("RUST_LOG")
        .stdin(Stdio::null());
    program
}

fn start(file: &str) -> Output {
    program(file).output().unwrap()
}

#[test]
fn whatever_is_wrong_is_said_without_waiting_for_a_key() {
    let output = start("no such file.ini");
    let said = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(said.contains("no such file.ini cannot be read"), "{said}");
}

#[test]
fn a_database_that_is_not_there_is_named_with_the_file_that_says_so() {
    // Free a moment ago, so nothing listens there.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("nobody.ini");
    fs::write(&file, format!("db.hostname=127.0.0.1\ndb.port={port}\n")).unwrap();
    let output = start(file.to_str().unwrap());
    let said = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(
        said.contains("could not be reached") && said.contains("nobody.ini right?"),
        "{said}"
    );
    assert!(!said.contains('\u{1b}'), "{said:?}");
}

#[cfg(unix)]
#[test]
fn it_closes_when_it_is_asked_to_before_it_is_open() {
    // Somebody answers, and never says anything, so the hotel goes on opening.
    let database = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = database.local_addr().unwrap().port();
    let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("silent.ini");
    fs::write(&file, format!("db.hostname=127.0.0.1\ndb.port={port}\n")).unwrap();
    let hotel = program(file.to_str().unwrap())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let _line = database.accept().unwrap();
    let asked = Command::new("kill")
        .args(["-TERM", &hotel.id().to_string()])
        .status()
        .unwrap();
    assert!(asked.success());
    let output = hotel.wait_with_output().unwrap();
    let said = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{said}");
    assert!(said.contains("before it was open"), "{said}");
}
