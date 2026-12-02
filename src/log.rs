//! The event log: a small plain-text file of what happened, for bug reports.
//!
//! On by default. `SCARLETT_TUI_LOG=off` turns it off, `debug` adds detail,
//! and anything else (or nothing) is `info`. The file is
//! `$XDG_STATE_HOME/scarlett-tui/scarlett-tui.log`, falling back to
//! `~/.local/state/scarlett-tui/`. It is capped at [`LOG_CAP`] bytes, with
//! one rotated copy (`.1`).
//!
//! Rules this module keeps:
//!
//! - **Events only.** Never meter data or anything written at a steady rate.
//!   A message that repeats within [`REPEAT_WINDOW`] is counted, not written,
//!   so a failing readback in a loop cannot fill the file.
//! - **Never breaks the program.** If the folder cannot be made or a write
//!   fails, logging carries on silently. Nothing goes to stdout (the JSON
//!   interface) or to the TUI screen.
//! - **Two processes may log at once** (the TUI and the panel's daemon). Each
//!   line is one `write` on a file opened for append, and rotation only
//!   renames the file this process just wrote to. A race at rotation can lose
//!   a few lines, never corrupt one.
//! - **Privacy.** Callers log the ALSA card index and model name, control
//!   names and values, never serial numbers, paths, hostnames, usernames,
//!   BYTES control values (the Gen 4 `Name`) or PipeWire application names
//!   at `info`. The tests below scan a scripted session for them.
//! - **One-shot commands stay quiet.** `--json`, `--list`, `--meters`,
//!   `--report` and a one-shot `--snapshot` log only at `debug`, so a bar
//!   that polls `--json` every few seconds cannot fill the file.
//!   `--snapshot --follow` logs its own start and stop at `info`, and
//!   everything it repeats each cycle (opening the card, a tool failing)
//!   only at `debug` ([`Process::Follower`]).

use crate::model::ScarlettModel;
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The size at which the log rotates to `.1`.
pub const LOG_CAP: u64 = 256 * 1024;
/// A message seen again within this window is counted, not written.
pub const REPEAT_WINDOW: Duration = Duration::from_secs(60);
/// The environment variable that sets the level.
pub const ENV_VAR: &str = "SCARLETT_TUI_LOG";
/// Longest message kept, in characters.
const MAX_MESSAGE_CHARS: usize = 400;
/// Distinct messages remembered for repeat counting before old ones are dropped.
const MAX_REPEAT_KEYS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Warn,
    Info,
    Debug,
}

impl Level {
    fn word(self) -> &'static str {
        match self {
            Level::Warn => "WARN",
            Level::Info => "INFO",
            Level::Debug => "DEBUG",
        }
    }
}

/// The part of the program a line comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Component {
    Tui,
    Daemon,
    Alsa,
    Pipewire,
    Cli,
}

impl Component {
    fn word(self) -> &'static str {
        match self {
            Component::Tui => "tui",
            Component::Daemon => "daemon",
            Component::Alsa => "alsa",
            Component::Pipewire => "pipewire",
            Component::Cli => "cli",
        }
    }
}

/// Which kind of process is running, which decides how much it logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Process {
    Tui,
    Daemon,
    /// `--json`, `--list`, `--meters`, `--report`: debug only.
    OneShot,
    /// `--snapshot --follow`: its own start and stop at info, the reads it
    /// repeats every cycle (card opened and closed, a tool failing) at debug.
    Follower,
}

/// The level `SCARLETT_TUI_LOG` asks for; `None` is off.
pub fn parse_level(value: Option<&str>) -> Option<Level> {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("off" | "0" | "false" | "no" | "none") => None,
        Some("debug") => Some(Level::Debug),
        _ => Some(Level::Info),
    }
}

/// The log folder for these environment values: `$XDG_STATE_HOME` when it is
/// an absolute path (the XDG spec says to ignore a relative one), else
/// `$HOME/.local/state`. `None` without either.
pub fn log_dir_from(xdg_state_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    let base = match xdg_state_home.filter(|x| x.starts_with('/')) {
        Some(x) => PathBuf::from(x),
        None => Path::new(home.filter(|h| h.starts_with('/'))?).join(".local/state"),
    };
    Some(base.join("scarlett-tui"))
}

