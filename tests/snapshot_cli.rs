//! `--snapshot`, `--snapshot --follow` and `--snapshot-dir` on the real
//! binary, with `--card 999` so no device is needed, in a temporary state
//! folder. Where PipeWire runs (a desktop), its tools really run; in CI
//! they are missing and the files say so.

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_scarlett-tui");
const FILES: [&str; 3] = ["state.json", "pipewire.json", "meters.json"];

fn temp_state_home(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("scarlett-tui-snap-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).expect("temp state folder");
    d
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).expect("read")).expect("valid JSON")
}

fn mode(p: &Path) -> u32 {
    fs::metadata(p).unwrap().permissions().mode() & 0o777
}

/// No USB serial of any sound card on this machine is in `dir`'s files.
fn assert_no_serial(dir: &Path) {
    let Ok(cards) = fs::read_dir("/sys/class/sound") else {
        return;
    };
    for card in cards.flatten() {
        let Ok(serial) = fs::read_to_string(card.path().join("device/../serial")) else {
            continue;
        };
        let serial = serial.trim();
        if serial.len() < 4 {
            continue;
        }
        for f in FILES {
            let text = fs::read_to_string(dir.join(f)).unwrap();
            // Never print the serial: say only which file.
            assert!(!text.contains(serial), "{f} holds a card's USB serial");
        }
    }
}

#[test]
fn one_shot_without_a_device_writes_a_disconnected_snapshot() {
    let home = temp_state_home("once");
    let out = Command::new(BIN)
        .args(["--snapshot", "--card", "999"])
        .env("XDG_STATE_HOME", &home)
        .env_remove("SCARLETT_TUI_LOG")
        .stdin(Stdio::null())
        .output()
        .expect("run --snapshot");
    assert!(out.status.success(), "exit {:?}", out.status);
    let dir = home.join("scarlett-tui/snapshot");
    let stdout = String::from_utf8(out.stdout).unwrap();
    let mut lines = stdout.lines();
    assert_eq!(lines.next(), Some(dir.to_str().unwrap()), "{stdout}");
    assert!(
        lines.next().is_some_and(|l| l.starts_with("findings: ")),
        "{stdout}"
    );
    assert_eq!(mode(&dir), 0o700);
    for f in FILES {
        let p = dir.join(f);
        assert_eq!(mode(&p), 0o600, "{f}");
        let v = read_json(&p);
        assert!(v["updated"].as_str().unwrap().ends_with('Z'), "{f}");
        assert!(v["interval_secs"].is_null(), "{f}: one shot");
    }
    let state = read_json(&dir.join("state.json"));
    assert_eq!(state["type"], "snapshot_state");
    assert_eq!(state["exit_code"], 1, "no card 999");
    assert_eq!(state["state"]["connected"], false);
    let meters = read_json(&dir.join("meters.json"));
    assert_eq!(meters["meters"]["type"], "meters_peak");
    let pw = read_json(&dir.join("pipewire.json"));
    assert!(pw.get("card").is_none());
    assert!(pw["findings"].is_array());
    let names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names.len(), 3, "no temporary file left: {names:?}");
    assert_no_serial(&dir);
    // A one-shot command logs only at debug: no log at the default level.
    assert!(!home.join("scarlett-tui/scarlett-tui.log").exists());
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn snapshot_dir_prints_the_folder_and_touches_nothing() {
    let home = temp_state_home("dir");
    let out = Command::new(BIN)
        .arg("--snapshot-dir")
        .env("XDG_STATE_HOME", &home)
        .output()
        .expect("run --snapshot-dir");
    assert!(out.status.success());
    let want = format!("{}\n", home.join("scarlett-tui/snapshot").display());
    assert_eq!(String::from_utf8(out.stdout).unwrap(), want);
    assert!(!home.join("scarlett-tui").exists(), "nothing made");
    let _ = fs::remove_dir_all(&home);
}

fn spawn_follower(home: &Path) -> Child {
    Command::new(BIN)
        .args(["--snapshot", "--follow", "--card", "999"])
        .env("XDG_STATE_HOME", home)
        .env_remove("SCARLETT_TUI_LOG")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn --snapshot --follow")
}

fn wait_until(what: &str, secs: u64, mut ok: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ok() {
        assert!(
            start.elapsed() < Duration::from_secs(secs),
            "timed out: {what}"
        );
        thread::sleep(Duration::from_millis(50));
    }
}

fn wait_exit(child: &mut Child, secs: u64) -> std::process::ExitStatus {
    let start = Instant::now();
    loop {
        if let Some(st) = child.try_wait().unwrap() {
            return st;
        }
        if start.elapsed() > Duration::from_secs(secs) {
            let _ = child.kill();
            panic!("the follower did not stop within {secs} s");
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// It rewrites the files with a new `updated`, says its interval, and
/// stops with exit 0 when its piped stdin closes, leaving the files.
#[test]
fn follower_refreshes_and_stops_when_stdin_closes() {
    let home = temp_state_home("follow");
    let state = home.join("scarlett-tui/snapshot/state.json");
    let mut child = spawn_follower(&home);
    wait_until("first snapshot", 15, || state.exists());
    let first = read_json(&state);
    assert_eq!(first["interval_secs"], 2);
    wait_until("a second snapshot", 15, || {
        read_json(&state)["updated"] != first["updated"]
    });
    // Its log says it started, at info, without a path.
    let log = fs::read_to_string(home.join("scarlett-tui/scarlett-tui.log")).unwrap();
    assert!(log.contains("snapshot follower started"), "{log}");
    assert!(!log.contains(home.to_str().unwrap()), "{log}");
    // Nothing per cycle: only its own lines, at info.
    assert!(
        log.lines().all(|l| l.contains(" INFO  cli[")),
        "only the follower's own lines:\n{log}"
    );

    drop(child.stdin.take());
    let status = wait_exit(&mut child, 10);
    assert!(status.success(), "{status}");
    assert!(state.exists(), "the last files stay");
    let log = fs::read_to_string(home.join("scarlett-tui/scarlett-tui.log")).unwrap();
    assert!(
        log.contains("snapshot follower stopped (stdin closed)"),
        "{log}"
    );
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn follower_stops_on_sigterm() {
    let home = temp_state_home("term");
    let state = home.join("scarlett-tui/snapshot/state.json");
    let mut child = spawn_follower(&home);
    // Keep stdin open, so only the signal can stop it.
    let mut stdin = child.stdin.take().unwrap();
    wait_until("first snapshot", 15, || state.exists());
    let kill = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()
        .expect("kill");
    assert!(kill.success());
    let status = wait_exit(&mut child, 10);
    assert!(status.success(), "{status}");
    let _ = stdin.write_all(b"");
    let _ = fs::remove_dir_all(&home);
}
