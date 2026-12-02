use crate::alsa_ctl::{
    AlsaCard, CardEntry, ControlError, ControlKind, OpenError, Unopened, discover_focusrite_cards,
    read_stream_rate,
};
use crate::log::{self, Component::Daemon};
use crate::model::{ClipLatch, RouteGroup, ScarlettModel, meter_to_dbfs_with_max};
use crate::pipewire;
use serde::Serialize;
use std::io::{self, Write};
use std::os::unix::io::AsRawFd;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const MAX_STDIN_LINE_BYTES: usize = 8192;
const PW_REFRESH_INTERVAL: Duration = Duration::from_secs(3);

/// The JSON interface's protocol number, sent in every `state` as
/// `protocol`. It goes up by one with every change a reader could notice:
/// a field or command added, removed, renamed, or changed in type or meaning
/// (docs/JSON.md "Version and protocol"). The panel's `Service.qml` names
/// the lowest it needs in `requiredProtocol`.
pub(crate) const JSON_PROTOCOL: u32 = 3;

/// Exit code of `--json`, `--meters` and `--report` when a Focusrite card is
/// found in `/proc/asound` but its control device cannot be opened.
pub const EXIT_UNOPENED: i32 = 3;

/// The binary's version, sent in every `state` as `version`.
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Serialize)]
struct SnapshotPayload<'a> {
    #[serde(rename = "type")]
    msg_type: &'static str,
    version: &'static str,
    protocol: u32,
    connected: bool,
    mixer_available: bool,
    generation: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    card: Option<&'a CardEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    firmware: Option<&'a str>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    firmware_versions: &'a [(String, String)],
    sync_status: String,
    locked: bool,
    active_rate: Option<u32>,
    playback_running: bool,
    capture_running: bool,
    inputs: Vec<InputSummary>,
    phantom: Vec<ToggleSummary>,
    outputs: Vec<OutputSummary>,
    routes: Vec<RouteSummary>,
    has_matrix: bool,
    matrix_size: String,
    matrix: MatrixSummary,
    pw_scarlett_links: usize,
    pipewire_available: bool,
    meter_labels: Vec<MeterLabel>,
}

#[derive(Serialize)]
struct ErrorPayload<'a> {
    #[serde(rename = "type")]
    msg_type: &'static str,
    message: &'a str,
}

#[derive(Serialize)]
struct ToggleSummary {
    numid: u32,
    label: String,
    kind: ControlKind,
    value: Option<i64>,
    text: String,
    active: bool,
    items: Vec<String>,
    rw: bool,
}

#[derive(Serialize)]
struct InputSummary {
    index: u32,
    label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    gain_numid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gain_db: Option<f64>,
    toggles: Vec<ToggleSummary>,
    /// Index of the meter that shows this input (`ScarlettModel::input_meter`).
    #[serde(skip_serializing_if = "Option::is_none")]
    meter: Option<usize>,
}

#[derive(Serialize)]
struct OutputSummary {
    index: u32,
    label: String,
    volume_numid: Option<u32>,
    volume_rw: bool,
    db: Option<f64>,
    mute_numid: Option<u32>,
    mute_rw: bool,
    muted: bool,
    /// The mute switch exists but its value could not be read.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    mute_unknown: bool,
    route_numid: Option<u32>,
    route_rw: bool,
    route: String,
    route_summary: String,
    route_items: Vec<String>,
    route_val: Option<i64>,
}

#[derive(Serialize)]
struct RouteSummary {
    numid: u32,
    group: String,
    label: String,
    current: String,
    summary: String,
    items: Vec<String>,
    val: Option<i64>,
    rw: bool,
}

/// The mix matrix as the Matrix tab shows it: one row per mixer input, one
/// cell per mix, in `mixes` order (docs/JSON.md "matrix").
#[derive(Serialize)]
struct MatrixSummary {
    mixes: Vec<String>,
    inputs: Vec<MatrixRow>,
}

#[derive(Serialize)]
struct MatrixRow {
    index: u32,
    source: String,
    cells: Vec<Option<MatrixCell>>,
}

#[derive(Serialize)]
struct MatrixCell {
    numid: u32,
    /// Raw value, the one `set` takes: record it to put the level back.
    value: Option<i64>,
    db: Option<f64>,
    muted: bool,
    rw: bool,
}

fn matrix_summary(model: &ScarlettModel) -> MatrixSummary {
    let m = &model.matrix;
    if m.is_empty() {
        return MatrixSummary {
            mixes: Vec::new(),
            inputs: Vec::new(),
        };
    }
    let inputs = m
        .inputs
        .iter()
        .map(|&index| MatrixRow {
            index,
            source: model.mixer_input_source(index).to_string(),
            cells: m
                .mixes
                .iter()
                .map(|&mix| {
                    let numid = *m.cells.get(&(mix, index))?;
                    let c = model.controls.get(&numid)?;
                    Some(MatrixCell {
                        numid,
                        value: c.opt_val(),
                        db: c.current_db().map(|db| (db * 100.0).round() / 100.0),
                        muted: c.opt_val().is_some_and(|v| v <= c.min),
                        rw: c.is_editable(),
                    })
                })
                .collect(),
        })
        .collect();
    MatrixSummary {
        mixes: m.mixes.iter().map(|c| c.to_string()).collect(),
        inputs,
    }
}

#[derive(Serialize)]
struct MeterLabel {
    index: usize,
    label: String,
    source: String,
    group: String,
}

#[derive(Serialize)]
struct MeterPayload {
    #[serde(rename = "type")]
    msg_type: &'static str,
    raw: Vec<i64>,
    dbfs: Vec<f64>,
    /// Per-channel clip latch (`model::meter_clips`: full scale on outputs,
    /// ≥ −1 dBFS on every other meter), held until `clip clear`.
    clip: Vec<bool>,
    clip_any: bool,
}

/// Clip latch state, sent when a channel newly latches while the panel is closed
/// and after `clip clear`, so the bar icon can show a clip ring.
#[derive(Serialize)]
struct ClipPayload {
    #[serde(rename = "type")]
    msg_type: &'static str,
    clip: Vec<bool>,
    clip_any: bool,
}

fn clip_payload(clips: &ClipLatch) -> ClipPayload {
    ClipPayload {
        msg_type: "clip",
        clip: clips.as_slice().to_vec(),
        clip_any: clips.any(),
    }
}

/// How often the daemon reads meters for clips while the panel is closed.
const CLIP_WATCH_EVERY: Duration = Duration::from_millis(200);

/// Meter frame interval while meters stream (20 Hz), also used by `--meters`.
const METER_EVERY: Duration = Duration::from_millis(50);

/// Incremental, bounded byte accumulator for non-blocking line-oriented stdin.
/// Preserves partial lines across `WouldBlock` reads and handles multiple
/// commands per chunk cleanly.
struct LineAccumulator {
    buf: Vec<u8>,
    discarding_oversize: bool,
}

impl LineAccumulator {
    fn new() -> Self {
        Self {
            buf: Vec::with_capacity(256),
            discarding_oversize: false,
        }
    }

    fn push_bytes(&mut self, chunk: &[u8]) -> Vec<String> {
        let mut lines = Vec::new();
        for &b in chunk {
            if b == b'\n' {
                if self.discarding_oversize {
                    self.discarding_oversize = false;
                    self.buf.clear();
                } else {
                    if self.buf.last() == Some(&b'\r') {
                        self.buf.pop();
                    }
                    let s = String::from_utf8_lossy(&self.buf).into_owned();
                    self.buf.clear();
                    lines.push(s);
                }
            } else if !self.discarding_oversize {
                if self.buf.len() >= MAX_STDIN_LINE_BYTES {
                    self.buf.clear();
                    self.discarding_oversize = true;
                } else {
                    self.buf.push(b);
                }
            }
        }
        lines
    }

    fn finish(&mut self) -> Option<String> {
        if self.discarding_oversize || self.buf.is_empty() {
            self.buf.clear();
            self.discarding_oversize = false;
            return None;
        }
        if self.buf.last() == Some(&b'\r') {
            self.buf.pop();
        }
        let s = String::from_utf8_lossy(&self.buf).into_owned();
        self.buf.clear();
        Some(s)
    }
}

struct PwShared {
    card: Option<CardEntry>,
    /// Scarlett links from the last `pw-link` run; `None` when it was
    /// missing, failed or timed out, or has not answered yet.
    count: Option<usize>,
    dirty: bool,
    trigger: bool,
    stop: bool,
}

