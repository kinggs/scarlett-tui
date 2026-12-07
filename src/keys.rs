//! The keymap. One table drives the event loop, the footer hints, the `?`
//! overlay and the brief's key list (`src/brief.rs`), so they cannot drift
//! (docs/DESIGN.md "Keymap").

use crossterm::event::KeyCode as K;

/// Where a binding applies. Modal scopes (`Picker`, `Help`) do not fall back
/// to global keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Global,
    /// Documented in the overlay only; handled by the armed-action logic in `ui/mod.rs`.
    Safety,
    Overview,
    Io,
    Routing,
    Matrix,
    PipeWire,
    Picker,
    Help,
    /// The "Ask an agent" pop-up `a` opens (modal, like `Help`).
    Agent,
}

/// What a key does, independent of which key it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Quit,
    GoTab(usize),
    NextTab,
    PrevTab,
    Rescan,
    SwitchCard,
    Help,
    Cancel,
    Confirm,
    Up,
    Down,
    Left,
    Right,
    Inc,
    Dec,
    IncBig,
    DecBig,
    Unity,
    Mute,
    Toggle,
    Off,
    PageUp,
    PageDown,
    First,
    Last,
    ShowAll,
    Disconnect,
    ClearClips,
    Filter,
    /// Put the fixed agent prompt on the terminal's clipboard (OSC 52).
    /// Touches neither the interface nor PipeWire.
    CopyPrompt,
}

impl Action {
    /// Moves the cursor, changes the view, or leaves. Everything else writes
    /// to the device or the PipeWire graph, opens a source to set, clears
    /// clip latches, or copies the agent prompt. The brief lists each tab's
    /// keys of that kind, and names the global `CopyPrompt` on its own as
    /// the person's key (`src/brief.rs`).
    pub fn is_navigation(self) -> bool {
        matches!(
            self,
            Action::Quit
                | Action::GoTab(_)
                | Action::NextTab
                | Action::PrevTab
                | Action::Rescan
                | Action::SwitchCard
                | Action::Help
                | Action::Cancel
                | Action::Up
                | Action::Down
                | Action::Left
                | Action::Right
                | Action::PageUp
                | Action::PageDown
                | Action::First
                | Action::Last
                | Action::ShowAll
                | Action::Filter
        )
    }
}

/// One line of the help overlay, and optionally one footer hint.
pub struct Binding {
    pub scope: Scope,
    /// Keys as shown to the user, e.g. `h/l`.
    pub label: &'static str,
    /// Overlay description.
    pub help: &'static str,
    /// Short footer word; `None` keeps the binding out of the footer.
    pub hint: Option<&'static str>,
    pub keys: &'static [(K, Action)],
}

use Action as A;

const fn b(
    scope: Scope,
    label: &'static str,
    help: &'static str,
    hint: Option<&'static str>,
    keys: &'static [(K, Action)],
) -> Binding {
    Binding {
        scope,
        label,
        help,
        hint,
        keys,
    }
}

const MOVE_ROWS: &[(K, Action)] = &[
    (K::Char('j'), A::Down),
    (K::Down, A::Down),
    (K::Char('k'), A::Up),
    (K::Up, A::Up),
];

/// −/+ 1 dB, or previous / next choice. The same keys on every tab; `=` and
/// `[` `]` are silent aliases, so Shift makes the same key bigger.
const STEP_ONE: &[(K, Action)] = &[
    (K::Char('-'), A::Dec),
    (K::Char('['), A::Dec),
    (K::Char('+'), A::Inc),
    (K::Char('='), A::Inc),
    (K::Char(']'), A::Inc),
];

/// −/+ 6 dB. One press never rises more than 6 dB, so it needs no confirm.
const STEP_SIX: &[(K, Action)] = &[(K::Char('{'), A::DecBig), (K::Char('}'), A::IncBig)];

