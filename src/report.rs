//! `scarlett-tui --report`: one plain-text document for a bug report.
//!
//! It gathers what the maintainer needs to reproduce a fault: the version,
//! the kernel release, the card, the `--json` snapshot, an `alsactl store`
//! dump of every control, and the last lines of the event log. It prints to
//! stdout and exits, so `scarlett-tui --report > scarlett-report.txt` and an
//! agent reading stdout both work.
//!
//! The device name is blanked by default. The large Gen 4 interfaces keep a
//! user-set name in a MIXER control named `Name` (type BYTES) that may hold
//! part of the serial number; its value becomes zeros of the same length.
//! `--keep-name` keeps it. The `--json` snapshot never carries it: the
//! program does not read BYTES controls (`describe_and_read` skips them).
//!
//! `alsactl store` reads controls through the control interface only, like
//! the rest of the program. It runs with a bounded timeout, and its absence or
//! failure is reported in the document, never as a failed report.

use crate::alsa_ctl::CardEntry;
use crate::daemon;
use crate::log;
use std::fs;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Log lines included: enough for the minutes before a fault, small enough
/// to attach (about 25 KB).
pub const LOG_TAIL_LINES: usize = 200;
/// Longest `alsactl store` may take. A large FCP device dumps in well under
/// a second ⚠ (measured only on a Scarlett 4i4 Gen 3).
const ALSACTL_TIMEOUT: Duration = Duration::from_secs(10);

/// What happened to the device name in the dump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameStatus {
    /// Its value was replaced with this many zero bytes.
    Blanked(usize),
    /// `--keep-name`: left as it is.
    Kept,
    /// The dump has no MIXER `Name` control of type BYTES.
    Absent,
}

/// Replace the value of every MIXER control named `Name` of type BYTES in an
/// `alsactl store` dump with zeros of the same length. Every other line is
/// returned unchanged, including its line ending.
pub fn blank_device_name(dump: &str) -> (String, NameStatus) {
    let mut out = String::with_capacity(dump.len());
    let mut block: Vec<&str> = Vec::new();
    let mut depth = 0i32;
    let mut blanked = 0usize;
    let mut found = false;
    for line in dump.split_inclusive('\n') {
        if block.is_empty() {
            let t = line.trim();
            if t.starts_with("control.") && t.ends_with('{') {
                block.push(line);
                depth = brace_delta(line);
            } else {
                out.push_str(line);
            }
            continue;
        }
        block.push(line);
        depth += brace_delta(line);
        if depth <= 0 {
            match blank_block(&block) {
                Some((text, bytes)) => {
                    found = true;
                    blanked += bytes;
                    out.push_str(&text);
                }
                None => block.iter().for_each(|l| out.push_str(l)),
            }
            block.clear();
        }
    }
    // An unterminated block is passed through as it was.
    block.iter().for_each(|l| out.push_str(l));
    let status = if found {
        NameStatus::Blanked(blanked)
    } else {
        NameStatus::Absent
    };
    (out, status)
}

/// `{` minus `}` on one line, outside quotes.
fn brace_delta(line: &str) -> i32 {
    let mut quote: Option<char> = None;
    let mut delta = 0;
    for c in line.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, '{') => delta += 1,
            (None, '}') => delta -= 1,
            (None, '#') => break,
            _ => {}
        }
    }
    delta
}

/// The key and the rest of a `key value` line, trimmed.
fn key_value(line: &str) -> (&str, &str) {
    let t = line.trim();
    match t.split_once(char::is_whitespace) {
        Some((k, v)) => (k, v.trim()),
        None => (t, ""),
    }
}

fn unquote(v: &str) -> &str {
    v.trim_matches(|c| c == '\'' || c == '"')
}