/// Background worker that queries `pw-link` with a bounded timeout so daemon
/// snapshot generation never blocks ALSA events, commands, or meter frames.
struct PwMonitor {
    shared: Arc<(Mutex<PwShared>, Condvar)>,
    handle: Option<thread::JoinHandle<()>>,
}

impl PwMonitor {
    fn spawn() -> Self {
        let shared = Arc::new((
            Mutex::new(PwShared {
                card: None,
                count: None,
                dirty: false,
                trigger: false,
                stop: false,
            }),
            Condvar::new(),
        ));
        let worker_shared = Arc::clone(&shared);
        let handle = thread::spawn(move || {
            loop {
                let card = {
                    let (lock, cv) = &*worker_shared;
                    let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
                    if !st.trigger && !st.stop {
                        let (guard, _) = cv
                            .wait_timeout(st, PW_REFRESH_INTERVAL)
                            .unwrap_or_else(|e| e.into_inner());
                        st = guard;
                    }
                    if st.stop {
                        break;
                    }
                    st.trigger = false;
                    st.card.clone()
                };

                let new_count = match card {
                    Some(ref c) => scarlett_link_count(c),
                    None => None,
                };

                let (lock, _) = &*worker_shared;
                let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
                if st.count != new_count {
                    st.count = new_count;
                    st.dirty = true;
                }
            }
        });
        Self {
            shared,
            handle: Some(handle),
        }
    }

    fn set_card(&self, card: Option<CardEntry>) {
        let (lock, cv) = &*self.shared;
        let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
        st.card = card;
        st.trigger = true;
        cv.notify_one();
    }

    fn request_refresh(&self) {
        let (lock, cv) = &*self.shared;
        let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
        st.trigger = true;
        cv.notify_one();
    }

    fn count(&self) -> Option<usize> {
        let (lock, _) = &*self.shared;
        lock.lock().unwrap_or_else(|e| e.into_inner()).count
    }

    fn take_dirty(&self) -> bool {
        let (lock, _) = &*self.shared;
        let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
        let d = st.dirty;
        st.dirty = false;
        d
    }
}

