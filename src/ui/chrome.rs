//! What frames every tab: the header, the tab bar, the footer, the `?`
//! overlay and the too-small message.

use super::matrix::{matrix_cell, mix_output};
use super::style::{badge, decoration, secondary, title_style, truncate};
use super::{App, Tab};
use crate::brief::AGENT_PROMPT;
use crate::keys::{self, Scope};
use crate::log;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Tabs},
};
use std::time::Duration;

impl App {
    pub(super) fn render_header(&self, f: &mut Frame, area: Rect) {
        let line = if let Some(ref m) = self.model {
            let rate_str = m
                .stream
                .active_rate
                .map(|r| format!("{:.1} kHz", r as f64 / 1000.0))
                .unwrap_or_else(|| "Idle".into());
            // Locked is green ●; unlocked or mixer unavailable is caution ▲ (docs/DESIGN.md).
            let (sync_glyph, sync_color) = if m.has_mixer_controls() && m.is_locked() {
                ("●", Color::Green)
            } else {
                ("▲", Color::Yellow)
            };
            let sync_label = if !m.has_mixer_controls() && m.sync_status == "Unknown" {
                "Mixer unavailable".to_string()
            } else {
                m.sync_status.clone()
            };
            let fw = m
                .firmware
                .as_ref()
                .map(|v| format!("FW {v}"))
                .unwrap_or_else(|| "FW ?".into());
            let pw_count = self.pw_links.iter().filter(|l| l.is_scarlett).count();

            // Priority order, left to right: sync · rate · 48V · model · USB/FW.
            // Segments that do not fit are dropped from the right; USB and FW
            // only show at 120+ columns (they are in the ? overlay's About block).
            let mut segs: Vec<Vec<Span<'static>>> = vec![
                vec![Span::styled(
                    format!(" {sync_glyph} {sync_label}"),
                    Style::default().fg(sync_color).add_modifier(Modifier::BOLD),
                )],
                vec![Span::styled(
                    format!("  {rate_str}"),
                    Style::default().add_modifier(Modifier::BOLD),
                )],
            ];
            if m.phantom_live() {
                segs.push(vec![
                    Span::raw("  "),
                    Span::styled(" 48V ", badge(Color::Red)),
                ]);
            }
            if self.clips.any() {
                segs.push(vec![
                    Span::raw("  "),
                    Span::styled(" CLIP ", badge(Color::Red)),
                ]);
            }
            segs.push(vec![
                Span::raw("  "),
                Span::styled(
                    m.card.name.clone(),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!(" · {}", m.card.generation), secondary()),
            ]);
            if area.width >= 120 {
                segs.push(vec![Span::styled(
                    format!("  USB {}  {fw}", m.card.usb_id),
                    secondary(),
                )]);
            }
            // "n/a" is PipeWire not answering; "0" is an answer (docs/DESIGN.md).
            let pw = if self.pw_error.is_some() {
                Span::styled("PW n/a ", secondary())
            } else if pw_count > 0 {
                Span::styled(
                    format!("PW {pw_count} "),
                    Style::default().fg(Color::Magenta),
                )
            } else {
                Span::styled("PW 0 ", secondary())
            };
            fit_header(segs, pw, area.width as usize)
        } else if let Some(u) = &self.unopened {
            Line::from(Span::styled(
                format!(
                    " ✕ {} found, controls cannot be opened · r rescan",
                    u.card.name
                ),
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            ))
        } else if let Some(req) = self.card_override {
            Line::from(Span::styled(
                format!(" ✕ Focusrite card {req} not connected · r rescan"),
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            ))
        } else {
            Line::from(Span::styled(
                " ✕ No Focusrite Scarlett connected · r rescan",
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            ))
        };

