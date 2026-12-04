//! rexia comes back after the network drops for a while, as it does when a laptop sleeps
//! or loses Wi-Fi: packets vanish without a reset, and the server gives up on the client.
//!
//! Needs a network the test can cut, so it runs only when given one:
//! - REXIA_TEST_SERVER: the Rex server, for setting up the session;
//! - REXIA_TEST_RELAY: a TCP address that reaches the same server;
//! - REXIA_TEST_CUT and REXIA_TEST_RESTORE: shell commands that drop every packet to and
//!   from the relay, and stop dropping them;
//! - REXIA_TEST_OUTAGE: how many seconds the network stays down (default 60).
//!
//! In a user and network namespace (`unshare -rn`) these can be a socat relay and
//! nftables rules; see the commit that added this test.
mod common;

use common::{Harness, Sessions};
use rexia::rex::host::Connection;
use std::time::{Duration, Instant};

fn shell(command: &str) {
    let status = std::process::Command::new("sh")
        .args(["-c", command])
        .status()
        .unwrap();
    assert!(status.success(), "{command} failed");
}

fn watch(h: &mut Harness, seconds: u64, label: &str) {
    let until = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < until {
        let connection = h.host.snapshot().connection;
        println!("{label}: {connection:?}");
        for _ in 0..20 {
            h.pump();
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

#[test]
fn reconnects_after_the_network_comes_back() {
    let (Some(address), Ok(relay), Ok(cut), Ok(restore)) = (
        common::server(),
        std::env::var("REXIA_TEST_RELAY"),
        std::env::var("REXIA_TEST_CUT"),
        std::env::var("REXIA_TEST_RESTORE"),
    ) else {
        return;
    };
    let outage: u64 = std::env::var("REXIA_TEST_OUTAGE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60);
    let control = common::connect(&address);
    let sessions = Sessions::create(&control, "rexia-reconnect");
    let mut h = Harness::open(&relay, &sessions.ids[0], 1000., 700.);
    h.wait("the connection", |m| {
        matches!(m.connection, Connection::Connected).then_some(())
    });
    h.wait("the shell", |m| {
        (!common::focused_text(m).trim().is_empty()).then_some(())
    });

    // A quiet connection stays up past the keepalive's 40 s: the server answers its pings.
    let epoch = h.host.snapshot().epoch;
    watch(&mut h, 50, "idle");
    assert_eq!(
        h.host.snapshot().epoch,
        epoch,
        "an idle connection reconnected"
    );

    shell(&cut);
    watch(&mut h, outage, "down");
    shell(&restore);

    // Back within a minute: the pane answers what's typed in it.
    let deadline = Instant::now() + Duration::from_secs(60);
    let marker = "back-after-outage";
    let mut typed: Option<Instant> = None;
    loop {
        let model = h.host.snapshot();
        // The echo's output, not the command line typed.
        if common::focused_text(&model)
            .lines()
            .any(|line| line.trim() == marker)
        {
            break;
        }
        // Typing into a connection that only looks alive goes nowhere, so try again.
        if matches!(model.connection, Connection::Connected)
            && typed.is_none_or(|at| at.elapsed() > Duration::from_secs(10))
        {
            h.type_text(&format!("echo {marker}"));
            h.press("enter");
            typed = Some(Instant::now());
        }
        println!("up: {:?}", model.connection);
        assert!(
            Instant::now() < deadline,
            "rexia didn't come back within a minute: {:?}",
            model.connection
        );
        for _ in 0..20 {
            h.pump();
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