impl Drop for PwMonitor {
    fn drop(&mut self) {
        let (lock, cv) = &*self.shared;
        {
            let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
            st.stop = true;
            cv.notify_one();
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn toggle_from(model: &ScarlettModel, numid: u32, label: &str) -> Option<ToggleSummary> {
    let c = model.controls.get(&numid)?;
    let val = c.opt_val();
    let (active, text) = match c.kind {
        ControlKind::Bool => match c.opt_bool_val() {
            Some(true) => (true, "On".into()),
            Some(false) => (false, "Off".into()),
            None => (false, "?".into()),
        },
        ControlKind::Enum => (val.unwrap_or(0) > 0, c.enum_label().to_string()),
        ControlKind::Int => match val {
            Some(v) => (
                v > c.min,
                c.current_db()
                    .map(|db| format!("{db:.1} dB"))
                    .unwrap_or_else(|| v.to_string()),
            ),
            None => (false, "?".into()),
        },
    };
    Some(ToggleSummary {
        numid,
        label: label.into(),
        kind: c.kind,
        value: val,
        text,
        active,
        items: c.items.clone(),
        rw: c.is_editable(),
    })
}

/// PipeWire links to `card`, or `None` when `pw-link` is missing, fails or
/// times out: "unreachable" is not "no links".
fn scarlett_link_count(card: &CardEntry) -> Option<usize> {
    pipewire::list_links_for_card(Some(card))
        .ok()
        .map(|ls| ls.iter().filter(|l| l.is_scarlett).count())
}

fn build_snapshot<'a>(
    model: &'a ScarlettModel,
    generation: u64,
    pw_links: Option<usize>,
) -> SnapshotPayload<'a> {
    let inputs = model
        .inputs
        .iter()
        .map(|inp| {
            let mut toggles = Vec::new();
            if let Some(id) = inp.level_numid
                && let Some(t) = toggle_from(model, id, "INST")
            {
                toggles.push(t);
            }
            if let Some(id) = inp.air_numid
                && let Some(t) = toggle_from(model, id, "AIR")
            {
                toggles.push(t);
            }
            if let Some(id) = inp.pad_numid
                && let Some(t) = toggle_from(model, id, "PAD")
            {
                toggles.push(t);
            }
            if let Some(id) = inp.safe_numid
                && let Some(t) = toggle_from(model, id, "SAFE")
            {
                toggles.push(t);
            }
            if let Some(id) = inp.autogain_numid
                && let Some(t) = toggle_from(model, id, "AUTO")
            {
                toggles.push(t);
            }
            if let Some(id) = inp.link_numid
                && let Some(t) = toggle_from(model, id, "LINK")
            {
                toggles.push(t);
            }
            let gain_db = inp
                .gain_numid
                .and_then(|id| model.controls.get(&id))
                .and_then(|c| c.current_db());
            InputSummary {
                index: inp.index,
                label: inp.label.clone(),
                gain_numid: inp.gain_numid,
                gain_db,
                toggles,
                meter: model.input_meter(inp.index),
            }
        })
        .collect();

    let phantom = model
        .phantom_numids
        .iter()
        .filter_map(|&id| {
            let c = model.controls.get(&id)?;
            let short = if c.name.contains("Persistence") {
                "Remember 48V".to_string()
            } else if let Some(rest) = c.name.strip_prefix("Line In ")
                && let Some(ch_range) = rest.split_whitespace().next()
            {
                format!("48V (In {})", ch_range.replace('-', "–"))
            } else {
                "48V Phantom".to_string()
            };
            toggle_from(model, id, &short)
        })
        .collect();

    let outputs = model
        .outputs
        .iter()
        .map(|out| {
            let vol_ctrl = out.volume_numid.and_then(|id| model.controls.get(&id));
            let mute_ctrl = out.mute_numid.and_then(|id| model.controls.get(&id));
            let db = vol_ctrl.and_then(|c| c.current_db());
            let volume_rw = vol_ctrl.map(|c| c.is_editable()).unwrap_or(false);
            let muted = mute_ctrl.map(|c| c.bool_val()).unwrap_or(false);
            let mute_unknown = mute_ctrl.is_some_and(|c| c.opt_bool_val().is_none());
            let mute_rw = mute_ctrl.map(|c| c.is_editable()).unwrap_or(false);
            let route_entry = model
                .routes
                .iter()
                .find(|r| r.group == RouteGroup::AnalogueOut && r.channel == out.index);
            let (route_numid, route_rw, route, route_summary, route_items, route_val) =
                match route_entry {
                    Some(r) => {
                        let c = model.controls.get(&r.numid);
                        (
                            Some(r.numid),
                            c.map(|x| x.is_editable()).unwrap_or(false),
                            r.current.clone(),
                            r.summary.clone(),
                            c.map(|x| x.items.clone()).unwrap_or_default(),
                            c.and_then(|x| x.opt_val()),
                        )
                    }
                    None => (None, false, String::new(), String::new(), Vec::new(), None),
                };
            OutputSummary {
                index: out.index,
                label: out.label.clone(),
                volume_numid: out.volume_numid,
                volume_rw,
                db,
                mute_numid: out.mute_numid,
                mute_rw,
                muted,
                mute_unknown,
                route_numid,
                route_rw,
                route,
                route_summary,
                route_items,
                route_val,
            }
        })
        .collect();

    let routes = model
        .routes
        .iter()
        .map(|r| {
            let c = model.controls.get(&r.numid);
            RouteSummary {
                numid: r.numid,
                group: r.group.title().into(),
                label: r.label.clone(),
                current: r.current.clone(),
                summary: r.summary.clone(),
                items: c.map(|x| x.items.clone()).unwrap_or_default(),
                val: c.and_then(|x| x.opt_val()),
                rw: c.map(|x| x.is_editable()).unwrap_or(false),
            }
        })
        .collect();

    let meter_labels = model
        .meter_channels
        .iter()
        .map(|m| MeterLabel {
            index: m.meter_index,
            label: m.label.clone(),
            source: m.source.clone(),
            group: m.group.title().into(),
        })
        .collect();

    let mixer_available = model.has_mixer_controls();
    let sync_status = if !mixer_available && model.sync_status == "Unknown" {
        "Mixer unavailable".to_string()
    } else {
        model.sync_status.clone()
    };

    SnapshotPayload {
        msg_type: "state",
        version: VERSION,
        protocol: JSON_PROTOCOL,
        connected: true,
        mixer_available,
        generation,
        card: Some(&model.card),
        firmware: model.firmware.as_deref(),
        firmware_versions: &model.firmware_versions,
        sync_status,
        locked: model.is_locked(),
        active_rate: model.stream.active_rate,
        playback_running: model.stream.playback_running,
        capture_running: model.stream.capture_running,
        inputs,
        phantom,
        outputs,
        routes,
        has_matrix: !model.matrix.is_empty(),
        matrix_size: if model.matrix.is_empty() {
            String::new()
        } else {
            format!("{}×{}", model.matrix.mixes.len(), model.matrix.inputs.len())
        },
        matrix: matrix_summary(model),
        pw_scarlett_links: pw_links.unwrap_or(0),
        pipewire_available: pw_links.is_some(),
        meter_labels,
    }
}

/// The `--json` snapshot of `model` as a JSON value, for tests elsewhere in
/// the crate (`alsa_state` builds one for every vendored state file).
#[cfg(test)]
pub(crate) fn snapshot_json(model: &ScarlettModel) -> serde_json::Value {
    serde_json::to_value(build_snapshot(model, 1, Some(0))).expect("snapshot serialises")
}

fn emit_json<T: Serialize>(val: &T) -> io::Result<()> {
    let line = serde_json::to_string(val).map_err(io::Error::other)?;
    let mut out = io::stdout().lock();
    writeln!(out, "{line}")?;
    out.flush()
}

fn emit_error(msg: &str) -> io::Result<()> {
    emit_json(&ErrorPayload {
        msg_type: "error",
        message: msg,
    })
}

fn emit_disconnected(generation: u64, unopened: Option<&Unopened>) -> io::Result<()> {
    emit_json(&disconnected_json(generation, unopened))
}

/// The fields that say a card was found but cannot be opened: `card`,
/// `control_error` and `control_error_message`, added to `doc`.
fn add_unopened(doc: &mut serde_json::Value, u: &Unopened) {
    doc["card"] = serde_json::to_value(&u.card).unwrap_or_default();
    doc["control_error"] = u.error.kind.as_str().into();
    doc["control_error_message"] = u.sentence().into();
}

/// The `state` message sent while no card can be read. With `unopened`, a
/// card was found and its control device would not open: it says which and why.
fn disconnected_json(generation: u64, unopened: Option<&Unopened>) -> serde_json::Value {
    let mut doc = serde_json::json!({
        "type": "state",
        "version": VERSION,
        "protocol": JSON_PROTOCOL,
        "connected": false,
        "mixer_available": false,
        "generation": generation,
        "sync_status": "Disconnected",
        "locked": false,
        "inputs": [],
        "phantom": [],
        "outputs": [],
        "routes": [],
        "has_matrix": false,
        "matrix_size": "",
        "matrix": {"mixes": [], "inputs": []},
        "pw_scarlett_links": 0,
        "pipewire_available": false,
        "meter_labels": []
    });
    if let Some(u) = unopened {
        add_unopened(&mut doc, u);
    }
    doc
}

/// Open `entry`'s control interface and build its model, or say why not.
fn open_entry(entry: CardEntry) -> Result<(AlsaCard, ScarlettModel), Box<Unopened>> {
    let alsa = match AlsaCard::open(entry.index) {
        Ok(a) => a,
        Err(error) => return Err(Box::new(Unopened { card: entry, error })),
    };
    let ctrls = match alsa.enumerate() {
        Ok(c) => c,
        Err(e) => {
            return Err(Box::new(Unopened {
                card: entry,
                error: OpenError::other(format!("control list: {e}")),
            }));
        }
    };
    let stream = read_stream_rate(entry.index);
    Ok((alsa, ScarlettModel::build(entry, stream, ctrls)))
}

/// Find the selected (or first) Focusrite card, open its control interface
/// and build its model. `Err(None)` when no card is found; `Err(Some(_))`
/// when one is found but cannot be opened or read.
fn open_model(
    card_override: Option<u32>,
) -> Result<(AlsaCard, ScarlettModel), Option<Box<Unopened>>> {
    let cards = discover_focusrite_cards();
    let entry = match card_override {
        Some(idx) => cards.into_iter().find(|c| c.index == idx),
        None => cards.into_iter().next(),
    }
    .ok_or(None)?;
    open_entry(entry).map_err(Some)
}

/// One `--list --json` element: the snapshot's `card` block, and whether
/// its control device opens.
#[derive(Serialize)]
struct ListEntry {
    #[serde(flatten)]
    card: CardEntry,
    control_open: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    control_error: Option<ControlError>,
    #[serde(skip_serializing_if = "Option::is_none")]
    control_error_message: Option<String>,
}

impl ListEntry {
    fn new(card: CardEntry, open: Result<(), OpenError>) -> Self {
        match open {
            Ok(()) => Self {
                card,
                control_open: true,
                control_error: None,
                control_error_message: None,
            },
            Err(error) => {
                let kind = error.kind;
                let u = Unopened { card, error };
                Self {
                    control_error: Some(kind),
                    control_error_message: Some(u.sentence()),
                    control_open: false,
                    card: u.card,
                }
            }
        }
    }
}

/// Each detected card, with the result of opening its control device once
/// (and closing it at once). `--list` and `--list --json` share it.
pub fn list_cards() -> Vec<(CardEntry, Result<(), OpenError>)> {
    discover_focusrite_cards()
        .into_iter()
        .map(|c| {
            let open = AlsaCard::open(c.index).map(drop);
            (c, open)
        })
        .collect()
}

/// One `--list` text line; a card whose control device does not open says
/// so and why, as the `control_error` value.
pub fn list_line(c: &CardEntry, error: Option<ControlError>) -> String {
    let line = format!(
        "card {} [{}]: {} ({}, USB {})",
        c.index, c.alsa_id, c.name, c.generation, c.usb_id
    );
    match error {
        None => line,
        Some(k) => format!("{line}: controls cannot be opened ({})", k.as_str()),
    }
}

/// `--list --json`: every detected Focusrite card, serialised as the
/// snapshot's `card` block plus `control_open`, as one JSON array. Always
/// exits 0; no card is `[]`.
pub fn run_list_json() -> i32 {
    let list: Vec<ListEntry> = list_cards()
        .into_iter()
        .map(|(c, open)| ListEntry::new(c, open))
        .collect();
    let _ = emit_json(&list);
    0
}

pub fn run_once_json(card_override: Option<u32>) -> i32 {
    let doc = snapshot_document(card_override);
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{}", doc.line).and_then(|_| out.flush());
    doc.code
}

/// The `--json` document, as `--json` prints it and `--report` embeds it.
pub struct SnapshotDocument {
    /// 0: the snapshot. 1: no card found. [`EXIT_UNOPENED`]: a card found
    /// but not opened, with the disconnected `state` saying why.
    pub code: i32,
    /// The card it describes, also when it could not be opened.
    pub card: Option<CardEntry>,
    /// The sentence saying why the card could not be opened.
    pub unopened: Option<String>,
    /// The document, one line.
    pub line: String,
}

pub fn snapshot_document(card_override: Option<u32>) -> SnapshotDocument {
    let (alsa, model) = match open_model(card_override) {
        Ok(opened) => opened,
        Err(None) => {
            return SnapshotDocument {
                code: 1,
                card: None,
                unopened: None,
                line: disconnected_json(0, None).to_string(),
            };
        }
        Err(Some(u)) => {
            return SnapshotDocument {
                code: EXIT_UNOPENED,
                line: disconnected_json(0, Some(&*u)).to_string(),
                unopened: Some(u.sentence()),
                card: Some(u.card),
            };
        }
    };
    drop(alsa);
    let pw_count = scarlett_link_count(&model.card);
    let line = serde_json::to_string(&build_snapshot(&model, 1, pw_count)).unwrap_or_else(|e| {
        serde_json::json!({"type": "error", "message": e.to_string()}).to_string()
    });
    SnapshotDocument {
        code: 0,
        card: Some(model.card.clone()),
        unopened: None,
        line,
    }
}

/// Log the channels that newly latched a clip on this frame.
fn log_clips(before: &[bool], clips: &ClipLatch, model: &ScarlettModel) {
    log::clips_latched(Daemon, before, clips.as_slice(), |i| {
        log::meter_label(model, i)
    });
}

/// Peak of each meter over a `--meters` run, with the clip latch over the
/// same frames.
#[derive(Debug, Default)]
struct MeterPeaks {
    peak_raw: Vec<i64>,
    clips: ClipLatch,
    samples: u64,
}

impl MeterPeaks {
    /// Fold one raw meter frame into the peaks and the clip latch.
    fn push(&mut self, raw: &[i64], model: &ScarlettModel) {
        if self.peak_raw.len() != raw.len() {
            self.peak_raw.resize(raw.len(), 0);
        }
        for (peak, &v) in self.peak_raw.iter_mut().zip(raw) {
            *peak = (*peak).max(v);
        }
        self.clips
            .update(raw, model.meter_max, |i| model.meter_group(i));
        self.samples += 1;
    }
}

#[derive(Serialize)]
struct MetersReport<'a> {
    #[serde(rename = "type")]
    msg_type: &'static str,
    connected: bool,
    mixer_available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    card: Option<&'a CardEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    control_error: Option<ControlError>,
    #[serde(skip_serializing_if = "Option::is_none")]
    control_error_message: Option<String>,
    /// Time from the first frame to the last; 0 for a single read.
    seconds: f64,
    samples: u64,
    /// Full scale of the `Level Meter` control; `null` when there is none.
    meter_max: Option<i64>,
    clip_any: bool,
    channels: Vec<MeterPeak>,
}

