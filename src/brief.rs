//! `--agent-brief`: the hand-written brief in docs/AGENT-BRIEF.md, with its
//! TUI section built at run time from `Tab::title` and `KEYMAP`, so the tab
//! names and keys an agent gives a person are the ones on screen (issue #46).

use crate::keys::{self, Action, Scope};
use crate::model::RouteGroup;
use crate::ui::{MATRIX_FEEDS, PHANTOM_ARM_WINDOW, SEC_OUTPUTS, SEC_PHANTOM, Tab};
use crossterm::event::KeyCode as K;

/// The hand-written part. The marker line is replaced by [`tui_section`].
pub const STATIC: &str = include_str!("../docs/AGENT-BRIEF.md");

/// The line in docs/AGENT-BRIEF.md where the generated section goes.
const MARKER: &str = "<!-- generated: `scarlett-tui --agent-brief` prints the tabs, keys and common tasks here, from the TUI's keymap -->\n";

/// The fixed prompt that hands a coding agent this brief. The TUI's `A`
/// copies it (OSC 52) and the panel's Ask agent passes it
/// (`scripts/ask-agent.sh`, whose `PROMPT` a test keeps equal). A constant:
/// nothing read from the device ever goes into it.
pub const AGENT_PROMPT: &str = "Run `scarlett-tui --agent-brief` and follow it. Start by asking me what I want to fix or set up on my Focusrite interface.";

/// `docs/JSON.md`, printed by `--json-doc`, so the brief needs no network.
pub const JSON_DOC: &str = include_str!("../docs/JSON.md");

/// The brief as `--agent-brief` prints it.
pub fn text() -> String {
    assert!(
        STATIC.contains(MARKER),
        "docs/AGENT-BRIEF.md lost its marker"
    );
    STATIC.replacen(MARKER, &tui_section(), 1)
}

/// A key as the person types it.
fn key_name(k: K) -> String {
    match k {
        K::Char(' ') => "Space".into(),
        K::Char(c) => c.to_string(),
        K::Enter => "Enter".into(),
        K::Esc => "Esc".into(),
        K::Tab => "Tab".into(),
        K::BackTab => "S-Tab".into(),
        K::Delete => "Del".into(),
        K::PageUp => "PgUp".into(),
        K::PageDown => "PgDn".into(),
        K::Home => "Home".into(),
        K::End => "End".into(),
        other => format!("{other:?}"),
    }
}

/// The first key bound to `action` in `scope`. Panics when the keymap has
/// none, so a task that names a missing key fails its test.
fn key(scope: Scope, action: Action) -> String {
    keys::bindings(scope)
        .flat_map(|b| b.keys.iter())
        .find(|(_, a)| *a == action)
        .map(|&(k, _)| key_name(k))
        .unwrap_or_else(|| panic!("the keymap has no {action:?} key in {scope:?}"))
}

/// The overlay label of the binding that holds `action` in `scope`, e.g. `h j k l`.
fn label(scope: Scope, action: Action) -> &'static str {
    keys::bindings(scope)
        .find(|b| b.keys.iter().any(|(_, a)| *a == action))
        .map(|b| b.label)
        .unwrap_or_else(|| panic!("the keymap has no {action:?} binding in {scope:?}"))
}

fn tab(t: Tab) -> String {
    format!("tab `{}`", t.title())
}