/// `Some((blanked block, bytes))` for a MIXER `Name` BYTES control block.
fn blank_block(block: &[&str]) -> Option<(String, usize)> {
    let fields: Vec<(&str, &str)> = block.iter().map(|l| key_value(l)).collect();
    let has = |key: &str, val: &str| fields.iter().any(|&(k, v)| k == key && unquote(v) == val);
    if !(has("iface", "MIXER") && has("name", "Name") && has("type", "BYTES")) {
        return None;
    }
    let mut bytes = 0;
    let mut text = String::new();
    for line in block {
        let (key, val) = key_value(line);
        if key == "value" {
            // One hex string, two digits per byte: `value '5363...'`.
            let hex = unquote(val);
            bytes += hex.len() / 2;
            let zeros: String = val
                .chars()
                .map(|c| if c.is_ascii_hexdigit() { '0' } else { c })
                .collect();
            text.push_str(&replace_value(line, val, &zeros));
        } else if key.starts_with("value.") {
            // One number per byte: `value.0 83`.
            bytes += 1;
            text.push_str(&replace_value(line, val, "0"));
        } else {
            text.push_str(line);
        }
    }
    Some((text, bytes))
}

/// `line` with its value `old` replaced by `new`, keeping indent and ending.
fn replace_value(line: &str, old: &str, new: &str) -> String {
    match line.rfind(old) {
        Some(at) => format!("{}{new}{}", &line[..at], &line[at + old.len()..]),
        None => line.to_string(),
    }
}

/// Run `program args` with stdout and stderr captured, killed after
/// `timeout`. The same pattern `pipewire.rs` uses for `pw-link`.
pub(crate) fn run_bounded(
    program: &str,
    args: &[&str],
    timeout: Duration,
) -> Result<String, String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => format!("{program} is not installed"),
            _ => format!("could not run {program}: {e}"),
        })?;
    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let out_thread = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(s) = stdout_pipe.as_mut() {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });
    let err_thread = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(s) = stderr_pipe.as_mut() {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Ok(st),
            Ok(None) if start.elapsed() >= timeout => {
                break Err(format!("{program} timed out after {} s", timeout.as_secs()));
            }
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(e) => break Err(format!("{program} wait failed: {e}")),
        }
    };
    if status.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let stdout = out_thread.join().unwrap_or_default();
    let stderr = err_thread.join().unwrap_or_default();
    let status = status?;
    if !status.success() {
        let first = String::from_utf8_lossy(&stderr)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        return Err(format!("{program} exited with {status}: {first}"));
    }
    Ok(String::from_utf8_lossy(&stdout).into_owned())
}

/// The kernel release, never the hostname.
fn kernel_release() -> String {
    if let Ok(s) = fs::read_to_string("/proc/sys/kernel/osrelease") {
        return s.trim().to_string();
    }
    run_bounded("uname", &["-r"], Duration::from_secs(2))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|e| format!("unknown ({e})"))
}

/// The pieces of a report, gathered before any of it is written.
pub struct Parts {
    pub version: String,
    pub kernel: String,
    pub card: Option<CardEntry>,
    pub card_requested: Option<u32>,
    /// Why the card could not be opened, when it was found but not read.
    pub unopened: Option<String>,
    pub snapshot: String,
    /// `Ok(dump)` with the name already handled, or why there is none.
    pub dump: Result<String, String>,
    pub name: NameStatus,
    pub log_place: String,
    pub log_off: bool,
    pub log_lines: Vec<String>,
}

fn header(out: &mut String, title: &str) {
    out.push_str(&format!("\n===== {title} =====\n"));
}