/// The folder as the TUI shows it: home-relative or in XDG form, never an
/// absolute `/home/<user>` path.
pub fn display_dir_from(xdg_state_home: Option<&str>) -> &'static str {
    if xdg_state_home.is_some_and(|x| x.starts_with('/')) {
        "$XDG_STATE_HOME/scarlett-tui"
    } else {
        "~/.local/state/scarlett-tui"
    }
}

pub const LOG_FILE: &str = "scarlett-tui.log";

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// The state folder this environment would use (`scarlett-tui/` under
/// `$XDG_STATE_HOME` or `~/.local/state`), whether or not logging is on.
/// The event log and the `--snapshot` folder live in it.
pub fn state_dir() -> Option<PathBuf> {
    log_dir_from(env("XDG_STATE_HOME").as_deref(), env("HOME").as_deref())
}

/// The log file this environment would use, whether or not logging is on.
pub fn log_path() -> Option<PathBuf> {
    state_dir().map(|d| d.join(LOG_FILE))
}

/// One-line description of where the log is, for the `?` overlay. Before
/// [`init`] (as in tests and screenshots) it is the default location.
pub fn location_hint() -> String {
    let guard = LOGGER.lock().unwrap_or_else(|e| e.into_inner());
    match guard.as_ref() {
        Some(State::Off) => format!("off ({ENV_VAR}=off)"),
        Some(State::On(l)) => format!("{}/", l.display_dir),
        None => format!("{}/", display_dir_from(None)),
    }
}

/// UTC ISO 8601 with milliseconds, from seconds and millis since the epoch.
pub fn format_utc(secs: u64, millis: u32) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Days since 1970-01-01 to a proleptic Gregorian (year, month, day), using
/// Howard Hinnant's public-domain `civil_from_days` algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// Now, as [`format_utc`] writes it.
pub fn now_utc() -> String {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format_utc(t.as_secs(), t.subsec_millis())
}

/// Control characters become spaces so one event is always one line.
fn sanitize(msg: &str) -> String {
    let mut out: String = msg
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(MAX_MESSAGE_CHARS)
        .collect();
    if msg.chars().count() > MAX_MESSAGE_CHARS {
        out.push('…');
    }
    out
}

struct Repeat {
    logged: Instant,
    suppressed: u64,
}

/// A log file and its repeat counter. The global logger is one of these;
/// tests make their own on a temporary path.
pub struct Logger {
    path: PathBuf,
    level: Level,
    process: Process,
    pid: u32,
    display_dir: &'static str,
    cap: u64,
    repeats: HashMap<String, Repeat>,
}

impl Logger {
    pub fn new(path: PathBuf, level: Level, process: Process) -> Self {
        Self {
            path,
            level,
            process,
            pid: std::process::id(),
            display_dir: display_dir_from(None),
            cap: LOG_CAP,
            repeats: HashMap::new(),
        }
    }

    fn enabled(&self, level: Level, component: Component) -> bool {
        match self.process {
            Process::OneShot => self.level == Level::Debug,
            // Its reads repeat every cycle, so only its own start and stop
            // are events; the rest is debug.
            Process::Follower if component != Component::Cli => self.level == Level::Debug,
            _ => level <= self.level,
        }
    }

    pub fn log(&mut self, level: Level, component: Component, msg: &str) {
        self.log_at(Instant::now(), level, component, msg);
    }

