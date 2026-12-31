//! `--snapshot [--follow]`: live readings in files, for an agent whose
//! sandbox cannot open `/dev/snd` or reach PipeWire.
//!
//! A coding agent in a sandbox (Codex's hides `/dev/snd` and blocks the
//! PipeWire socket) can still read ordinary files under the home folder. So
//! a process outside the sandbox (`scarlett-tui --snapshot --follow` in the
//! person's own terminal) reads the device and PipeWire, and writes what it
//! read to `snapshot/` beside the event log. The agent reads the files. The
//! one-shot form also prints the findings, for an agent that can read live.
//!
//! - `state.json`: the `--json` document, under `state`.
//! - `meters.json`: a one-second `--meters` document, under `meters`.
//! - `pipewire.json`: the links touching the card, its profile and volumes,
//!   the graph clock settings, one row per node from `pw-top`, and
//!   `findings`.
//!
//! Every file carries `updated` (UTC) and `interval_secs` (`null` for one
//! shot), so a reader can tell a stale snapshot. Files are written to a
//! temporary name and renamed, so a reader never sees half a file. The
//! folder is 0700, the files 0600.
//!
//! Read-only: the control interface only (never PCM), no control writes,
//! and nothing that changes PipeWire. Every subprocess runs under a timeout;
//! a missing or failing tool gives `"available": false` for its part.
//!
//! Privacy: PipeWire node names carry the interface's USB serial number.
//! Every string written is scrubbed: the card's serial read from sysfs, any
//! serial in a `usb-<vendor>_<model>_<serial>-NN` name by pattern (so a failed
//! sysfs read still hides it), the home folder, the username and the
//! hostname. The Gen 4 `Name` control is never read (`--json` skips BYTES
//! controls), so it cannot appear.

use crate::alsa_ctl::CardEntry;
use crate::daemon::{self, JSON_PROTOCOL};
use crate::log::{self, Component::Cli};
use crate::pipewire::{self, PwCardState, PwLink};
use crate::report::run_bounded;
use serde::Serialize;
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

/// The folder's name inside the state folder.
pub const SNAPSHOT_DIR: &str = "snapshot";
/// How often `--follow` rewrites the files, in seconds.
pub const FOLLOW_EVERY_SECS: u64 = 2;
/// The meter window of each cycle, in seconds.
const METER_SECS: f64 = 1.0;
/// Longest any PipeWire tool may take. `pw-top -b -n 2` took about 20 ms
/// on one machine ⚠.
const TOOL_TIMEOUT: Duration = Duration::from_secs(3);
/// A running client busy for less than this per cycle may be doing almost
/// no work. ⚠ A judgement from one machine: VCV Rack, silent, showed 1.0 and
/// 3.4 µs; Chromium playing showed 5.3 and 7.3 µs.
pub const IDLE_BUSY_US: f64 = 2.0;
/// What a blanked serial number becomes.
pub const BLANKED: &str = "XXXX";

/// `findings[].kind` values.
pub const QUANTUM_MISMATCH: &str = "quantum_mismatch";
pub const DRIVER_ERRORS: &str = "driver_errors";

/// The snapshot folder this environment uses.
pub fn snapshot_dir() -> Option<PathBuf> {
    log::state_dir().map(|d| d.join(SNAPSHOT_DIR))
}

// ---------------------------------------------------------------- pw-top

/// One node row of `pw-top -b`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NodeRow {
    /// "running", "idle", "suspended", "creating", "error", or pw-top's letter.
    pub state: String,
    pub id: u32,
    pub quantum: u32,
    pub rate: u32,
    /// Microseconds; `None` where pw-top prints `---`.
    pub wait_us: Option<f64>,
    pub busy_us: Option<f64>,
    pub errors: u64,
    /// pw-top's FORMAT column, e.g. "S32LE 6 48000"; "" when it is empty.
    pub format: String,
    pub name: String,
    /// The driver this node follows (`+` in pw-top); `None` for a driver or
    /// a node in no graph.
    pub driver_id: Option<u32>,
}

impl NodeRow {
    fn running(&self) -> bool {
        self.state == "running"
    }
}

fn state_word(letter: &str) -> String {
    match letter {
        "R" => "running",
        "I" => "idle",
        "S" => "suspended",
        "C" => "creating",
        "E" => "error",
        other => other,
    }
    .to_string()
}

/// `41.0us`, `1.2ms`, `1.0s` in microseconds; `---` and `???` are `None`.
fn parse_time_us(s: &str) -> Option<f64> {
    let (num, scale) = if let Some(n) = s.strip_suffix("us") {
        (n, 1.0)
    } else if let Some(n) = s.strip_suffix("ms") {
        (n, 1e3)
    } else if let Some(n) = s.strip_suffix("ns") {
        (n, 1e-3)
    } else {
        (s.strip_suffix('s')?, 1e6)
    };
    num.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|v| v * scale)
}

/// The first `n` whitespace-separated words of `line` and the byte offset
/// just after the last of them.
fn words(line: &str, n: usize) -> Option<(Vec<&str>, usize)> {
    let mut out = Vec::with_capacity(n);
    let mut rest = 0;
    let bytes = line.as_bytes();
    let mut i = 0;
    while out.len() < n {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            return None;
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        out.push(&line[start..i]);
        rest = i;
    }
    Some((out, rest))
}