/// The document, from its parts.
pub fn render(p: &Parts) -> String {
    let mut out = String::new();
    out.push_str("===== scarlett-tui report =====\n");
    out.push_str(
        "Review this file before posting it. It holds the scarlett-tui version,\n\
         the kernel release, the Focusrite card, the --json snapshot, an\n\
         `alsactl store` dump of every control on the card, and the last lines\n\
         of the event log. It holds no serial number, hostname, username or\n\
         home path by design; check anyway.\n",
    );
    let name = match p.name {
        NameStatus::Blanked(bytes) => format!(
            "Device name: BLANKED. The `Name` control's value ({bytes} bytes) is replaced\n\
             with zeros, because it may hold part of the serial number.\n\
             `scarlett-tui --report --keep-name` keeps it."
        ),
        NameStatus::Kept => {
            "Device name: KEPT (--keep-name). The `Name` control's value is in the\n\
             dump and may hold part of the serial number."
                .to_string()
        }
        NameStatus::Absent if p.dump.is_ok() => {
            "Device name: this card has no `Name` control, so nothing was blanked.".to_string()
        }
        NameStatus::Absent => "Device name: there is no dump, so nothing to blank.".to_string(),
    };
    out.push('\n');
    out.push_str(&name);
    out.push('\n');

    header(&mut out, "Version");
    out.push_str(&format!("scarlett-tui {}\n", p.version));

    header(&mut out, "Kernel");
    out.push_str(&format!("{}\n", p.kernel));

    header(&mut out, "Card");
    match &p.card {
        Some(c) => {
            out.push_str(&format!(
                "{}\n",
                serde_json::to_string(c).unwrap_or_default()
            ));
            if let Some(why) = &p.unopened {
                out.push_str(&format!("{why}\n"));
            }
        }
        None => out.push_str(&match p.card_requested {
            Some(n) => format!("No Focusrite card {n} found.\n"),
            None => "No Focusrite card found.\n".to_string(),
        }),
    }

    header(&mut out, "--json snapshot");
    out.push_str(&p.snapshot);
    out.push('\n');

    match &p.card {
        Some(c) => header(&mut out, &format!("alsactl store (card {})", c.index)),
        None => header(&mut out, "alsactl store"),
    }
    match &p.dump {
        Ok(d) => {
            out.push_str(d);
            if !d.ends_with('\n') {
                out.push('\n');
            }
        }
        Err(why) => {
            out.push_str(&format!("No dump: {why}.\n"));
            if let Some(c) = &p.card {
                out.push_str(&format!(
                    "To make one by hand: alsactl --file scarlett-state.txt store {}\n\
                     Then blank or delete the `Name` control before posting it.\n",
                    c.index
                ));
            }
        }
    }

    header(
        &mut out,
        &format!("Event log (last {LOG_TAIL_LINES} lines of {})", p.log_place),
    );
    if p.log_off {
        out.push_str(&format!(
            "Logging is off ({}=off). Lines below, if any, are from before.\n",
            log::ENV_VAR
        ));
    }
    if p.log_lines.is_empty() {
        out.push_str("The log is empty or absent.\n");
    }
    for l in &p.log_lines {
        out.push_str(l);
        out.push('\n');
    }
    header(&mut out, "End of report");
    out
}

/// Gather the parts from this machine. Read-only: the control interface
/// through `--json`'s code and `alsactl store`, and the log file.
fn gather(card_override: Option<u32>, keep_name: bool) -> (i32, Parts) {
    let daemon::SnapshotDocument {
        code,
        card,
        unopened,
        line: snapshot,
    } = daemon::snapshot_document(card_override);
    let (dump, name) = match &card {
        // alsactl opens the same control device, so it would fail the same way.
        Some(_) if unopened.is_some() => (
            Err("the card's control device cannot be opened".into()),
            NameStatus::Absent,
        ),
        Some(c) => {
            let idx = c.index.to_string();
            match run_bounded(
                "alsactl",
                &["-L", "--file", "-", "store", &idx],
                ALSACTL_TIMEOUT,
            ) {
                Ok(d) if d.trim().is_empty() => (
                    Err("alsactl store printed nothing".into()),
                    NameStatus::Absent,
                ),
                Ok(d) if keep_name => (Ok(d), NameStatus::Kept),
                Ok(d) => {
                    let (d, s) = blank_device_name(&d);
                    (Ok(d), s)
                }
                Err(e) => (Err(e), NameStatus::Absent),
            }
        }
        None => (Err("no card".into()), NameStatus::Absent),
    };
    // `--keep-name` on a card without the control: say there was none.
    let name = match (name, &dump) {
        (NameStatus::Kept, Ok(d)) if blank_device_name(d).1 == NameStatus::Absent => {
            NameStatus::Absent
        }
        (n, _) => n,
    };
    let xdg = std::env::var("XDG_STATE_HOME").ok();
    let log_place = format!(
        "{}/{}",
        log::display_dir_from(xdg.as_deref().filter(|x| !x.is_empty())),
        log::LOG_FILE
    );
    let log_off = log::parse_level(std::env::var(log::ENV_VAR).ok().as_deref()).is_none();
    let log_lines = log::log_path()
        .map(|p| log::tail_lines(&p, LOG_TAIL_LINES))
        .unwrap_or_default();
    let parts = Parts {
        version: env!("CARGO_PKG_VERSION").to_string(),
        kernel: kernel_release(),
        card,
        card_requested: card_override,
        unopened,
        snapshot,
        dump,
        name,
        log_place,
        log_off,
        log_lines,
    };
    (code, parts)
}