/// Footer hints are taken in table order within a scope, so put the most
/// useful binding first.
pub const KEYMAP: &[Binding] = &[
    // Overview tab
    b(
        Scope::Overview,
        "C",
        "clear clip latches",
        Some("clear clips"),
        &[(K::Char('C'), A::ClearClips)],
    ),
    // I/O tab: a board, so h/l move between a row's controls.
    b(
        Scope::Io,
        "h j k l",
        "move (never changes a value)",
        Some("move"),
        &[
            (K::Char('h'), A::Left),
            (K::Left, A::Left),
            (K::Char('j'), A::Down),
            (K::Down, A::Down),
            (K::Char('k'), A::Up),
            (K::Up, A::Up),
            (K::Char('l'), A::Right),
            (K::Right, A::Right),
        ],
    ),
    b(
        Scope::Io,
        "- +",
        "−/+ 1 dB, or previous / next choice",
        Some("±1 dB"),
        STEP_ONE,
    ),
    b(Scope::Io, "{ }", "−/+ 6 dB", Some("±6 dB"), STEP_SIX),
    b(
        Scope::Io,
        "0",
        "unity (confirm if > +6 dB)",
        Some("unity"),
        &[(K::Char('0'), A::Unity)],
    ),
    b(
        Scope::Io,
        "m",
        "mute this row's output",
        Some("mute"),
        &[(K::Char('m'), A::Mute)],
    ),
    b(
        Scope::Io,
        "Space",
        "toggle (48V: press twice)",
        Some("toggle"),
        &[(K::Char(' '), A::Toggle)],
    ),
    // Enter toggles like Space, except that it never arms 48V. It has no
    // footer hint; the overlay documents it.
    b(
        Scope::Io,
        "Enter",
        "toggle, but never 48V",
        None,
        &[(K::Enter, A::Confirm)],
    ),
    // Device routing tab
    b(Scope::Routing, "j/k", "move", Some("move"), MOVE_ROWS),
    b(
        Scope::Routing,
        "Enter",
        "pick source",
        Some("pick"),
        &[(K::Enter, A::Toggle)],
    ),
    b(
        Scope::Routing,
        "- +",
        "previous / next source",
        Some("source"),
        STEP_ONE,
    ),
    b(
        Scope::Routing,
        "x",
        "route off",
        Some("off"),
        &[(K::Char('x'), A::Off)],
    ),
    // Matrix tab
    b(
        Scope::Matrix,
        "h j k l",
        "move cell",
        Some("move"),
        &[
            (K::Char('h'), A::Left),
            (K::Left, A::Left),
            (K::Char('j'), A::Down),
            (K::Down, A::Down),
            (K::Char('k'), A::Up),
            (K::Up, A::Up),
            (K::Char('l'), A::Right),
            (K::Right, A::Right),
        ],
    ),
    b(Scope::Matrix, "- +", "−/+ 1 dB", Some("±1 dB"), STEP_ONE),
    b(Scope::Matrix, "{ }", "−/+ 6 dB", Some("±6 dB"), STEP_SIX),
    b(
        Scope::Matrix,
        "0",
        "unity (confirm if > +6 dB)",
        Some("unity"),
        &[(K::Char('0'), A::Unity)],
    ),
    b(
        Scope::Matrix,
        "m",
        "mute cell; again restores",
        Some("mute"),
        &[(K::Char('m'), A::Mute)],
    ),
    b(
        Scope::Matrix,
        "PgUp PgDn",
        "page rows",
        None,
        &[(K::PageUp, A::PageUp), (K::PageDown, A::PageDown)],
    ),
    b(
        Scope::Matrix,
        "Home End",
        "first / last mix",
        None,
        &[(K::Home, A::First), (K::End, A::Last)],
    ),
    // PipeWire graph tab
    b(Scope::PipeWire, "j/k", "move", Some("move"), MOVE_ROWS),
    b(
        Scope::PipeWire,
        "x",
        "disconnect link (also Del)",
        Some("disconnect"),
        &[(K::Char('x'), A::Disconnect), (K::Delete, A::Disconnect)],
    ),
    // `f`, for filter. It was `a` in 0.1.0 and 0.1.1; `a` became the agent
    // prompt on every tab (Kenny's ruling, 7 December 2026).
    b(
        Scope::PipeWire,
        "f",
        "all links / Scarlett only",
        Some("all"),
        &[(K::Char('f'), A::ShowAll)],
    ),
    // Route picker (modal)
    b(Scope::Picker, "j/k", "move", Some("move"), MOVE_ROWS),
    b(
        Scope::Picker,
        "Enter",
        "set source",
        Some("set"),
        &[(K::Enter, A::Confirm)],
    ),
    b(
        Scope::Picker,
        "/",
        "filter sources (Esc clears)",
        Some("filter"),
        &[(K::Char('/'), A::Filter)],
    ),
    b(
        Scope::Picker,
        "Esc",
        "cancel",
        Some("cancel"),
        &[(K::Esc, A::Cancel), (K::Char('q'), A::Cancel)],
    ),
    // Help overlay (modal). `A` works here too: the overlay shows the
    // prompt it copies.
    b(
        Scope::Help,
        "? Esc",
        "close help",
        Some("close help"),
        &[
            (K::Char('?'), A::Cancel),
            (K::Esc, A::Cancel),
            (K::Char('q'), A::Cancel),
        ],
    ),
    // In help, `a` closes help and opens the agent pop-up.
    b(
        Scope::Help,
        "a",
        "agent prompt (also A)",
        Some("agent prompt"),
        &[(K::Char('a'), A::CopyPrompt), (K::Char('A'), A::CopyPrompt)],
    ),
    // The agent pop-up (modal). Every other key is swallowed, so a stray
    // Space cannot reach the tab underneath; `a` again closes, never resends.
    b(
        Scope::Agent,
        "Esc",
        "closes (also Enter, q, a)",
        Some("close"),
        &[
            (K::Esc, A::Cancel),
            (K::Enter, A::Cancel),
            (K::Char('q'), A::Cancel),
            (K::Char('a'), A::Cancel),
            (K::Char('A'), A::Cancel),
        ],
    ),
    // Safety: documented here, handled by the armed-action logic.
    b(
        Scope::Safety,
        "Space Space",
        "enable 48V (Space only)",
        None,
        &[],
    ),
    b(Scope::Safety, "0 0", "unity, rise over +6 dB", None, &[]),
    b(Scope::Safety, "Esc", "cancel an armed action", None, &[]),
    b(
        Scope::Safety,
        "C",
        "clear clip latches (any tab)",
        None,
        &[(K::Char('C'), A::ClearClips)],
    ),
    // Everywhere
    b(
        Scope::Global,
        "1–5",
        "jump to tab",
        // The tab bar already shows the numbers.
        None,
        &[
            (K::Char('1'), A::GoTab(0)),
            (K::Char('2'), A::GoTab(1)),
            (K::Char('3'), A::GoTab(2)),
            (K::Char('4'), A::GoTab(3)),
            (K::Char('5'), A::GoTab(4)),
        ],
    ),
    b(
        Scope::Global,
        "Tab S-Tab",
        "next / previous tab",
        None,
        &[(K::Tab, A::NextTab), (K::BackTab, A::PrevTab)],
    ),
    b(
        Scope::Global,
        "r",
        "rescan device",
        None,
        &[(K::Char('r'), A::Rescan)],
    ),
    b(
        Scope::Global,
        "c",
        "switch card (2+ cards)",
        None,
        &[(K::Char('c'), A::SwitchCard)],
    ),
    b(
        Scope::Global,
        "?",
        "this help",
        None,
        &[(K::Char('?'), A::Help)],
    ),
    b(
        Scope::Global,
        "q",
        "quit (also Ctrl-C)",
        Some("quit"),
        &[(K::Char('q'), A::Quit)],
    ),
    // Last, so the overlay prints the prompt right under it. `a` and `A`,
    // for Agent (Kenny's ruling, 7 December 2026: both cases, consistent;
    // the panel takes both too). Its hint is the footer's fixed tail, never
    // dropped for width (`tail_hint`; Kenny, the same day: hard to find
    // inside `?` only). The tail shows the label's first key, `a`.
    b(
        Scope::Global,
        "a A",
        "copy and show the prompt",
        Some("agent prompt"),
        &[(K::Char('a'), A::CopyPrompt), (K::Char('A'), A::CopyPrompt)],
    ),
];

