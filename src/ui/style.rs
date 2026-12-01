//! Shared drawing: the styles every tab uses, the colour-free and ASCII
//! modes, and small text helpers.

use ratatui::style::{Color, Modifier, Style};

/// How the TUI draws (docs/DESIGN.md "Colour-free modes").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderOpts {
    /// Drop every colour; keep bold, dim, reversed, glyphs and words.
    pub no_color: bool,
    /// Replace Unicode glyphs and box drawing with ASCII.
    pub ascii: bool,
}

impl RenderOpts {
    /// Colour is off for `--no-color`, a non-empty `NO_COLOR` (no-color.org) or `TERM=dumb`.
    pub fn from_env(
        no_color_flag: bool,
        ascii: bool,
        no_color_env: Option<&str>,
        term: Option<&str>,
    ) -> Self {
        let no_color =
            no_color_flag || no_color_env.is_some_and(|v| !v.is_empty()) || term == Some("dumb");
        Self { no_color, ascii }
    }
}

/// ASCII stand-in for one drawn glyph; `None` keeps the symbol.
fn ascii_for(sym: &str) -> Option<char> {
    let mut chars = sym.chars();
    let c = chars.next()?;
    if chars.next().is_none() && c.is_ascii() {
        return None;
    }
    Some(match c {
        '█' => '#',
        '░' => '-',
        '│' | '┃' | '║' | '▏' => '|',
        '─' | '━' | '═' => '-',
        '┌' | '┐' | '└' | '┘' | '├' | '┤' | '┬' | '┴' | '┼' | '╭' | '╮' | '╯' | '╰' => {
            '+'
        }
        '●' => '*',
        '○' => 'o',
        '■' => 'x',
        '□' => '.',
        '▲' => '!',
        '✕' | '×' => 'x',
        '⊘' => '/',
        '·' | '…' => '.',
        '⟲' | '∞' => '~',
        '◂' | '←' => '<',
        '▸' | '→' => '>',
        '↓' => 'v',
        '↑' => '^',
        '−' | '–' | '—' => '-',
        '±' => '+',
        _ => '?',
    })
}

/// Apply colour-free and ASCII modes to a finished frame.
pub(super) fn apply_render_opts(buf: &mut ratatui::buffer::Buffer, opts: RenderOpts) {
    if !opts.no_color && !opts.ascii {
        return;
    }
    for cell in buf.content.iter_mut() {
        if opts.no_color {
            cell.fg = Color::Reset;
            cell.bg = Color::Reset;
        }
        if opts.ascii
            && let Some(c) = ascii_for(cell.symbol())
        {
            cell.set_char(c);
        }
    }
}

/// Secondary text: default foreground, dimmed. Never DarkGray, which Omarchy
/// maps to the theme's `muted` at 1.9:1 contrast (docs/DESIGN.md rule 1).
pub(super) fn secondary() -> Style {
    Style::default().add_modifier(Modifier::DIM)
}

/// Decoration only: borders, the empty meter track and `·` (docs/DESIGN.md rule 2).
/// Never use this for words a user must read.
pub(super) fn decoration() -> Style {
    Style::default().fg(Color::DarkGray)
}

/// Alert badge: reversed colour so the word survives light themes (docs/DESIGN.md rule 3).
pub(super) fn badge(color: Color) -> Style {
    Style::default()
        .fg(color)
        .add_modifier(Modifier::REVERSED | Modifier::BOLD)
}

/// Block titles are readable text: default foreground, so they do not inherit
/// the DarkGray border colour.
pub(super) fn title_style() -> Style {
    Style::default().fg(Color::Reset)
}

pub(super) fn window_start(cursor: usize, total: usize, visible: usize) -> usize {
    if total == 0 || visible == 0 {
        return 0;
    }
    let clamped = cursor.min(total - 1);
    let start = if clamped >= visible {
        clamped + 1 - visible
    } else {
        0
    };
    start.min(total.saturating_sub(1))
}

pub(super) fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_color_comes_from_flag_env_or_dumb_terminal() {
        assert!(!RenderOpts::from_env(false, false, None, Some("xterm-256color")).no_color);
        assert!(RenderOpts::from_env(true, false, None, None).no_color);
        assert!(RenderOpts::from_env(false, false, Some("1"), None).no_color);
        assert!(
            !RenderOpts::from_env(false, false, Some(""), None).no_color,
            "empty NO_COLOR is unset"
        );
        assert!(RenderOpts::from_env(false, false, None, Some("dumb")).no_color);
        assert!(RenderOpts::from_env(false, true, None, None).ascii);
    }

    #[test]
    fn window_start_never_exceeds_bounds_after_shrink() {
        assert_eq!(window_start(25, 4, 10), 0);
        assert_eq!(window_start(25, 0, 10), 0);
        assert_eq!(window_start(12, 20, 5), 8);
        assert_eq!(window_start(19, 20, 5), 15);
    }
}
