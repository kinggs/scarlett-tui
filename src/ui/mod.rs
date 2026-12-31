//! The terminal UI: the app's state, its event loop and the frame layout.
//! Each tab lives in its own file beside its tests.

use crate::alsa_ctl::{
    AlsaCard, AlsaControl, CardEntry, OpenError, Unopened, discover_focusrite_cards,
    read_stream_rate,
};
use crate::keys::{self, Action, Scope};
use crate::log::{self, Component::Tui};
use crate::model::{ClipLatch, ScarlettModel, UnityJump, unity_jump};
use crate::pipewire::{PwCardState, PwError, PwLink};
use crossterm::{
    cursor::Show,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
};
use std::collections::HashMap;
use std::io::{self, IsTerminal};
use std::panic;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

mod chrome;
mod io_device;
mod matrix;
mod overview;
mod pw_graph;
mod routing;
mod style;
#[cfg(test)]
mod tests;

use chrome::{MIN_HEIGHT, MIN_WIDTH, render_too_small};
use routing::RoutePicker;
use style::apply_render_opts;

pub(crate) use io_device::{SEC_OUTPUTS, SEC_PHANTOM};
pub(crate) use matrix::MATRIX_FEEDS;
pub use style::RenderOpts;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Overview = 0,
    IoDevice = 1,
    Routing = 2,
    Matrix = 3,
    PipeWire = 4,
}

impl Tab {
    pub(crate) const ALL: [Tab; 5] = [
        Tab::Overview,
        Tab::IoDevice,
        Tab::Routing,
        Tab::Matrix,
        Tab::PipeWire,
    ];

    pub(crate) fn scope(self) -> Scope {
        match self {
            Tab::Overview => Scope::Overview,
            Tab::IoDevice => Scope::Io,
            Tab::Routing => Scope::Routing,
            Tab::Matrix => Scope::Matrix,
            Tab::PipeWire => Scope::PipeWire,
        }
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Tab::Overview => "1 Overview",
            Tab::IoDevice => "2 I/O",
            Tab::Routing => "3 Device routing",
            Tab::Matrix => "4 Matrix",
            Tab::PipeWire => "5 PipeWire graph",
        }
    }
}

/// How long an armed 48V waits for its confirming Space.
pub(crate) const PHANTOM_ARM_WINDOW: Duration = Duration::from_secs(3);
/// A safety action waiting for its confirming key press (docs/DESIGN.md).
#[derive(Clone, Debug, PartialEq)]
enum ArmedAction {
    /// Jump a level to 0 dB; confirmed by pressing `0` again within 2 s.
    Unity {
        numid: u32,
        raw: i64,
        label: String,
        rise_db: Option<f64>,
    },
    /// Enable 48 V phantom power; confirmed by Space within 3 s.
    Phantom { numid: u32, label: String },
}

impl ArmedAction {
    fn window(&self) -> Duration {
        match self {
            ArmedAction::Unity { .. } => Duration::from_secs(2),
            ArmedAction::Phantom { .. } => PHANTOM_ARM_WINDOW,
        }
    }

    fn confirmed_by(&self, code: KeyCode) -> bool {
        match self {
            ArmedAction::Unity { .. } => code == KeyCode::Char('0'),
            // Only Space confirms 48V (docs/DESIGN.md "48V keys").
            ArmedAction::Phantom { .. } => code == KeyCode::Char(' '),
        }
    }

    fn prompt(&self) -> String {
        match self {
            ArmedAction::Unity {
                label,
                rise_db: Some(rise),
                ..
            } => format!("Press 0 again: +{rise:.0} dB to 0.0 dB on {label}"),
            ArmedAction::Unity { label, .. } => {
                format!("Press 0 again: −∞ to 0.0 dB on {label}")
            }
            ArmedAction::Phantom { label, .. } => {
                format!("48V for {label}. Check connected mics, then Space to enable.")
            }
        }
    }

    fn confirm_hint(&self) -> &'static str {
        match self {
            ArmedAction::Unity { .. } => " 0 confirm · Esc cancel",
            ArmedAction::Phantom { .. } => " Space confirm · Esc cancel",
        }
    }
}

struct Armed {
    action: ArmedAction,
    at: Instant,
    generation: u64,
}