/// The footer's fixed tail, before `? help`: the agent prompt key.
fn is_tail(b: &Binding) -> bool {
    b.scope == Scope::Global && b.keys.iter().any(|(_, a)| *a == Action::CopyPrompt)
}

pub fn bindings(scope: Scope) -> impl Iterator<Item = &'static Binding> {
    KEYMAP.iter().filter(move |b| b.scope == scope)
}

fn find(scope: Scope, code: K) -> Option<Action> {
    bindings(scope)
        .flat_map(|b| b.keys.iter())
        .find(|(k, _)| *k == code)
        .map(|&(_, a)| a)
}

/// The action for `code` in `scope`, falling back to global keys unless the
/// scope is modal.
pub fn lookup(scope: Scope, code: K) -> Option<Action> {
    find(scope, code).or_else(|| match scope {
        Scope::Picker | Scope::Help | Scope::Agent => None,
        _ => find(Scope::Global, code).or_else(|| find(Scope::Safety, code)),
    })
}

/// Footer hints for `scope` in priority order: the scope's own, then global.
/// The caller appends `? help` last.
/// The fixed tail ([`tail_hint`]) is not among them.
pub fn hints(scope: Scope) -> Vec<(&'static str, &'static str)> {
    let own = bindings(scope).filter_map(|b| b.hint.map(|h| (b.label, h)));
    let global: Vec<_> = match scope {
        Scope::Picker | Scope::Help | Scope::Agent => Vec::new(),
        _ => bindings(Scope::Global)
            .filter(|b| !is_tail(b))
            .filter_map(|b| b.hint.map(|h| (b.label, h)))
            .collect(),
    };
    own.chain(global).collect()
}