        f.render_widget(Paragraph::new(line), area);
    }

    pub(super) fn render_tabs(&self, f: &mut Frame, area: Rect) {
        let titles: Vec<Line> = Tab::ALL.iter().map(|t| Line::from(t.title())).collect();
        let tabs = Tabs::new(titles)
            .select(self.tab as usize)
            .style(secondary())
            .highlight_style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            )
            .divider(" │ ");
        f.render_widget(tabs, area);
    }

    pub(super) fn render_footer(&self, f: &mut Frame, area: Rect) {
        if let Some(ref a) = self.armed {
            let left = a.action.window().saturating_sub(a.at.elapsed());
            let prompt = Line::from(vec![
                Span::styled(" ARMED ", badge(Color::Yellow)),
                Span::raw(format!(" {} ", a.action.prompt())),
                Span::styled(format!("{:.1} s", left.as_secs_f32()), secondary()),
            ]);
            let hint = Line::from(Span::styled(a.action.confirm_hint(), secondary()));
            f.render_widget(Paragraph::new(vec![prompt, hint]), area);
            return;
        }
        let width = area.width as usize;
        let status =
            if !self.status_msg.is_empty() && self.status_at.elapsed() < Duration::from_secs(5) {
                self.status_msg.as_str()
            } else {
                ""
            };
        let scope = if self.agent_popup.is_some() {
            Scope::Agent
        } else if self.show_help {
            Scope::Help
        } else if self.route_picker.is_some() {
            Scope::Picker
        } else {
            self.tab.scope()
        };
        let rows = vec![
            status_line(status, &self.selection_context(), width),
            hint_line(
                &keys::hints(scope),
                keys::tail_hint(scope),
                !matches!(scope, Scope::Help | Scope::Agent),
                width,
            ),
        ];
        f.render_widget(Paragraph::new(rows), area);
    }

    /// What the cursor is on, for the right of footer row 1.
    fn selection_context(&self) -> String {
        let Some(ref m) = self.model else {
            return String::new();
        };
        match self.tab {
            Tab::Overview => String::new(),
            Tab::IoDevice => self
                .io_rows()
                .get(self.io_cursor)
                .map(|row| {
                    let cell = row.cells.get(self.io_col.min(row.cells.len() - 1));
                    let name = cell.map_or("", |c| c.name);
                    let read_only = cell
                        .and_then(|c| m.controls.get(&c.numid))
                        .is_some_and(|c| !c.is_editable());
                    let mut s = row.label.clone();
                    if !name.is_empty() {
                        s.push_str(&format!(" · {name}"));
                    }
                    if read_only {
                        s.push_str(" · ⊘ read-only");
                    }
                    s
                })
                .unwrap_or_default(),
            Tab::Routing => m
                .routes
                .get(self.route_cursor)
                .map(|r| format!("{} ← {}", r.label, r.current))
                .unwrap_or_default(),
            Tab::Matrix => {
                match (
                    m.matrix.mixes.get(self.matrix_col),
                    m.matrix.inputs.get(self.matrix_row),
                ) {
                    (Some(&mix), Some(&input)) => {
                        let feeds = mix_output(m, mix)
                            .map(|o| format!(" (feeds {o})"))
                            .unwrap_or_default();
                        let level = m
                            .matrix
                            .cells
                            .get(&(mix, input))
                            .and_then(|id| m.controls.get(id))
                            .map(|c| match matrix_cell(Some(c)).0.trim() {
                                "·" => "  −∞".to_string(),
                                t => format!("  {t} dB"),
                            })
                            .unwrap_or_default();
                        format!(
                            "In {input:02} {} → Mix {mix}{feeds}{level}",
                            m.mixer_input_source(input)
                        )
                    }
                    _ => String::new(),
                }
            }
            Tab::PipeWire => self
                .visible_pw_links()
                .get(self.pw_cursor)
                .map(|l| format!("link #{}", l.id))
                .unwrap_or_default(),
        }
    }

    pub(super) fn render_help(&self, f: &mut Frame, area: Rect) {
        let scope = self.tab.scope();
        let entry = |b: &keys::Binding| {
            Line::from(vec![
                Span::styled(
                    format!(" {:<12}", b.label),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::raw(b.help),
            ])
        };
        let heading = |t: &str| {
            Line::from(Span::styled(
                format!(" {t}"),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ))
        };

        let mut left = vec![heading("This tab")];
        let own: Vec<Line> = keys::bindings(scope).map(entry).collect();
        if own.is_empty() {
            left.push(Line::from(Span::styled(
                " No keys of its own; see Everywhere",
                secondary(),
            )));
        } else {
            left.extend(own);
        }
        if scope == Scope::Matrix {
            left.push(Line::from(""));
            left.push(heading("Cells"));
            left.push(Line::from(vec![
                Span::styled(" ·", decoration()),
                Span::raw(" −∞ (off)   "),
                Span::styled("0.0", Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(" unity   "),
                Span::styled(
                    "+3.0",
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(" boost"),
            ]));
            left.push(Line::from(" —  mix not routed to an output"));
        }
        left.push(Line::from(""));
        left.push(heading("Safety"));
        left.extend(keys::bindings(Scope::Safety).map(entry));

        let mut right = vec![heading("Everywhere")];
        right.extend(keys::bindings(Scope::Global).map(entry));
        right.push(Line::from(""));
        right.push(heading("About"));
        let about = |k: &str, v: String| {
            Line::from(vec![
                Span::styled(format!(" {k:<7}"), secondary()),
                Span::raw(v),
            ])
        };
        if let Some(ref m) = self.model {
            right.push(about(
                "Model",
                format!("{} {}", m.card.name, m.card.generation),
            ));
            right.push(about("USB", m.card.usb_id.clone()));
            right.push(about(
                "FW",
                m.firmware.clone().unwrap_or_else(|| "?".into()),
            ));
            right.push(about(
                "Card",
                format!("hw:{} · {} found", m.card.index, self.cards.len().max(1)),
            ));
        } else {
            right.push(Line::from(Span::styled(" No device", secondary())));
        }
        // Home-relative or XDG form, never an absolute /home/<user> path.
        right.push(about("Log", log::location_hint()));
        right.push(about("Agent", "scarlett-tui --agent-brief".into()));

        let body_h = left.len().max(right.len()) as u16;
        let w = 86.min(area.width.saturating_sub(2));
        let h = (body_h + 4).min(area.height.saturating_sub(2));
        let rect = Rect::new(
            area.x + area.width.saturating_sub(w) / 2,
            area.y + area.height.saturating_sub(h) / 2,
            w,
            h,
        );
        f.render_widget(Clear, rect);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan))
            .title_style(title_style().add_modifier(Modifier::BOLD))
            .title(format!(" Keys · {} ", self.tab.title()));
        let inner = block.inner(rect);
        f.render_widget(block, rect);
        let parts = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(1), Constraint::Length(1)])
            .split(inner);
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(parts[0]);
        f.render_widget(Paragraph::new(left), cols[0]);
        f.render_widget(Paragraph::new(right), cols[1]);
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                " Generated from the keymap the app uses, so this list cannot drift.",
                secondary(),
            ))),
            parts[1],
        );
    }

    /// The pop-up `a` opens: what an agent does here, the prompt it just
    /// sent, whether it was sent, and how to close it (docs/DESIGN.md
    /// "Agent prompt"). `sent` is false when stdout is not a terminal.
    pub(super) fn render_agent_popup(&self, f: &mut Frame, area: Rect, sent: bool) {
        let w = 66.min(area.width.saturating_sub(4));
        let text_w = w.saturating_sub(4) as usize;
        let para = |text: &str, style: Style, indent: &str| -> Vec<Line<'static>> {
            wrap_words(text, text_w.saturating_sub(indent.len()))
                .into_iter()
                .map(|l| Line::from(Span::styled(format!(" {indent}{l}"), style)))
                .collect()
        };
        let mut lines = Vec::new();
        lines.extend(para(AGENT_INTRO, Style::default(), ""));
        lines.push(Line::from(""));
        lines.extend(para(AGENT_HOW, Style::default(), ""));
        lines.push(Line::from(""));
        lines.extend(para(
            AGENT_PROMPT,
            Style::default().add_modifier(Modifier::BOLD),
            "  ",
        ));
        lines.push(Line::from(""));
        let (said, then) = if sent {
            (AGENT_SENT, AGENT_SENT_THEN)
        } else {
            (AGENT_NOT_SENT, AGENT_NOT_SENT_THEN)
        };
        lines.extend(para(said, Style::default(), ""));
        lines.extend(para(then, secondary(), ""));
        lines.push(Line::from(""));
        if let Some(b) = keys::bindings(Scope::Agent).next() {
            lines.push(Line::from(vec![
                Span::styled(
                    format!(" {}", b.label),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!(" {}", b.help), secondary()),
            ]));
        }

        let h = (lines.len() as u16 + 2).min(area.height.saturating_sub(2));
        let rect = Rect::new(
            area.x + area.width.saturating_sub(w) / 2,
            area.y + area.height.saturating_sub(h) / 2,
            w,
            h,
        );
        f.render_widget(Clear, rect);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan))
            .title_style(title_style().add_modifier(Modifier::BOLD))
            .title(" Ask an agent ");
        let inner = block.inner(rect);
        f.render_widget(block, rect);
        let inner = Rect::new(
            inner.x + 1,
            inner.y,
            inner.width.saturating_sub(1),
            inner.height,
        );
        f.render_widget(Paragraph::new(lines), inner);
    }
}

