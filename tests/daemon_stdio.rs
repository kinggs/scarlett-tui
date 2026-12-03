use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

/// A fresh, empty state folder, so a test run never writes the real log.
fn temp_state_home(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("scarlett-tui-it-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).expect("temp state folder");
    d
}

#[test]
fn daemon_handles_fragmented_stdin_and_stale_set_rejection() {
    let bin = env!("CARGO_BIN_EXE_scarlett-tui");
    let state_home = temp_state_home("daemon");
    let mut child = Command::new(bin)
        .args(["--daemon", "--card", "999"])
        .env("XDG_STATE_HOME", &state_home)
        .env_remove("SCARLETT_TUI_LOG")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn scarlett-tui --daemon");

    let mut stdin = child.stdin.take().expect("stdin pipe");
    let stdout = child.stdout.take().expect("stdout pipe");
    let mut reader = BufReader::new(stdout);

    // First line: initial disconnected state snapshot
    let mut line = String::new();
    let n = reader.read_line(&mut line).expect("read initial state");
    assert!(n > 0, "expected initial state line");
    let v: serde_json::Value = serde_json::from_str(&line).expect("valid json");
    assert_eq!(v["type"], "state");
    assert_eq!(v["connected"], false);

    // Send a fragmented `refresh\n` command across separate pipe writes.
    stdin.write_all(b"ref").expect("write part 1");
    stdin.flush().expect("flush part 1");
    thread::sleep(Duration::from_millis(80));
    stdin.write_all(b"resh\n").expect("write part 2");
    stdin.flush().expect("flush part 2");

    line.clear();
    let n = reader.read_line(&mut line).expect("read refresh response");
    assert!(n > 0, "expected response to fragmented refresh");
    let v: serde_json::Value = serde_json::from_str(&line).expect("valid json");
    assert_eq!(v["type"], "state");

    // Send a `set` with a bogus generation -> should emit an error payload cleanly.
    stdin
        .write_all(b"set 1 1 99999\n")
        .expect("write stale set");
    stdin.flush().expect("flush stale set");

    line.clear();
    let n = reader.read_line(&mut line).expect("read error response");
    assert!(n > 0, "expected error response");
    let v: serde_json::Value = serde_json::from_str(&line).expect("valid json");
    assert_eq!(v["type"], "error");

    // Close stdin -> daemon must exit cleanly with status 0.
    drop(stdin);
    let status = child.wait().expect("wait for daemon exit");
    assert!(status.success(), "daemon should exit 0 on EOF: {status}");

    // The event log, on by default: start, the rejected set, stdin EOF.
    let log = fs::read_to_string(state_home.join("scarlett-tui/scarlett-tui.log"))
        .expect("the daemon wrote its log");
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 3, "{log}");
    assert!(lines[0].contains(" INFO  daemon["), "{log}");
    assert!(lines[0].contains("started (scarlett-tui "), "{log}");
    assert!(
        lines[1].contains(" WARN  daemon[") && lines[1].contains("stale set #1 rejected"),
        "{log}"
    );
    assert!(lines[2].ends_with("stdin reached EOF; stopped"), "{log}");
    assert!(
        !log.contains(&state_home.display().to_string()),
        "no paths in the log"
    );
    let _ = fs::remove_dir_all(&state_home);
}

#[test]
fn log_off_and_one_shot_commands_write_nothing() {
    let bin = env!("CARGO_BIN_EXE_scarlett-tui");
    let state_home = temp_state_home("quiet");
    let status = Command::new(bin)
        .args(["--json", "--card", "999"])
        .env("XDG_STATE_HOME", &state_home)
        .env_remove("SCARLETT_TUI_LOG")
        .stdout(Stdio::null())
        .status()
        .expect("run --json");
    assert_eq!(status.code(), Some(1), "no card 999");
    let mut child = Command::new(bin)
        .args(["--daemon", "--card", "999"])
        .env("XDG_STATE_HOME", &state_home)
        .env("SCARLETT_TUI_LOG", "off")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .expect("spawn daemon");
    assert!(child.wait().expect("daemon exits on EOF").success());
    assert!(
        !state_home.join("scarlett-tui").exists(),
        "--json and SCARLETT_TUI_LOG=off make no log folder"
    );
    let _ = fs::remove_dir_all(&state_home);
}

#[test]
fn report_without_a_card_still_prints_and_exits_like_json() {
    let bin = env!("CARGO_BIN_EXE_scarlett-tui");
    let state_home = temp_state_home("report");
    let log_dir = state_home.join("scarlett-tui");
    fs::create_dir_all(&log_dir).unwrap();
    let old: String = (0..250).map(|i| format!("old line {i}\n")).collect();
    fs::write(log_dir.join("scarlett-tui.log.1"), old).unwrap();
    fs::write(log_dir.join("scarlett-tui.log"), "newest line\n").unwrap();

    let out = Command::new(bin)
        .args(["--report", "--card", "999"])
        .env("XDG_STATE_HOME", &state_home)
        .env_remove("SCARLETT_TUI_LOG")
        .output()
        .expect("run --report");
    assert_eq!(out.status.code(), Some(1), "no card: the --json exit code");
    let text = String::from_utf8(out.stdout).expect("utf-8");
    for want in [
        "===== scarlett-tui report =====",
        "No Focusrite card 999 found.",
        "\"connected\":false",
        "No dump: no card.",
        "===== Event log (last 200 lines of $XDG_STATE_HOME/scarlett-tui/scarlett-tui.log) =====",
        "old line 51\n",
        "newest line\n\n===== End of report =====\n",
    ] {
        assert!(text.contains(want), "{want:?} in\n{text}");
    }
    assert!(!text.contains("old line 50\n"), "only the last 200 lines");
    assert!(
        !text.contains(&state_home.display().to_string()),
        "no paths"
    );
    let _ = fs::remove_dir_all(&state_home);
}

/// Only the interactive TUI names the terminal window (`WINDOW_TITLE` in
/// `src/ui/mod.rs`). Every other mode writes no escape sequence at all:
/// not the title, nor its push or pop. Their stdout is a pipe here; the
/// title code is reached only from `ui::run_tui`.
#[test]
fn non_tui_modes_write_no_escape_sequences() {
    let bin = env!("CARGO_BIN_EXE_scarlett-tui");
    let state_home = temp_state_home("notitle");
    let modes: &[&[&str]] = &[
        &["--version"],
        &["--list"],
        &["--list", "--json"],
        &["--json", "--card", "999"],
        &["--daemon", "--card", "999"],
        &["--meters", "1", "--card", "999"],
        &["--report", "--card", "999"],
        &["--snapshot", "--card", "999"],
        &["--snapshot-dir"],
        &["--agent-brief"],
        &["--json-doc"],
    ];
    for args in modes {
        let out = Command::new(bin)
            .args(*args)
            .env("XDG_STATE_HOME", &state_home)
            .env("SCARLETT_TUI_LOG", "off")
            .stdin(Stdio::null())
            .output()
            .expect("run scarlett-tui");
        for (name, bytes) in [("stdout", &out.stdout), ("stderr", &out.stderr)] {
            assert!(
                !bytes.contains(&0x1b),
                "{args:?} wrote an escape sequence to {name}"
            );
        }
    }
    let _ = fs::remove_dir_all(&state_home);
}