/// The hint the footer always shows before `? help`, whatever the width:
/// only where its key does what it says. Not in the route picker (`A` is
/// not bound there, and while filtering it types a letter), and not in the
/// help overlay, whose own `A` binding is among its hints, nor in the
/// agent pop-up, where `a` closes it.
pub fn tail_hint(scope: Scope) -> Option<(&'static str, &'static str)> {
    if matches!(scope, Scope::Help | Scope::Agent) {
        return None;
    }
    KEYMAP
        .iter()
        .filter(|b| is_tail(b))
        .find(|b| b.keys.iter().all(|&(k, a)| lookup(scope, k) == Some(a)))
        .and_then(|b| {
            let key = b.label.split(' ').next().unwrap_or(b.label);
            b.hint.map(|h| (key, h))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const SCOPES: [Scope; 10] = [
        Scope::Global,
        Scope::Safety,
        Scope::Overview,
        Scope::Io,
        Scope::Routing,
        Scope::Matrix,
        Scope::PipeWire,
        Scope::Picker,
        Scope::Help,
        Scope::Agent,
    ];

    #[test]
    fn no_key_is_bound_twice_in_one_scope() {
        for scope in SCOPES {
            let mut seen: HashMap<K, &str> = HashMap::new();
            for b in bindings(scope) {
                for (k, _) in b.keys {
                    if let Some(prev) = seen.insert(*k, b.label) {
                        panic!("{scope:?}: {k:?} bound by both {prev:?} and {:?}", b.label);
                    }
                }
            }
        }
    }

    #[test]
    fn every_live_binding_has_keys_and_help() {
        for b in KEYMAP {
            assert!(!b.help.is_empty() && !b.label.is_empty());
            if b.scope != Scope::Safety {
                assert!(!b.keys.is_empty(), "{:?} {} has no keys", b.scope, b.label);
            }
        }
        // A Safety key must not shadow, or be shadowed by, a global key.
        for s in bindings(Scope::Safety).flat_map(|b| b.keys) {
            assert!(
                find(Scope::Global, s.0).is_none(),
                "{:?} clashes with a global key",
                s.0
            );
        }
    }

    #[test]
    fn lookup_falls_back_to_global_except_in_modals() {
        assert_eq!(lookup(Scope::Io, K::Char('q')), Some(Action::Quit));
        assert_eq!(lookup(Scope::Io, K::Char('}')), Some(Action::IncBig));
        assert_eq!(lookup(Scope::Matrix, K::Char('3')), Some(Action::GoTab(2)));
        assert_eq!(lookup(Scope::Overview, K::Char('?')), Some(Action::Help));
        assert_eq!(
            lookup(Scope::Matrix, K::Char('C')),
            Some(Action::ClearClips)
        );
        assert_eq!(lookup(Scope::Help, K::Char('C')), None);
        // Modal scopes: q cancels, digits do nothing.
        assert_eq!(lookup(Scope::Picker, K::Char('q')), Some(Action::Cancel));
        assert_eq!(lookup(Scope::Picker, K::Char('1')), None);
        assert_eq!(lookup(Scope::Help, K::Char('r')), None);
        // The agent prompt keys work everywhere, the help overlay included;
        // the PipeWire toggle is `f`, and only there (it was `a` to 0.1.1).
        for scope in SCOPES
            .into_iter()
            .filter(|s| !matches!(s, Scope::Picker | Scope::Agent))
        {
            for k in ['a', 'A'] {
                assert_eq!(
                    lookup(scope, K::Char(k)),
                    Some(Action::CopyPrompt),
                    "{scope:?} {k}"
                );
            }
            let f = (scope == Scope::PipeWire).then_some(Action::ShowAll);
            assert_eq!(lookup(scope, K::Char('f')), f, "{scope:?}");
        }
        assert_eq!(lookup(Scope::Picker, K::Char('a')), None);
    }

    /// docs/DESIGN.md "One vocabulary": a key means one thing on every tab.
    #[test]
    fn level_keys_are_the_same_on_routing_and_matrix() {
        for scope in [Scope::Routing, Scope::Matrix] {
            for (k, a) in [
                ('-', Action::Dec),
                ('[', Action::Dec),
                ('+', Action::Inc),
                ('=', Action::Inc),
                (']', Action::Inc),
            ] {
                assert_eq!(lookup(scope, K::Char(k)), Some(a), "{scope:?} {k}");
            }
        }
        assert_eq!(lookup(Scope::Matrix, K::Char('{')), Some(Action::DecBig));
        assert_eq!(lookup(Scope::Matrix, K::Char('}')), Some(Action::IncBig));
        // Move keys never change a value.
        assert_eq!(lookup(Scope::Routing, K::Char('h')), None);
        assert_eq!(lookup(Scope::Routing, K::Char('l')), None);
        assert_eq!(lookup(Scope::Matrix, K::Char('l')), Some(Action::Right));
    }

    #[test]
    fn m_is_the_only_mute_and_x_the_only_disconnect() {
        assert_eq!(lookup(Scope::Matrix, K::Char('m')), Some(Action::Mute));
        for k in [K::Char('x'), K::Char(' '), K::Enter] {
            assert_eq!(lookup(Scope::Matrix, k), None, "{k:?} must not mute a cell");
        }
        assert_eq!(lookup(Scope::Routing, K::Char('x')), Some(Action::Off));
        // 0 is unity only; it must never mean "route off".
        assert_eq!(lookup(Scope::Routing, K::Char('0')), None);
        assert_eq!(lookup(Scope::Matrix, K::Char('0')), Some(Action::Unity));
        assert_eq!(
            lookup(Scope::PipeWire, K::Char('x')),
            Some(Action::Disconnect)
        );
        assert_eq!(lookup(Scope::PipeWire, K::Delete), Some(Action::Disconnect));
        assert_eq!(lookup(Scope::PipeWire, K::Char('d')), None);
    }

    #[test]
    fn space_never_opens_or_sets_a_route() {
        assert_eq!(lookup(Scope::Routing, K::Char(' ')), None);
        assert_eq!(lookup(Scope::Routing, K::Enter), Some(Action::Toggle));
        assert_eq!(lookup(Scope::Picker, K::Char(' ')), None);
        assert_eq!(lookup(Scope::Picker, K::Enter), Some(Action::Confirm));
    }

    /// docs/DESIGN.md "One vocabulary": on the I/O board h/l only move.
    #[test]
    fn io_move_keys_never_map_to_a_value_change() {
        for (k, a) in [
            ('h', Action::Left),
            ('l', Action::Right),
            ('j', Action::Down),
            ('k', Action::Up),
        ] {
            assert_eq!(lookup(Scope::Io, K::Char(k)), Some(a));
        }
        assert_eq!(lookup(Scope::Io, K::Char('-')), Some(Action::Dec));
        assert_eq!(lookup(Scope::Io, K::Char('+')), Some(Action::Inc));
        assert_eq!(lookup(Scope::Io, K::Char('{')), Some(Action::DecBig));
        // H/L are gone; Enter is not the 48V key.
        assert_eq!(lookup(Scope::Io, K::Char('H')), None);
        assert_eq!(lookup(Scope::Io, K::Char('L')), None);
        assert_eq!(lookup(Scope::Io, K::Char(' ')), Some(Action::Toggle));
        assert_eq!(lookup(Scope::Io, K::Enter), Some(Action::Confirm));
    }

    /// Every key that writes, picks a source or clears clips is an action;
    /// moving, switching tabs, filtering and leaving are navigation.
    #[test]
    fn navigation_never_includes_a_write() {
        for (scope, k) in [
            (Scope::Io, K::Char('+')),
            (Scope::Io, K::Char('}')),
            (Scope::Io, K::Char('m')),
            (Scope::Io, K::Char(' ')),
            (Scope::Io, K::Enter),
            (Scope::Routing, K::Enter),
            (Scope::Routing, K::Char('x')),
            (Scope::Matrix, K::Char('0')),
            (Scope::PipeWire, K::Char('x')),
            (Scope::Picker, K::Enter),
            (Scope::Overview, K::Char('C')),
        ] {
            let a = lookup(scope, k).unwrap();
            assert!(!a.is_navigation(), "{scope:?} {k:?} {a:?}");
        }
        for (scope, k) in [
            (Scope::Matrix, K::Char('h')),
            (Scope::Routing, K::Char('j')),
            (Scope::Matrix, K::PageDown),
            (Scope::Matrix, K::Home),
            (Scope::PipeWire, K::Char('f')),
            (Scope::Picker, K::Char('/')),
            (Scope::Io, K::Char('3')),
            (Scope::Io, K::Char('q')),
            (Scope::Io, K::Char('?')),
        ] {
            let a = lookup(scope, k).unwrap();
            assert!(a.is_navigation(), "{scope:?} {k:?} {a:?}");
        }
    }

    #[test]
    fn the_agent_prompt_is_the_tail_only_where_a_works() {
        for scope in [
            Scope::Overview,
            Scope::Io,
            Scope::Routing,
            Scope::Matrix,
            Scope::PipeWire,
        ] {
            assert_eq!(tail_hint(scope), Some(("a", "agent prompt")), "{scope:?}");
            assert!(
                !hints(scope).iter().any(|(_, w)| w.contains("agent")),
                "{scope:?}"
            );
        }
        assert_eq!(lookup(Scope::Picker, K::Char('A')), None);
        assert_eq!(tail_hint(Scope::Picker), None);
        assert_eq!(tail_hint(Scope::Help), None);
        assert!(hints(Scope::Help).contains(&("a", "agent prompt")));
        // In the pop-up `a` closes it; nothing else is bound there.
        assert_eq!(tail_hint(Scope::Agent), None);
        for k in [K::Esc, K::Enter, K::Char('q'), K::Char('a'), K::Char('A')] {
            assert_eq!(lookup(Scope::Agent, k), Some(Action::Cancel), "{k:?}");
        }
        for k in [K::Char(' '), K::Char('1'), K::Char('m'), K::Char('?')] {
            assert_eq!(lookup(Scope::Agent, k), None, "{k:?}");
        }
    }

    #[test]
    fn hints_lead_with_the_scope_then_global() {
        let h = hints(Scope::Matrix);
        assert_eq!(h.first(), Some(&("h j k l", "move")));
        assert!(h.contains(&("q", "quit")));
        let picker = hints(Scope::Picker);
        assert!(!picker.iter().any(|(_, w)| *w == "quit"));
    }
}