#[derive(Serialize)]
struct MeterPeak {
    index: usize,
    label: String,
    group: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    peak_raw: i64,
    peak_dbfs: f64,
    /// The same latch as the TUI and the daemon (`model::meter_clips`).
    clipped: bool,
}

/// The `--meters` report for `model` (`None`: no card read; `unopened`
/// then says which card was found and why it was not opened), from `peaks`.
fn meters_report<'a>(
    model: Option<&'a ScarlettModel>,
    unopened: Option<&'a Unopened>,
    peaks: &MeterPeaks,
    seconds: f64,
) -> MetersReport<'a> {
    let has_meter = model.is_some_and(|m| m.meter_numid.is_some());
    let channels = match model {
        Some(m) if has_meter => peaks
            .peak_raw
            .iter()
            .enumerate()
            .map(|(i, &raw)| {
                let mc = m.meter_channels.get(i);
                MeterPeak {
                    index: i,
                    label: mc.map_or_else(|| format!("Meter {:02}", i + 1), |c| c.label.clone()),
                    group: m.meter_group(i).title().into(),
                    source: mc.map(|c| c.source.clone()).filter(|s| !s.is_empty()),
                    peak_raw: raw,
                    peak_dbfs: (meter_to_dbfs_with_max(raw, m.meter_max) * 100.0).round() / 100.0,
                    clipped: peaks.clips.get(i),
                }
            })
            .collect(),
        _ => Vec::new(),
    };
    MetersReport {
        msg_type: "meters_peak",
        connected: model.is_some(),
        mixer_available: model.is_some_and(|m| m.has_mixer_controls()),
        card: model.map(|m| &m.card).or(unopened.map(|u| &u.card)),
        control_error: unopened.map(|u| u.error.kind),
        control_error_message: unopened.map(Unopened::sentence),
        seconds: (seconds * 100.0).round() / 100.0,
        samples: peaks.samples,
        meter_max: model.filter(|_| has_meter).map(|m| m.meter_max),
        clip_any: peaks.clips.any(),
        channels,
    }
}

/// `--meters [SECS]`: read the meters once, or at the daemon's 20 Hz for
/// `secs`, then print one JSON document of each channel's peak. Exit codes
/// follow `--json`: 1 when no card is found, [`EXIT_UNOPENED`] when one is
/// found but cannot be opened, 0 otherwise (also when the device has no
/// `Level Meter` control: `channels` is then empty).
pub fn run_meters(card_override: Option<u32>, secs: f64) -> i32 {
    let (code, doc) = meters_document(card_override, secs);
    let _ = emit_json(&doc);
    code
}

/// The `--meters` document and its exit code, as `--meters` prints it and
/// `--snapshot` writes it: a `meters_peak`, or an `error` when a read fails.
pub fn meters_document(card_override: Option<u32>, secs: f64) -> (i32, serde_json::Value) {
    let to_value = |r: MetersReport| serde_json::to_value(r).unwrap_or_default();
    let mut peaks = MeterPeaks::default();
    let (alsa, model) = match open_model(card_override) {
        Ok(opened) => opened,
        Err(unopened) => {
            let doc = to_value(meters_report(None, unopened.as_deref(), &peaks, 0.0));
            return (if unopened.is_some() { EXIT_UNOPENED } else { 1 }, doc);
        }
    };
    let Some(meter) = model.meter_numid.and_then(|id| model.controls.get(&id)) else {
        return (0, to_value(meters_report(Some(&model), None, &peaks, 0.0)));
    };
    let length = Duration::from_secs_f64(secs);
    let start = Instant::now();
    let seconds = loop {
        match alsa.read_values(meter.numid, meter.kind, meter.count) {
            Ok(raw) => peaks.push(&raw, &model),
            Err(e) => {
                let message = format!("Level Meter read failed: {e}");
                let doc = serde_json::to_value(ErrorPayload {
                    msg_type: "error",
                    message: &message,
                })
                .unwrap_or_default();
                return (1, doc);
            }
        }
        let read_at = start.elapsed();
        let next = METER_EVERY * peaks.samples as u32;
        if next > length {
            break read_at.as_secs_f64();
        }
        thread::sleep(next.saturating_sub(start.elapsed()));
    };
    (
        0,
        to_value(meters_report(Some(&model), None, &peaks, seconds)),
    )
}

#[derive(Debug, PartialEq, Eq)]
enum DaemonCmd {
    MetersOn,
    MetersOff,
    Refresh,
    ClipClear,
    Set {
        numid: u32,
        val: i64,
        expected_gen: Option<u64>,
    },
    Unknown,
}

fn parse_command(line: &str) -> DaemonCmd {
    let trimmed = line.trim();
    if trimmed == "meters on" {
        return DaemonCmd::MetersOn;
    }
    if trimmed == "meters off" {
        return DaemonCmd::MetersOff;
    }
    if trimmed == "refresh" {
        return DaemonCmd::Refresh;
    }
    if trimmed == "clip clear" {
        return DaemonCmd::ClipClear;
    }
    if let Some(rest) = trimmed.strip_prefix("set ") {
        let mut parts = rest.split_whitespace();
        if let (Some(id_s), Some(val_s)) = (parts.next(), parts.next())
            && let (Ok(numid), Ok(val)) = (id_s.parse::<u32>(), val_s.parse::<i64>())
        {
            let expected_gen = match parts.next() {
                Some(gen_s) => match gen_s.parse::<u64>() {
                    Ok(g) => Some(g),
                    Err(_) => return DaemonCmd::Unknown,
                },
                None => None,
            };
            return DaemonCmd::Set {
                numid,
                val,
                expected_gen,
            };
        }
    }
    DaemonCmd::Unknown
}

fn read_stdin_nonblocking(fd: i32, acc: &mut LineAccumulator) -> (Vec<String>, bool) {
    let mut lines = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        let n = unsafe { libc::read(fd, chunk.as_mut_ptr().cast(), chunk.len()) };
        if n > 0 {
            lines.extend(acc.push_bytes(&chunk[..n as usize]));
        } else if n == 0 {
            if let Some(last) = acc.finish() {
                lines.push(last);
            }
            return (lines, true);
        } else {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            if err.kind() == io::ErrorKind::WouldBlock {
                return (lines, false);
            }
            return (lines, true);
        }
    }
}

struct DaemonState {
    alsa: Option<AlsaCard>,
    model: Option<ScarlettModel>,
    generation: u64,
    meters_on: bool,
    clips: ClipLatch,
    pw: PwMonitor,
}

impl DaemonState {
    fn disconnect(&mut self) -> io::Result<()> {
        if let Some(m) = &self.model {
            log::warn(Daemon, &format!("card {} disconnected", m.card.index));
        }
        self.alsa = None;
        self.model = None;
        self.clips = ClipLatch::default();
        self.generation = self.generation.wrapping_add(1);
        self.pw.set_card(None);
        emit_disconnected(self.generation, None)
    }

    fn emit_current_snapshot(&self) -> io::Result<()> {
        match &self.model {
            Some(m) => emit_json(&build_snapshot(m, self.generation, self.pw.count())),
            None => emit_disconnected(self.generation, None),
        }
    }

