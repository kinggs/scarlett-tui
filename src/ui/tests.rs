//! Tests that span tabs, the shared test helpers, and the README demo
//! (`demo_app`) with the screenshot check.

use super::*;

use crate::model::fixtures::model_4i4;
use ratatui::{
    backend::TestBackend,
    buffer::Buffer,
    style::{Color, Modifier},
};

/// Render one frame of `app` into a `w`×`h` buffer.
pub(super) fn render_to_buffer(app: &App, w: u16, h: u16) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).expect("test backend");
    term.draw(|f| app.render(f)).expect("draw");
    term.backend().buffer().clone()
}

/// Glyphs DarkGray may draw: box-drawing borders, the empty meter track and `·`.
fn is_decoration(sym: &str) -> bool {
    sym.chars()
        .all(|c| c == ' ' || c == '░' || c == '·' || ('\u{2500}'..='\u{257F}').contains(&c))
}

#[test]
fn darkgray_never_draws_readable_text() {
    let sizes = [(95, 30), (160, 36), (80, 24)];
    for model in [Some(model_4i4()), None] {
        let mut app = App::for_test(model);
        app.status_msg.clear();
        for tab in Tab::ALL {
            app.tab = tab;
            for (w, h) in sizes {
                let buf = render_to_buffer(&app, w, h);
                for cell in buf.content() {
                    if cell.fg == Color::DarkGray {
                        assert!(
                            is_decoration(cell.symbol()),
                            "DarkGray text {:?} on tab {} at {w}x{h}",
                            cell.symbol(),
                            tab.title()
                        );
                    }
                }
            }
        }
    }
}

/// Every model built from a vendored `alsactl store` file draws every
/// tab, with and without the help overlay, at the smallest supported
/// size and a wide one, without panicking.
#[test]
fn every_state_file_model_renders_every_tab() {
    for f in crate::alsa_state::FIXTURES {
        let mut app = App::for_test(Some(crate::alsa_state::fixture_model(f)));
        for tab in Tab::ALL {
            app.tab = tab;
            for help in [false, true] {
                app.show_help = help;
                for (w, h) in [(95, 30), (160, 36)] {
                    render_to_buffer(&app, w, h);
                }
            }
        }
    }
}

pub(super) fn row_text(buf: &Buffer, y: u16) -> String {
    (0..buf.area.width)
        .map(|x| buf[(x, y)].symbol().to_string())
        .collect()
}

pub(super) fn press(app: &mut App, code: KeyCode) {
    app.handle_key(code, KeyModifiers::NONE);
}

pub(super) fn armed_action(app: &App) -> Option<&ArmedAction> {
    app.armed.as_ref().map(|a| &a.action)
}

#[test]
fn block_titles_hold_names_only() {
    let mut app = App::for_test(Some(model_4i4()));
    for tab in Tab::ALL {
        app.tab = tab;
        let buf = render_to_buffer(&app, 95, 30);
        let body = row_text(&buf, 2);
        assert!(
            !body.contains("·  ") && !body.contains("toggle"),
            "{body:?}"
        );
    }
}