/// One data line, or `None` for anything else (a header, a blank line, a
/// line pw-top printed in a shape this does not know).
fn parse_top_line(line: &str) -> Option<(NodeRow, bool)> {
    let (w, end) = words(line, 9)?;
    if w[0].len() != 1 || !w[0].chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let id = w[1].parse().ok()?;
    let quantum = w[2].parse().ok()?;
    let rate = w[3].parse().ok()?;
    let errors = w[8].parse().ok()?;
    // After ERR, pw-top prints " %16.16s %s%s": the format right-aligned in
    // 16 columns, a space, " + " for a follower, then the name.
    let rest = &line[end..];
    let (format, tail) = if rest.len() > 17 && rest.is_char_boundary(17) && rest.starts_with(' ') {
        (rest[1..17].trim(), &rest[17..])
    } else {
        ("", rest)
    };
    let tail = tail.trim();
    let (follower, name) = match tail.strip_prefix("+ ") {
        Some(n) => (true, n.trim()),
        None => (false, tail),
    };
    if name.is_empty() {
        return None;
    }
    let row = NodeRow {
        state: state_word(w[0]),
        id,
        quantum,
        rate,
        wait_us: parse_time_us(w[4]),
        busy_us: parse_time_us(w[5]),
        errors,
        format: format.to_string(),
        name: name.to_string(),
        driver_id: None,
    };
    Some((row, follower))
}

/// The rows of the last sample in `pw-top -b -n 2` output. The first sample
/// is taken before pw-top has measured anything, so only the last counts.
/// An unparseable line is skipped.
pub fn parse_pw_top(text: &str) -> Vec<NodeRow> {
    let is_header =
        |l: &str| words(l, 3).is_some_and(|(w, _)| w[0] == "S" && w[1] == "ID" && w[2] == "QUANT");
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .rposition(|l| is_header(l))
        .map_or(0, |i| i + 1);
    let mut rows = Vec::new();
    let mut driver: Option<u32> = None;
    for line in &lines[start..] {
        let Some((mut row, follower)) = parse_top_line(line) else {
            continue;
        };
        if follower {
            row.driver_id = driver;
        } else {
            driver = Some(row.id);
        }
        rows.push(row);
    }
    rows
}

// ------------------------------------------------------------ pw-metadata

/// The graph clock settings from `pw-metadata -n settings`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ClockSettings {
    pub rate: Option<u32>,
    pub quantum: Option<u32>,
    pub min_quantum: Option<u32>,
    pub max_quantum: Option<u32>,
    /// 0 when not forced.
    pub force_quantum: Option<u32>,
    pub force_rate: Option<u32>,
    /// As PipeWire prints it, e.g. "[ 48000 ]".
    pub allowed_rates: Option<String>,
}

/// The text between `prefix'` and the next `'` in `line`.
fn quoted<'a>(line: &'a str, prefix: &str) -> Option<&'a str> {
    let at = line.find(prefix)? + prefix.len();
    let rest = line[at..].strip_prefix('\'')?;
    Some(&rest[..rest.find('\'')?])
}

/// Parse `pw-metadata -n settings`: `update: id:0 key:'clock.rate' value:'48000' type:''`.
/// Unknown keys and unparseable lines are skipped.
pub fn parse_pw_metadata(text: &str) -> ClockSettings {
    let mut c = ClockSettings::default();
    for line in text.lines() {
        let (Some(key), Some(value)) = (quoted(line, "key:"), quoted(line, "value:")) else {
            continue;
        };
        let n = value.trim().parse::<u32>().ok();
        match key {
            "clock.rate" => c.rate = n,
            "clock.quantum" => c.quantum = n,
            "clock.min-quantum" => c.min_quantum = n,
            "clock.max-quantum" => c.max_quantum = n,
            "clock.force-quantum" => c.force_quantum = n,
            "clock.force-rate" => c.force_rate = n,
            "clock.allowed-rates" => c.allowed_rates = Some(value.trim().to_string()),
            _ => {}
        }
    }
    c
}

// --------------------------------------------------------------- findings

/// One thing worth looking at, measured, with a plain sentence.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Finding {
    pub kind: &'static str,
    pub sentence: String,
    pub driver_id: u32,
    pub driver_name: String,
    pub driver_quantum: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_quantum: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_busy_us: Option<f64>,
    /// Other clients in the same state, as "name (node N)": an application
    /// often has several (its MIDI ports), and one finding names them all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub other_nodes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub errors: Option<u64>,
}

/// What the rows say about the graph the card is in: each running driver
/// whose group holds a card node, compared with each running client that
/// follows it.
pub fn findings(rows: &[NodeRow], card: Option<&CardEntry>) -> Vec<Finding> {
    let is_card = |r: &NodeRow| pipewire::port_matches_focusrite(&r.name, card);
    let mut out = Vec::new();
    for d in rows
        .iter()
        .filter(|r| r.driver_id.is_none() && r.running() && r.quantum > 0)
    {
        let members: Vec<&NodeRow> = rows.iter().filter(|r| r.driver_id == Some(d.id)).collect();
        if !is_card(d) && !members.iter().any(|m| is_card(m)) {
            continue;
        }
        let base = |kind, sentence| Finding {
            kind,
            sentence,
            driver_id: d.id,
            driver_name: d.name.clone(),
            driver_quantum: d.quantum,
            node_id: None,
            node_name: None,
            node_quantum: None,
            node_busy_us: None,
            other_nodes: Vec::new(),
            errors: None,
        };
        if d.errors > 0 {
            out.push(Finding {
                errors: Some(d.errors),
                ..base(
                    DRIVER_ERRORS,
                    format!(
                        "The graph driver {} (node {}) shows {} in pw-top's ERR column; \
                         these may be xruns, cycles that finished late. The count is since \
                         the node started: read it again to see whether it is still rising.",
                        d.name,
                        d.id,
                        plural(d.errors, "error")
                    ),
                )
            });
        }
        // Only a client that asks for LESS than the graph runs at. One
        // that asks for more (a browser at 1024 in a graph at 256) is
        // normal and plays fine; reporting it cried wolf on a healthy
        // machine. And a client that is merely idle, at the graph's own
        // quantum, is a paused player or a MIDI port, not a fault: it was
        // a finding of its own (`idle_client`) and is no longer.
        //
        // One finding per quantum asked for, not per client: an application
        // usually has several clients in the graph (VCV Rack and its MIDI
        // ports), and three sentences about one fault read as three faults.
        // The client named is the first that is not a MIDI port.
        let mut small: Vec<&NodeRow> = members
            .iter()
            .copied()
            .filter(|m| m.running() && !is_card(m) && m.quantum > 0 && m.quantum < d.quantum)
            .collect();
        small.sort_by_key(|m| (m.quantum, m.name.to_lowercase().contains("midi"), m.id));
        let mut i = 0;
        while i < small.len() {
            let m = small[i];
            let group: Vec<&NodeRow> = small[i..]
                .iter()
                .copied()
                .take_while(|x| x.quantum == m.quantum)
                .collect();
            i += group.len();
            let others: Vec<String> = group[1..]
                .iter()
                .map(|x| format!("{} (node {})", x.name, x.id))
                .collect();
            let who = if others.is_empty() {
                format!("{} (node {}) asks", m.name, m.id)
            } else {
                format!("{} (node {}) and {} ask", m.name, m.id, others.join(", "))
            };
            let mut s = format!(
                "{who} for a quantum of {} frames, but the graph runs at {} frames, driven \
                 by {} (node {}). The application may be waiting on larger blocks than it \
                 expects, which may leave it silent or unable to start playing.",
                m.quantum, d.quantum, d.name, d.id
            );
            if let Some(b) = m.busy_us.filter(|b| *b < IDLE_BUSY_US) {
                s.push_str(&format!(
                    " {} was busy for {b:.1} µs per cycle, so it may be doing almost no work.",
                    m.name
                ));
            }
            out.push(Finding {
                node_id: Some(m.id),
                node_name: Some(m.name.clone()),
                node_quantum: Some(m.quantum),
                node_busy_us: m.busy_us,
                other_nodes: others,
                ..base(QUANTUM_MISMATCH, s)
            });
        }
    }
    out
}

