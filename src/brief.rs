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

/// The words of `text`, keeping each `code span` and (short aside) whole.
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_code = false;
    let mut depth = 0usize;
    for c in text.chars() {
        match c {
            '`' => in_code = !in_code,
            '(' if !in_code => depth += 1,
            ')' if !in_code => depth = depth.saturating_sub(1),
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

/// One list item, wrapped to 76 columns with a hanging indent under its text.
fn item(prefix: &str, text: &str) -> String {
    let indent = " ".repeat(prefix.chars().count() + 1);
    let mut out = String::new();
    let mut line = prefix.to_string();
    let mut empty = true;
    for word in words(text) {
        if !empty && line.chars().count() + 1 + word.chars().count() > 76 {
            out.push_str(&line);
            out.push('\n');
            line = indent.clone();
        } else {
            line.push(' ');
        }
        line.push_str(&word);
        empty = false;
    }
    out.push_str(&line);
    out.push('\n');
    out
}

/// What each keymap scope is called in the brief, in the order it lists them.
fn scope_names() -> Vec<(Scope, String)> {
    let mut v = vec![(Scope::Global, "Everywhere".to_string())];
    v.extend(
        Tab::ALL
            .iter()
            .map(|t| (t.scope(), format!("`{}`", t.title()))),
    );
    v.push((
        Scope::Picker,
        format!(
            "Route picker (`{}` on a route)",
            key(Scope::Routing, Action::Toggle)
        ),
    ));
    v.push((
        Scope::Help,
        format!("Help overlay (`{}`)", key(Scope::Global, Action::Help)),
    ));
    v.push((Scope::Safety, "Safety, on any tab".to_string()));
    v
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
    let mut s = String::new();

    s.push_str(&format!(
        "Built from the TUI's own keymap, so these are the names on screen.\n\
         Start the TUI with `scarlett-tui`. Name a tab by its number and title,\n\
         as in {}.\n\n",
        tab(routing)
    ));

    s.push_str("Keys only the person presses (section 1):\n\n");
    s.push_str(&item(
        "-",
        &format!(
            "48V: {}, the input's row under {SEC_PHANTOM}, `{space}`, then `{space}` again within {} s.",
            tab(io),
            PHANTOM_ARM_WINDOW.as_secs()
        ),
    ));
    s.push_str(&item(
        "-",
        &format!(
            "Raise an output level: {}, the output's row under {SEC_OUTPUTS}, `{}` (1 dB) or `{}` (6 dB).",
            tab(io),
            key(io_s, Action::Inc),
            key(io_s, Action::IncBig)
        ),
    ));
    s.push_str(&item(
        "-",
        &format!(
            "Unmute an output: {}, the output's row under {SEC_OUTPUTS}, `{}`.",
            tab(io),
            key(io_s, Action::Mute)
        ),
    ));

    s.push_str("\nEvery key, by tab:\n\n");
    for (scope, name) in scope_names() {
        let list: Vec<String> = keys::bindings(scope)
            .map(|b| format!("`{}` {}", b.label, b.help))
            .collect();
        let list = if list.is_empty() {
            "no keys of its own".to_string()
        } else {
            list.join(" · ")
        };
        s.push_str(&item("-", &format!("{name}: {list}.")));
    }

    let pick = key(rt_s, Action::Toggle);
    s.push_str(&format!(
        "\nOn a route, `{}` and `{}` write every source they pass, in\n\
         `routes[].items` order. To set one source: `{pick}`, move to it, `{}`.\n",
        key(rt_s, Action::Dec),
        key(rt_s, Action::Inc),
        key(Scope::Picker, Action::Confirm),
    ));

    let mute = key(mx_s, Action::Mute);
    let mx_move = label(mx_s, Action::Down);
    s.push_str("\nCommon tasks:\n\n");
    s.push_str(&item(
        "1.",
        &format!(
            "Silence an input in monitoring, still recording it: {}, row `In NN` \
             (`matrix.inputs[].index`). In every mix whose column shows an output \
             under \"{MATRIX_FEEDS}\", move to the cell (`{mx_move}`) and press `{mute}`. \
             Both mixes of a stereo pair are one action. The row keeps its source \
             name. Undo: `{mute}` on the same cell. When the mute was not made in \
             the same TUI session, `{mute}` asks for `{}` and sets 0 dB; `{}` then \
             steps down to the old level.",
            tab(matrix),
            key(mx_s, Action::Unity),
            key(mx_s, Action::Dec),
        ),
    ));
    s.push_str(&item(
        "2.",
        &format!(
            "Stop an input reaching the computer: {}, the `{} NN` row whose source \
             is that input. `{}` routes it off. Undo: `{pick}` on the row, move to the \
             old source (`{}` filters), `{}`. Note the old source first.",
            tab(routing),
            RouteGroup::PcmCapture.short_prefix(),
            key(rt_s, Action::Off),
            key(Scope::Picker, Action::Filter),
            key(Scope::Picker, Action::Confirm),
        ),
    ));
    s.push_str(&item(
        "3.",
        &format!(
            "Find why nothing is heard. First the meters: `scarlett-tui --meters 5 --card N` \
             while the person plays, or {}. Then the routing: what the output plays \
             on {}, that mix's cells on {}, the output's level and mute on {}. \
             Then PipeWire: {}, `pw-link -l`, `wpctl status`.",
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

    #[test]
    fn every_tab_and_keymap_scope_is_in_the_brief() {
        let brief = text();
        // One line per scope, read with its wrapping undone.
        let items: Vec<String> = brief
            .split("\n- ")
            .map(|i| i.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        for t in Tab::ALL {
            assert!(brief.contains(&format!("`{}`", t.title())), "{t:?}");
        }
        let names = scope_names();
        for b in keys::KEYMAP {
            let (_, name) = names
                .iter()
                .find(|(s, _)| *s == b.scope)
                .unwrap_or_else(|| panic!("{:?} has no name in the brief", b.scope));
            let line = items
                .iter()
                .find(|l| l.starts_with(&format!("{name}:")))
                .unwrap_or_else(|| panic!("no line for {name}"));
            assert!(
                line.contains(&format!("`{}` {}", b.label, b.help)),
                "{:?} {} missing from {line}",
                b.scope,
                b.label
            );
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

    #[test]
    fn wrapping_keeps_every_word_and_the_indent() {
        let long = "word ".repeat(40);
        let out = item("-", long.trim());
        assert!(out.lines().all(|l| l.chars().count() <= 76));
        assert!(out.lines().skip(1).all(|l| l.starts_with("  ")));
        assert_eq!(out.split_whitespace().filter(|w| *w == "word").count(), 40);
    }
}