/// The terminal window title the interactive TUI sets while it runs: the
/// reverse-DNS id the program uses everywhere (the plugin id, the desktop
/// entry's `--title`). Any window manager or launcher can then find an open
/// TUI by its title however it was started, from a desktop entry, a
/// launcher wizard or a shell. On Omarchy the panel's TUI button and the
/// desktop entry `make install` writes focus it with
/// `omarchy-launch-or-focus '^io.github.kinggs.scarlett-tui'`; the `^`
/// keeps a shell whose prompt shows the plugin's folder from matching.
pub(crate) const WINDOW_TITLE: &str = "io.github.kinggs.scarlett-tui";

/// xterm's "push the icon and window title on the stack" (XTWINOPS 22;0),
/// so the title the terminal had comes back on exit. Crossterm has
/// `SetTitle` but no push or pop. Terminals without a title stack ignore
/// the sequence, as they ignore any `CSI ... t` they do not know.
struct PushTitle;

impl crossterm::Command for PushTitle {
    fn write_ansi(&self, f: &mut impl std::fmt::Write) -> std::fmt::Result {
        f.write_str("\x1b[22;0t")
    }
}

/// xterm's "pop the icon and window title from the stack" (XTWINOPS 23;0).
struct PopTitle;

impl crossterm::Command for PopTitle {
    fn write_ansi(&self, f: &mut impl std::fmt::Write) -> std::fmt::Result {
        f.write_str("\x1b[23;0t")
    }
}

/// Standard base64 (RFC 4648, with `=` padding), for [`CopyToClipboard`].
/// Hand-written so the terminal clipboard needs no new crate (crossterm's
/// own `osc52` feature pulls in `base64`).
fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ABC[(n >> (18 - 6 * i)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// OSC 52, "set the clipboard" (`ESC ] 52 ; c ; <base64> ESC \`), written to
/// the terminal the TUI already draws in: terminal-general, no helper
/// process. Write-only: the query form (`?`) is never sent and the
/// clipboard is never read. A terminal may ignore it, and nothing comes
/// back to say whether it did (docs/DESIGN.md "Agent prompt").
struct CopyToClipboard<'a>(&'a str);

impl crossterm::Command for CopyToClipboard<'_> {
    fn write_ansi(&self, f: &mut impl std::fmt::Write) -> std::fmt::Result {
        write!(f, "\x1b]52;c;{}\x1b\\", base64(self.0.as_bytes()))
    }
}

/// Whether to set the window title: only when stdout is a terminal, and not
/// on the Linux console or a dumb terminal, which have no window to name.
fn sets_title(stdout_is_terminal: bool, term: Option<&str>) -> bool {
    stdout_is_terminal && !matches!(term, Some("linux" | "dumb"))
}

/// Save the terminal's title, then name the window [`WINDOW_TITLE`].
fn enter_title(out: &mut impl io::Write) -> io::Result<()> {
    execute!(out, PushTitle, crossterm::terminal::SetTitle(WINDOW_TITLE))
}

/// Give the terminal back the title [`enter_title`] saved.
fn leave_title(out: &mut impl io::Write) -> io::Result<()> {
    execute!(out, PopTitle)
}

/// What the TUI changed in the terminal, and whether it still has to be
/// undone. The guard and the panic hook share one, so whichever comes first
/// restores the terminal and the other does nothing. Twice is not harmless:
/// a second "leave the alternate screen" also moves the cursor back to where
/// it was saved, over the panic's message, and a second title pop takes a
/// title some other program pushed.
struct TerminalState {
    titled: bool,
    changed: AtomicBool,
}

impl TerminalState {
    /// Undo raw mode, the alternate screen, the hidden cursor and the window
    /// title, the first time it is called.
    fn restore(&self) {
        if !self.changed.swap(false, Ordering::SeqCst) {
            return;
        }
        let _ = disable_raw_mode();
        let mut stdout = io::stdout();
        let _ = execute!(stdout, LeaveAlternateScreen, Show);
        if self.titled {
            let _ = leave_title(&mut stdout);
        }
    }
}

/// RAII guard that restores the terminal on every way out of the TUI.
struct TerminalGuard(Arc<TerminalState>);

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        self.0.restore();
    }
}