fn plural(n: u64, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{n} {word}s")
    }
}

// ---------------------------------------------------------------- privacy

/// Replace every serial number in a `usb-<vendor>_<model>_<serial>-NN` name
/// (PipeWire's ALSA node, device and port names) with [`BLANKED`]. The
/// serial is the part after the last `_` before `-NN`, where `NN` is one to
/// three digits followed by `.`, `:` or the end of the name.
pub fn blank_usb_serials(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find("usb-") {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let end = from
            .find(|c: char| c.is_whitespace() || matches!(c, ':' | '"' | ',' | '/' | '\\'))
            .unwrap_or(from.len());
        let seg = &from[..end];
        out.push_str(&blank_segment(seg));
        rest = &from[end..];
    }
    out.push_str(rest);
    out
}

/// One `usb-...` name, with its serial blanked when it has the shape.
fn blank_segment(seg: &str) -> String {
    let b = seg.as_bytes();
    let mut i = 4;
    while i < b.len() {
        if b[i] == b'-' {
            let digits = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
            let after = i + 1 + digits;
            if (1..=3).contains(&digits) && (after == b.len() || b[after] == b'.') {
                let body = &seg[4..i];
                if let Some(us) = body.rfind('_')
                    && us + 1 < body.len()
                {
                    return format!("{}{BLANKED}{}", &seg[..4 + us + 1], &seg[i..]);
                }
                return seg.to_string();
            }
        }
        i += 1;
    }
    seg.to_string()
}

/// What is private on this machine, with what replaces it: the card's
/// serial from sysfs, the home folder, the username and the hostname.
pub fn private_words(card: Option<&CardEntry>) -> Vec<(String, String)> {
    let mut words = Vec::new();
    if let Some(c) = card
        && let Some(serial) = sysfs_serial(c.index)
    {
        words.push((serial, BLANKED.to_string()));
    }
    let env = |k: &str| std::env::var(k).ok().map(|v| v.trim().to_string());
    if let Some(home) = env("HOME").filter(|h| h.len() > 1 && h.starts_with('/')) {
        words.push((home.trim_end_matches('/').to_string(), "~".into()));
    }
    for var in ["USER", "LOGNAME"] {
        if let Some(u) = env(var).filter(|u| u.len() > 2) {
            words.push((u, "<user>".into()));
        }
    }
    if let Ok(h) = fs::read_to_string("/proc/sys/kernel/hostname") {
        let h = h.trim();
        if h.len() > 4 && h != "localhost" {
            words.push((h.to_string(), "<host>".into()));
        }
    }
    words
}

/// The USB serial of ALSA card `index`, from sysfs: the card's device is a
/// USB interface, whose parent holds `serial`.
fn sysfs_serial(index: u32) -> Option<String> {
    let p = format!("/sys/class/sound/card{index}/device/../serial");
    let s = fs::read_to_string(p).ok()?;
    let s = s.trim();
    (s.len() >= 4).then(|| s.to_string())
}

/// Scrub every string in `v` (never a key): each private word, then the
/// serial pattern.
pub fn scrub(v: &mut Value, words: &[(String, String)]) {
    match v {
        Value::String(s) => {
            let mut t = s.clone();
            for (word, with) in words {
                if !word.is_empty() {
                    t = t.replace(word.as_str(), with);
                }
            }
            *s = blank_usb_serials(&t);
        }
        Value::Array(items) => items.iter_mut().for_each(|i| scrub(i, words)),
        Value::Object(map) => map.values_mut().for_each(|i| scrub(i, words)),
        _ => {}
    }
}

// -------------------------------------------------------------- documents

/// When a set of files was written, and how often they are rewritten.
#[derive(Debug, Clone)]
pub struct Stamp {
    pub updated: String,
    /// `None` for one shot.
    pub interval_secs: Option<u64>,
}

fn header(kind: &str, stamp: &Stamp) -> serde_json::Map<String, Value> {
    let v = json!({
        "type": kind,
        "version": env!("CARGO_PKG_VERSION"),
        "protocol": JSON_PROTOCOL,
        "updated": stamp.updated,
        "interval_secs": stamp.interval_secs,
    });
    match v {
        Value::Object(m) => m,
        _ => unreachable!("an object literal"),
    }
}

