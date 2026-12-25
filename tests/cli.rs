//! CLI end-to-end tests using assert_cmd against the real binary.

use assert_cmd::Command;
use predicates::prelude::*;
use std::net::TcpListener;

fn portnet() -> Command {
    Command::cargo_bin("portnet").expect("portnet binary")
}

#[test]
fn version_flag() {
    portnet()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains(format!(
            "portnet {}",
            env!("CARGO_PKG_VERSION")
        )));
}

#[test]
fn version_subcommand() {
    portnet()
        .arg("version")
        .assert()
        .success()
        .stdout(predicate::str::contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn help_works() {
    portnet()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Usage:"));
}

#[test]
fn list_human_output() {
    portnet()
        .arg("list")
        .assert()
        .success()
        .stderr(predicate::str::contains("sockets"));
}

#[test]
fn list_json_is_array() {
    let assert = portnet().arg("list").arg("--json").assert().success();
    let out = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&out).expect("valid json");
    assert!(parsed.is_array());
}

#[test]
fn list_csv_has_header() {
    portnet()
        .arg("list")
        .arg("--csv")
        .assert()
        .success()
        .stdout(predicate::str::contains("pid,process,local_port"));
}

#[test]
fn list_protocol_filter() {
    portnet()
        .arg("list")
        .arg("--protocol")
        .arg("tcp")
        .arg("--json")
        .assert()
        .success();
}

#[test]
fn list_bad_state_errors() {
    portnet()
        .arg("list")
        .arg("--state")
        .arg("not_a_state")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown state"));
}

#[test]
fn port_command_finds_own_listener() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    portnet()
        .arg("port")
        .arg(port.to_string())
        .arg("--json")
        .assert()
        .success();
}

#[test]
fn port_out_of_range_rejected() {
    portnet().arg("port").arg("99999").assert().failure();
}

#[test]
fn inspect_self_pid() {
    let pid = std::process::id().to_string();
    // The test process owns no sockets necessarily, but inspect must succeed
    // for a live PID.
    portnet().arg("inspect").arg(&pid).assert().success();
}

#[test]
fn inspect_missing_pid_fails() {
    portnet()
        .arg("inspect")
        .arg("999999")
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

#[test]
fn info_command() {
    portnet()
        .arg("info")
        .assert()
        .success()
        .stdout(predicate::str::contains("PortNet"));
}

#[test]
fn completion_generates() {
    for shell in ["bash", "zsh", "fish", "powershell"] {
        portnet().arg("completion").arg(shell).assert().success();
    }
}

#[test]
fn kill_requires_target() {
    portnet().arg("kill").assert().failure();
}

#[test]
fn kill_noninteractive_without_yes_refuses() {
    // Spawn a listener on an ephemeral port, then attempt kill without --yes.
    // stdin is not a tty under assert_cmd, so it must refuse safely.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    portnet()
        .arg("kill")
        .arg(port.to_string())
        .assert()
        .failure()
        .stderr(predicate::str::contains("non-interactive"));
}

#[test]
fn quiet_list_outputs_lines() {
    portnet().arg("list").arg("--quiet").assert().success();
}