/// Restore the terminal before a panic prints its message. Rust prints it
/// before it unwinds, so with the guard alone the message went to the
/// alternate screen and vanished with it (issue #71). Only for a panic on
/// the calling thread: one in a helper thread (`src/pipewire.rs`) does not
/// end the TUI, which still needs its screen.
fn restore_before_panic_message(state: Arc<TerminalState>) {
    let tui_thread = thread::current().id();
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        if thread::current().id() == tui_thread {
            state.restore();
        }
        previous(info);
    }));
}

pub struct App {
    cards: Vec<CardEntry>,
    card_override: Option<u32>,
    current_card_index: Option<u32>,
    generation: u64,
    alsa: Option<AlsaCard>,
    model: Option<ScarlettModel>,
    tab: Tab,

    // Meters (raw + peak hold)
    meter_raw: Vec<i64>,
    meter_peak: Vec<f64>,
    meter_peak_time: Vec<Instant>,
    clips: ClipLatch,

    // Per-tab cursors & remembered matrix levels for safe unmute
    io_cursor: usize,
    /// Which control on the I/O row the cursor is on.
    io_col: usize,
    route_cursor: usize,
    route_picker: Option<RoutePicker>,
    armed: Option<Armed>,
    show_help: bool,
    matrix_row: usize,
    matrix_col: usize,
    matrix_prev_levels: HashMap<(char, u32), i64>,
    pw_links: Vec<PwLink>,
    /// Why PipeWire could not be asked at the last refresh; `None` when it
    /// answered. Then `pw_links` is empty because nothing is known.
    pw_error: Option<PwError>,
    /// Profile and volumes from `pw-dump`; `None` when it gave nothing.
    pw_state: Option<PwCardState>,
    pw_show_all: bool,
    pw_cursor: usize,

    status_msg: String,
    status_at: Instant,
    last_rate_check: Instant,
    last_poll_fallback: Instant,
    should_quit: bool,
    opts: RenderOpts,
    /// The card was found but its control device would not open: which and why.
    unopened: Option<Unopened>,
    /// Stdout is a terminal, so `A` can send the agent prompt to it.
    can_copy: bool,
    /// `A` was pressed: the event loop writes the OSC 52 sequence once.
    copy_pending: bool,
    /// The "Ask an agent" pop-up is open; `Some(true)` when the prompt was
    /// sent to the terminal, `Some(false)` when there was none.
    agent_popup: Option<bool>,
}

impl App {
    fn new(card_override: Option<u32>, opts: RenderOpts) -> Self {
        let cards = discover_focusrite_cards();
        let current_card_index = match card_override {
            Some(idx) => cards.iter().find(|c| c.index == idx).map(|c| c.index),
            None => cards.first().map(|c| c.index),
        };
        let mut app = Self {
            cards,
            card_override,
            current_card_index,
            generation: 0,
            alsa: None,
            model: None,
            tab: Tab::Overview,
            meter_raw: Vec::new(),
            meter_peak: Vec::new(),
            meter_peak_time: Vec::new(),
            clips: ClipLatch::default(),
            io_cursor: 0,
            io_col: 0,
            route_cursor: 0,
            route_picker: None,
            armed: None,
            show_help: false,
            matrix_row: 0,
            matrix_col: 0,
            matrix_prev_levels: HashMap::new(),
            pw_links: Vec::new(),
            pw_error: None,
            pw_state: None,
            pw_show_all: false,
            pw_cursor: 0,
            status_msg: String::new(),
            status_at: Instant::now(),
            last_rate_check: Instant::now(),
            last_poll_fallback: Instant::now(),
            should_quit: false,
            opts,
            unopened: None,
            can_copy: false,
            copy_pending: false,
            agent_popup: None,
        };
        app.connect_current();
        app.refresh_pipewire();
        app
    }

    /// An app with no ALSA handle, no card scan and no `pw-link` call, for render tests.
    #[cfg(test)]
    fn for_test(model: Option<ScarlettModel>) -> Self {
        let n = model.as_ref().map_or(0, |m| m.meter_channels.len());
        Self {
            cards: Vec::new(),
            card_override: None,
            current_card_index: model.as_ref().map(|m| m.card.index),
            generation: 1,
            alsa: None,
            model,
            tab: Tab::Overview,
            meter_raw: vec![0; n],
            meter_peak: vec![-96.0; n],
            meter_peak_time: vec![Instant::now(); n],
            clips: ClipLatch::default(),
            io_cursor: 0,
            io_col: 0,
            route_cursor: 0,
            route_picker: None,
            armed: None,
            show_help: false,
            matrix_row: 0,
            matrix_col: 0,
            matrix_prev_levels: HashMap::new(),
            pw_links: Vec::new(),
            pw_error: None,
            pw_state: None,
            pw_show_all: false,
            pw_cursor: 0,
            status_msg: String::new(),
            status_at: Instant::now(),
            last_rate_check: Instant::now(),
            last_poll_fallback: Instant::now(),
            should_quit: false,
            opts: RenderOpts::default(),
            unopened: None,
            can_copy: true,
            copy_pending: false,
            agent_popup: None,
        }
    }