/// The words of `text`, keeping each `code span` whole. With `asides`, a
/// short (parenthesised aside) also stays whole, so "(1 dB)" never splits;
/// a long one breaks like plain text.
fn words_with(text: &str, asides: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_code = false;
    let mut depth = 0usize;
    for c in text.chars() {
        match c {
            '`' => in_code = !in_code,
            '(' if asides && !in_code => depth += 1,
            ')' if asides && !in_code => depth = depth.saturating_sub(1),
            _ => {}
        }
        if c == ' ' && !in_code && depth == 0 {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn words(text: &str) -> Vec<String> {
    words_with(text, true)
        .into_iter()
        .flat_map(|w| {
            if w.contains('(') && w.chars().count() > 24 {
                words_with(&w, false)
            } else {
                vec![w]
            }
        })
        .collect()
}

/// A paragraph, wrapped to 76 columns.
fn para(text: &str) -> String {
    wrap("", "", text)
}

/// One list item, wrapped to 76 columns with a hanging indent under its text.
fn item(prefix: &str, text: &str) -> String {
    wrap(prefix, &" ".repeat(prefix.chars().count() + 1), text)
}

fn wrap(prefix: &str, indent: &str, text: &str) -> String {
    let mut out = String::new();
    let mut line = prefix.to_string();
    let mut empty = true;
    for word in words(text) {
        if !empty && line.chars().count() + 1 + word.chars().count() > 76 {
            out.push_str(&line);
            out.push('\n');
            line = indent.to_string();
        } else if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&word);
        empty = false;
    }
    out.push_str(&line);
    out.push('\n');
    out
}

/// The bindings of `scope` that do more than navigate (`Action::is_navigation`).
fn action_bindings(scope: Scope) -> impl Iterator<Item = &'static keys::Binding> {
    keys::bindings(scope).filter(|b| b.keys.iter().any(|(_, a)| !a.is_navigation()))
}

/// The generated part of section 4.
pub fn tui_section() -> String {
    let io = Tab::IoDevice;
    let routing = Tab::Routing;
    let matrix = Tab::Matrix;
    let io_s = io.scope();
    let rt_s = routing.scope();
    let mx_s = matrix.scope();
    let space = key(io_s, Action::Toggle);
    let pick = key(rt_s, Action::Toggle);
    let set = key(Scope::Picker, Action::Confirm);
    let mut s = String::new();

    s.push_str(&format!(
        "Taken from the TUI's keymap. Start it with `scarlett-tui`; name a tab\n\
         as in {}.\n\n",
        tab(routing)
    ));

    s.push_str(&para(&format!(
        "Only the person presses these, on {}: 48V is `{space}` on the input's row \
         under {SEC_PHANTOM}, then `{space}` again within {} s; an output's row under \
         {SEC_OUTPUTS} takes `{}` (1 dB), `{}` (6 dB) or `{}` (unmute).",
        tab(io),
        PHANTOM_ARM_WINDOW.as_secs(),
        key(io_s, Action::Inc),
        key(io_s, Action::IncBig),
        key(io_s, Action::Mute)
    )));

    s.push_str("\nKeys that change something, by tab:\n\n");
    for t in Tab::ALL {
        let list: Vec<String> = action_bindings(t.scope())
            .map(|b| format!("`{}` {}", b.label, b.help))
            .collect();
        if !list.is_empty() {
            let line = format!("`{}`: {}.", t.title(), list.join(" · "));
            s.push_str(&item("-", &line));
        }
    }
    s.push_str(&item(
        "-",
        &format!(
            "Otherwise: move with `{}` or the arrows, `{}` switch tabs, `{}` lists \
             every key. On a route, `{}` and `{}` write every source they pass; to \
             set one, `{pick}`, move to it (`{}` filters), `{set}`.",
            label(mx_s, Action::Down),
            label(Scope::Global, Action::GoTab(0)),
            key(Scope::Global, Action::Help),
            key(rt_s, Action::Dec),
            key(rt_s, Action::Inc),
            key(Scope::Picker, Action::Filter),
        ),
    ));
    s.push_str(&item(
        "-",
        &format!(
            "`{}` or `A`, on any tab, is the person's key, not yours: it copies the \
             fixed prompt that starts a session like this one to the terminal's \
             clipboard, to paste into an agent, and opens a small pop-up that shows \
             it; while it is open other keys do nothing, and `Esc` closes it. It changes \
             nothing on the interface.",
            key(Scope::Global, Action::CopyPrompt),
        ),
    ));

    let mute = key(mx_s, Action::Mute);
    s.push_str("\nCommon tasks:\n\n");
    s.push_str(&item(
        "1.",
        &format!(
            "Silence an input in monitoring, still recorded: {}, row `In NN`. In \
             each mix with an output under \"{MATRIX_FEEDS}\", press `{mute}` on its \
             cell; a stereo pair is one action. Undo: \
             `{mute}` on the cell; if this TUI session did not mute it, `{mute}` then \
             `{}` sets 0 dB and `{}` steps down.",
            tab(matrix),
            key(mx_s, Action::Unity),
            key(mx_s, Action::Dec),
        ),
    ));
    s.push_str(&item(
        "2.",
        &format!(
            "Stop an input reaching the computer: {}, the `{} NN` row it feeds, \
             `{}`. Undo: `{pick}` on the row, the old source, `{set}`; note it first.",
            tab(routing),
            RouteGroup::PcmCapture.short_prefix(),
            key(rt_s, Action::Off),
        ),
    ));
    s.push_str(&item(
        "3.",
        &format!(
            "Find why nothing is heard, while the person plays: the meters \
             (`scarlett-tui --meters 5 --card N` or {}), then the routing ({}, {}, \
             and {} for level and mute), then PipeWire ({}, `pw-link -l`, \
             `wpctl status`).",
            tab(Tab::Overview),
            tab(routing),
            tab(matrix),
            tab(io),
            tab(Tab::PipeWire),
        ),
    ));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Inline code spans of `text`.
    fn spans(text: &str) -> impl Iterator<Item = &str> {
        text.split('`').skip(1).step_by(2)
    }

    /// Every tab title appears. Each tab's line lists every binding of that
    /// tab that does more than navigate, and none that only navigates.
    #[test]
    fn every_tab_and_every_tab_action_is_in_the_brief() {
        let brief = text();
        // One item per line, read with its wrapping undone.
        let items: Vec<String> = brief
            .split("\n- ")
            .map(|i| i.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        for t in Tab::ALL {
            assert!(brief.contains(&format!("`{}`", t.title())), "{t:?}");
            let line = items
                .iter()
                .find(|l| l.starts_with(&format!("`{}`:", t.title())));
            for b in keys::bindings(t.scope()) {
                let entry = format!("`{}` {}", b.label, b.help);
                let shown = line.is_some_and(|l| l.contains(&entry));
                let acts = b.keys.iter().any(|(_, a)| !a.is_navigation());
                assert_eq!(shown, acts, "{t:?} {entry}");
            }
        }
        assert!(!brief.contains("<!-- generated"), "marker left in");
    }

    /// The hand-written text names tabs only as `Tab::title` does, and never
    /// one past the last tab.
    #[test]
    fn the_hand_written_brief_names_only_real_tabs() {
        let titles: Vec<&str> = Tab::ALL.iter().map(|t| t.title()).collect();
        for span in spans(STATIC) {
            let mut w = span.split_whitespace();
            if let (Some(n), Some(_)) = (w.next(), w.next())
                && n.parse::<usize>().is_ok()
                && span
                    .chars()
                    .nth(n.len() + 1)
                    .is_some_and(char::is_uppercase)
            {
                assert!(titles.contains(&span), "`{span}` is not a tab title");
            }
        }
        let lower = STATIC.to_lowercase();
        for (i, _) in lower.match_indices("tab ") {
            let n: String = lower[i + 4..]
                .chars()
                .skip_while(|c| *c == '`')
                .take_while(char::is_ascii_digit)
                .collect();
            if let Ok(n) = n.parse::<usize>() {
                assert!((1..=Tab::ALL.len()).contains(&n), "names tab {n}");
            }
        }
    }

    /// Each key a task or the safety list gives is bound to that action on
    /// that tab. `key` panics on a missing one; this checks the other way.
    #[test]
    fn task_keys_do_what_the_brief_says() {
        let section = tui_section();
        for (scope, code, action) in [
            (Scope::Io, K::Char(' '), Action::Toggle),
            (Scope::Io, K::Char('+'), Action::Inc),
            (Scope::Io, K::Char('}'), Action::IncBig),
            (Scope::Io, K::Char('m'), Action::Mute),
            (Scope::Matrix, K::Char('m'), Action::Mute),
            (Scope::Matrix, K::Char('0'), Action::Unity),
            (Scope::Matrix, K::Char('-'), Action::Dec),
            (Scope::Routing, K::Char('x'), Action::Off),
            (Scope::Routing, K::Enter, Action::Toggle),
            (Scope::Routing, K::Char('+'), Action::Inc),
            (Scope::Picker, K::Enter, Action::Confirm),
            (Scope::Picker, K::Char('/'), Action::Filter),
        ] {
            assert_eq!(
                keys::lookup(scope, code),
                Some(action),
                "{scope:?} {code:?}"
            );
            assert!(section.contains(&format!("`{}`", key_name(code))));
        }
        // Every key span in the tasks is a key or a label the keymap has.
        let tasks = section.split("Common tasks:").nth(1).unwrap();
        let known: Vec<String> = keys::KEYMAP
            .iter()
            .flat_map(|b| {
                b.keys
                    .iter()
                    .map(|&(k, _)| key_name(k))
                    .chain([b.label.to_string()])
            })
            .collect();
        for span in spans(tasks) {
            let is_other = span.contains("scarlett-tui")
                || span.contains('[')
                || span.starts_with("pw-")
                || span.starts_with("wpctl")
                || span.contains(" NN")
                || Tab::ALL.iter().any(|t| t.title() == span);
            assert!(is_other || known.contains(&span.to_string()), "`{span}`");
        }
    }

    /// Task 2 names a capture row as `Rec NN`: tab 3 shows routes by label.
    #[test]
    fn capture_rows_are_labelled_as_the_tasks_say() {
        let model = crate::model::fixtures::model_demo();
        let rec: Vec<&str> = model
            .routes
            .iter()
            .filter(|r| r.group == RouteGroup::PcmCapture)
            .map(|r| r.label.as_str())
            .collect();
        assert_eq!(rec.first(), Some(&"Rec 01"), "{rec:?}");
    }

    /// The sandbox advice (issue #56) names fields docs/JSON.md lists and
    /// the exit code `--json` really gives for a card it cannot open.
    #[test]
    fn sandbox_advice_names_real_fields_and_the_exit_code() {
        let flat = STATIC.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains("`control_open: false`"), "{flat}");
        assert!(flat.contains("`control_error`"));
        assert!(flat.contains(&format!(
            "exits {} with `control_error`",
            crate::daemon::EXIT_UNOPENED
        )));
        assert!(flat.contains("never conclude") || flat.contains("Never conclude"));
        for field in ["[].control_open ", "control_error ", "[].control_error "] {
            assert!(JSON_DOC.contains(field), "docs/JSON.md lists {field:?}");
        }
        assert!(
            !flat.contains("needs only `/dev/snd`"),
            "the old claim is gone"
        );
    }

    /// The snapshot advice names the real folder, files, fields and finding
    /// kind, and the plain instruction for the person.
    #[test]
    fn snapshot_advice_names_real_files_and_fields() {
        use crate::snapshot;
        let flat = STATIC.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains(&format!(
            "`~/.local/state/scarlett-tui/{}/`",
            snapshot::SNAPSHOT_DIR
        )));
        assert!(flat.contains(
            "\"Please run `scarlett-tui --snapshot --follow` in a terminal and leave it open"
        ));
        for span in [
            "`state.json`",
            "`pipewire.json`",
            "`meters.json`",
            "`updated`",
            "`interval_secs`",
            "`findings`",
            &format!("`{}`", snapshot::QUANTUM_MISMATCH),
        ] {
            assert!(flat.contains(span), "the brief names {span}");
        }
        for (file, kind) in [
            ("state.json", "snapshot_state"),
            ("meters.json", "snapshot_meters"),
            ("pipewire.json", "snapshot_pipewire"),
        ] {
            assert!(JSON_DOC.contains(&format!("### `{file}`")), "{file}");
            assert!(JSON_DOC.contains(&format!("<!-- shape: {kind} -->")));
        }
        for field in ["updated ", "interval_secs ", "findings[].kind "] {
            assert!(JSON_DOC.contains(field), "docs/JSON.md lists {field:?}");
        }
        assert!(JSON_DOC.contains(&format!("| `{}` |", snapshot::QUANTUM_MISMATCH)));
    }

    /// The TUI's `A` and the panel's Ask agent hand over the same prompt.
    #[test]
    fn agent_prompt_is_the_panel_scripts_prompt() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/ask-agent.sh");
        let script = std::fs::read_to_string(path).expect("scripts/ask-agent.sh");
        let line = script
            .lines()
            .find_map(|l| l.strip_prefix("readonly PROMPT='"))
            .expect("ask-agent.sh sets PROMPT in single quotes");
        assert_eq!(line.strip_suffix('\''), Some(AGENT_PROMPT));
        assert!(AGENT_PROMPT.contains("`scarlett-tui --agent-brief`"));
    }

    /// The brief names the prompt key as the person's, and it is that key.
    #[test]
    fn the_prompt_key_is_named_as_the_persons() {
        let flat = text().split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat.contains("`a` or `A`, on any tab, is the person's key, not yours"),
            "{flat}"
        );
        for k in ['a', 'A'] {
            assert_eq!(
                keys::lookup(Scope::Io, K::Char(k)),
                Some(Action::CopyPrompt)
            );
        }
        assert!(!Action::CopyPrompt.is_navigation());
    }

    #[test]
    fn wrapping_keeps_every_word_and_the_indent() {
        let long = "word ".repeat(40);
        let out = item("-", long.trim());
        assert!(out.lines().all(|l| l.chars().count() <= 76));
        assert!(out.lines().skip(1).all(|l| l.starts_with("  ")));
        assert_eq!(out.split_whitespace().filter(|w| *w == "word").count(), 40);
    }
}