    /// Drain pending ALSA events and apply value, metadata, or structural updates.
    /// Returns `Ok(true)` if an event changed state (and emitted a snapshot).
    fn process_alsa_events(&mut self) -> io::Result<bool> {
        let (Some(alsa), Some(model)) = (&self.alsa, &mut self.model) else {
            return Ok(false);
        };
        if !alsa.exists() {
            self.disconnect()?;
            return Ok(true);
        }
        let events = match alsa.drain_events() {
            Ok(ev) => ev,
            Err(_) => {
                self.disconnect()?;
                return Ok(true);
            }
        };

        let meter_id = model.meter_numid;
        if events.structural {
            if let Ok(ctrls) = alsa.enumerate() {
                let stream = read_stream_rate(model.card.index);
                *model = ScarlettModel::build(model.card.clone(), stream, ctrls);
                log::info(
                    Daemon,
                    &log::rebuilt_message("controls added or removed", model),
                );
                self.generation = self.generation.wrapping_add(1);
                self.emit_current_snapshot()?;
                return Ok(true);
            }
            return Ok(false);
        }

        let mut changed_any = false;
        for id in events.meta_changed {
            if Some(id) == meter_id {
                continue;
            }
            if let Some(updated) = alsa.describe_and_read(id) {
                model.controls.insert(id, updated);
                changed_any = true;
            }
        }
        for id in events.value_changed {
            if Some(id) == meter_id {
                continue;
            }
            if let Some(c) = model.controls.get_mut(&id) {
                let _ = alsa.refresh_control_value(c);
                changed_any = true;
            }
        }

        if changed_any {
            model.stream = read_stream_rate(model.card.index);
            model.recompute_derived();
            self.emit_current_snapshot()?;
        }
        Ok(changed_any)
    }

    fn handle_command(&mut self, line: &str) -> io::Result<()> {
        match parse_command(line) {
            DaemonCmd::MetersOn => {
                self.meters_on = true;
            }
            DaemonCmd::MetersOff => {
                self.meters_on = false;
            }
            DaemonCmd::ClipClear => {
                self.clips.clear();
                emit_json(&clip_payload(&self.clips))?;
            }
            DaemonCmd::Refresh => {
                self.pw.request_refresh();
                if let (Some(alsa), Some(model)) = (&self.alsa, &mut self.model)
                    && let Ok(ctrls) = alsa.enumerate()
                {
                    let stream = read_stream_rate(model.card.index);
                    *model = ScarlettModel::build(model.card.clone(), stream, ctrls);
                    self.generation = self.generation.wrapping_add(1);
                    self.emit_current_snapshot()?;
                } else {
                    self.emit_current_snapshot()?;
                }
            }
            DaemonCmd::Set {
                numid,
                val,
                expected_gen,
            } => {
                // Process any pending ALSA structural/metadata events BEFORE writing.
                self.process_alsa_events()?;

                if let Some(g) = expected_gen
                    && g != self.generation
                {
                    log::warn(
                        Daemon,
                        &format!(
                            "stale set #{numid} rejected: generation {g}, current {}",
                            self.generation
                        ),
                    );
                    emit_error("Stale control write rejected after state change")?;
                    self.emit_current_snapshot()?;
                    return Ok(());
                }

                let (Some(alsa), Some(model)) = (&self.alsa, &mut self.model) else {
                    emit_error("No Focusrite device connected")?;
                    return Ok(());
                };
                let Some(ctrl) = model.controls.get(&numid).cloned() else {
                    log::warn(Daemon, &format!("set #{numid} rejected: no such control"));
                    emit_error(&format!("Control #{numid} not found"))?;
                    self.emit_current_snapshot()?;
                    return Ok(());
                };
                if let Err(e) = alsa.write_single(&ctrl, val) {
                    emit_error(&e)?;
                    self.emit_current_snapshot()?;
                    return Ok(());
                }
                let readback = match model.controls.get_mut(&numid) {
                    Some(c) => alsa.refresh_control_value(c),
                    None => Err(format!("Control #{numid} vanished after write")),
                };
                if let Err(e) = readback {
                    emit_error(&format!("Write readback failed: {e}"))?;
                    self.emit_current_snapshot()?;
                    return Ok(());
                }
                model.recompute_derived();
                self.emit_current_snapshot()?;
            }
            DaemonCmd::Unknown => {}
        }
        Ok(())
    }
}

/// Why the daemon loop ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Exit {
    StdinEof,
    StdoutClosed,
}

/// `--daemon`: log the start, run until stdin reaches EOF or stdout closes,
/// log why it stopped. Always exits 0.
pub fn run_daemon(card_override: Option<u32>) -> i32 {
    log::info(
        Daemon,
        &format!(
            "started (scarlett-tui {}, {})",
            env!("CARGO_PKG_VERSION"),
            log::card_choice(card_override)
        ),
    );
    let why = daemon_loop(card_override);
    log::info(
        Daemon,
        match why {
            Exit::StdinEof => "stdin reached EOF; stopped",
            Exit::StdoutClosed => "stdout closed; stopped",
        },
    );
    log::shutdown();
    0
}