    fn log_at(&mut self, now: Instant, level: Level, component: Component, msg: &str) {
        if !self.enabled(level, component) {
            return;
        }
        let msg = sanitize(msg);
        let key = format!("{}\u{1f}{}\u{1f}{msg}", level.word(), component.word());
        let mut suffix = String::new();
        match self.repeats.get_mut(&key) {
            Some(r) if now.duration_since(r.logged) < REPEAT_WINDOW => {
                r.suppressed += 1;
                return;
            }
            Some(r) => {
                if r.suppressed > 0 {
                    suffix = format!(
                        " [repeated {} more times since the last entry]",
                        r.suppressed
                    );
                }
                r.logged = now;
                r.suppressed = 0;
            }
            None => {
                if self.repeats.len() >= MAX_REPEAT_KEYS {
                    self.repeats
                        .retain(|_, r| now.duration_since(r.logged) < REPEAT_WINDOW);
                    if self.repeats.len() >= MAX_REPEAT_KEYS {
                        self.repeats.clear();
                    }
                }
                self.repeats.insert(
                    key,
                    Repeat {
                        logged: now,
                        suppressed: 0,
                    },
                );
            }
        }
        self.write_line(level, component, &format!("{msg}{suffix}"));
    }

    /// Write the counts of messages that repeated since they were last logged.
    pub fn flush_repeats(&mut self) {
        let mut pending: Vec<(String, u64)> = self
            .repeats
            .iter()
            .filter(|(_, r)| r.suppressed > 0)
            .map(|(k, r)| (k.clone(), r.suppressed))
            .collect();
        pending.sort();
        for (key, n) in pending {
            let mut parts = key.splitn(3, '\u{1f}');
            let (Some(lv), Some(comp), Some(msg)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let level = match lv {
                "WARN" => Level::Warn,
                "DEBUG" => Level::Debug,
                _ => Level::Info,
            };
            let component = [
                Component::Tui,
                Component::Daemon,
                Component::Alsa,
                Component::Pipewire,
                Component::Cli,
            ]
            .into_iter()
            .find(|c| c.word() == comp)
            .unwrap_or(Component::Cli);
            self.write_line(
                level,
                component,
                &format!("{msg} [repeated {n} more times before exit]"),
            );
        }
        self.repeats.clear();
    }

    /// Append one line in one `write`, then rotate if the file is over the cap.
    fn write_line(&self, level: Level, component: Component, msg: &str) {
        let line = format!(
            "{} {:<5} {}[{}]: {msg}\n",
            now_utc(),
            level.word(),
            component.word(),
            self.pid
        );
        let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&self.path)
        else {
            return;
        };
        // One write call: with O_APPEND, a short write to a local file lands
        // whole, so two processes cannot interleave inside a line.
        if file.write(line.as_bytes()).is_err() {
            return;
        }
        let Ok(written) = file.metadata() else {
            return;
        };
        if written.len() > self.cap {
            self.rotate(&written);
        }
    }

    /// Rename the log to `.1`, but only if the path is still the file this
    /// process just wrote to. If another process rotated first, the path is a
    /// new, small file (or gone) and is left alone.
    fn rotate(&self, written: &fs::Metadata) {
        let Ok(now) = fs::metadata(&self.path) else {
            return;
        };
        if now.ino() != written.ino() || now.dev() != written.dev() || now.len() <= self.cap {
            return;
        }
        let _ = fs::rename(&self.path, rotated_path(&self.path));
    }
}

/// `scarlett-tui.log` → `scarlett-tui.log.1`.
pub fn rotated_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".1");
    PathBuf::from(s)
}

enum State {
    Off,
    On(Logger),
}

static LOGGER: Mutex<Option<State>> = Mutex::new(None);

/// Start logging for this process from the environment. Call once, from
/// `main`. Without it (in tests) every log call does nothing.
pub fn init(process: Process) {
    let level = parse_level(env(ENV_VAR).as_deref());
    let xdg = env("XDG_STATE_HOME");
    let dir = log_dir_from(xdg.as_deref(), env("HOME").as_deref());
    let state = match (level, dir) {
        // A one-shot command below debug writes nothing, so make no folder.
        (Some(level), _) if process == Process::OneShot && level != Level::Debug => State::Off,
        (Some(level), Some(dir)) => {
            let made = fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&dir)
                .is_ok();
            if made {
                let mut logger = Logger::new(dir.join(LOG_FILE), level, process);
                logger.display_dir = display_dir_from(xdg.as_deref());
                State::On(logger)
            } else {
                State::Off
            }
        }
        _ => State::Off,
    };
    *LOGGER.lock().unwrap_or_else(|e| e.into_inner()) = Some(state);
}

