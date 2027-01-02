//! What is left in the log of a program in which something goes wrong. It is another process, as there is one log in each.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::env;
use std::panic::catch_unwind;
use std::process::Command;

use octane_server::{problems, reporting};

const GOES_WRONG: &str = "OCTANE_TEST_GOES_WRONG";

#[test]
fn a_panic_is_in_the_log_with_where_it_was() {
    if env::var_os(GOES_WRONG).is_some() {
        reporting::begin(false);
        let _about = tracing::error_span!("packet", header = 2312).entered();
        assert!(catch_unwind(|| panic!("not\nmeant")).is_err());
        tracing::warn!("odd");
        tracing::warn!("odd as well");
        problems::sum_up();
        return;
    }
    let output = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "a_panic_is_in_the_log_with_where_it_was",
            "--nocapture",
        ])
        .env(GOES_WRONG, "1")
        .env_remove("RUST_LOG")
        .output()
        .unwrap();
    let said = String::from_utf8(output.stdout).unwrap();
    let found = |what: &str| {
        let line = said.lines().find(|line| line.contains(what));
        line.unwrap_or_else(|| panic!("{what} in {said}"))
    };
    let panic = found("ERROR packet{header=2312}: panic: a fault in the program itself");
    assert!(
        panic.contains("panicked_at=crates/server/tests/problems.rs:"),
        "{panic}"
    );
    assert!(panic.contains(r#"why="not\nmeant""#), "{panic}");
    let sum = found("what went wrong");
    assert!(sum.contains("errors=1 warnings=2"), "{sum}");
    assert!(
        sum.contains("ERROR 1x crates/server/tests/problems.rs:"),
        "{sum}"
    );
    assert!(
        output.stderr.is_empty()
            || !String::from_utf8_lossy(&output.stderr).contains("panicked at")
    );
}