fn daemon_loop(card_override: Option<u32>) -> Exit {
    let stdin_fd = io::stdin().as_raw_fd();
    // Set stdin non-blocking so poll() drives both stdin and ALSA events cleanly.
    unsafe {
        let flags = libc::fcntl(stdin_fd, libc::F_GETFL);
        if flags >= 0 {
            libc::fcntl(stdin_fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }

    let mut state = DaemonState {
        alsa: None,
        model: None,
        generation: 0,
        meters_on: false,
        clips: ClipLatch::default(),
        pw: PwMonitor::spawn(),
    };
    let mut last_meter = Instant::now();
    let mut last_clip_watch = Instant::now();
    let mut last_scan = Instant::now() - Duration::from_secs(10);
    let mut last_poll_fallback = Instant::now();
    let mut last_rate_poll = Instant::now();
    let mut acc = LineAccumulator::new();

    loop {
        // Scan for device when disconnected
        if state.alsa.is_none() && last_scan.elapsed() >= Duration::from_secs(2) {
            last_scan = Instant::now();
            let cards = discover_focusrite_cards();
            let selected = match card_override {
                Some(idx) => cards.into_iter().find(|c| c.index == idx),
                None => cards.into_iter().next(),
            };
            match selected.map(open_entry) {
                Some(Ok((alsa, model))) => {
                    state.pw.set_card(Some(model.card.clone()));
                    log::info(
                        Daemon,
                        &log::connected_message(&model, alsa.events_subscribed),
                    );
                    state.generation = state.generation.wrapping_add(1);
                    state.alsa = Some(alsa);
                    state.model = Some(model);
                    if state.emit_current_snapshot().is_err() {
                        return Exit::StdoutClosed;
                    }
                }
                opened => {
                    let unopened = opened.and_then(Result::err);
                    if emit_disconnected(state.generation, unopened.as_deref()).is_err() {
                        return Exit::StdoutClosed;
                    }
                }
            }
        }

        // If connected without event subscription or waiting for FCP mixer controls,
        // periodically re-enumerate so late-appearing controls are discovered.
        if let (Some(alsa), Some(model)) = (&state.alsa, &mut state.model)
            && (!alsa.events_subscribed || !model.has_mixer_controls())
            && last_poll_fallback.elapsed() >= Duration::from_secs(2)
        {
            last_poll_fallback = Instant::now();
            if !alsa.exists() {
                if state.disconnect().is_err() {
                    return Exit::StdoutClosed;
                }
                continue;
            }
            if let Ok(ctrls) = alsa.enumerate() {
                let prev_count = model.controls.len();
                let prev_avail = model.has_mixer_controls();
                let stream = read_stream_rate(model.card.index);
                let new_model = ScarlettModel::build(model.card.clone(), stream, ctrls);
                let rebuilt = new_model.controls.len() != prev_count
                    || new_model.has_mixer_controls() != prev_avail;
                *model = new_model;
                if rebuilt {
                    log::info(Daemon, &log::rebuilt_message("polling", model));
                }
                if rebuilt || !alsa.events_subscribed {
                    state.generation = state.generation.wrapping_add(1);
                    if state.emit_current_snapshot().is_err() {
                        return Exit::StdoutClosed;
                    }
                }
            }
        }

        let mut pfds = vec![libc::pollfd {
            fd: stdin_fd,
            events: libc::POLLIN,
            revents: 0,
        }];
        if let Some(ref alsa) = state.alsa {
            pfds.extend(alsa.poll_fds());
        }

        let timeout_ms = if state.meters_on && state.alsa.is_some() {
            METER_EVERY.as_millis() as i32
        } else if state.alsa.is_some() {
            CLIP_WATCH_EVERY.as_millis() as i32
        } else {
            500
        };
        let _ = unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as libc::nfds_t, timeout_ms) };

        // 1. Always process pending ALSA events before executing stdin writes.
        if state.process_alsa_events().is_err() {
            return Exit::StdoutClosed;
        }

        // 2. Process stdin commands with persistent line buffering across WouldBlock.
        if (pfds[0].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR)) != 0 {
            let (lines, eof) = read_stdin_nonblocking(stdin_fd, &mut acc);
            for line in lines {
                if state.handle_command(&line).is_err() {
                    return Exit::StdoutClosed;
                }
            }
            if eof {
                return Exit::StdinEof;
            }
        }

        // 3. Emit updated state if PipeWire links or stream sample rate changed.
        let mut status_changed = state.pw.take_dirty();
        if last_rate_poll.elapsed() >= Duration::from_secs(2) {
            last_rate_poll = Instant::now();
            if let Some(ref mut model) = state.model {
                let new_stream = read_stream_rate(model.card.index);
                if new_stream.active_rate != model.stream.active_rate
                    || new_stream.playback_running != model.stream.playback_running
                    || new_stream.capture_running != model.stream.capture_running
                {
                    model.stream = new_stream;
                    status_changed = true;
                }
            }
        }
        if status_changed && state.model.is_some() && state.emit_current_snapshot().is_err() {
            return Exit::StdoutClosed;
        }

        // 5. With the panel closed, watch for clips at 5 Hz and report new latches.
        if !state.meters_on
            && last_clip_watch.elapsed() >= CLIP_WATCH_EVERY
            && let (Some(alsa), Some(model)) = (&state.alsa, &state.model)
            && let Some(mid) = model.meter_numid
            && let Some(mc) = model.controls.get(&mid)
            && let Ok(raw) = alsa.read_values(mid, mc.kind, mc.count)
        {
            last_clip_watch = Instant::now();
            let before = state.clips.as_slice().to_vec();
            let newly = state
                .clips
                .update(&raw, model.meter_max, |i| model.meter_group(i));
            if newly {
                log_clips(&before, &state.clips, model);
            }
            if newly && emit_json(&clip_payload(&state.clips)).is_err() {
                return Exit::StdoutClosed;
            }
        }

        // 4. Stream hardware meters when requested (panel open)
        if state.meters_on
            && last_meter.elapsed() >= METER_EVERY
            && let (Some(alsa), Some(model)) = (&state.alsa, &state.model)
            && let Some(mid) = model.meter_numid
            && let Some(mc) = model.controls.get(&mid)
            && let Ok(raw) = alsa.read_values(mid, mc.kind, mc.count)
        {
            last_meter = Instant::now();
            let dbfs: Vec<f64> = raw
                .iter()
                .map(|&v| meter_to_dbfs_with_max(v, model.meter_max))
                .collect();
            let before = state.clips.as_slice().to_vec();
            if state
                .clips
                .update(&raw, model.meter_max, |i| model.meter_group(i))
            {
                log_clips(&before, &state.clips, model);
            }
            if emit_json(&MeterPayload {
                msg_type: "meters",
                raw,
                dbfs,
                clip: state.clips.as_slice().to_vec(),
                clip_any: state.clips.any(),
            })
            .is_err()
            {
                return Exit::StdoutClosed;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::collections::{BTreeMap, BTreeSet};

    /// Key path → JSON types seen there. Object keys join with `.`; array
    /// elements add `[]` (`inputs[].toggles[].label`).
    type Shape = BTreeMap<String, BTreeSet<&'static str>>;

    fn json_type(v: &Value) -> &'static str {
        match v {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Number(n) if n.is_f64() => "number",
            Value::Number(_) => "integer",
            Value::String(_) => "string",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        }
    }

    fn collect_shape(v: &Value, path: &str, out: &mut Shape) {
        let mut visit = |child: &Value, p: String| {
            out.entry(p.clone()).or_default().insert(json_type(child));
            collect_shape(child, &p, out);
        };
        match v {
            Value::Object(map) => {
                for (k, child) in map {
                    let p = if path.is_empty() {
                        k.clone()
                    } else {
                        format!("{path}.{k}")
                    };
                    visit(child, p);
                }
            }
            Value::Array(items) => {
                for child in items {
                    visit(child, format!("{path}[]"));
                }
            }
            _ => {}
        }
    }

    /// One documented field: its allowed types, and whether it may be absent.
    struct DocField {
        types: BTreeSet<String>,
        optional: bool,
    }

    /// Read the ```text block after `<!-- shape: NAME -->` in docs/JSON.md.
    /// Each line is `path  type[|type]  required|optional  description…`.
    fn doc_shape(name: &str) -> BTreeMap<String, DocField> {
        const DOC: &str = include_str!("../docs/JSON.md");
        let marker = format!("<!-- shape: {name} -->");
        let after = DOC
            .split_once(&marker)
            .unwrap_or_else(|| panic!("docs/JSON.md has no {marker}"))
            .1;
        let body = after
            .split_once("```text\n")
            .and_then(|(_, rest)| rest.split_once("```"))
            .unwrap_or_else(|| panic!("{marker} is not followed by a text block"))
            .0;
        body.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let mut cols = l.split_whitespace();
                let path = cols.next().unwrap().to_string();
                let types = cols
                    .next()
                    .unwrap_or_else(|| panic!("{name}: {path} has no type"))
                    .split('|')
                    .map(String::from)
                    .collect();
                let optional = match cols.next() {
                    Some("optional") => true,
                    Some("required") => false,
                    other => panic!("{name}: {path}: want required|optional, got {other:?}"),
                };
                (path, DocField { types, optional })
            })
            .collect()
    }

    /// Fail on any field the doc does not list, any type it does not allow,
    /// and any required field no sample carried.
    fn assert_documented(name: &str, samples: &[Value]) {
        let mut seen = Shape::new();
        for s in samples {
            collect_shape(s, "", &mut seen);
        }
        let doc = doc_shape(name);
        let mut problems = Vec::new();
        for (path, types) in &seen {
            match doc.get(path) {
                None => problems.push(format!("undocumented field {path} ({types:?})")),
                Some(d) => {
                    for t in types {
                        if !d.types.contains(*t) {
                            problems.push(format!("{path} is {t}, docs say {:?}", d.types));
                        }
                    }
                }
            }
        }
        for (path, d) in &doc {
            if !d.optional && !seen.contains_key(path) {
                problems.push(format!("documented field {path} never appeared"));
            }
        }
        assert!(
            problems.is_empty(),
            "docs/JSON.md `{name}` is out of date:\n  {}",
            problems.join("\n  ")
        );
    }

    #[test]
    fn json_doc_matches_every_message_shape() {
        // The snapshot of the demo and of every vendored real-device dump.
        let mut snapshots = vec![snapshot_json(&crate::model::fixtures::model_demo())];
        for f in crate::alsa_state::FIXTURES {
            snapshots.push(snapshot_json(&crate::alsa_state::fixture_model(f)));
        }
        assert_documented("state", &snapshots);
        let model = crate::model::fixtures::model_demo();
        let unopened = unopened_demo(ControlError::DeviceMissing);
        assert_documented(
            "state-disconnected",
            &[
                disconnected_json(3, None),
                disconnected_json(3, Some(&unopened)),
            ],
        );

        let mut raw = vec![0; model.meter_channels.len()];
        raw[12] = model.meter_max;
        let mut peaks = MeterPeaks::default();
        peaks.push(&raw, &model);
        assert_documented(
            "meters_peak",
            &[
                serde_json::to_value(meters_report(Some(&model), None, &peaks, 1.0)).unwrap(),
                serde_json::to_value(meters_report(None, None, &MeterPeaks::default(), 0.0))
                    .unwrap(),
                serde_json::to_value(meters_report(
                    None,
                    Some(&unopened),
                    &MeterPeaks::default(),
                    0.0,
                ))
                .unwrap(),
            ],
        );
        assert_documented(
            "meters",
            &[serde_json::to_value(MeterPayload {
                msg_type: "meters",
                raw: raw.clone(),
                dbfs: raw
                    .iter()
                    .map(|&v| meter_to_dbfs_with_max(v, model.meter_max))
                    .collect(),
                clip: peaks.clips.as_slice().to_vec(),
                clip_any: peaks.clips.any(),
            })
            .unwrap()],
        );
        assert_documented(
            "clip",
            &[serde_json::to_value(clip_payload(&peaks.clips)).unwrap()],
        );
        let cards = vec![
            ListEntry::new(model.card.clone(), Ok(())),
            ListEntry::new(model.card.clone(), Err(unopened.error.clone())),
        ];
        let list = serde_json::to_value(&cards).unwrap();
        assert_documented("list", &[list.clone(), serde_json::json!([])]);
        // The snapshot's card block, plus whether the control device opens.
        let mut card = list[0].clone();
        assert_eq!(card["control_open"], true);
        card.as_object_mut().unwrap().remove("control_open");
        assert_eq!(card, snapshot_json(&model)["card"]);
        assert_eq!(list[1]["control_open"], false);
        assert_eq!(list[1]["control_error"], "device_missing");
        assert_documented(
            "error",
            &[serde_json::to_value(ErrorPayload {
                msg_type: "error",
                message: "Control #1 not found",
            })
            .unwrap()],
        );
        snapshot_files_match_their_shapes(&model, &peaks, &unopened);
    }

    /// The `--snapshot` files: each wrapper against its own list, and the
    /// document it wraps against the list of that document.
    fn snapshot_files_match_their_shapes(
        model: &ScarlettModel,
        peaks: &MeterPeaks,
        unopened: &Unopened,
    ) {
        use crate::pipewire::{PwCardState, PwLink, PwSink, PwVolume};
        use crate::snapshot::{self, PwRead, Stamp};
        let stamps = [
            Stamp {
                updated: "2026-12-02T10:00:00.000Z".into(),
                interval_secs: None,
            },
            Stamp {
                updated: "2026-12-02T10:00:02.000Z".into(),
                interval_secs: Some(2),
            },
        ];
        /// The wrapper with `{}` under `key`, and what was there.
        fn split(mut doc: Value, key: &str) -> (Value, Value) {
            let inner = doc[key].take();
            doc[key] = serde_json::json!({});
            (doc, inner)
        }
        let states = [
            (0, snapshot_json(model)),
            (EXIT_UNOPENED, disconnected_json(0, Some(unopened))),
            (1, disconnected_json(0, None)),
        ];
        let (mut outer, mut connected, mut disconnected) = (vec![], vec![], vec![]);
        for s in &stamps {
            for (code, state) in &states {
                let (o, i) = split(snapshot::state_doc(s, *code, state.clone()), "state");
                outer.push(o);
                if *code == 0 {
                    &mut connected
                } else {
                    &mut disconnected
                }
                .push(i);
            }
        }
        assert_documented("snapshot_state", &outer);
        assert_documented("state", &connected);
        assert_documented("state-disconnected", &disconnected);

        let meters = serde_json::to_value(meters_report(Some(model), None, peaks, 1.0)).unwrap();
        let (o, i) = split(snapshot::meters_doc(&stamps[1], 0, meters), "meters");
        assert_documented("snapshot_meters", &[o]);
        assert_documented("meters_peak", &[i]);

        let volume = |linear| PwVolume {
            linear,
            muted: false,
        };
        let full = PwRead {
            links: Ok(vec![PwLink {
                id: 7,
                output_port: "VCV Rack:out_1".into(),
                input_port:
                    "alsa_output.usb-Focusrite_Scarlett_4i4_USB_XXXX-00.pro-output-0:playback_AUX0"
                        .into(),
                is_scarlett: true,
            }]),
            card_state: Some(PwCardState {
                profile: Some("Pro Audio".into()),
                sinks: vec![PwSink {
                    name: "pro-output-0".into(),
                    volume: volume(1.0),
                }],
                stream_volumes: [(7, volume(0.5))].into_iter().collect(),
            }),
            metadata: Ok(include_str!("../tests/fixtures/pw-metadata/settings.txt").into()),
            top: Ok(include_str!("../tests/fixtures/pw-top/4i4-rack-quantum.txt").into()),
        };
        let down = PwRead {
            links: Err("pw-link is not installed".into()),
            card_state: None,
            metadata: Err("pw-metadata is not installed".into()),
            top: Err("pw-top is not installed".into()),
        };
        let mut docs = Vec::new();
        for s in &stamps {
            docs.push(snapshot::pipewire_doc(s, Some(&model.card), &full));
            docs.push(snapshot::pipewire_doc(s, None, &down));
        }
        let mut idle = full.top.clone().unwrap();
        idle = idle.replace("15.6us   3.4us", "15.6us   0.4us");
        let idle = PwRead {
            top: Ok(idle.replace("R   97    256", "R   97   1024")),
            ..down
        };
        docs.push(snapshot::pipewire_doc(&stamps[0], Some(&model.card), &idle));
        let kinds: BTreeSet<String> = docs
            .iter()
            .flat_map(|d| d["findings"].as_array().unwrap().clone())
            .map(|f| f["kind"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            kinds,
            [
                snapshot::DRIVER_ERRORS,
                snapshot::IDLE_CLIENT,
                snapshot::QUANTUM_MISMATCH
            ]
            .map(String::from)
            .into(),
            "every kind is in a sample"
        );
        assert_documented("snapshot_pipewire", &docs);
    }

    /// The demo card, found but not opened for `kind`.
    fn unopened_demo(kind: ControlError) -> Unopened {
        Unopened {
            card: crate::model::fixtures::model_demo().card,
            error: OpenError {
                kind,
                detail: "snd_ctl_open(hw:1) failed: -2".into(),
            },
        }
    }

    /// A card found in /proc/asound whose control device does not open is
    /// still `connected: false`, so older readers stay right, and says which
    /// card and why in every document that can describe it (issue #56).
    #[test]
    fn a_found_card_that_cannot_be_opened_says_why() {
        for kind in [
            ControlError::DeviceMissing,
            ControlError::PermissionDenied,
            ControlError::Other,
        ] {
            let u = unopened_demo(kind);
            let state = disconnected_json(4, Some(&u));
            assert_eq!(state["connected"], false);
            assert_eq!(state["card"]["index"], 1);
            assert_eq!(state["control_error"], kind.as_str());
            assert_eq!(state["control_error_message"], u.sentence());
            let meters =
                serde_json::to_value(meters_report(None, Some(&u), &MeterPeaks::default(), 0.0))
                    .unwrap();
            assert_eq!(meters["connected"], false);
            assert_eq!(meters["card"], state["card"]);
            assert_eq!(meters["control_error"], kind.as_str());
        }
        // Nothing found: no card and no reason, as before.
        let none = disconnected_json(0, None);
        assert!(none.get("card").is_none() && none.get("control_error").is_none());
        let card = crate::model::fixtures::model_demo().card;
        assert_eq!(
            list_line(&card, Some(ControlError::PermissionDenied)),
            format!(
                "{}: controls cannot be opened (permission_denied)",
                list_line(&card, None)
            )
        );
    }

    /// Every `state`, connected or not, names the binary and its protocol,
    /// so a reader can tell an old binary from a broken one.
    #[test]
    fn state_names_its_version_and_protocol() {
        let model = crate::model::fixtures::model_demo();
        for v in [snapshot_json(&model), disconnected_json(0, None)] {
            assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
            assert_eq!(v["protocol"], JSON_PROTOCOL);
        }
    }

    /// docs/JSON.md states the current protocol number, and the panel on
    /// `main` never needs a protocol this binary does not speak.
    #[test]
    fn protocol_is_documented_and_the_panel_can_use_it() {
        let doc = include_str!("../docs/JSON.md");
        let stated = format!("The current protocol is **{JSON_PROTOCOL}**.");
        assert!(doc.contains(&stated), "docs/JSON.md must say {stated:?}");
        // The panel's service (Service.qml) owns the daemon and the handshake.
        let service = include_str!("../Service.qml");
        let needed: u32 = service
            .lines()
            .find_map(|l| {
                l.trim()
                    .strip_prefix("readonly property int requiredProtocol:")
                    .map(|v| v.trim().parse().expect("requiredProtocol is a number"))
            })
            .expect("Service.qml declares requiredProtocol");
        assert!(
            (1..=JSON_PROTOCOL).contains(&needed),
            "Service.qml needs protocol {needed}, this binary speaks {JSON_PROTOCOL}"
        );
    }

    #[test]
    fn clip_payload_reports_latched_channels() {
        let mut clips = ClipLatch::default();
        clips.update(&[400, 4095], 4095, |_| RouteGroup::Unknown);
        let v = serde_json::to_value(clip_payload(&clips)).unwrap();
        assert_eq!(v["type"], "clip");
        assert_eq!(v["clip"], serde_json::json!([false, true]));
        assert_eq!(v["clip_any"], true);
    }

    #[test]
    fn meter_peaks_keep_the_highest_frame_and_latch() {
        let model = crate::model::fixtures::model_demo();
        let n = model.meter_channels.len();
        let max = model.meter_max;
        let mut peaks = MeterPeaks::default();
        let mut a = vec![0; n];
        a[0] = 1000;
        a[12] = max; // capture channel at full scale
        let mut b = vec![0; n];
        b[0] = 2000;
        b[12] = 10;
        peaks.push(&a, &model);
        peaks.push(&b, &model);
        assert_eq!(peaks.samples, 2);
        assert_eq!(peaks.peak_raw[0], 2000);
        assert_eq!(peaks.peak_raw[12], max, "peak holds after the level drops");
        assert!(peaks.clips.get(12) && !peaks.clips.get(0));
    }

    #[test]
    fn meters_report_shape_from_the_demo() {
        let model = crate::model::fixtures::model_demo();
        let max = model.meter_max;
        let mut raw = vec![0; model.meter_channels.len()];
        let hot = (max as f64 * 10f64.powf(-0.5 / 20.0)).round() as i64;
        raw[0] = hot; // output: mastered playback, no latch
        raw[12] = hot; // capture: latches from −1 dBFS
        let mut peaks = MeterPeaks::default();
        peaks.push(&raw, &model);
        let v = serde_json::to_value(meters_report(Some(&model), None, &peaks, 1.0)).unwrap();
        assert_eq!(v["type"], "meters_peak");
        assert_eq!(v["connected"], true);
        assert_eq!(v["card"]["index"], 1);
        assert_eq!(v["seconds"], 1.0);
        assert_eq!(v["samples"], 1);
        assert_eq!(v["meter_max"], max);
        assert_eq!(v["clip_any"], true);
        let ch = v["channels"].as_array().unwrap();
        assert_eq!(ch.len(), model.meter_channels.len());
        assert_eq!(ch[0]["group"], "Analogue Outputs");
        assert_eq!(ch[0]["peak_raw"], hot);
        assert_eq!(ch[0]["peak_dbfs"], -0.5);
        assert_eq!(ch[0]["clipped"], false);
        assert_eq!(ch[12]["group"], "PC Capture (Rec)");
        assert_eq!(ch[12]["source"], "Analogue 1");
        assert_eq!(ch[12]["clipped"], true);
        assert_eq!(ch[2]["peak_dbfs"], -96.0, "silence");
        // The same label as the snapshot's meter_labels.
        let snap = serde_json::to_value(build_snapshot(&model, 1, Some(0))).unwrap();
        assert_eq!(ch[5]["label"], snap["meter_labels"][5]["label"]);
    }

    #[test]
    fn meters_report_without_a_card_or_meter() {
        let peaks = MeterPeaks::default();
        let v = serde_json::to_value(meters_report(None, None, &peaks, 0.0)).unwrap();
        assert_eq!(v["connected"], false);
        assert!(v.get("card").is_none());
        assert_eq!(v["meter_max"], serde_json::Value::Null);
        assert_eq!(v["channels"], serde_json::json!([]));
        let mut model = crate::model::fixtures::model_demo();
        model.meter_numid = None;
        let v = serde_json::to_value(meters_report(Some(&model), None, &peaks, 0.0)).unwrap();
        assert_eq!(v["connected"], true);
        assert_eq!(v["samples"], 0);
        assert_eq!(v["channels"], serde_json::json!([]));
    }

    #[test]
    fn snapshot_names_each_inputs_meter() {
        let model = crate::model::fixtures::model_demo();
        let v = serde_json::to_value(build_snapshot(&model, 1, Some(0))).unwrap();
        let inputs = v["inputs"].as_array().unwrap();
        assert_eq!(inputs[0]["label"], "Input 1");
        assert_eq!(inputs[0]["meter"], 12, "Input 1 → PC capture 1's meter");
        assert_eq!(inputs[1]["meter"], 13);
        // The panel reads the meter's source name from meter_labels.
        assert_eq!(v["meter_labels"][12]["source"], "Analogue 1");
    }

    #[test]
    fn line_accumulator_handles_fragmented_commands() {
        let mut acc = LineAccumulator::new();
        assert!(acc.push_bytes(b"ref").is_empty());
        assert!(acc.push_bytes(b"re").is_empty());
        assert_eq!(acc.push_bytes(b"sh\n"), vec!["refresh"]);
    }

    #[test]
    fn line_accumulator_handles_multiple_commands_and_crlf() {
        let mut acc = LineAccumulator::new();
        let lines = acc.push_bytes(b"meters on\r\nset 22 11 3\nref");
        assert_eq!(lines, vec!["meters on", "set 22 11 3"]);
        assert_eq!(acc.finish(), Some("ref".into()));
    }

    #[test]
    fn line_accumulator_drops_oversize_lines_safely() {
        let mut acc = LineAccumulator::new();
        let big = vec![b'a'; MAX_STDIN_LINE_BYTES + 100];
        assert!(acc.push_bytes(&big).is_empty());
        assert!(acc.push_bytes(b"\n").is_empty());
        assert_eq!(acc.push_bytes(b"refresh\n"), vec!["refresh"]);
    }

    #[test]
    fn parses_set_command_with_and_without_generation() {
        assert_eq!(
            parse_command("set 22 11"),
            DaemonCmd::Set {
                numid: 22,
                val: 11,
                expected_gen: None
            }
        );
        assert_eq!(
            parse_command("set 22 11 42"),
            DaemonCmd::Set {
                numid: 22,
                val: 11,
                expected_gen: Some(42)
            }
        );
        assert_eq!(parse_command("set 22 11 bogus"), DaemonCmd::Unknown);
        assert_eq!(parse_command(" clip clear "), DaemonCmd::ClipClear);
        assert_eq!(parse_command("clip"), DaemonCmd::Unknown);
    }

    /// The matrix export follows the model: every mix and mixer input in
    /// order, each cell's numid from the model, never a hardcoded count.
    #[test]
    fn matrix_export_matches_the_model() {
        let mut models = vec![crate::model::fixtures::model_demo()];
        models.extend(
            crate::alsa_state::FIXTURES
                .iter()
                .map(crate::alsa_state::fixture_model),
        );
        for model in &models {
            let v = snapshot_json(model);
            let mx = &v["matrix"];
            let mixes = mx["mixes"].as_array().unwrap();
            let rows = mx["inputs"].as_array().unwrap();
            let name = &model.card.name;
            assert_eq!(mixes.len(), model.matrix.mixes.len(), "{name}");
            assert_eq!(rows.len(), model.matrix.inputs.len(), "{name}");
            for (row, &input) in rows.iter().zip(&model.matrix.inputs) {
                assert_eq!(row["index"], input);
                assert_eq!(row["source"], model.mixer_input_source(input));
                let cells = row["cells"].as_array().unwrap();
                assert_eq!(cells.len(), mixes.len(), "{name} In {input}");
                for (cell, &mix) in cells.iter().zip(&model.matrix.mixes) {
                    match model.matrix.cells.get(&(mix, input)) {
                        Some(&numid) => assert_eq!(cell["numid"], numid),
                        None => assert!(cell.is_null()),
                    }
                }
            }
        }
    }

    #[test]
    fn matrix_export_of_the_demo() {
        let model = crate::model::fixtures::model_demo();
        let v = snapshot_json(&model);
        let mx = &v["matrix"];
        assert_eq!(
            mx["mixes"],
            serde_json::json!(["A", "B", "C", "D", "E", "F"])
        );
        let in1 = &mx["inputs"][0];
        assert_eq!(in1["index"], 1);
        assert_eq!(in1["source"], "Analogue 1");
        assert_eq!(in1["cells"][0]["db"], 0.0);
        assert_eq!(in1["cells"][0]["muted"], false);
        assert_eq!(in1["cells"][0]["rw"], true);
        assert_eq!(in1["cells"][2]["db"], 3.0, "Mix C boosts the instrument");
        assert_eq!(in1["cells"][4]["muted"], true, "Mix E is silent");
        assert_eq!(mx["inputs"][6]["source"], "Off");
        // The numid is the one `set` and `amixer cset` take.
        let numid = in1["cells"][1]["numid"].as_u64().unwrap() as u32;
        assert_eq!(
            model.controls[&numid].name,
            "Mix B Input 01 Playback Volume"
        );
    }

    /// `pw-link` missing, failing or timing out is not "no links".
    #[test]
    fn pipewire_unreachable_is_not_zero_links() {
        let model = crate::model::fixtures::model_demo();
        let down = serde_json::to_value(build_snapshot(&model, 1, None)).unwrap();
        assert_eq!(down["pipewire_available"], false);
        assert_eq!(down["pw_scarlett_links"], 0, "still an integer");
        let none = serde_json::to_value(build_snapshot(&model, 1, Some(0))).unwrap();
        assert_eq!(none["pipewire_available"], true);
        assert_eq!(none["pw_scarlett_links"], 0);
        let six = serde_json::to_value(build_snapshot(&model, 1, Some(6))).unwrap();
        assert_eq!(six["pw_scarlett_links"], 6);
        assert_eq!(disconnected_json(1, None)["pipewire_available"], false);
    }
}