/// Write any pending repeat counts. Call before the process exits.
pub fn shutdown() {
    if let Some(State::On(l)) = LOGGER.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        l.flush_repeats();
    }
}

pub fn log(level: Level, component: Component, msg: &str) {
    #[cfg(test)]
    if capture::push(level, component, msg) {
        return;
    }
    if let Some(State::On(l)) = LOGGER.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        l.log(level, component, msg);
    }
}

pub fn warn(component: Component, msg: &str) {
    log(Level::Warn, component, msg);
}

pub fn info(component: Component, msg: &str) {
    log(Level::Info, component, msg);
}

pub fn debug(component: Component, msg: &str) {
    log(Level::Debug, component, msg);
}

/// `--card N`, or the first card found, as a start line says it.
pub fn card_choice(card_override: Option<u32>) -> String {
    match card_override {
        Some(n) => format!("card {n} requested"),
        None => "first card found".into(),
    }
}

/// The line for a card connecting: ALSA index, model name, generation, USB
/// id, firmware and counts. Never a path, serial number or BYTES value.
pub fn connected_message(model: &ScarlettModel, events: bool) -> String {
    let c = &model.card;
    format!(
        "connected: card {} [{}] {} ({}, USB {}), firmware {}, {} controls, mixer {}, {}",
        c.index,
        c.alsa_id,
        c.name,
        c.generation,
        c.usb_id,
        model.firmware.as_deref().unwrap_or("unknown"),
        model.controls.len(),
        if model.has_mixer_controls() {
            "available"
        } else {
            "unavailable"
        },
        if events {
            "event-driven"
        } else {
            "polling every 2 s"
        }
    )
}

/// The line for a structural rebuild of the model.
pub fn rebuilt_message(why: &str, model: &ScarlettModel) -> String {
    format!(
        "card {}: model rebuilt ({why}): {} controls, {} routes, mixer {}",
        model.card.index,
        model.controls.len(),
        model.routes.len(),
        if model.has_mixer_controls() {
            "available"
        } else {
            "unavailable"
        }
    )
}

/// A meter's label as `--meters` names it.
pub fn meter_label(model: &ScarlettModel, i: usize) -> String {
    model
        .meter_channels
        .get(i)
        .map_or_else(|| format!("Meter {:02}", i + 1), |c| c.label.clone())
}

/// Log the channels that newly latched a clip, by meter label.
pub fn clips_latched(
    component: Component,
    before: &[bool],
    after: &[bool],
    label: impl Fn(usize) -> String,
) {
    let newly: Vec<String> = after
        .iter()
        .enumerate()
        .filter(|&(i, &now)| now && !before.get(i).copied().unwrap_or(false))
        .map(|(i, _)| label(i))
        .collect();
    if !newly.is_empty() {
        info(component, &format!("clip latched: {}", newly.join(", ")));
    }
}

/// The last `n` lines of the log and its rotated copy, oldest first.
pub fn tail_lines(path: &Path, n: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for p in [rotated_path(path), path.to_path_buf()] {
        if let Ok(bytes) = fs::read(&p) {
            lines.extend(String::from_utf8_lossy(&bytes).lines().map(str::to_string));
        }
    }
    let skip = lines.len().saturating_sub(n);
    lines.split_off(skip)
}

/// Test-only capture: while [`capture::start`] is active on a thread, that
/// thread's log calls go to a buffer instead of the global logger, so a test
/// can read what real call sites log.
#[cfg(test)]
pub mod capture {
    use super::{Component, Level};
    use std::cell::RefCell;

    thread_local! {
        static BUF: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    }

    pub fn start() {
        BUF.with(|b| *b.borrow_mut() = Some(Vec::new()));
    }