pub(super) fn screen_text(buf: &Buffer) -> String {
    (0..buf.area.height)
        .map(|y| row_text(buf, y))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn no_color_mode_keeps_badges_by_modifier() {
    let mut app = App::for_test(Some(model_4i4()));
    app.opts.no_color = true;
    app.model
        .as_mut()
        .unwrap()
        .controls
        .get_mut(&20)
        .unwrap()
        .values = vec![1];
    for tab in Tab::ALL {
        app.tab = tab;
        let buf = render_to_buffer(&app, 95, 30);
        assert!(
            buf.content()
                .iter()
                .all(|c| c.fg == Color::Reset && c.bg == Color::Reset),
            "colour left on {}",
            tab.title()
        );
    }
    app.tab = Tab::Overview;
    let buf = render_to_buffer(&app, 95, 30);
    let row = row_text(&buf, 0);
    let x = row[..row.find("48V").unwrap()].chars().count() as u16;
    assert!(
        buf[(x, 0)].modifier.contains(Modifier::REVERSED),
        "48V badge still reversed"
    );
}

#[test]
fn ascii_mode_draws_only_ascii() {
    let mut app = App::for_test(Some(model_4i4()));
    app.opts.ascii = true;
    app.ingest_meters(vec![2048, 4095], Instant::now());
    for tab in Tab::ALL {
        app.tab = tab;
        for (w, h) in [(95, 30), (160, 36), (60, 20)] {
            let buf = render_to_buffer(&app, w, h);
            for cell in buf.content() {
                assert!(
                    cell.symbol().is_ascii(),
                    "{:?} on {} at {w}x{h}",
                    cell.symbol(),
                    tab.title()
                );
            }
        }
    }
    app.tab = Tab::Overview;
    let screen: String = (0..30)
        .map(|y| row_text(&render_to_buffer(&app, 95, 30), y))
        .collect();
    assert!(
        screen.contains('#') && screen.contains("CLIP"),
        "meter fill and clip word survive"
    );
}

/// Renders the real TUI against an attached Scarlett into
/// `target/device-shots/tui-*.svg`, for checking a change on hardware.
/// Opens the ALSA control interface read-only (no writes, no PCM). The
/// README pictures come from the demo fixture instead: `make screenshots`.
/// Run with: cargo test --locked -- --ignored capture_device_screens
#[test]
#[ignore = "needs a Scarlett attached; writes target/device-shots/tui-*.svg"]
fn capture_device_screens() {
    let mut app = App::new(None, RenderOpts::default());
    assert!(app.model.is_some(), "no Scarlett attached");
    app.status_msg.clear();
    for _ in 0..12 {
        app.tick();
        std::thread::sleep(Duration::from_millis(60));
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/device-shots");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, svg) in shots(&mut app) {
        std::fs::write(dir.join(format!("tui-{name}.svg")), svg).unwrap();
    }
}

/// The five README screens of `app`, as `(name, svg)`.
fn shots(app: &mut App) -> Vec<(&'static str, String)> {
    let shot = |app: &App, w: u16, h: u16| {
        crate::screenshot_svg::buffer_to_svg(&render_to_buffer(app, w, h))
    };
    let mut out = Vec::new();
    app.tab = Tab::Overview;
    out.push(("overview", shot(app, 95, 30)));
    out.push(("overview-wide", shot(app, 160, 36)));
    app.tab = Tab::IoDevice;
    out.push(("io", shot(app, 95, 30)));
    app.tab = Tab::Matrix;
    out.push(("matrix", shot(app, 95, 30)));
    app.show_help = true;
    out.push(("help", shot(app, 95, 30)));
    app.show_help = false;
    out
}

/// The demo the README shows: the `model_demo` fixture with scripted
/// meters. Nothing here reads a clock or a device, so the render is the
/// same on every machine.
fn demo_app() -> App {
    let mut app = App::for_test(Some(crate::model::fixtures::model_demo()));
    let max = app.model.as_ref().unwrap().meter_max as f64;
    let raw = |db: f64| (max * 10f64.powf(db / 20.0)).round() as i64;
    // dBFS per meter: 4 outputs, 8 mixer inputs, 6 capture channels.
    // `None` is silence. The first frame is the louder one, so the peak
    // ticks sit above the bars; it also clips capture channel 1.
    let frame = |levels: [Option<f64>; 18]| levels.map(|l| l.map_or(0, raw)).to_vec();
    let now = Instant::now();
    app.ingest_meters(
        frame([
            Some(-8.0),
            Some(-9.0),
            Some(-12.0),
            Some(-13.0),
            Some(-3.0),
            Some(-16.0),
            Some(-11.0),
            Some(-12.0),
            Some(-24.0),
            Some(-25.0),
            None,
            None,
            Some(0.0),
            Some(-16.0),
            Some(-8.0),
            Some(-9.0),
            None,
            None,
        ]),
        now,
    );
    app.ingest_meters(
        frame([
            Some(-14.0),
            Some(-15.0),
            Some(-18.0),
            Some(-19.0),
            Some(-4.0),
            Some(-22.0),
            Some(-16.0),
            Some(-17.0),
            Some(-30.0),
            Some(-31.0),
            None,
            None,
            Some(-7.0),
            Some(-22.0),
            Some(-14.0),
            Some(-15.0),
            None,
            None,
        ]),
        now,
    );
    // Cursors on something worth looking at: Input 1's Air, and the
    // second input of Mix A.
    app.io_col = 1;
    app.matrix_row = 1;
    app
}

/// The committed `design/tui-*.svg` must match what the code draws, so the
/// README cannot fall behind the UI. `make screenshots` rewrites them (and
/// the PNGs) after a visible change.
#[test]
fn demo_screenshots_are_current() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("design");
    let update = std::env::var_os("UPDATE_SCREENSHOTS").is_some();
    let mut stale = Vec::new();
    for (name, svg) in shots(&mut demo_app()) {
        let path = dir.join(format!("tui-{name}.svg"));
        if update {
            std::fs::write(&path, svg).unwrap();
            continue;
        }
        // Compare line by line, so a checkout that turned LF into CRLF
        // (core.autocrlf) still passes; `.gitattributes` pins LF as well.
        let committed = std::fs::read_to_string(&path).unwrap_or_default();
        let first_diff = committed
            .lines()
            .map(|l| l.trim_end_matches('\r'))
            .zip(svg.lines())
            .position(|(a, b)| a != b);
        if first_diff.is_some() || committed.lines().count() != svg.lines().count() {
            let line = first_diff.map_or("length".into(), |n| format!("line {}", n + 1));
            stale.push(format!("design/tui-{name}.svg ({line})"));
        }
    }
    assert!(
        stale.is_empty(),
        "README screenshots are out of date: {stale:?}. Run `make screenshots` and commit design/."
    );
}