    /// `a` / `A`: ask the event loop to send the agent prompt to the
    /// terminal, and open the pop-up that shows it (closing `?` first: one
    /// modal at a time). Needs no card and changes nothing on it.
    fn copy_prompt(&mut self) {
        self.copy_pending = self.can_copy;
        self.show_help = false;
        self.agent_popup = Some(self.can_copy);
    }

    /// The OSC 52 sequence to write now, once per press.
    fn take_clipboard(&mut self) -> Option<CopyToClipboard<'static>> {
        std::mem::take(&mut self.copy_pending)
            .then_some(CopyToClipboard(crate::brief::AGENT_PROMPT))
    }

    fn set_status(&mut self, msg: impl Into<String>) {
        self.status_msg = msg.into();
        self.status_at = Instant::now();
    }

    /// Clamp every cursor and invalidate any open modal after a model change so
    /// switching to a smaller interface can never index out of bounds.
    fn clamp_cursors(&mut self) {
        self.route_picker = None;
        self.armed = None;
        let rows = self.io_rows();
        self.io_cursor = self.io_cursor.min(rows.len().saturating_sub(1));
        self.io_col = rows
            .get(self.io_cursor)
            .map_or(0, |r| self.io_col.min(r.cells.len().saturating_sub(1)));
        if let Some(ref m) = self.model {
            self.route_cursor = if m.routes.is_empty() {
                0
            } else {
                self.route_cursor.min(m.routes.len() - 1)
            };
            self.matrix_row = if m.matrix.inputs.is_empty() {
                0
            } else {
                self.matrix_row.min(m.matrix.inputs.len() - 1)
            };
            self.matrix_col = if m.matrix.mixes.is_empty() {
                0
            } else {
                self.matrix_col.min(m.matrix.mixes.len() - 1)
            };
        } else {
            self.route_cursor = 0;
            self.matrix_row = 0;
            self.matrix_col = 0;
        }
        let pw_len = self.visible_pw_links().len();
        self.pw_cursor = if pw_len == 0 {
            0
        } else {
            self.pw_cursor.min(pw_len - 1)
        };
    }

    fn connect_current(&mut self) {
        self.alsa = None;
        self.model = None;
        self.route_picker = None;
        self.matrix_prev_levels.clear();
        self.meter_raw.clear();
        self.meter_peak.clear();
        self.meter_peak_time.clear();
        self.clips = ClipLatch::default();
        self.generation = self.generation.wrapping_add(1);
        self.unopened = None;

        let entry = self
            .current_card_index
            .and_then(|idx| self.cards.iter().find(|c| c.index == idx))
            .cloned();

        let Some(entry) = entry else {
            if let Some(req) = self.card_override {
                if self.cards.is_empty() {
                    self.set_status(format!(
                        "Requested card {req} not found (no Focusrite USB interfaces detected)"
                    ));
                } else {
                    let avail: Vec<String> = self
                        .cards
                        .iter()
                        .map(|c| format!("{} ({})", c.index, c.name))
                        .collect();
                    self.set_status(format!(
                        "Requested card {req} not found (available: {})",
                        avail.join(", ")
                    ));
                }
            } else {
                self.set_status("No Focusrite Scarlett USB interface found");
            }
            log::info(Tui, &format!("not connected: {}", self.status_msg));
            self.clamp_cursors();
            return;
        };

        match AlsaCard::open(entry.index) {
            Ok(alsa) => match alsa.enumerate() {
                Ok(ctrls) => {
                    let stream = read_stream_rate(entry.index);
                    let model = ScarlettModel::build(entry, stream, ctrls);
                    log::info(Tui, &log::connected_message(&model, alsa.events_subscribed));
                    let n = model.meter_channels.len();
                    self.meter_raw = vec![0; n];
                    self.meter_peak = vec![-96.0; n];
                    self.meter_peak_time = vec![Instant::now(); n];
                    if !alsa.events_subscribed {
                        self.set_status("ALSA event subscription unavailable; polling every 2s");
                    } else if !model.has_mixer_controls() {
                        self.set_status("Mixer unavailable: tab 1 says what to do");
                    }
                    self.alsa = Some(alsa);
                    self.model = Some(model);
                    self.clamp_cursors();
                }
                Err(e) => self.cannot_open(entry, OpenError::other(format!("control list: {e}"))),
            },
            Err(error) => self.cannot_open(entry, error),
        }
    }

    /// The card is there but its controls are not: say so in words.
    fn cannot_open(&mut self, card: CardEntry, error: OpenError) {
        let u = Unopened { card, error };
        self.set_status(u.sentence());
        self.unopened = Some(u);
        self.clamp_cursors();
    }

    fn refresh_all(&mut self) {
        log::info(Tui, "rescan requested");
        self.cards = discover_focusrite_cards();
        self.current_card_index = match self.card_override {
            Some(req) => self.cards.iter().find(|c| c.index == req).map(|c| c.index),
            None => self
                .current_card_index
                .filter(|idx| self.cards.iter().any(|c| c.index == *idx))
                .or_else(|| self.cards.first().map(|c| c.index)),
        };
        self.connect_current();
        self.refresh_pipewire();
        if self.model.is_some() {
            self.set_status(if self.pw_error.is_none() {
                "Refreshed ALSA & PipeWire state"
            } else {
                "Refreshed ALSA state; PipeWire not available"
            });
        }
    }

    fn arm(&mut self, action: ArmedAction) {
        self.armed = Some(Armed {
            action,
            at: Instant::now(),
            generation: self.generation,
        });
    }

    fn fire_armed(&mut self, action: ArmedAction) {
        match action {
            ArmedAction::Unity {
                numid, raw, label, ..
            } => {
                if self.write_control(numid, raw) {
                    self.set_status(format!("{label} → 0.0 dB"));
                }
            }
            ArmedAction::Phantom { numid, label } => {
                if self.write_control(numid, 1) {
                    self.set_status(format!("48V on: {label}"));
                }
            }
        }
    }

    /// Drop an armed action whose confirm window has passed.
    fn expire_armed(&mut self, now: Instant) {
        let expired = self
            .armed
            .as_ref()
            .filter(|a| now.duration_since(a.at) >= a.action.window())
            .map(|a| match a.action {
                ArmedAction::Phantom { .. } => "48V not enabled (timed out)",
                ArmedAction::Unity { .. } => "Unity not applied (timed out)",
            });
        if let Some(msg) = expired {
            self.armed = None;
            self.set_status(msg);
        }
    }

    /// Set `ctrl` to `unity`, or arm a confirm when that is a rise of more than +6 dB.
    fn unity_or_arm(&mut self, ctrl: &AlsaControl, unity: i64, label: String) {
        let cur = ctrl.opt_val();
        let jump = if cur.is_some_and(|v| v >= unity) {
            UnityJump::Instant
        } else {
            unity_jump(ctrl.current_db(), cur.is_some_and(|v| v <= ctrl.min))
        };
        match jump {
            UnityJump::Instant => {
                if self.write_control(ctrl.numid, unity) {
                    self.set_status(format!("{label} → 0.0 dB"));
                }
            }
            UnityJump::Confirm { rise_db } => self.arm(ArmedAction::Unity {
                numid: ctrl.numid,
                raw: unity,
                label,
                rise_db,
            }),
        }
    }

    fn write_control(&mut self, numid: u32, new_val: i64) -> bool {
        let Some(ref alsa) = self.alsa else {
            return false;
        };
        let Some(ref mut model) = self.model else {
            return false;
        };
        let Some(ctrl) = model.controls.get(&numid).cloned() else {
            self.set_status(format!("Control #{numid} not found"));
            return false;
        };
        if let Err(e) = alsa.write_single(&ctrl, new_val) {
            self.set_status(format!("Write failed: {e}"));
            return false;
        }
        let readback = match model.controls.get_mut(&numid) {
            Some(c) => alsa.refresh_control_value(c),
            None => Err(format!("Control #{numid} disappeared")),
        };
        if let Err(e) = readback {
            self.set_status(format!("Readback failed: {e}"));
            return false;
        }
        model.recompute_derived();
        true
    }

    fn tick(&mut self) {
        self.expire_armed(Instant::now());

        // Drain hardware events (physical button presses / plugin changes / access changes)
        let mut disconnected = false;
        let mut structural_rebuild = false;
        if let (Some(alsa), Some(model)) = (&self.alsa, &mut self.model) {
            if !alsa.exists() {
                disconnected = true;
            } else {
                match alsa.drain_events() {
                    Ok(events) => {
                        let mid = model.meter_numid;
                        if events.structural {
                            if let Ok(ctrls) = alsa.enumerate() {
                                let stream = read_stream_rate(model.card.index);
                                *model = ScarlettModel::build(model.card.clone(), stream, ctrls);
                                log::info(
                                    Tui,
                                    &log::rebuilt_message("controls added or removed", model),
                                );
                                structural_rebuild = true;
                            }
                        } else {
                            let mut dirty = false;
                            for id in events.meta_changed {
                                if Some(id) == mid {
                                    continue;
                                }
                                if let Some(updated) = alsa.describe_and_read(id) {
                                    model.controls.insert(id, updated);
                                    dirty = true;
                                }
                            }
                            for id in events.value_changed {
                                if Some(id) == mid {
                                    continue;
                                }
                                if let Some(c) = model.controls.get_mut(&id) {
                                    let _ = alsa.refresh_control_value(c);
                                    dirty = true;
                                }
                            }
                            if dirty {
                                model.recompute_derived();
                            }
                        }
                    }
                    Err(_) => {
                        disconnected = true;
                    }
                }
            }
        }

        if disconnected {
            if let Some(m) = &self.model {
                log::warn(Tui, &format!("card {} disconnected", m.card.index));
            }
            self.alsa = None;
            self.model = None;
            self.generation = self.generation.wrapping_add(1);
            self.clamp_cursors();
            self.set_status("Scarlett disconnected — press r to rescan");
            return;
        }
        if structural_rebuild {
            self.generation = self.generation.wrapping_add(1);
            self.clamp_cursors();
        }

        // Polling fallback when event subscription failed or waiting for FCP mixer controls.
        if let (Some(alsa), Some(model)) = (&self.alsa, &mut self.model)
            && (!alsa.events_subscribed || !model.has_mixer_controls())
            && self.last_poll_fallback.elapsed() >= Duration::from_secs(2)
        {
            self.last_poll_fallback = Instant::now();
            if let Ok(ctrls) = alsa.enumerate() {
                let prev_len = model.controls.len();
                let prev_avail = model.has_mixer_controls();
                let stream = read_stream_rate(model.card.index);
                let new_model = ScarlettModel::build(model.card.clone(), stream, ctrls);
                let rebuilt = new_model.controls.len() != prev_len
                    || new_model.has_mixer_controls() != prev_avail;
                *model = new_model;
                if rebuilt {
                    log::info(Tui, &log::rebuilt_message("polling", model));
                    self.generation = self.generation.wrapping_add(1);
                    self.clamp_cursors();
                }
            }
        }

        // Poll live hardware meters on Overview tab
        if self.tab == Tab::Overview
            && let (Some(alsa), Some(model)) = (&self.alsa, &self.model)
            && let Some(mid) = model.meter_numid
            && let Some(mc) = model.controls.get(&mid)
            && let Ok(raw) = alsa.read_values(mid, mc.kind, mc.count)
        {
            self.ingest_meters(raw, Instant::now());
        }

        // Periodically refresh active stream sample rate
        if self.last_rate_check.elapsed() >= Duration::from_secs(1) {
            self.last_rate_check = Instant::now();
            if let Some(ref mut model) = self.model {
                model.stream = read_stream_rate(model.card.index);
            }
        }
    }

    fn handle_key(&mut self, code: KeyCode, mods: KeyModifiers) {
        if code == KeyCode::Char('c') && mods.contains(KeyModifiers::CONTROL) {
            self.should_quit = true;
            return;
        }

        // An armed safety action consumes its confirm key; Esc cancels it, and any
        // other key cancels it and is then handled normally.
        if let Some(armed) = self.armed.take() {
            let live =
                armed.generation == self.generation && armed.at.elapsed() < armed.action.window();
            if live && armed.action.confirmed_by(code) {
                self.fire_armed(armed.action);
                return;
            }
            if code == KeyCode::Esc {
                self.set_status("Cancelled");
                return;
            }
        }

        // The agent pop-up swallows every key but its own.
        if self.agent_popup.is_some() {
            if keys::lookup(Scope::Agent, code) == Some(Action::Cancel) {
                self.agent_popup = None;
            }
            return;
        }

        if self.show_help {
            match keys::lookup(Scope::Help, code) {
                Some(Action::Cancel) => self.show_help = false,
                Some(Action::CopyPrompt) => self.copy_prompt(),
                _ => {}
            }
            return;
        }

        // Route picker modal intercepts keys
        if let Some(mut picker) = self.route_picker.take() {
            // While filtering, typed characters edit the filter; Enter and the
            // arrow keys still go through the keymap.
            if picker.filtering {
                match code {
                    KeyCode::Char(c) => {
                        picker.filter.push(c);
                        picker.snap();
                        self.route_picker = Some(picker);
                        return;
                    }
                    KeyCode::Backspace => {
                        picker.filter.pop();
                        picker.snap();
                        self.route_picker = Some(picker);
                        return;
                    }
                    KeyCode::Esc => {
                        picker.filtering = false;
                        picker.filter.clear();
                        self.route_picker = Some(picker);
                        return;
                    }
                    _ => {}
                }
            }
            match keys::lookup(Scope::Picker, code) {
                Some(Action::Cancel) => {}
                Some(Action::Filter) => {
                    picker.filtering = true;
                    self.route_picker = Some(picker);
                }
                Some(Action::Up) => {
                    picker.step(-1);
                    self.route_picker = Some(picker);
                }
                Some(Action::Down) => {
                    picker.step(1);
                    self.route_picker = Some(picker);
                }
                Some(Action::Confirm) if !picker.visible().contains(&picker.selected) => {
                    self.set_status("No source matches the filter");
                    self.route_picker = Some(picker);
                }
                Some(Action::Confirm) => {
                    let valid_gen = picker.generation == self.generation
                        && self
                            .model
                            .as_ref()
                            .is_some_and(|m| m.card.index == picker.card_index);
                    if !valid_gen {
                        self.set_status("Route selection expired after device update");
                        return;
                    }
                    let numid = picker.numid;
                    let sel = picker.selected as i64;
                    let label = picker
                        .items
                        .get(picker.selected)
                        .cloned()
                        .unwrap_or_default();
                    let title = picker.title.clone();
                    if self.write_control(numid, sel) {
                        self.set_status(format!("{title} → {label}"));
                    }
                }
                _ => {
                    self.route_picker = Some(picker);
                }
            }
            return;
        }

        let Some(action) = keys::lookup(self.tab.scope(), code) else {
            return;
        };
        match action {
            Action::Quit => {
                self.should_quit = true;
                return;
            }
            Action::GoTab(n) => {
                self.go_tab(Tab::ALL[n.min(Tab::ALL.len() - 1)]);
                return;
            }
            Action::NextTab => {
                self.go_tab(Tab::ALL[(self.tab as usize + 1) % Tab::ALL.len()]);
                return;
            }
            Action::PrevTab => {
                let prev = (self.tab as usize + Tab::ALL.len() - 1) % Tab::ALL.len();
                self.go_tab(Tab::ALL[prev]);
                return;
            }
            Action::Rescan => {
                self.refresh_all();
                return;
            }
            Action::Help => {
                self.show_help = true;
                return;
            }
            Action::CopyPrompt => {
                self.copy_prompt();
                return;
            }
            Action::ClearClips => {
                self.clips.clear();
                self.set_status("Clip latches cleared");
                return;
            }
            Action::SwitchCard if self.cards.len() > 1 && self.card_override.is_none() => {
                let cur_pos = self
                    .current_card_index
                    .and_then(|idx| self.cards.iter().position(|c| c.index == idx))
                    .unwrap_or(0);
                let next_pos = (cur_pos + 1) % self.cards.len();
                self.current_card_index = Some(self.cards[next_pos].index);
                self.connect_current();
                self.refresh_pipewire();
                if let Some(ref m) = self.model {
                    self.set_status(format!("Switched to {}", m.card.name));
                }
                return;
            }
            _ => {}
        }

        match self.tab {
            Tab::Overview => {}
            Tab::IoDevice => self.handle_io_key(action),
            Tab::Routing => self.handle_routing_key(action),
            Tab::Matrix => self.handle_matrix_key(action),
            Tab::PipeWire => self.handle_pw_key(action),
        }
    }

    fn go_tab(&mut self, tab: Tab) {
        self.tab = tab;
        if tab == Tab::PipeWire {
            self.refresh_pipewire();
        }
    }

    fn render(&self, f: &mut Frame) {
        self.render_frame(f);
        apply_render_opts(f.buffer_mut(), self.opts);
    }

    fn render_frame(&self, f: &mut Frame) {
        let area = f.area();
        if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
            render_too_small(f, area);
            return;
        }
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                // One header line and one tab line; the body's own border is
                // the rule under them (docs/DESIGN.md "Layout: Chrome").
                Constraint::Length(1), // Header
                Constraint::Length(1), // Tabs
                Constraint::Min(8),    // Body
                Constraint::Length(2), // Footer / key hints
            ])
            .split(area);

        self.render_header(f, chunks[0]);
        self.render_tabs(f, chunks[1]);

        match self.tab {
            Tab::Overview => self.render_overview(f, chunks[2]),
            Tab::IoDevice => self.render_io(f, chunks[2]),
            Tab::Routing => self.render_routing(f, chunks[2]),
            Tab::Matrix => self.render_matrix(f, chunks[2]),
            Tab::PipeWire => self.render_pipewire(f, chunks[2]),
        }

        self.render_footer(f, chunks[3]);

        if let Some(ref picker) = self.route_picker {
            self.render_route_picker(f, area, picker);
        }
        if self.show_help {
            self.render_help(f, area);
        }
        if let Some(sent) = self.agent_popup {
            self.render_agent_popup(f, area, sent);
        }
    }
}