    /// Stop capturing and return the lines, as `LEVEL component: message`.
    pub fn take() -> Vec<String> {
        BUF.with(|b| b.borrow_mut().take()).unwrap_or_default()
    }

    pub(super) fn push(level: Level, component: Component, msg: &str) -> bool {
        BUF.with(|b| match b.borrow_mut().as_mut() {
            Some(v) => {
                v.push(format!("{} {}: {msg}", level.word(), component.word()));
                true
            }
            None => false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "scarlett-tui-log-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn utc_conversion_on_known_instants() {
        assert_eq!(format_utc(0, 0), "1970-01-01T00:00:00.000Z");
        // Leap days: 1972 (first after the epoch), 2000 (divisible by 400), 2024.
        assert_eq!(format_utc(68_169_600, 0), "1972-02-29T00:00:00.000Z");
        assert_eq!(format_utc(951_782_400, 5), "2000-02-29T00:00:00.005Z");
        assert_eq!(format_utc(951_868_800, 0), "2000-03-01T00:00:00.000Z");
        assert_eq!(format_utc(1_709_164_800, 999), "2024-02-29T00:00:00.999Z");
        assert_eq!(format_utc(1_798_761_599, 0), "2026-12-31T23:59:59.000Z");
        assert_eq!(format_utc(4_102_444_799, 0), "2099-12-31T23:59:59.000Z");
    }

    #[test]
    fn level_from_environment_value() {
        assert_eq!(parse_level(None), Some(Level::Info), "on by default");
        assert_eq!(parse_level(Some("")), Some(Level::Info));
        assert_eq!(parse_level(Some("info")), Some(Level::Info));
        assert_eq!(parse_level(Some("DEBUG")), Some(Level::Debug));
        assert_eq!(parse_level(Some("off")), None);
        assert_eq!(parse_level(Some("0")), None);
        assert_eq!(parse_level(Some("bogus")), Some(Level::Info));
    }

    #[test]
    fn folder_follows_xdg_then_home() {
        let p = |x, h| log_dir_from(x, h).map(|d| d.display().to_string());
        assert_eq!(
            p(Some("/x/state"), Some("/h")).as_deref(),
            Some("/x/state/scarlett-tui")
        );
        assert_eq!(
            p(None, Some("/h")).as_deref(),
            Some("/h/.local/state/scarlett-tui")
        );
        assert_eq!(
            p(Some("relative"), Some("/h")).as_deref(),
            Some("/h/.local/state/scarlett-tui"),
            "a relative XDG_STATE_HOME is ignored"
        );
        assert_eq!(p(None, None), None);
        assert_eq!(display_dir_from(None), "~/.local/state/scarlett-tui");
        assert_eq!(display_dir_from(Some("/x")), "$XDG_STATE_HOME/scarlett-tui");
    }

    #[test]
    fn line_format_is_timestamp_level_component_message() {
        let d = temp_dir("format");
        let path = d.join(LOG_FILE);
        let mut l = Logger::new(path.clone(), Level::Info, Process::Tui);
        l.log(Level::Info, Component::Alsa, "card 1 opened\nsecond line");
        l.log(Level::Debug, Component::Alsa, "hidden at info");
        let text = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 1, "{text}");
        let (ts, rest) = lines[0].split_once(' ').unwrap();
        assert_eq!(ts.len(), "2026-12-01T00:00:00.000Z".len());
        assert!(ts.ends_with('Z') && ts.as_bytes()[10] == b'T');
        assert!(
            rest.starts_with(&format!(
                "INFO  alsa[{}]: card 1 opened second line",
                std::process::id()
            )),
            "{rest}"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_follower_logs_only_its_own_start_and_stop_at_info() {
        let d = temp_dir("follower");
        let path = d.join(LOG_FILE);
        let mut l = Logger::new(path.clone(), Level::Info, Process::Follower);
        l.log(Level::Info, Component::Cli, "snapshot follower started");
        l.log(
            Level::Info,
            Component::Alsa,
            "card 3: control interface opened",
        );
        l.log(Level::Warn, Component::Pipewire, "pw-link -l failed");
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 1, "{text}");
        let mut l = Logger::new(path.clone(), Level::Debug, Process::Follower);
        l.log(
            Level::Info,
            Component::Alsa,
            "card 3: control interface opened",
        );
        assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 2);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn one_shot_commands_log_only_at_debug() {
        let d = temp_dir("oneshot");
        let path = d.join(LOG_FILE);
        Logger::new(path.clone(), Level::Info, Process::OneShot).log(
            Level::Warn,
            Component::Cli,
            "not written",
        );
        assert!(!path.exists());
        Logger::new(path.clone(), Level::Debug, Process::OneShot).log(
            Level::Info,
            Component::Cli,
            "written",
        );
        assert!(fs::read_to_string(&path).unwrap().contains("written"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn repeats_are_counted_not_written() {
        let d = temp_dir("repeat");
        let path = d.join(LOG_FILE);
        let mut l = Logger::new(path.clone(), Level::Info, Process::Daemon);
        let t0 = Instant::now();
        for i in 0..500u64 {
            // A readback failing at 5 Hz for 100 s.
            let at = t0 + Duration::from_millis(200 * i);
            l.log_at(
                at,
                Level::Warn,
                Component::Alsa,
                "readback failed: 'Line 01 Mute'",
            );
        }
        l.log_at(t0, Level::Info, Component::Daemon, "other");
        l.flush_repeats();
        let text = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        // The first, one after the 60 s window, the other message, the exit count.
        assert_eq!(lines.len(), 4, "{text}");
        assert!(
            lines[1].ends_with("[repeated 299 more times since the last entry]"),
            "{text}"
        );
        assert!(
            lines[3].ends_with("[repeated 199 more times before exit]"),
            "{text}"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn rotates_at_the_cap_and_keeps_one_copy() {
        let d = temp_dir("rotate");
        let path = d.join(LOG_FILE);
        let mut l = Logger::new(path.clone(), Level::Debug, Process::Tui);
        l.cap = 4096;
        for i in 0..400 {
            l.log(Level::Debug, Component::Tui, &format!("event {i}"));
        }
        let cur = fs::metadata(&path).unwrap().len();
        let old = fs::metadata(rotated_path(&path)).unwrap().len();
        assert!(cur <= 4096 + 200, "current {cur}");
        assert!(old > 4096 && old <= 4096 + 200, "rotated {old}");
        assert!(!d.join("scarlett-tui.log.1.1").exists());
        let tail = tail_lines(&path, 5);
        assert_eq!(tail.len(), 5);
        assert!(tail[4].ends_with("event 399"), "{tail:?}");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn two_writers_never_corrupt_a_line() {
        // Two threads stand in for the TUI and the daemon: separate Loggers
        // on one path, each opening, appending and rotating on its own.
        let d = temp_dir("race");
        let path = d.join(LOG_FILE);
        let writers: Vec<_> = ["tui", "daemon"]
            .into_iter()
            .map(|who| {
                let path = path.clone();
                std::thread::spawn(move || {
                    let mut l = Logger::new(path, Level::Debug, Process::Tui);
                    l.cap = 8192;
                    for i in 0..3000 {
                        l.log(Level::Debug, Component::Tui, &format!("{who} event {i} ok"));
                    }
                })
            })
            .collect();
        for w in writers {
            w.join().expect("no panic");
        }
        let mut seen = 0;
        for p in [rotated_path(&path), path.clone()] {
            let text = fs::read_to_string(&p).unwrap_or_default();
            for line in text.lines() {
                assert!(line.ends_with(" ok"), "corrupt line {line:?}");
                assert!(line.contains(" DEBUG tui["), "corrupt line {line:?}");
                seen += 1;
            }
        }
        assert!(seen > 0);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn unwritable_folder_is_silent() {
        let mut l = Logger::new(
            PathBuf::from("/proc/scarlett-tui-no/such.log"),
            Level::Debug,
            Process::Tui,
        );
        l.log(Level::Warn, Component::Tui, "goes nowhere, no panic");
        l.flush_repeats();
    }

    /// A scripted session on the Gen 4 16i16 state file, whose `Name` control
    /// holds a user-set device name: every message the program builds for a
    /// card, its controls, rebuilds, clips and failures, written through a
    /// real logger at `debug`. The file must hold no home path, username,
    /// hostname, `/proc` or `/dev` path, and not the `Name` value.
    #[test]
    fn scripted_session_logs_nothing_private() {
        use crate::alsa_ctl::log_line;
        use crate::alsa_state::{FIXTURES, fixture_dir, fixture_model};

        let f = FIXTURES
            .iter()
            .find(|f| f.file == "Scarlett Gen 4 16i16.state")
            .expect("16i16 fixture");
        let model = fixture_model(f);
        let state = fs::read_to_string(fixture_dir().join(f.file)).unwrap();
        let name_hex = "536361726c657474203136693136203474682047656e2d353900000000000000";
        assert!(
            state.contains(name_hex),
            "the fixture still holds the Name value"
        );
        let name_text = "Scarlett 16i16 4th Gen-59";

        capture::start();
        info(
            Component::Daemon,
            &format!("started (scarlett-tui 0.1.0, {})", card_choice(None)),
        );
        info(Component::Daemon, &connected_message(&model, false));
        info(Component::Tui, &connected_message(&model, true));
        info(
            Component::Daemon,
            &rebuilt_message("controls added or removed", &model),
        );
        for c in model.controls.values() {
            debug(Component::Alsa, &log_line("set", c, &c.val().to_string()));
            warn(
                Component::Alsa,
                &log_line("write failed", c, "snd_ctl_elem_write failed: -5"),
            );
            warn(
                Component::Alsa,
                &log_line("readback failed", c, "snd_ctl_elem_read failed: -19"),
            );
        }
        let none = vec![false; model.meter_channels.len()];
        let all = vec![true; model.meter_channels.len()];
        clips_latched(Component::Daemon, &none, &all, |i| meter_label(&model, i));
        warn(Component::Daemon, "card 0 disconnected");
        info(Component::Daemon, "stdin reached EOF; stopped");
        let lines = capture::take();
        assert!(lines.len() > 3 * model.controls.len(), "the session logged");

        let d = temp_dir("privacy");
        let path = d.join(LOG_FILE);
        let mut l = Logger::new(path.clone(), Level::Debug, Process::Daemon);
        for line in &lines {
            let (lv, rest) = line.split_once(' ').unwrap();
            let (_, msg) = rest.split_once(": ").unwrap();
            let level = if lv == "WARN" {
                Level::Warn
            } else {
                Level::Debug
            };
            l.log(level, Component::Daemon, msg);
        }
        let text = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_dir_all(&d);

        let mut forbidden = vec![
            "/home/".to_string(),
            "/proc/".into(),
            "/dev/".into(),
            name_hex.into(),
            name_hex[..24].into(),
            name_text.into(),
            d.display().to_string(),
        ];
        for var in ["HOME", "USER", "LOGNAME"] {
            if let Some(v) = env(var).filter(|v| v.len() > 2) {
                forbidden.push(v);
            }
        }
        if let Ok(h) = fs::read_to_string("/proc/sys/kernel/hostname") {
            let h = h.trim();
            // A short or generic hostname would match ordinary words.
            if h.len() > 4 && h != "localhost" {
                forbidden.push(h.to_string());
            }
        }
        for bad in &forbidden {
            assert!(!text.contains(bad.as_str()), "log holds {bad:?}");
        }
    }

    #[test]
    fn clip_lines_name_only_new_latches() {
        capture::start();
        clips_latched(
            Component::Tui,
            &[true, false, false],
            &[true, true, false],
            |i| format!("Meter {i}"),
        );
        clips_latched(Component::Tui, &[true], &[true], |i| format!("Meter {i}"));
        assert_eq!(
            capture::take(),
            vec!["INFO tui: clip latched: Meter 1".to_string()]
        );
    }
}