/// DESIGN rule 6: no hex colours in any file of `src/ui/`. The README
/// screenshots' theme lives in `src/screenshot_svg.rs` instead.
#[test]
fn ui_source_has_no_hex_colours() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
    let mut scanned = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("src/ui/") {
        let path = entry.expect("src/ui/ entry").path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let name = format!("src/ui/{}", path.file_name().unwrap().to_string_lossy());
        let src = std::fs::read_to_string(&path).expect(&name);
        let hits: Vec<&str> = src
            .match_indices("\"#")
            .map(|(i, _)| &src[i + 2..])
            .filter(|rest| {
                let hex = rest.chars().take_while(|c| c.is_ascii_hexdigit()).count();
                (hex == 3 || hex == 6 || hex == 8) && rest[hex..].starts_with('"')
            })
            .collect();
        assert!(hits.is_empty(), "hex colour literal in {name}");
        scanned.push(name);
    }
    // A scan that found no files would prove nothing.
    assert!(
        scanned.len() >= 9 && scanned.iter().any(|n| n == "src/ui/mod.rs"),
        "{scanned:?}"
    );
}

#[test]
fn demo_shows_the_states_the_readme_promises() {
    let mut app = demo_app();
    let overview = screen_text(&render_to_buffer(&app, 95, 30));
    for needle in [
        " 48V ",
        "CLIP",
        " MUTED ",
        "← Mix A",
        "← Analogue 1",
        "48.0 kHz",
    ] {
        assert!(overview.contains(needle), "overview lacks {needle:?}");
    }
    assert!(!overview.contains(" more"), "every meter fits at 95×30");
    app.tab = Tab::IoDevice;
    let io = screen_text(&render_to_buffer(&app, 95, 30));
    for needle in ["● Inst", "■ on", " 48V ", " MUTED ", "-12.0 dB"] {
        assert!(io.contains(needle), "I/O lacks {needle:?}");
    }
    app.tab = Tab::Matrix;
    let matrix = screen_text(&render_to_buffer(&app, 95, 30));
    for needle in ["Mon L", "PhnL", "−6.0", "+3.0"] {
        assert!(matrix.contains(needle), "matrix lacks {needle:?}");
    }
}

#[test]
fn window_title_is_saved_set_and_given_back_with_exact_bytes() {
    // The panel's TUI button and the desktop entry (`Panel.qml`, `Makefile`)
    // find an open TUI by this title; change all three together.
    assert_eq!(WINDOW_TITLE, "io.github.kinggs.scarlett-tui");
    let mut enter = Vec::new();
    enter_title(&mut enter).expect("write to a buffer");
    assert_eq!(
        enter, b"\x1b[22;0t\x1b]0;io.github.kinggs.scarlett-tui\x07",
        "push the title stack (XTWINOPS 22;0), then OSC 0"
    );
    let mut leave = Vec::new();
    leave_title(&mut leave).expect("write to a buffer");
    assert_eq!(leave, b"\x1b[23;0t", "pop the title stack (XTWINOPS 23;0)");
}

#[test]
fn window_title_only_on_a_terminal_with_a_window() {
    assert!(sets_title(true, Some("foot")));
    assert!(sets_title(true, Some("xterm-256color")));
    assert!(sets_title(true, None));
    assert!(!sets_title(false, Some("xterm-256color")), "stdout piped");
    assert!(!sets_title(true, Some("linux")), "the Linux console");
    assert!(!sets_title(true, Some("dumb")));
}

/// RFC 4648 section 10's test vectors.
#[test]
fn base64_matches_the_rfc_vectors() {
    for (plain, encoded) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(base64(plain.as_bytes()), encoded, "{plain:?}");
    }
    // Every byte value, so the high bit and the last symbols (+, /) are covered.
    let all: Vec<u8> = (0..=255).collect();
    let enc = base64(&all);
    assert!(enc.starts_with("AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIj"));
    assert!(enc.ends_with("+/w=="), "{enc}");
}