/// The pop-up's words. Plain, no agent named, and nothing promised about
/// how an agent behaves: its own permission settings are the brake.
pub(super) const AGENT_INTRO: &str = "A coding agent can help set up or debug this interface. It works \
     through scarlett-tui's own commands (--agent-brief, --json, --meters, --report), \
     not through this screen.";
pub(super) const AGENT_HOW: &str =
    "Start an agent yourself, in a mode that asks before it acts, and paste this prompt:";
pub(super) const AGENT_SENT: &str = "Sent to the terminal's clipboard.";
pub(super) const AGENT_SENT_THEN: &str = "If paste gives nothing, select the prompt above.";
pub(super) const AGENT_NOT_SENT: &str = "Not sent: there is no terminal to send it to.";
pub(super) const AGENT_NOT_SENT_THEN: &str = "Select the prompt above to copy it by hand.";

/// `text` broken at spaces into lines of at most `width` characters.
fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Footer row 1: transient status on the left, selection context on the right.
fn status_line(status: &str, context: &str, width: usize) -> Line<'static> {
    let ctx = truncate(context, width / 2);
    let room = width.saturating_sub(ctx.chars().count() + 2);
    let left = truncate(status, room.saturating_sub(1));
    let pad = width.saturating_sub(left.chars().count() + 1 + ctx.chars().count() + 1);
    Line::from(vec![
        Span::raw(format!(" {left}")),
        Span::raw(" ".repeat(pad)),
        Span::styled(format!("{ctx} "), secondary()),
    ])
}