/// `state.json`: the `--json` document and its exit code.
pub fn state_doc(stamp: &Stamp, exit_code: i32, state: Value) -> Value {
    let mut m = header("snapshot_state", stamp);
    m.insert("exit_code".into(), exit_code.into());
    m.insert("state".into(), state);
    Value::Object(m)
}

/// `meters.json`: the `--meters` document and its exit code.
pub fn meters_doc(stamp: &Stamp, exit_code: i32, meters: Value) -> Value {
    let mut m = header("snapshot_meters", stamp);
    m.insert("exit_code".into(), exit_code.into());
    m.insert("meters".into(), meters);
    Value::Object(m)
}

/// What the PipeWire tools printed, or why they did not.
pub struct PwRead {
    pub links: Result<Vec<PwLink>, String>,
    /// `None`: `pw-dump` failed, or the card's device was not found in it.
    pub card_state: Option<PwCardState>,
    pub metadata: Result<String, String>,
    pub top: Result<String, String>,
}

impl PwRead {
    /// Run the tools, each under a timeout. Read-only.
    pub fn gather(card: Option<&CardEntry>) -> Self {
        PwRead {
            links: pipewire::list_links_for_card(card).map_err(|e| e.to_string()),
            card_state: pipewire::query_card_state(card),
            metadata: run_bounded("pw-metadata", &["-n", "settings"], TOOL_TIMEOUT),
            top: run_bounded("pw-top", &["-b", "-n", "2"], TOOL_TIMEOUT),
        }
    }
}

fn part(available: bool, error: Option<&String>) -> serde_json::Map<String, Value> {
    let mut m = serde_json::Map::new();
    m.insert("available".into(), available.into());
    if let Some(e) = error {
        m.insert("error".into(), e.clone().into());
    }
    m
}