/// `--report [--card N] [--keep-name]`: print the document. Exit codes match
/// `--json`: 0 when a card was read, 1 when none was found, 3 when one was
/// found but its control device cannot be opened (the document still
/// prints, saying so).
pub fn run_report(card_override: Option<u32>, keep_name: bool) -> i32 {
    let (code, parts) = gather(card_override, keep_name);
    let text = render(&parts);
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(text.as_bytes()).and_then(|_| out.flush());
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alsa_state::{fixture_dir, parse_state};

    const NAME_HEX: &str = "536361726c657474203136693136203474682047656e2d353900000000000000";

    fn fixture(file: &str) -> String {
        fs::read_to_string(fixture_dir().join(file)).expect("fixture")
    }

    #[test]
    fn blanks_the_16i16_name_and_changes_nothing_else() {
        let orig = fixture("Scarlett Gen 4 16i16.state");
        assert!(orig.contains(NAME_HEX), "fixture holds the name");
        let (blanked, status) = blank_device_name(&orig);
        assert_eq!(status, NameStatus::Blanked(32));
        assert!(!blanked.contains(NAME_HEX), "the original value is gone");
        assert!(!blanked.contains(&NAME_HEX[..16]), "no part of it is left");

        let a: Vec<&str> = orig.split_inclusive('\n').collect();
        let b: Vec<&str> = blanked.split_inclusive('\n').collect();
        assert_eq!(a.len(), b.len(), "same number of lines");
        let changed: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
        assert_eq!(changed.len(), 1, "exactly one line changes");
        let i = changed[0];
        assert_eq!(a[i].len(), b[i].len(), "same length");
        assert_eq!(b[i], format!("\t\tvalue '{}'\n", "0".repeat(64)));

        // Still a valid state file, with the same controls.
        let before = parse_state(&orig).expect("original parses");
        let after = parse_state(&blanked).expect("blanked dump parses");
        assert_eq!(before.len(), after.len());
        for (x, y) in before.iter().zip(&after) {
            assert_eq!(x.card_id, y.card_id);
            assert_eq!(x.controls.len(), y.controls.len());
            assert_eq!(x.skipped, y.skipped);
        }
    }

    #[test]
    fn a_dump_without_a_name_is_returned_unchanged() {
        let orig = fixture("Scarlett Gen 3 4i4.state");
        let (out, status) = blank_device_name(&orig);
        assert_eq!(status, NameStatus::Absent);
        assert_eq!(out, orig);
    }

    #[test]
    fn only_a_mixer_name_of_type_bytes_is_blanked() {
        let dump = "state.X {\n\
            \tcontrol.1 {\n\t\tiface MIXER\n\t\tname 'Name'\n\t\tvalue.0 83\n\t\tvalue.1 99\n\
            \t\tcomment {\n\t\t\taccess 'read write'\n\t\t\ttype BYTES\n\t\t\tcount 2\n\t\t}\n\t}\n\
            \tcontrol.2 {\n\t\tiface CARD\n\t\tname Name\n\t\tvalue 'abcd'\n\
            \t\tcomment {\n\t\t\ttype BYTES\n\t\t\tcount 2\n\t\t}\n\t}\n\
            \tcontrol.3 {\n\t\tiface MIXER\n\t\tname Name\n\t\tvalue 7\n\
            \t\tcomment {\n\t\t\taccess 'read write'\n\t\t\ttype INTEGER\n\t\t\tcount 1\n\t\t\trange '0 - 9'\n\t\t}\n\t}\n\
            }\n";
        let (out, status) = blank_device_name(dump);
        assert_eq!(status, NameStatus::Blanked(2));
        assert!(out.contains("\t\tvalue.0 0\n\t\tvalue.1 0\n"), "{out}");
        assert!(out.contains("value 'abcd'"), "CARD iface untouched");
        assert!(out.contains("value 7"), "INTEGER Name untouched");
        assert_eq!(parse_state(&out).expect("parses")[0].controls.len(), 1);
    }

    fn parts() -> Parts {
        Parts {
            version: "0.1.0".into(),
            kernel: "7.2.15".into(),
            card: Some(CardEntry {
                index: 1,
                alsa_id: "USB".into(),
                name: "Scarlett 4i4 USB".into(),
                usb_id: "1235:8212".into(),
                generation: "Gen 3".into(),
            }),
            card_requested: None,
            unopened: None,
            snapshot: "{\"type\":\"state\"}".into(),
            dump: Ok("state.USB {\n}\n".into()),
            name: NameStatus::Blanked(32),
            log_place: "~/.local/state/scarlett-tui/scarlett-tui.log".into(),
            log_off: false,
            log_lines: vec!["2026-12-01T00:00:00.000Z INFO  tui[1]: started".into()],
        }
    }

    #[test]
    fn document_has_every_section_in_order() {
        let text = render(&parts());
        let order = [
            "===== scarlett-tui report =====",
            "Device name: BLANKED",
            "===== Version =====",
            "scarlett-tui 0.1.0",
            "===== Kernel =====",
            "===== Card =====",
            "\"usb_id\":\"1235:8212\"",
            "===== --json snapshot =====",
            "===== alsactl store (card 1) =====",
            "state.USB {",
            "===== Event log (last 200 lines of ~/.local/state/scarlett-tui/scarlett-tui.log) =====",
            "INFO  tui[1]: started",
            "===== End of report =====",
        ];
        let mut at = 0;
        for want in order {
            let found = text[at..]
                .find(want)
                .unwrap_or_else(|| panic!("{want:?} in\n{text}"));
            at += found + want.len();
        }
    }

    #[test]
    fn missing_alsactl_and_card_are_said_not_failed() {
        let mut p = parts();
        p.dump = Err("alsactl is not installed".into());
        p.name = NameStatus::Absent;
        p.log_lines.clear();
        p.log_off = true;
        let text = render(&p);
        assert!(text.contains("No dump: alsactl is not installed."));
        assert!(text.contains("alsactl --file scarlett-state.txt store 1"));
        assert!(text.contains("there is no dump, so nothing to blank"));
        assert!(text.contains("Logging is off (SCARLETT_TUI_LOG=off)"));
        assert!(text.contains("The log is empty or absent."));

        p.card = None;
        p.card_requested = Some(7);
        p.dump = Err("no card".into());
        let text = render(&p);
        assert!(text.contains("No Focusrite card 7 found."));
        assert!(!text.contains("To make one by hand"));
    }

    /// A card found but not opened: the report names it and says why.
    #[test]
    fn an_unopened_card_is_named_with_the_reason() {
        let mut p = parts();
        let why = "Scarlett 4i4 USB found, but its controls cannot be opened: \
                   permission to open /dev/snd/controlC1 was denied.";
        p.unopened = Some(why.into());
        p.dump = Err("the card's control device cannot be opened".into());
        p.name = NameStatus::Absent;
        let text = render(&p);
        let card = section(&text, "Card");
        assert!(
            card.contains("\"usb_id\":\"1235:8212\"") && card.contains(why),
            "{card}"
        );
        assert!(text.contains("No dump: the card's control device cannot be opened."));
    }

    /// The section of a report under `===== title`, up to the next header.
    fn section<'a>(report: &'a str, title: &str) -> &'a str {
        let start = report
            .find(&format!("===== {title}"))
            .unwrap_or_else(|| panic!("no {title} section"));
        let body = &report[start..];
        let body = &body[body.find('\n').unwrap() + 1..];
        &body[..body.find("\n===== ").unwrap_or(body.len())]
    }

    /// Hardware check: `SCARLETT_REPORT=path cargo test -- --ignored report_matches`.
    /// The dump in a real report must parse with the state-file reader, hold
    /// the controls the live code enumerated, and build the same snapshot
    /// as the report's `--json` section (stream and PipeWire fields aside,
    /// which do not come from controls).
    #[test]
    #[ignore = "needs a report from a real card in SCARLETT_REPORT"]
    fn report_matches_its_own_json() {
        use crate::alsa_ctl::StreamRateInfo;
        use crate::model::ScarlettModel;
        let path = std::env::var("SCARLETT_REPORT").expect("SCARLETT_REPORT=path");
        let report = fs::read_to_string(path).expect("read report");
        let card: CardEntry = {
            let v: serde_json::Value =
                serde_json::from_str(section(&report, "Card").trim()).expect("card JSON");
            CardEntry {
                index: v["index"].as_u64().unwrap() as u32,
                alsa_id: v["alsa_id"].as_str().unwrap().into(),
                name: v["name"].as_str().unwrap().into(),
                usb_id: v["usb_id"].as_str().unwrap().into(),
                generation: v["generation"].as_str().unwrap().into(),
            }
        };
        let dump = section(&report, "alsactl store");
        let blocks = parse_state(dump).expect("the dump parses");
        let block = blocks
            .into_iter()
            .find(|b| b.card_id == card.alsa_id)
            .expect("a block for the card");
        let n = block.controls.len();
        let mut from_dump = crate::daemon::snapshot_json(&ScarlettModel::build(
            card,
            StreamRateInfo::default(),
            block.controls,
        ));
        let mut live: serde_json::Value =
            serde_json::from_str(section(&report, "--json snapshot").trim()).expect("json");
        for v in [&mut from_dump, &mut live] {
            let o = v.as_object_mut().unwrap();
            for k in [
                "active_rate",
                "playback_running",
                "capture_running",
                "pw_scarlett_links",
                "pipewire_available",
            ] {
                o.remove(k);
            }
        }
        eprintln!(
            "dump: {n} controls; snapshot inputs {}, outputs {}, routes {}, meters {}",
            live["inputs"].as_array().unwrap().len(),
            live["outputs"].as_array().unwrap().len(),
            live["routes"].as_array().unwrap().len(),
            live["meter_labels"].as_array().unwrap().len()
        );
        assert_eq!(from_dump, live, "the dump builds the report's own snapshot");
    }

    #[test]
    fn a_missing_program_is_reported_not_raised() {
        let e =
            run_bounded("scarlett-tui-no-such-program", &[], Duration::from_secs(1)).unwrap_err();
        assert_eq!(e, "scarlett-tui-no-such-program is not installed");
        let e = run_bounded("sleep", &["5"], Duration::from_millis(100)).unwrap_err();
        assert!(e.contains("timed out"), "{e}");
        let e = run_bounded("false", &[], Duration::from_secs(2)).unwrap_err();
        assert!(e.contains("exited with"), "{e}");
    }
}