/// Footer row 2: as many hints as fit, highest value first, then the fixed
/// `tail` (the agent prompt key) and `? help`, which are never dropped.
fn hint_line(
    hints: &[(&str, &str)],
    tail: Option<(&str, &str)>,
    with_help: bool,
    width: usize,
) -> Line<'static> {
    let hint_len =
        |(key, word): &(&str, &str)| 1 + key.chars().count() + 1 + word.chars().count() + 1;
    let help_len = if with_help { " ? help".len() } else { 0 };
    let fixed = help_len + tail.as_ref().map_or(0, hint_len);
    let mut spans = Vec::new();
    let mut used = 0;
    let push = |spans: &mut Vec<Span<'static>>, key: &str, word: &str| {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            key.to_string(),
            Style::default().add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(format!(" {word} "), secondary()));
    };
    for hint in hints {
        let len = hint_len(hint);
        if used + len + fixed > width {
            break;
        }
        push(&mut spans, hint.0, hint.1);
        used += len;
    }
    if let Some((key, word)) = tail {
        push(&mut spans, key, word);
    }
    if with_help {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            "?",
            Style::default().add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(" help", secondary()));
    }
    Line::from(spans)
}

/// Smallest terminal the layout supports (Kenny's ruling: design for 95×30,
/// show a message under 80×24).
pub(super) const MIN_WIDTH: u16 = 80;
pub(super) const MIN_HEIGHT: u16 = 24;

pub(super) fn render_too_small(f: &mut Frame, area: Rect) {
    let lines = vec![
        Line::from(Span::styled(
            "Terminal too small",
            Style::default().add_modifier(Modifier::BOLD),
        )),
        Line::from(format!(
            "{}×{} now; scarlett-tui needs at least {MIN_WIDTH}×{MIN_HEIGHT}.",
            area.width, area.height
        )),
        Line::from(Span::styled(
            "Enlarge the window, or press q to quit.",
            secondary(),
        )),
    ];
    let h = (lines.len() as u16).min(area.height);
    let y = area.y + area.height.saturating_sub(h) / 2;
    let rect = Rect::new(area.x, y, area.width, h);
    f.render_widget(
        Paragraph::new(lines).alignment(ratatui::layout::Alignment::Center),
        rect,
    );
}