/// `pipewire.json`, before scrubbing.
pub fn pipewire_doc(stamp: &Stamp, card: Option<&CardEntry>, pw: &PwRead) -> Value {
    let mut m = header("snapshot_pipewire", stamp);
    if let Some(c) = card {
        m.insert("card".into(), serde_json::to_value(c).unwrap_or_default());
    }

    let rows = pw.top.as_ref().map(|t| parse_pw_top(t)).ok();
    let found = rows
        .as_deref()
        .map(|r| findings(r, card))
        .unwrap_or_default();
    m.insert(
        "findings".into(),
        serde_json::to_value(&found).unwrap_or_default(),
    );

    let mut clock = part(pw.metadata.is_ok(), pw.metadata.as_ref().err());
    if let Ok(text) = &pw.metadata
        && let Value::Object(c) = serde_json::to_value(parse_pw_metadata(text)).unwrap_or_default()
    {
        clock.extend(c);
    }
    m.insert("clock".into(), Value::Object(clock));

    let mut nodes = part(rows.is_some(), pw.top.as_ref().err());
    nodes.insert(
        "rows".into(),
        serde_json::to_value(rows.unwrap_or_default()).unwrap_or_default(),
    );
    m.insert("nodes".into(), Value::Object(nodes));

    let mut links = part(pw.links.is_ok(), pw.links.as_ref().err());
    let items: Vec<Value> = pw
        .links
        .as_ref()
        .map(|ls| {
            ls.iter()
                .filter(|l| l.is_scarlett)
                .map(|l| {
                    json!({
                        "id": l.id,
                        "output_port": l.output_port,
                        "input_port": l.input_port,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    links.insert("items".into(), Value::Array(items));
    m.insert("links".into(), Value::Object(links));

    let mut cs = part(pw.card_state.is_some(), None);
    let percent = |p: f64| (p * 10.0).round() / 10.0;
    match &pw.card_state {
        Some(s) => {
            cs.insert("profile".into(), json!(s.profile));
            let sinks: Vec<Value> = s
                .sinks
                .iter()
                .map(|k| {
                    json!({
                        "name": k.name,
                        "volume_percent": percent(k.volume.percent()),
                        "muted": k.volume.muted,
                    })
                })
                .collect();
            cs.insert("sinks".into(), Value::Array(sinks));
            let mut ids: Vec<&u32> = s.stream_volumes.keys().collect();
            ids.sort();
            let streams: Vec<Value> = ids
                .into_iter()
                .map(|id| {
                    let v = &s.stream_volumes[id];
                    json!({
                        "link_id": id,
                        "volume_percent": percent(v.percent()),
                        "muted": v.muted,
                    })
                })
                .collect();
            cs.insert("streams".into(), Value::Array(streams));
        }
        None => {
            cs.insert("profile".into(), Value::Null);
            cs.insert("sinks".into(), json!([]));
            cs.insert("streams".into(), json!([]));
        }
    }
    m.insert("card_state".into(), Value::Object(cs));
    Value::Object(m)
}

// ------------------------------------------------------------------ files

/// Make the folder (0700), refusing a symbolic link in its place.
pub fn ensure_dir(dir: &Path) -> io::Result<()> {
    if let Ok(meta) = fs::symlink_metadata(dir)
        && meta.file_type().is_symlink()
    {
        return Err(io::Error::other("the snapshot folder is a symbolic link"));
    }
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
}

/// Write `body` to `dir/name` (0600) through a temporary file and a rename,
/// so a reader sees the old file or the new one, never half of one.
pub fn write_atomic(dir: &Path, name: &str, body: &str) -> io::Result<()> {
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let _ = fs::remove_file(&tmp);
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let written = f.write_all(body.as_bytes()).and_then(|_| f.sync_all());
    drop(f);
    if let Err(e) = written.and_then(|_| fs::rename(&tmp, dir.join(name))) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// Read everything once and write the three files. Returns the findings,
/// scrubbed, as `kind: sentence` lines.
fn cycle(
    dir: &Path,
    card_override: Option<u32>,
    interval_secs: Option<u64>,
) -> io::Result<Vec<String>> {
    let state = daemon::snapshot_document(card_override);
    let card = state.card.clone();
    let pw_card = card.clone();
    let pw = thread::spawn(move || PwRead::gather(pw_card.as_ref()));
    let (meters_code, meters) = daemon::meters_document(card_override, METER_SECS);
    let pw = pw.join().unwrap_or_else(|_| PwRead {
        links: Err("PipeWire reader failed".into()),
        card_state: None,
        metadata: Err("PipeWire reader failed".into()),
        top: Err("PipeWire reader failed".into()),
    });
    let stamp = Stamp {
        updated: log::now_utc(),
        interval_secs,
    };
    let state_value: Value = serde_json::from_str(&state.line).unwrap_or(Value::Null);
    let words = private_words(card.as_ref());
    let mut summary = Vec::new();
    for (name, mut doc) in [
        ("state.json", state_doc(&stamp, state.code, state_value)),
        ("pipewire.json", pipewire_doc(&stamp, card.as_ref(), &pw)),
        ("meters.json", meters_doc(&stamp, meters_code, meters)),
    ] {
        scrub(&mut doc, &words);
        if let Some(found) = doc.get("findings").and_then(Value::as_array) {
            summary = found.iter().map(summary_line).collect();
        }
        let mut body = serde_json::to_string_pretty(&doc).map_err(io::Error::other)?;
        body.push('\n');
        write_atomic(dir, name, &body)?;
    }
    Ok(summary)
}

/// One finding as the one-shot prints it: `kind: sentence`.
pub fn summary_line(f: &Value) -> String {
    format!(
        "{}: {}",
        f["kind"].as_str().unwrap_or("?"),
        f["sentence"].as_str().unwrap_or("")
    )
}

/// What the one-shot prints after the folder, so an agent that can read
/// live gets the findings in one command.
pub fn summary_text(lines: &[String]) -> String {
    if lines.is_empty() {
        return "findings: none\n".into();
    }
    let mut out = format!("findings: {}\n", lines.len());
    for l in lines {
        out.push_str(&format!("- {l}\n"));
    }
    out
}

/// The folder, made, or the message for stderr.
fn prepare() -> Result<PathBuf, String> {
    let dir = snapshot_dir().ok_or("no state folder: set HOME or XDG_STATE_HOME")?;
    ensure_dir(&dir).map_err(|e| format!("cannot make the snapshot folder: {e}"))?;
    Ok(dir)
}

fn print_dir(dir: &Path) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{}", dir.display()).and_then(|_| out.flush());
}

/// `--snapshot-dir`: print the folder, touching neither it nor the device.
pub fn run_print_dir() -> i32 {
    match snapshot_dir() {
        Some(d) => {
            print_dir(&d);
            0
        }
        None => {
            eprintln!("scarlett-tui: no state folder: set HOME or XDG_STATE_HOME");
            1
        }
    }
}

/// `--snapshot`: write the files once, print the folder, then the findings
/// (`findings: N` and one `- kind: sentence` line each, or `findings: none`).
/// 0 when written (also with no card: the files say so), 1 when they could
/// not be.
pub fn run_once(card_override: Option<u32>) -> i32 {
    let dir = match prepare() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("scarlett-tui: {e}");
            return 1;
        }
    };
    let found = match cycle(&dir, card_override, None) {
        Ok(f) => f,
        Err(e) => {
            log::debug(Cli, &format!("snapshot write failed: {e}"));
            eprintln!("scarlett-tui: cannot write the snapshot: {e}");
            return 1;
        }
    };
    print_dir(&dir);
    let mut out = io::stdout().lock();
    let _ = out
        .write_all(summary_text(&found).as_bytes())
        .and_then(|_| out.flush());
    0
}

static STOP: AtomicBool = AtomicBool::new(false);
static STOP_SIGNAL: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(_: libc::c_int) {
    STOP_SIGNAL.store(true, Ordering::SeqCst);
    STOP.store(true, Ordering::SeqCst);
}

/// Stop on SIGTERM, SIGHUP and SIGINT, unless SIGINT was ignored when the
/// program started (`nohup`, or `trap '' INT` in a script that wants a
/// Ctrl-C meant for something else to leave the follower running).
fn install_signal_handlers() {
    let handler = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
    // SAFETY: the handler only stores to atomics, which is async-signal-safe.
    unsafe {
        libc::signal(libc::SIGTERM, handler);
        libc::signal(libc::SIGHUP, handler);
        if libc::signal(libc::SIGINT, handler) == libc::SIG_IGN {
            libc::signal(libc::SIGINT, libc::SIG_IGN);
        }
    }
}

/// When stdin is a pipe, stop when it closes: whoever started the follower
/// holds the other end, so the follower ends with it, however it ends.
/// A terminal or `/dev/null` on stdin is left alone.
fn watch_stdin_pipe() -> bool {
    let is_pipe = fs::metadata("/dev/stdin").is_ok_and(|m| m.file_type().is_fifo());
    if is_pipe {
        thread::spawn(|| {
            let mut sink = [0u8; 256];
            let mut stdin = io::stdin().lock();
            loop {
                match stdin.read(&mut sink) {
                    Ok(0) => break,
                    Ok(_) => {}
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
            STOP.store(true, Ordering::SeqCst);
        });
    }
    is_pipe
}

/// `--snapshot --follow`: rewrite the files every [`FOLLOW_EVERY_SECS`]
/// until a signal, or the end of a piped stdin. The last files stay; their
/// `updated` says how old they are. 0 on a clean stop, 1 when the first
/// write fails.
pub fn run_follow(card_override: Option<u32>) -> i32 {
    install_signal_handlers();
    let dir = match prepare() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("scarlett-tui: {e}");
            return 1;
        }
    };
    let piped = watch_stdin_pipe();
    if let Err(e) = cycle(&dir, card_override, Some(FOLLOW_EVERY_SECS)) {
        eprintln!("scarlett-tui: cannot write the snapshot: {e}");
        return 1;
    }
    print_dir(&dir);
    eprintln!(
        "scarlett-tui: writing a live, read-only snapshot for a coding agent every {FOLLOW_EVERY_SECS} s.\n\
         Leave this open while the agent works; Ctrl-C stops it."
    );
    log::info(
        Cli,
        &format!(
            "snapshot follower started (scarlett-tui {}, {}, every {FOLLOW_EVERY_SECS} s{})",
            env!("CARGO_PKG_VERSION"),
            log::card_choice(card_override),
            if piped { ", until stdin closes" } else { "" }
        ),
    );
    let every = Duration::from_secs(FOLLOW_EVERY_SECS);
    let mut started = Instant::now();
    while !STOP.load(Ordering::SeqCst) {
        if started.elapsed() < every {
            thread::sleep(Duration::from_millis(100));
            continue;
        }
        started = Instant::now();
        if let Err(e) = cycle(&dir, card_override, Some(FOLLOW_EVERY_SECS)) {
            log::debug(Cli, &format!("snapshot write failed: {e}"));
        }
    }
    log::info(
        Cli,
        if STOP_SIGNAL.load(Ordering::SeqCst) {
            "snapshot follower stopped (signal)"
        } else {
            "snapshot follower stopped (stdin closed)"
        },
    );
    log::shutdown();
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `pw-top -b -n 2` from PipeWire 1.6.9 with a Scarlett 4i4 3rd Gen on
    /// Pro Audio driving the graph at quantum 1024, Chromium playing and VCV
    /// Rack asking for 256 (2 December 2026). Trimmed; the serial in node
    /// names is `XXXX`, and other devices' names are dropped.
    const TOP: &str = include_str!("../tests/fixtures/pw-top/4i4-rack-quantum.txt");
    /// `pw-metadata -n settings` from the same machine.
    const METADATA: &str = include_str!("../tests/fixtures/pw-metadata/settings.txt");
    /// A made-up serial, never a real one.
    const FAKE_SERIAL: &str = "S9FAKE0SERIAL1";

    fn card_4i4() -> CardEntry {
        CardEntry {
            index: 1,
            alsa_id: "USB".into(),
            name: "Scarlett 4i4 USB".into(),
            usb_id: "1235:8212".into(),
            generation: "Gen 3".into(),
        }
    }

    fn stamp(interval: Option<u64>) -> Stamp {
        Stamp {
            updated: "2026-12-02T10:00:00.000Z".into(),
            interval_secs: interval,
        }
    }

    #[test]
    fn pw_top_reads_the_last_sample_with_drivers_and_followers() {
        let rows = parse_pw_top(TOP);
        let ids: Vec<u32> = rows.iter().map(|r| r.id).collect();
        assert_eq!(
            ids,
            vec![29, 30, 61, 60, 103, 97, 137],
            "the last sample only"
        );
        let by = |id| rows.iter().find(|r| r.id == id).unwrap();
        let drv = by(61);
        assert_eq!(drv.state, "running");
        assert_eq!((drv.quantum, drv.rate, drv.errors), (1024, 48000, 267));
        assert_eq!(drv.wait_us, Some(30.5));
        assert_eq!(drv.busy_us, Some(0.5));
        assert_eq!(drv.format, "S32LE 6 48000");
        assert_eq!(
            drv.name,
            "alsa_input.usb-Focusrite_Scarlett_4i4_USB_XXXX-00.pro-input-0"
        );
        assert_eq!(drv.driver_id, None);
        assert_eq!(by(60).driver_id, Some(61));
        assert_eq!(by(103).name, "Chromium");
        assert_eq!(by(103).format, "F32LE 2 48000");
        let rack = by(97);
        assert_eq!((rack.name.as_str(), rack.quantum), ("VCV Rack", 256));
        assert_eq!(rack.format, "", "an empty FORMAT column");
        assert_eq!(rack.driver_id, Some(61));
        assert_eq!(by(29).state, "idle");
        assert_eq!(by(30).wait_us, None, "--- is no value");
        assert_eq!(by(137).driver_id, None, "a suspended node follows nothing");
    }

    #[test]
    fn pw_top_skips_what_it_cannot_parse() {
        assert!(parse_pw_top("").is_empty());
        assert!(parse_pw_top("garbage\nR x y z\n\n").is_empty());
        let text = "S   ID  QUANT   RATE    WAIT    BUSY   W/Q   B/Q  ERR FORMAT           NAME\n\
                    R   61   1024  48000  30.5us   0.5us  0.00  0.00  267    S32LE 6 48000 drv\n\
                    R   bad line\n\
                    R   97    256  48000  15.6ms   3.4us  0.00  0.00    0                   + Client One\n";
        let rows = parse_pw_top(text);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].name, "Client One", "a name with a space");
        assert_eq!(rows[1].wait_us, Some(15600.0));
        assert_eq!(rows[1].driver_id, Some(61));
        // A cut-off first sample alone still parses.
        assert!(!parse_pw_top(&TOP[..TOP.len() / 3]).is_empty());
    }

    #[test]
    fn pw_metadata_settings() {
        let c = parse_pw_metadata(METADATA);
        assert_eq!(c.rate, Some(48000));
        assert_eq!(c.quantum, Some(256));
        assert_eq!(c.min_quantum, Some(32));
        assert_eq!(c.max_quantum, Some(2048));
        assert_eq!(c.force_quantum, Some(0));
        assert_eq!(c.force_rate, Some(0));
        assert_eq!(c.allowed_rates.as_deref(), Some("[ 48000 ]"));
        assert_eq!(
            parse_pw_metadata("nothing here\n"),
            ClockSettings::default()
        );
    }

    /// The case seen for real: Rack silent at 256 in a graph at 1024.
    #[test]
    fn quantum_mismatch_from_the_fixture() {
        let rows = parse_pw_top(TOP);
        let f = findings(&rows, Some(&card_4i4()));
        let kinds: Vec<&str> = f.iter().map(|x| x.kind).collect();
        assert_eq!(kinds, vec![DRIVER_ERRORS, QUANTUM_MISMATCH], "{f:#?}");
        let m = &f[1];
        assert_eq!(m.node_id, Some(97));
        assert_eq!(m.node_name.as_deref(), Some("VCV Rack"));
        assert_eq!((m.node_quantum, m.driver_quantum), (Some(256), 1024));
        assert_eq!(m.driver_id, 61);
        assert!(m.sentence.contains("256") && m.sentence.contains("1024"));
        assert!(m.sentence.contains("VCV Rack") && m.sentence.contains(" may "));
        assert!(!m.sentence.contains("almost no work"), "3.4 µs is not idle");
        assert_eq!(f[0].errors, Some(267));
        // Chromium matches the driver and is busy: nothing to say.
        assert!(f.iter().all(|x| x.node_id != Some(103)));
        // Another card's graph is not this card's business.
        let mut other = card_4i4();
        other.name = "Scarlett 18i20 USB".into();
        assert!(findings(&rows, Some(&other)).is_empty());
    }

    #[test]
    fn an_idle_mismatch_says_so_and_idleness_alone_is_not_a_finding() {
        let mut rows = parse_pw_top(TOP);
        for r in rows.iter_mut() {
            if r.id == 97 {
                r.busy_us = Some(1.0);
            }
            if r.id == 103 {
                r.busy_us = Some(0.4);
            }
        }
        let f = findings(&rows, Some(&card_4i4()));
        let rack = f.iter().find(|x| x.node_id == Some(97)).unwrap();
        assert_eq!(rack.kind, QUANTUM_MISMATCH);
        assert!(rack.sentence.contains("1.0 µs"), "{}", rack.sentence);
        // Chromium, idle at the graph's own quantum: a paused player.
        assert!(f.iter().all(|x| x.node_id != Some(103)), "{f:#?}");
    }

    /// An application's MIDI ports stall with it: one finding names them all,
    /// and the client it is about is the one that is not a MIDI port.
    #[test]
    fn one_finding_names_an_application_and_its_midi_ports() {
        let mut rows = parse_pw_top(TOP);
        let rack = rows.iter().find(|r| r.id == 97).unwrap().clone();
        for (id, name) in [(90, "RtMidi Input Client"), (91, "RtMidi Output Client")] {
            let mut r = rack.clone();
            r.id = id;
            r.name = name.into();
            r.busy_us = Some(0.3);
            rows.push(r);
        }
        let f = findings(&rows, Some(&card_4i4()));
        let m: Vec<&Finding> = f.iter().filter(|x| x.kind == QUANTUM_MISMATCH).collect();
        assert_eq!(m.len(), 1, "{f:#?}");
        assert_eq!(m[0].node_name.as_deref(), Some("VCV Rack"));
        assert_eq!(
            m[0].other_nodes,
            [
                "RtMidi Input Client (node 90)",
                "RtMidi Output Client (node 91)"
            ]
        );
        assert!(
            m[0].sentence
                .starts_with("VCV Rack (node 97) and RtMidi Input Client (node 90), ")
        );
    }

    /// The healthy machine, seen after the fix on 2 December 2026: the graph
    /// at 256, Rack at 256 and working, a browser asking for 1024. Nothing
    /// is wrong, so nothing is found.
    #[test]
    fn a_client_asking_for_more_than_the_graph_runs_at_is_not_a_finding() {
        let mut rows = parse_pw_top(TOP);
        for r in rows.iter_mut() {
            match r.id {
                61 => {
                    r.quantum = 256;
                    r.errors = 0;
                }
                97 => r.busy_us = Some(478.0),
                _ => {}
            }
        }
        assert_eq!(rows.iter().find(|r| r.id == 103).unwrap().quantum, 1024);
        let f = findings(&rows, Some(&card_4i4()));
        assert!(f.is_empty(), "{f:#?}");
    }

    #[test]
    fn serials_are_blanked_by_pattern() {
        for (input, want) in [
            (
                "alsa_input.usb-Focusrite_Scarlett_4i4_USB_S9FAKE0SERIAL1-00.pro-input-0",
                "alsa_input.usb-Focusrite_Scarlett_4i4_USB_XXXX-00.pro-input-0",
            ),
            (
                "alsa_card.usb-Focusrite_Scarlett_4i4_USB_S9FAKE0SERIAL1-00",
                "alsa_card.usb-Focusrite_Scarlett_4i4_USB_XXXX-00",
            ),
            (
                "alsa_output.usb-Focusrite_Scarlett_4i4_USB_S9FAKE0SERIAL1-00.pro-output-0:playback_AUX0",
                "alsa_output.usb-Focusrite_Scarlett_4i4_USB_XXXX-00.pro-output-0:playback_AUX0",
            ),
            (
                "alsa_input.usb-Some_Webcam_01.00.00-02.analog-stereo",
                "alsa_input.usb-Some_Webcam_XXXX-02.analog-stereo",
            ),
            // No `-NN`: a bus path, left alone.
            (
                "v4l2_input.pci-0000_0d_00.4-usb-0_2_1.0",
                "v4l2_input.pci-0000_0d_00.4-usb-0_2_1.0",
            ),
            ("VCV Rack", "VCV Rack"),
            ("usb-", "usb-"),
        ] {
            assert_eq!(blank_usb_serials(input), want, "{input}");
        }
    }

    /// The fixture with a fake serial planted in every node name, run
    /// through the real document and scrub, with and without the serial
    /// known from sysfs: the serial is nowhere in the file.
    #[test]
    fn no_serial_reaches_the_pipewire_file() {
        let planted = TOP.replace("XXXX", FAKE_SERIAL);
        assert!(planted.contains(FAKE_SERIAL));
        let link = |a: &str, b: &str| PwLink {
            id: 7,
            output_port: a.replace("XXXX", FAKE_SERIAL),
            input_port: b.to_string(),
            is_scarlett: true,
        };
        let pw = PwRead {
            links: Ok(vec![link(
                "alsa_input.usb-Focusrite_Scarlett_4i4_USB_XXXX-00.pro-input-0:capture_AUX0",
                "VCV Rack:in_1",
            )]),
            card_state: None,
            metadata: Ok(METADATA.into()),
            top: Ok(planted),
        };
        for known in [vec![], vec![(FAKE_SERIAL.to_string(), BLANKED.to_string())]] {
            let mut doc = pipewire_doc(&stamp(Some(2)), Some(&card_4i4()), &pw);
            assert!(
                doc.to_string().contains(FAKE_SERIAL),
                "planted before scrub"
            );
            scrub(&mut doc, &known);
            let text = doc.to_string();
            assert!(!text.contains(FAKE_SERIAL), "{text}");
            assert!(text.contains("USB_XXXX-00"), "names stay readable");
            assert_eq!(doc["findings"][1]["kind"], QUANTUM_MISMATCH);
        }
        // A serial known from sysfs is blanked anywhere, not only in names.
        let mut v = json!({"error": format!("odd text {FAKE_SERIAL} here")});
        scrub(&mut v, &[(FAKE_SERIAL.into(), BLANKED.into())]);
        assert_eq!(v["error"], "odd text XXXX here");
    }

    #[test]
    fn the_one_shot_summary_names_each_finding() {
        let rows = parse_pw_top(TOP);
        let found: Vec<String> = findings(&rows, Some(&card_4i4()))
            .iter()
            .map(|f| summary_line(&serde_json::to_value(f).unwrap()))
            .collect();
        let text = summary_text(&found);
        assert!(text.starts_with("findings: 2\n"), "{text}");
        assert!(text.contains("\n- quantum_mismatch: VCV Rack (node 97) asks"));
        assert_eq!(summary_text(&[]), "findings: none\n");
    }

    #[test]
    fn home_user_and_host_are_scrubbed_from_values_not_keys() {
        let words = vec![
            ("/users/someone".to_string(), "~".to_string()),
            ("someone".to_string(), "<user>".to_string()),
        ];
        let mut v = json!({"someone": "/users/someone/x and someone", "n": 1});
        scrub(&mut v, &words);
        assert_eq!(v, json!({"someone": "~/x and <user>", "n": 1}));
    }

    /// The Gen 4 `Name` (user-set, may hold part of the serial) is never in
    /// `state.json`: `--json` does not read BYTES controls.
    #[test]
    fn the_gen4_name_never_reaches_state_json() {
        use crate::alsa_state::{FIXTURES, fixture_model};
        let f = FIXTURES
            .iter()
            .find(|f| f.file == "Scarlett Gen 4 16i16.state")
            .unwrap();
        let state = crate::daemon::snapshot_json(&fixture_model(f));
        let text = state_doc(&stamp(None), 0, state).to_string();
        for bad in [
            "536361726c657474203136693136203474682047656e2d3539",
            "Scarlett 16i16 4th Gen-59",
        ] {
            assert!(!text.contains(bad), "state.json holds {bad}");
        }
    }

    #[test]
    fn every_file_says_when_and_how_often() {
        let pw = PwRead {
            links: Err("pw-link is not installed".into()),
            card_state: None,
            metadata: Err("pw-metadata is not installed".into()),
            top: Err("pw-top is not installed".into()),
        };
        for s in [stamp(None), stamp(Some(2))] {
            for doc in [
                state_doc(&s, 1, json!({"type": "state"})),
                meters_doc(&s, 1, json!({"type": "meters_peak"})),
                pipewire_doc(&s, None, &pw),
            ] {
                assert_eq!(doc["updated"], "2026-12-02T10:00:00.000Z");
                assert_eq!(doc["interval_secs"], json!(s.interval_secs));
                assert_eq!(doc["protocol"], JSON_PROTOCOL);
            }
        }
        // A missing tool is "available": false with the reason, never a failure.
        let doc = pipewire_doc(&stamp(None), None, &pw);
        for k in ["clock", "nodes", "links", "card_state"] {
            assert_eq!(doc[k]["available"], false, "{k}");
        }
        assert_eq!(doc["nodes"]["error"], "pw-top is not installed");
        assert_eq!(doc["findings"], json!([]));
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "scarlett-tui-snapshot-{tag}-{}-{:?}",
            std::process::id(),
            thread::current().id()
        ));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn files_are_written_whole_and_private() {
        let d = temp_dir("atomic").join(SNAPSHOT_DIR);
        ensure_dir(&d).unwrap();
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&d), 0o700);
        write_atomic(&d, "state.json", "{\"a\":1}\n").unwrap();
        write_atomic(&d, "state.json", "{\"a\":2}\n").unwrap();
        assert_eq!(
            fs::read_to_string(d.join("state.json")).unwrap(),
            "{\"a\":2}\n"
        );
        assert_eq!(mode(&d.join("state.json")), 0o600);
        let left: Vec<_> = fs::read_dir(&d).unwrap().map(|e| e.unwrap()).collect();
        assert_eq!(left.len(), 1, "no temporary file left behind");

        // A reader racing the writer always sees one whole document.
        let first = json!({"i": -1, "pad": "x".repeat(100_000)}).to_string();
        write_atomic(&d, "state.json", &first).unwrap();
        let reader_dir = d.clone();
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let stop_r = stop.clone();
        let reader = thread::spawn(move || {
            let mut reads = 0;
            while !stop_r.load(Ordering::SeqCst) {
                let t = fs::read_to_string(reader_dir.join("state.json")).unwrap();
                let v: Value = serde_json::from_str(&t).expect("a whole document");
                assert!(v["pad"].as_str().unwrap().len() == 100_000);
                reads += 1;
            }
            reads
        });
        for i in 0..200 {
            let body = json!({"i": i, "pad": "x".repeat(100_000)}).to_string();
            write_atomic(&d, "state.json", &body).unwrap();
        }
        stop.store(true, Ordering::SeqCst);
        assert!(reader.join().expect("reader saw only whole files") > 0);

        // A symbolic link in the folder's place is refused.
        let link = d.parent().unwrap().join("linked");
        std::os::unix::fs::symlink(&d, &link).unwrap();
        assert!(ensure_dir(&link).is_err());
        let _ = fs::remove_dir_all(d.parent().unwrap());
    }
}