/// Undo [`base64`], for checking the payload in tests.
fn unbase64(s: &str) -> Vec<u8> {
    const ABC: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bits = 0u32;
    let mut n = 0;
    let mut out = Vec::new();
    for c in s.trim_end_matches('=').chars() {
        bits = bits << 6 | ABC.find(c).expect("base64 symbol") as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    out
}

/// The exact bytes `A` writes: OSC 52 to the clipboard selection, ended by
/// ST, never the query form, and the payload is the prompt.
#[test]
fn copy_writes_one_osc52_set_with_the_prompt() {
    let mut out = Vec::new();
    execute!(out, CopyToClipboard(crate::brief::AGENT_PROMPT)).expect("write to a buffer");
    let s = String::from_utf8(out).expect("ASCII");
    let payload = s
        .strip_prefix("\x1b]52;c;")
        .and_then(|p| p.strip_suffix("\x1b\\"))
        .unwrap_or_else(|| panic!("{s:?}"));
    assert!(!payload.contains('?') && !payload.contains('\x1b'));
    assert_eq!(unbase64(payload), crate::brief::AGENT_PROMPT.as_bytes());
    assert_eq!(s.matches("\x1b]").count(), 1);
}

pub(super) fn control_values(app: &App) -> Vec<(u32, Vec<i64>)> {
    app.model.as_ref().map_or(Vec::new(), |m| {
        let mut v: Vec<_> = m
            .controls
            .iter()
            .map(|(k, c)| (*k, c.values.clone()))
            .collect();
        v.sort();
        v
    })
}

/// `a` and `A` need no card, change no control, write once per press and
/// open the pop-up, from every tab and from `?`; each closing key closes
/// it, and a second `a` closes it without writing again.
#[test]
fn agent_key_opens_the_popup_and_writes_once() {
    for model in [None, Some(model_4i4())] {
        let mut app = App::for_test(model);
        let before = control_values(&app);
        for tab in Tab::ALL {
            app.tab = tab;
            for k in ['a', 'A'] {
                press(&mut app, KeyCode::Char(k));
                assert_eq!(app.agent_popup, Some(true), "{} {k}", tab.title());
                assert!(app.take_clipboard().is_some(), "{} {k}", tab.title());
                assert!(app.take_clipboard().is_none(), "one write per press");
                press(&mut app, KeyCode::Char(k));
                assert_eq!(app.agent_popup, None, "{k} again closes it");
                assert!(app.take_clipboard().is_none(), "and does not resend");
                assert_eq!(app.tab, tab);
            }
            // `a` no longer toggles the PipeWire graph's links (now `f`).
            assert!(!app.pw_show_all, "{}", tab.title());
        }
        for close in [KeyCode::Esc, KeyCode::Enter, KeyCode::Char('q')] {
            press(&mut app, KeyCode::Char('a'));
            assert!(app.take_clipboard().is_some());
            press(&mut app, close);
            assert_eq!(app.agent_popup, None, "{close:?} closes it");
            assert!(!app.should_quit, "q closes the pop-up, as in ?");
        }
        // From `?`: help closes and the pop-up opens, one modal at a time.
        for k in ['a', 'A'] {
            press(&mut app, KeyCode::Char('?'));
            press(&mut app, KeyCode::Char(k));
            assert!(!app.show_help, "{k} closes help");
            assert_eq!(app.agent_popup, Some(true));
            assert!(app.take_clipboard().is_some());
            press(&mut app, KeyCode::Esc);
            assert!(!app.show_help && app.agent_popup.is_none());
        }
        app.tab = Tab::PipeWire;
        press(&mut app, KeyCode::Char('f'));
        assert!(app.pw_show_all, "f toggles all links");
        assert!(app.take_clipboard().is_none());
        press(&mut app, KeyCode::Char('f'));
        assert!(!app.pw_show_all);
        assert_eq!(before, control_values(&app), "no control changed");
        assert!(app.armed.is_none() && app.route_picker.is_none());
    }
    // No terminal: the pop-up says it was not sent, and nothing is written.
    let mut app = App::for_test(None);
    app.can_copy = false;
    press(&mut app, KeyCode::Char('A'));
    assert_eq!(app.agent_popup, Some(false));
    assert!(
        app.take_clipboard().is_none(),
        "nothing written off a terminal"
    );
}