pub fn run_tui(card_override: Option<u32>, opts: RenderOpts) -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    let is_terminal = stdout.is_terminal();
    let titled = sets_title(is_terminal, std::env::var("TERM").ok().as_deref())
        && enter_title(&mut stdout).is_ok();
    if let Err(e) = execute!(stdout, EnterAlternateScreen) {
        let _ = disable_raw_mode();
        if titled {
            let _ = leave_title(&mut stdout);
        }
        return Err(e);
    }
    let state = Arc::new(TerminalState {
        titled,
        changed: AtomicBool::new(true),
    });
    let _guard = TerminalGuard(Arc::clone(&state));
    restore_before_panic_message(state);

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    log::info(
        Tui,
        &format!(
            "started (scarlett-tui {}, {})",
            env!("CARGO_PKG_VERSION"),
            log::card_choice(card_override)
        ),
    );
    let mut app = App::new(card_override, opts);
    app.can_copy = is_terminal;
    let result = run_loop(&mut terminal, &mut app);
    drop(app); // closes the card first, so "stopped" is the last line
    match &result {
        Ok(()) => log::info(Tui, "stopped"),
        Err(e) => log::warn(Tui, &format!("stopped on a terminal error: {e}")),
    }
    log::shutdown();
    result
}

/// A deliberate panic with the first frame on the screen, for
/// `tests/tui_panic.rs`. Debug builds only: a release binary has neither the
/// variable nor the panic.
#[cfg(debug_assertions)]
fn panic_if_asked() {
    if std::env::var_os("SCARLETT_TUI_TEST_PANIC").is_some() {
        panic!("deliberate test panic");
    }
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> io::Result<()> {
    while !app.should_quit {
        app.tick();
        terminal.draw(|f| app.render(f))?;
        #[cfg(debug_assertions)]
        panic_if_asked();
        if event::poll(Duration::from_millis(50))?
            && let Event::Key(k) = event::read()?
            && k.kind == KeyEventKind::Press
        {
            app.handle_key(k.code, k.modifiers);
            // Through the backend that draws the frames, then flushed. The
            // sequence draws nothing and moves no cursor, so the frame stays
            // whole; the next pass redraws the status line.
            if let Some(copy) = app.take_clipboard() {
                execute!(terminal.backend_mut(), copy)?;
            }
        }
    }
    Ok(())
}