/// Join header segments in priority order, dropping whatever does not fit,
/// and right-align `right` (the PipeWire link count) when there is room.
fn fit_header(segs: Vec<Vec<Span<'static>>>, right: Span<'static>, width: usize) -> Line<'static> {
    let span_w = |s: &Span| s.content.chars().count();
    let right_w = span_w(&right);
    let mut out: Vec<Span<'static>> = Vec::new();
    let mut used = 0;
    for seg in segs {
        let w: usize = seg.iter().map(span_w).sum();
        if used + w > width {
            break;
        }
        used += w;
        out.extend(seg);
    }
    if used + 2 + right_w <= width {
        out.push(Span::raw(" ".repeat(width - used - right_w)));
        out.push(right);
    }
    Line::from(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixtures::model_4i4;
    use crate::ui::tests::{press, render_to_buffer, row_text, screen_text};
    use crossterm::event::KeyCode;

    #[test]
    fn footer_hints_are_dim_default_foreground() {
        let app = App::for_test(Some(model_4i4()));
        let buf = render_to_buffer(&app, 95, 30);
        let y = 29;
        let row: String = (0..95).map(|x| buf[(x, y)].symbol().to_string()).collect();
        let byte = row
            .find("q quit")
            .unwrap_or_else(|| panic!("footer row was {row:?}"));
        let x = row[..byte].chars().count() as u16;
        // The key is bold default foreground; its word is dimmed default foreground.
        let key = &buf[(x, y)];
        assert_eq!(key.fg, Color::Reset);
        assert!(key.modifier.contains(Modifier::BOLD));
        let word = &buf[(x + 2, y)];
        assert_eq!(word.fg, Color::Reset);
        assert!(word.modifier.contains(Modifier::DIM));
    }

    #[test]
    fn header_shows_48v_badge_only_while_live() {
        let mut app = App::for_test(Some(model_4i4()));
        let buf = render_to_buffer(&app, 95, 30);
        assert!(!row_text(&buf, 0).contains("48V"));

        app.model
            .as_mut()
            .unwrap()
            .controls
            .get_mut(&20)
            .unwrap()
            .values = vec![1];
        let buf = render_to_buffer(&app, 95, 30);
        let row = row_text(&buf, 0);
        let x = row[..row.find("48V").expect("header badge")]
            .chars()
            .count() as u16;
        let cell = &buf[(x, 0)];
        assert_eq!(cell.fg, Color::Red);
        assert!(cell.modifier.contains(Modifier::REVERSED));
    }

    #[test]
    fn footer_ends_with_help_at_every_width() {
        let mut app = App::for_test(Some(model_4i4()));
        for tab in Tab::ALL {
            app.tab = tab;
            for w in [80, 95, 160] {
                let buf = render_to_buffer(&app, w, 30);
                let hints = row_text(&buf, 29);
                assert!(
                    hints.trim_end().ends_with("? help"),
                    "{w} cols, {}: {hints:?}",
                    tab.title()
                );
            }
        }
        // At 95 columns the matrix footer leads with its own keys.
        app.tab = Tab::Matrix;
        let hints = row_text(&render_to_buffer(&app, 95, 30), 29);
        assert!(hints.starts_with(" h j k l move"), "{hints:?}");
    }

    /// Kenny, 7 December 2026: `A` was hard to find inside `?` only. Its
    /// hint is the footer's fixed tail on every tab at every width, with or
    /// without a card; not in the picker, where `A` does nothing.
    #[test]
    fn agent_prompt_hint_sits_before_help_on_every_tab_and_width() {
        for model in [Some(model_4i4()), None] {
            let mut app = App::for_test(model);
            for tab in Tab::ALL {
                app.tab = tab;
                for w in [80, 95, 160] {
                    let hints = row_text(&render_to_buffer(&app, w, 30), 29);
                    assert!(
                        hints.trim_end().ends_with("  a agent prompt  ? help"),
                        "{w} cols, {}: {hints:?}",
                        tab.title()
                    );
                    assert_eq!(hints.matches("agent prompt").count(), 1);
                }
            }
        }
        // The key is bold like every other hint key; its word is dim.
        let app = App::for_test(Some(model_4i4()));
        let buf = render_to_buffer(&app, 95, 30);
        let row = row_text(&buf, 29);
        let x = row[..row.find("a agent prompt").unwrap()].chars().count() as u16;
        assert!(buf[(x, 29)].modifier.contains(Modifier::BOLD));
        assert!(buf[(x + 2, 29)].modifier.contains(Modifier::DIM));
        assert_eq!(buf[(x + 2, 29)].fg, Color::Reset);
        // The picker's footer does not offer it: `A` is not bound there.
        let mut app = App::for_test(Some(model_4i4()));
        app.tab = Tab::Routing;
        press(&mut app, KeyCode::Enter);
        assert!(app.route_picker.is_some());
        let hints = row_text(&render_to_buffer(&app, 95, 30), 29);
        assert!(!hints.contains("agent"), "{hints:?}");
        press(&mut app, KeyCode::Char('A'));
        assert!(
            app.take_clipboard().is_none(),
            "A does nothing in the picker"
        );
    }

    #[test]
    fn footer_row_one_shows_selection_context() {
        let mut app = App::for_test(Some(model_4i4()));
        app.tab = Tab::Matrix;
        let row = row_text(&render_to_buffer(&app, 95, 30), 28);
        assert!(
            row.trim_end().ends_with("In 01 PCM 1 → Mix A  −∞"),
            "{row:?}"
        );
    }

    #[test]
    fn help_overlay_lists_tab_keys_from_the_keymap() {
        let mut app = App::for_test(Some(model_4i4()));
        app.tab = Tab::Matrix;
        press(&mut app, KeyCode::Char('?'));
        assert!(app.show_help);
        let buf = render_to_buffer(&app, 95, 30);
        let screen: String = (0..30)
            .map(|y| row_text(&buf, y))
            .collect::<Vec<_>>()
            .join("\n");
        for b in keys::bindings(Scope::Matrix).chain(keys::bindings(Scope::Global)) {
            assert!(screen.contains(b.help), "overlay is missing {:?}", b.help);
        }
        assert!(screen.contains("1235:8212"), "About block shows the USB id");
        assert!(
            screen.contains("scarlett-tui --agent-brief"),
            "About block names the agent brief"
        );
        // Keys other than ?/Esc/q do nothing while help is open.
        press(&mut app, KeyCode::Char('2'));
        assert_eq!(app.tab, Tab::Matrix);
        press(&mut app, KeyCode::Esc);
        assert!(!app.show_help);
    }

    /// docs/DESIGN.md "Layout: Chrome": the body gets 26 of 30 rows.
    #[test]
    fn chrome_is_one_header_line_and_one_tab_line() {
        let app = App::for_test(Some(model_4i4()));
        let buf = render_to_buffer(&app, 95, 30);
        assert!(row_text(&buf, 0).contains("● Locked"), "header on row 0");
        assert!(!row_text(&buf, 0).contains("scarlett-tui"), "no header box");
        assert!(row_text(&buf, 1).contains("1 Overview"), "tabs on row 1");
        assert!(row_text(&buf, 2).starts_with('┌'), "body starts on row 2");
        assert!(row_text(&buf, 27).starts_with('└'), "body ends on row 27");
    }

    #[test]
    fn footer_keeps_tab_keys_and_drops_global_noise() {
        let mut app = App::for_test(Some(model_4i4()));
        app.tab = Tab::Matrix;
        let hints = row_text(&render_to_buffer(&app, 95, 30), 29);
        assert!(
            hints.contains("unity") && hints.contains("quit"),
            "{hints:?}"
        );
        assert!(
            !hints.contains("tabs") && !hints.contains("rescan"),
            "{hints:?}"
        );
        assert!(hints.trim_end().ends_with("? help"), "{hints:?}");
    }

    /// The `?` overlay names the agent key on one line and the brief's
    /// command in About; the prompt itself lives in the pop-up now. It fits
    /// on every tab at 80×24 and 95×30, with a card and without.
    #[test]
    fn help_overlay_names_the_agent_key_and_the_brief_and_fits() {
        for model in [Some(model_4i4()), None] {
            let mut app = App::for_test(model);
            app.show_help = true;
            for tab in Tab::ALL {
                app.tab = tab;
                for (w, h) in [(80u16, 24u16), (95, 30)] {
                    let screen = screen_text(&render_to_buffer(&app, w, h));
                    let ctx = format!("{} {w}x{h}\n{screen}", tab.title());
                    assert!(screen.contains("a A"), "{ctx}");
                    assert!(screen.contains("copy and show the prompt"), "{ctx}");
                    assert!(
                        screen.contains("Agent  scarlett-tui --agent-brief"),
                        "{ctx}"
                    );
                    assert!(screen.contains(" Log "), "{ctx}");
                    assert!(screen.contains("so this list cannot drift"), "{ctx}");
                    assert!(!screen.contains("follow it"), "no prompt in ?: {ctx}");
                }
            }
        }
    }

    /// The pop-up shows what an agent does here, the whole prompt, whether
    /// it was sent and how to close it, inside the screen, on every tab at
    /// 80×24 and 95×30, with a card and without, sent or not.
    #[test]
    fn agent_popup_shows_everything_and_fits() {
        for model in [Some(model_4i4()), None] {
            let mut app = App::for_test(model);
            for tab in Tab::ALL {
                app.tab = tab;
                for sent in [true, false] {
                    app.agent_popup = Some(sent);
                    for (w, h) in [(80u16, 24u16), (95, 30)] {
                        let buf = render_to_buffer(&app, w, h);
                        let rows: Vec<String> = (0..h).map(|y| row_text(&buf, y)).collect();
                        let screen = rows.join("\n");
                        let ctx = format!("{} {w}x{h} sent={sent}\n{screen}", tab.title());
                        let at = |needle: &str| {
                            rows.iter()
                                .position(|r| r.contains(needle))
                                .unwrap_or_else(|| panic!("no {needle:?}: {ctx}"))
                        };
                        let text_w = (66.min(w - 4) - 4) as usize;
                        let top = at(" Ask an agent ");
                        let mut last = top;
                        let (said, then) = if sent {
                            (AGENT_SENT, AGENT_SENT_THEN)
                        } else {
                            (AGENT_NOT_SENT, AGENT_NOT_SENT_THEN)
                        };
                        for (text, width) in [
                            (AGENT_INTRO, text_w),
                            (AGENT_HOW, text_w),
                            (AGENT_PROMPT, text_w - 2),
                            (said, text_w),
                            (then, text_w),
                        ] {
                            let lines = wrap_words(text, width);
                            assert_eq!(lines.join(" "), text);
                            for line in &lines {
                                // In order: each line below the one before.
                                last += 1 + rows[last + 1..]
                                    .iter()
                                    .position(|r| r.contains(line.as_str()))
                                    .unwrap_or_else(|| panic!("no {line:?} in order: {ctx}"));
                            }
                        }
                        let close = at(" Esc closes (also Enter, q, a)");
                        assert!(close > last);
                        let bottom = rows[close + 1].trim();
                        assert!(bottom.contains('└') && bottom.contains('┘'), "{ctx}");
                        assert!(close + 1 < h as usize - 2, "above the footer: {ctx}");
                        // The footer offers only the pop-up's own key.
                        let hints = rows[h as usize - 1].trim_end().to_string();
                        assert_eq!(hints, " Esc close", "{ctx}");
                    }
                }
            }
        }
    }

    /// The prompt is bold, the rest is not coloured, and DarkGray draws no
    /// text; under `--ascii` every cell is ASCII.
    #[test]
    fn agent_popup_styles_and_ascii() {
        let mut app = App::for_test(Some(model_4i4()));
        app.agent_popup = Some(true);
        let buf = render_to_buffer(&app, 95, 30);
        let rows: Vec<String> = (0..30).map(|y| row_text(&buf, y)).collect();
        let y = rows
            .iter()
            .position(|r| r.contains("Run `scarlett"))
            .unwrap();
        let x = rows[y][..rows[y].find("Run `").unwrap()].chars().count() as u16;
        assert!(buf[(x, y as u16)].modifier.contains(Modifier::BOLD));
        assert_eq!(buf[(x, y as u16)].fg, Color::Reset);
        let y = rows.iter().position(|r| r.contains(AGENT_SENT)).unwrap();
        let x = rows[y][..rows[y].find(AGENT_SENT).unwrap()].chars().count() as u16;
        assert_eq!(buf[(x, y as u16)].fg, Color::Reset);
        for cell in buf.content() {
            if cell.fg == Color::DarkGray {
                assert!(cell.symbol().trim().is_empty() || !cell.symbol().is_ascii());
            }
        }
        for s in [
            AGENT_INTRO,
            AGENT_HOW,
            AGENT_SENT,
            AGENT_SENT_THEN,
            AGENT_NOT_SENT,
            AGENT_NOT_SENT_THEN,
        ] {
            assert!(!s.to_lowercase().contains("copied"), "{s}");
            assert!(!s.contains("Omarchy"));
            assert!(!s.contains("before every"), "promises nothing: {s}");
        }
        app.opts.ascii = true;
        for (w, h) in [(80, 24), (95, 30)] {
            let buf = render_to_buffer(&app, w, h);
            assert!(buf.content().iter().all(|c| c.symbol().is_ascii()));
        }
    }

    #[test]
    fn wrap_words_keeps_words_whole_and_within_width() {
        let lines = wrap_words(AGENT_PROMPT, 36);
        assert!(lines.iter().all(|l| l.chars().count() <= 36), "{lines:?}");
        assert_eq!(lines[0], "Run `scarlett-tui --agent-brief` and");
        assert_eq!(lines.join(" "), AGENT_PROMPT);
        assert!(wrap_words("", 10).is_empty());
    }

    #[test]
    fn matrix_legend_is_in_the_help_overlay() {
        let mut app = App::for_test(Some(model_4i4()));
        app.tab = Tab::Matrix;
        let tab = screen_text(&render_to_buffer(&app, 95, 30));
        assert!(!tab.contains("mix not routed"), "legend left the tab");
        press(&mut app, KeyCode::Char('?'));
        let help = screen_text(&render_to_buffer(&app, 95, 30));
        assert!(help.contains("−∞ (off)") && help.contains("mix not routed"));
    }

    #[test]
    fn too_small_message_below_80_by_24_only() {
        let app = App::for_test(Some(model_4i4()));
        for (w, h) in [(79, 24), (80, 23), (40, 10)] {
            let buf = render_to_buffer(&app, w, h);
            let screen: String = (0..h).map(|y| row_text(&buf, y)).collect();
            assert!(screen.contains("Terminal too small"), "{w}x{h}");
        }
        let buf = render_to_buffer(&app, 80, 24);
        let screen: String = (0..24).map(|y| row_text(&buf, y)).collect();
        assert!(!screen.contains("Terminal too small"));
    }

    #[test]
    fn header_keeps_priority_items_and_drops_usb_when_narrow() {
        let mut app = App::for_test(Some(model_4i4()));
        app.model
            .as_mut()
            .unwrap()
            .controls
            .get_mut(&20)
            .unwrap()
            .values = vec![1];
        let narrow = row_text(&render_to_buffer(&app, 95, 30), 0);
        let (sync, rate, v48, model) = (
            narrow.find("● Locked").expect("sync"),
            narrow.find("Idle").expect("rate"),
            narrow.find("48V").expect("48V badge"),
            narrow.find("Scarlett 4i4").expect("model"),
        );
        assert!(sync < rate && rate < v48 && v48 < model, "{narrow:?}");
        assert!(!narrow.contains("USB 1235"), "{narrow:?}");
        assert!(
            narrow
                .trim_end()
                .trim_end_matches('│')
                .trim_end()
                .ends_with("PW 0")
        );
        let wide = row_text(&render_to_buffer(&app, 160, 36), 0);
        assert!(wide.contains("USB 1235:8212"), "{wide:?}");
    }

    #[test]
    fn fit_header_drops_from_the_right() {
        let segs = vec![
            vec![Span::raw("aaaa")],
            vec![Span::raw("bbbb")],
            vec![Span::raw("cccc")],
        ];
        let line = fit_header(segs, Span::raw("PW"), 9);
        let text: String = line.spans.iter().map(|s| s.content.to_string()).collect();
        assert_eq!(text, "aaaabbbb");
    }

    #[test]
    fn tabs_name_device_routing_and_pipewire_graph() {
        let app = App::for_test(Some(model_4i4()));
        let tabs = row_text(&render_to_buffer(&app, 95, 30), 1);
        assert!(
            tabs.contains("3 Device routing") && tabs.contains("5 PipeWire graph"),
            "{tabs:?}"
        );
    }
}
