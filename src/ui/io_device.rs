//! Tab 2, I/O: the board of inputs, 48V, outputs and device settings.

use super::overview::render_no_mixer;
use super::style::{badge, decoration, secondary, title_style, truncate, window_start};
use super::{App, ArmedAction};
use crate::alsa_ctl::{AlsaControl, ControlKind};
use crate::keys::Action;
use crate::model::ScarlettModel;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

/// Section titles of the I/O board, in display order.
const SEC_INPUTS: &str = "Inputs";
pub(crate) const SEC_PHANTOM: &str = "Phantom power";
pub(crate) const SEC_OUTPUTS: &str = "Outputs";

const SEC_DEVICE: &str = "Device";

/// One control on an I/O board row.
pub(super) struct IoCell {
    /// Short name drawn before the value; empty when the row label says it all.
    pub(super) name: &'static str,
    pub(super) numid: u32,
}

/// One row of the I/O board: a channel (or a device setting) and its controls,
/// laid out across. `h`/`l` step between `cells` (docs/DESIGN.md "Layout: I/O").
pub(super) struct IoRow {
    section: &'static str,
    pub(super) label: String,
    pub(super) cells: Vec<IoCell>,
}

impl IoRow {
    /// The mute switch on this row, if it is an output row that has one.
    fn mute_numid(&self) -> Option<u32> {
        (self.section == SEC_OUTPUTS)
            .then(|| self.cells.iter().find(|c| c.name == "Mute"))
            .flatten()
            .map(|c| c.numid)
    }
}

impl App {
    /// The I/O board's rows. Built from what the model discovered, so a row
    /// only has the controls this device exposes, and rows with none are left out.
    pub(super) fn io_rows(&self) -> Vec<IoRow> {
        let Some(ref m) = self.model else {
            return Vec::new();
        };
        let cell = |name: &'static str, id: Option<u32>| id.map(|numid| IoCell { name, numid });
        let mut rows = Vec::new();
        for inp in &m.inputs {
            let cells: Vec<IoCell> = [
                cell("Gain", inp.gain_numid),
                cell("Level", inp.level_numid),
                cell("Air", inp.air_numid),
                cell("Pad", inp.pad_numid),
                cell("Safe", inp.safe_numid),
                cell("Auto", inp.autogain_numid),
                cell("Link", inp.link_numid),
            ]
            .into_iter()
            .flatten()
            .collect();
            if !cells.is_empty() {
                rows.push(IoRow {
                    section: SEC_INPUTS,
                    label: inp.label.clone(),
                    cells,
                });
            }
        }
        // 48V and its settings get rows of their own, one control each, so
        // h/l can never land on a phantom switch from another control.
        for &id in &m.phantom_numids {
            if let Some(c) = m.controls.get(&id) {
                // The section title already says "Phantom power".
                let name = c.name.replace(" Capture Switch", "");
                let label = name
                    .strip_suffix(" Phantom Power")
                    .or_else(|| name.strip_prefix("Phantom Power "))
                    .unwrap_or(&name)
                    .to_string();
                rows.push(IoRow {
                    section: SEC_PHANTOM,
                    label,
                    cells: vec![IoCell {
                        name: "",
                        numid: id,
                    }],
                });
            }
        }
        for out in &m.outputs {
            let cells: Vec<IoCell> = [
                cell("Volume", out.volume_numid),
                cell("Mute", out.mute_numid),
            ]
            .into_iter()
            .flatten()
            .collect();
            if !cells.is_empty() {
                rows.push(IoRow {
                    section: SEC_OUTPUTS,
                    label: out.label.clone(),
                    cells,
                });
            }
        }
        for id in m.direct_monitor_numid.iter().chain(&m.device_numids) {
            if let Some(c) = m.controls.get(id) {
                rows.push(IoRow {
                    section: SEC_DEVICE,
                    label: c.name.clone(),
                    cells: vec![IoCell {
                        name: "",
                        numid: *id,
                    }],
                });
            }
        }
        rows
    }

    pub(super) fn handle_io_key(&mut self, action: Action) {
        let rows = self.io_rows();
        if rows.is_empty() {
            return;
        }
        self.io_cursor = self.io_cursor.min(rows.len() - 1);
        let row = &rows[self.io_cursor];
        self.io_col = self.io_col.min(row.cells.len() - 1);

        // Move keys never write (docs/DESIGN.md "One vocabulary").
        match action {
            Action::Up => {
                self.io_cursor = self.io_cursor.saturating_sub(1);
                self.io_col = self.io_col.min(rows[self.io_cursor].cells.len() - 1);
                return;
            }
            Action::Down => {
                self.io_cursor = (self.io_cursor + 1).min(rows.len() - 1);
                self.io_col = self.io_col.min(rows[self.io_cursor].cells.len() - 1);
                return;
            }
            Action::Left => {
                self.io_col = self.io_col.saturating_sub(1);
                return;
            }
            Action::Right => {
                self.io_col = (self.io_col + 1).min(row.cells.len() - 1);
                return;
            }
            _ => {}
        }

        // m mutes the row's output from any of its controls; it is the only
        // mute, and does nothing on rows without a mute switch.
        if action == Action::Mute {
            let muted = row.mute_numid().and_then(|id| {
                let m = self.model.as_ref()?;
                Some((id, m.controls.get(&id)?.opt_bool_val()?))
            });
            if let Some((id, muted)) = muted
                && self.write_control(id, if muted { 0 } else { 1 })
            {
                let word = if muted { "unmuted" } else { "muted" };
                self.set_status(format!("{} {word}", row.label));
            }
            return;
        }

        let cell = &row.cells[self.io_col];
        let Some(ctrl) = self
            .model
            .as_ref()
            .and_then(|m| m.controls.get(&cell.numid))
            .cloned()
        else {
            return;
        };
        let is_phantom = self
            .model
            .as_ref()
            .is_some_and(|m| m.is_phantom_switch(cell.numid));
        let label = if cell.name.is_empty() {
            row.label.clone()
        } else {
            format!("{} {}", row.label, cell.name)
        };
        let step_db = if matches!(action, Action::IncBig | Action::DecBig) {
            6.0
        } else {
            1.0
        };
        let writes = matches!(
            (action, ctrl.kind),
            (Action::Toggle | Action::Confirm, _)
                | (
                    Action::Inc | Action::Dec,
                    ControlKind::Int | ControlKind::Enum
                )
                | (
                    Action::IncBig | Action::DecBig | Action::Unity,
                    ControlKind::Int
                )
        );
        if !writes {
            return;
        }
        if !ctrl.is_editable() {
            self.set_status(format!("'{}' is read-only", ctrl.name));
            return;
        }

        match (action, ctrl.kind) {
            // Space toggles a switch. Enter does the same, except on 48V:
            // only Space arms and confirms phantom power.
            (Action::Toggle | Action::Confirm, ControlKind::Bool) => {
                let Some(on) = ctrl.opt_bool_val() else {
                    return;
                };
                if !on && is_phantom {
                    if action == Action::Toggle {
                        self.arm(ArmedAction::Phantom {
                            numid: ctrl.numid,
                            label,
                        });
                    } else {
                        self.set_status("48V: press Space, then Space again");
                    }
                } else {
                    self.write_control(ctrl.numid, if on { 0 } else { 1 });
                }
            }
            (Action::Toggle | Action::Confirm, ControlKind::Enum) => {
                if !ctrl.items.is_empty()
                    && let Some(cur) = ctrl.opt_val()
                {
                    self.write_control(ctrl.numid, (cur + 1) % ctrl.items.len() as i64);
                }
            }
            (Action::Toggle | Action::Confirm, ControlKind::Int) => {
                // Never jump a level on Space or Enter.
                self.set_status("- + ±1 dB · { } ±6 dB · 0 unity");
            }
            (Action::Inc | Action::Dec, ControlKind::Enum) => {
                if let Some(cur) = ctrl.opt_val() {
                    let next = if action == Action::Inc {
                        (cur + 1).min(ctrl.max)
                    } else {
                        (cur - 1).max(ctrl.min)
                    };
                    self.write_control(ctrl.numid, next);
                }
            }
            (Action::Inc | Action::Dec | Action::IncBig | Action::DecBig, ControlKind::Int) => {
                let up = matches!(action, Action::Inc | Action::IncBig);
                let signed = if up { step_db } else { -step_db };
                let next = self
                    .alsa
                    .as_ref()
                    .and_then(|a| a.step_db(&ctrl, signed))
                    .or_else(|| {
                        let cur = ctrl.opt_val()?;
                        let step = ((ctrl.max - ctrl.min) / 64).max(1) * step_db as i64;
                        Some(if up {
                            (cur + step).min(ctrl.max)
                        } else {
                            (cur - step).max(ctrl.min)
                        })
                    });
                if let Some(v) = next {
                    self.write_control(ctrl.numid, v);
                }
            }
            (Action::Unity, ControlKind::Int) => {
                if let Some(unity) = self
                    .model
                    .as_ref()
                    .and_then(|m| m.unity_raw_for(ctrl.numid))
                {
                    self.unity_or_arm(&ctrl, unity, label);
                } else {
                    self.set_status(format!("No 0 dB reference for {label}"));
                }
            }
            _ => {}
        }
    }

    pub(super) fn render_io(&self, f: &mut Frame, area: Rect) {
        let Some(ref m) = self.model else { return };
        if !m.has_mixer_controls() {
            return render_no_mixer(f, area, " I/O & Device ");
        }
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" I/O & Device ")
            .border_style(decoration())
            .title_style(title_style());
        let inner = block.inner(area);
        f.render_widget(block, area);

        let rows = self.io_rows();
        if rows.is_empty() {
            f.render_widget(Paragraph::new(" No I/O or device controls exposed."), inner);
            return;
        }
        let cursor = self.io_cursor.min(rows.len() - 1);
        let width = inner.width as usize;

        // Build every line, remembering which board row each belongs to, then
        // show the window that keeps the cursor row in view.
        let mut lines: Vec<(Line, Option<usize>)> = Vec::new();
        let mut section = "";
        for (ri, row) in rows.iter().enumerate() {
            if row.section != section {
                if !section.is_empty() {
                    lines.push((Line::from(""), None));
                }
                section = row.section;
                let title = format!(" {section} ");
                let rule = "─".repeat(width.saturating_sub(title.chars().count()));
                lines.push((
                    Line::from(vec![
                        Span::styled(
                            title,
                            Style::default()
                                .fg(Color::Cyan)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(rule, decoration()),
                    ]),
                    None,
                ));
            }
            let selected = ri == cursor;
            let label_style = if selected {
                Style::default().add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            let muted = row
                .mute_numid()
                .and_then(|id| m.controls.get(&id))
                .is_some_and(|c| c.opt_bool_val() == Some(true));
            let mut spans = vec![Span::styled(
                format!(" {:<IO_LABEL_W$} ", truncate(&row.label, IO_LABEL_W)),
                label_style,
            )];
            let mut used = IO_LABEL_W + 2;
            for (ci, cell) in row.cells.iter().enumerate() {
                let Some(c) = m.controls.get(&cell.numid) else {
                    continue;
                };
                let on_cursor = selected && ci == self.io_col.min(row.cells.len() - 1);
                let cell_spans = self.io_cell_spans(m, cell, c, muted, on_cursor);
                let w: usize = cell_spans.iter().map(|s| s.content.chars().count()).sum();
                // Wrap to a continuation line under the label when a row has
                // more controls than the width holds (Gen 4 inputs).
                if used + w > width && used > IO_LABEL_W + 2 {
                    lines.push((Line::from(std::mem::take(&mut spans)), Some(ri)));
                    spans.push(Span::raw(" ".repeat(IO_LABEL_W + 2)));
                    used = IO_LABEL_W + 2;
                }
                spans.extend(cell_spans);
                spans.push(Span::raw("   "));
                used += w + 3;
            }
            lines.push((Line::from(spans), Some(ri)));
        }

        let inner_h = inner.height as usize;
        let total = lines.len();
        let shown: Vec<Line> = if total <= inner_h || inner_h < 2 {
            lines.into_iter().map(|(l, _)| l).collect()
        } else {
            // Keep the cursor row's last line in view; the window leaves one
            // line for the "more" count.
            let cursor_line = lines
                .iter()
                .rposition(|(_, r)| *r == Some(cursor))
                .unwrap_or(0);
            let visible = inner_h - 1;
            let start = window_start(cursor_line, total, visible);
            let end = (start + visible).min(total);
            let last_shown = lines[..end].iter().rev().find_map(|(_, r)| *r);
            let hidden = rows.len() - 1 - last_shown.unwrap_or(0);
            let mut out: Vec<Line> = lines
                .into_iter()
                .skip(start)
                .take(visible)
                .map(|(l, _)| l)
                .collect();
            if hidden > 0 {
                out.push(Line::from(Span::styled(
                    format!(" ↓ {hidden} more"),
                    secondary(),
                )));
            }
            out
        };
        f.render_widget(Paragraph::new(shown), inner);
    }

    /// One control on the I/O board. The cell under the cursor is drawn
    /// reversed and bold in plain text, so the cursor shows even on a badge;
    /// its state is still carried by the glyph and the word.
    fn io_cell_spans(
        &self,
        m: &ScarlettModel,
        cell: &IoCell,
        c: &AlsaControl,
        row_muted: bool,
        on_cursor: bool,
    ) -> Vec<Span<'static>> {
        let green = Style::default().fg(Color::Green);
        let bold = Style::default().add_modifier(Modifier::BOLD);
        let caution = Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD);
        let armed_here = matches!(
            self.armed.as_ref().map(|a| &a.action),
            Some(ArmedAction::Phantom { numid, .. }) if *numid == cell.numid
        );
        let mut spans: Vec<Span<'static>> = Vec::new();
        // An output's volume and mute need no name: the bar and the word say it.
        if !cell.name.is_empty() && !matches!(cell.name, "Volume" | "Mute") {
            spans.push(Span::styled(format!("{} ", cell.name), secondary()));
        }
        match c.kind {
            ControlKind::Int => match c.opt_val() {
                Some(v) => {
                    let frac = if c.max > c.min {
                        ((v - c.min) as f64 / (c.max - c.min) as f64).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let fill = (frac * IO_BAR_W as f64).round() as usize;
                    // A muted output greys its bar (docs/DESIGN.md "States").
                    let fill_style = if row_muted {
                        decoration()
                    } else {
                        Style::default().fg(Color::Cyan)
                    };
                    spans.push(Span::styled("█".repeat(fill), fill_style));
                    spans.push(Span::styled("░".repeat(IO_BAR_W - fill), decoration()));
                    let txt = c
                        .current_db()
                        .map(|db| format!(" {db:+6.1} dB"))
                        .unwrap_or_else(|| format!(" {v:>6}   "));
                    spans.push(Span::styled(
                        txt,
                        if row_muted { secondary() } else { bold },
                    ));
                }
                None => spans.push(Span::styled("?", caution)),
            },
            ControlKind::Enum => {
                let cur = c.opt_val().filter(|_| c.value_valid);
                if cur.is_none() {
                    spans.push(Span::styled("?", caution));
                } else if c.items.len() <= 3 {
                    // Few choices: show them all, the current one marked ●.
                    for (i, item) in c.items.iter().enumerate() {
                        if i > 0 {
                            spans.push(Span::raw("  "));
                        }
                        if cur == Some(i as i64) {
                            spans.push(Span::styled(format!("● {item}"), bold));
                        } else {
                            spans.push(Span::styled(format!("○ {item}"), secondary()));
                        }
                    }
                } else {
                    spans.push(Span::styled(format!("● {}", c.enum_label()), bold));
                }
            }
            ControlKind::Bool => match c.opt_bool_val() {
                _ if armed_here => {
                    spans.push(Span::styled(" ARM 48V? ", badge(Color::Yellow)));
                    spans.push(Span::styled(
                        " Space again within 3 s · Esc cancels",
                        secondary(),
                    ));
                }
                Some(true) if m.is_phantom_switch(cell.numid) => {
                    spans.push(Span::styled(" 48V ", badge(Color::Red)));
                    spans.push(Span::styled(
                        " live",
                        Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                    ));
                }
                Some(true) if cell.name == "Mute" => {
                    spans.push(Span::styled(" MUTED ", badge(Color::Red)));
                }
                Some(false) if cell.name == "Mute" => {
                    spans.push(Span::styled("□ mute", secondary()));
                }
                Some(true) => spans.push(Span::styled("■ on", green)),
                Some(false) => spans.push(Span::styled("□ off", secondary())),
                None => spans.push(Span::styled("?", caution)),
            },
        }
        if !c.is_editable() {
            spans.push(Span::styled(" ⊘", secondary()));
        }
        if on_cursor && !armed_here {
            let text: String = spans.iter().map(|s| s.content.as_ref()).collect();
            return vec![Span::styled(
                text,
                Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD),
            )];
        }
        spans
    }
}

/// I/O board: width of the row label column and of a level bar.
const IO_LABEL_W: usize = 22;
const IO_BAR_W: usize = 20;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{self, Scope};
    use crate::model::fixtures::model_4i4;
    use crate::ui::Tab;
    use crate::ui::tests::{
        armed_action, control_values, press, render_to_buffer, row_text, screen_text,
    };
    use crossterm::event::KeyCode;
    use std::time::{Duration, Instant};

    fn io_app_on_phantom() -> App {
        let mut app = App::for_test(Some(model_4i4()));
        app.tab = Tab::IoDevice;
        app.io_cursor = app
            .io_rows()
            .iter()
            .position(|r| r.section == SEC_PHANTOM)
            .expect("fixture has a phantom row");
        app
    }

    #[test]
    fn phantom_enable_needs_two_presses_and_esc_cancels() {
        let mut app = io_app_on_phantom();
        press(&mut app, KeyCode::Char(' '));
        assert!(matches!(
            armed_action(&app),
            Some(ArmedAction::Phantom { numid: 20, .. })
        ));
        // The first press never writes.
        let ctrl = &app.model.as_ref().unwrap().controls[&20];
        assert_eq!(ctrl.opt_bool_val(), Some(false));
        let buf = render_to_buffer(&app, 95, 30);
        assert!(row_text(&buf, 28).contains("ARMED"));
        assert!(row_text(&buf, 29).contains("Space confirm"));

        press(&mut app, KeyCode::Esc);
        assert!(app.armed.is_none());

        // Only Space arms: not +, not l, not Enter (docs/DESIGN.md "48V keys").
        for code in [KeyCode::Char('+'), KeyCode::Char('l'), KeyCode::Enter] {
            press(&mut app, code);
            assert!(app.armed.is_none(), "{code:?} must not arm 48V");
        }
        assert!(
            app.status_msg.contains("Space"),
            "Enter says which key to use"
        );

        // Moving away cancels an arm.
        press(&mut app, KeyCode::Char(' '));
        assert!(app.armed.is_some());
        press(&mut app, KeyCode::Char('k'));
        assert!(app.armed.is_none());

        // A second Space inside the window consumes the arm (and writes, given ALSA).
        app.io_cursor += 1;
        press(&mut app, KeyCode::Char(' '));
        press(&mut app, KeyCode::Char(' '));
        assert!(app.armed.is_none());
    }

    #[test]
    fn only_space_confirms_an_armed_48v() {
        let mut app = io_app_on_phantom();
        press(&mut app, KeyCode::Char(' '));
        assert!(app.armed.is_some());
        // Enter cancels the arm and never confirms or re-arms: 48V stays off.
        press(&mut app, KeyCode::Enter);
        assert!(app.armed.is_none(), "Enter must not confirm or arm 48V");
        assert!(app.status_msg.contains("Space"));
        press(&mut app, KeyCode::Char(' '));
        assert!(app.armed.is_some(), "Space arms");
        press(&mut app, KeyCode::Char(' '));
        assert!(app.armed.is_none(), "Space confirms");
    }

    #[test]
    fn phantom_arm_times_out_after_three_seconds() {
        let mut app = io_app_on_phantom();
        press(&mut app, KeyCode::Char(' '));
        app.expire_armed(Instant::now() + Duration::from_millis(2500));
        assert!(app.armed.is_some(), "still armed inside 3 s");
        app.expire_armed(Instant::now() + Duration::from_secs(3));
        assert!(app.armed.is_none());
        assert!(app.status_msg.contains("timed out"));
    }

    #[test]
    fn phantom_disable_is_one_step() {
        let mut app = io_app_on_phantom();
        app.model
            .as_mut()
            .unwrap()
            .controls
            .get_mut(&20)
            .unwrap()
            .values = vec![1];
        press(&mut app, KeyCode::Char(' '));
        assert!(app.armed.is_none(), "turning 48V off must not arm");
    }

    #[test]
    fn unity_on_low_gain_states_the_jump() {
        let mut app = App::for_test(Some(model_4i4()));
        app.tab = Tab::IoDevice;
        app.io_cursor = 0; // Input 1 Gain, raw 40 = −60 dB in the fixture
        press(&mut app, KeyCode::Char('0'));
        match armed_action(&app) {
            Some(ArmedAction::Unity {
                rise_db: Some(r), ..
            }) => assert!((*r - 60.0).abs() < 0.5),
            other => panic!("expected a unity confirm, got {other:?}"),
        }
    }

    #[test]
    fn io_brace_steps_six_db_through_the_keymap() {
        assert_eq!(
            keys::lookup(Scope::Io, KeyCode::Char('}')),
            Some(Action::IncBig)
        );
        let mut app = App::for_test(Some(model_4i4()));
        app.tab = Tab::IoDevice;
        // Without ALSA the write fails, but the key must reach the I/O handler
        // and not be swallowed as a global key.
        press(&mut app, KeyCode::Char('}'));
        assert_eq!(app.tab, Tab::IoDevice);
    }

    fn io_app() -> App {
        let mut app = App::for_test(Some(model_4i4()));
        app.tab = Tab::IoDevice;
        app
    }

    /// docs/DESIGN.md "Layout: I/O": a board with one row per channel.
    #[test]
    fn io_board_puts_a_channels_controls_on_one_row() {
        let app = io_app();
        let buf = render_to_buffer(&app, 95, 30);
        let screen = screen_text(&buf);
        let lines: Vec<&str> = screen.lines().collect();
        let y = lines
            .iter()
            .position(|l| l.contains("Gain"))
            .expect("input row");
        let input = lines[y];
        assert!(
            input.contains("Input 1") && input.contains("● Line"),
            "{input:?}"
        );
        // What does not fit wraps to a continuation line under the label.
        let wrapped = format!("{input}{}", lines[y + 1]);
        assert!(
            wrapped.contains("Air") && !lines[y + 1].contains("Input"),
            "{wrapped:?}"
        );
        let output = screen
            .lines()
            .find(|l| l.contains("Monitor L"))
            .expect("output row");
        assert!(
            output.contains(" dB") && output.contains("□ mute"),
            "{output:?}"
        );
        // Sections in order, 48V on its own; the flat table is gone.
        let at = |needle: &str| screen.find(needle).unwrap_or_else(|| panic!("{needle}"));
        assert!(at(" Inputs ") < at(" Phantom power ") && at(" Phantom power ") < at(" Outputs "));
        assert!(!screen.contains("Section") && !screen.contains("Control"));
        // Each channel is one board row: fewer rows than controls.
        let rows = app.io_rows();
        let controls: usize = rows.iter().map(|r| r.cells.len()).sum();
        assert!(
            rows.len() < controls,
            "{} rows, {controls} controls",
            rows.len()
        );
    }

    #[test]
    fn io_h_and_l_move_between_controls_and_never_write() {
        let mut app = io_app();
        let cells = app.io_rows()[0].cells.len();
        assert!(cells > 1, "fixture's first input has several controls");
        press(&mut app, KeyCode::Char('l'));
        assert_eq!((app.io_cursor, app.io_col), (0, 1));
        for _ in 0..10 {
            press(&mut app, KeyCode::Right);
        }
        assert_eq!(app.io_col, cells - 1, "stops at the row's last control");
        // Moving to a shorter row clamps the column.
        let phantom = app
            .io_rows()
            .iter()
            .position(|r| r.section == SEC_PHANTOM)
            .unwrap();
        for _ in 0..phantom {
            press(&mut app, KeyCode::Char('j'));
        }
        assert_eq!((app.io_cursor, app.io_col), (phantom, 0));
        press(&mut app, KeyCode::Char('h'));
        assert!(
            app.armed.is_none() && app.status_msg.is_empty(),
            "move keys do nothing but move"
        );
    }

    #[test]
    fn io_cursor_reverses_one_control_and_names_it_in_the_footer() {
        let mut app = io_app();
        press(&mut app, KeyCode::Char('l')); // Input 1 · Level
        let buf = render_to_buffer(&app, 95, 30);
        let y = (0..30)
            .find(|&y| row_text(&buf, y).contains("Gain"))
            .unwrap();
        let row = row_text(&buf, y);
        let col = |needle: &str| row[..row.find(needle).unwrap()].chars().count() as u16;
        let reversed = |x: u16| buf[(x, y)].modifier.contains(Modifier::REVERSED);
        assert!(reversed(col("● Line")), "the Level control has the cursor");
        assert!(!reversed(col("Gain")), "the Gain control does not");
        assert!(!reversed(1), "the row label is not reversed");
        let context = row_text(&buf, 28);
        assert!(context.contains("· Level"), "{context:?}");
    }

    #[test]
    fn io_m_is_an_output_mute_only() {
        let app = io_app();
        let rows = app.io_rows();
        let input = rows.iter().find(|r| r.section == SEC_INPUTS).unwrap();
        let output = rows.iter().find(|r| r.section == SEC_OUTPUTS).unwrap();
        assert_eq!(input.mute_numid(), None, "m does nothing on an input");
        assert_eq!(output.mute_numid(), Some(7));
        // A muted output shows the badge on its volume row.
        let mut app = io_app();
        app.model
            .as_mut()
            .unwrap()
            .controls
            .get_mut(&7)
            .unwrap()
            .values = vec![1];
        let screen = screen_text(&render_to_buffer(&app, 95, 30));
        let row = screen.lines().find(|l| l.contains("Monitor L")).unwrap();
        assert!(row.contains(" MUTED "), "{row:?}");
    }

    #[test]
    fn io_read_only_controls_show_the_glyph_not_ro() {
        let mut app = io_app();
        app.model
            .as_mut()
            .unwrap()
            .controls
            .get_mut(&14)
            .unwrap()
            .rw = false;
        press(&mut app, KeyCode::Char('l'));
        let buf = render_to_buffer(&app, 95, 30);
        let screen = screen_text(&buf);
        assert!(screen.contains("⊘") && !screen.contains("[RO]"), "{screen}");
        assert!(row_text(&buf, 28).contains("read-only"));
        press(&mut app, KeyCode::Char(' '));
        assert!(app.status_msg.contains("read-only"));
    }

    #[test]
    fn io_board_scrolls_and_counts_hidden_rows() {
        let mut model = model_4i4();
        let template = model.outputs[0].clone();
        for i in 0..40 {
            let mut out = template.clone();
            out.label = format!("Extra {i:02}");
            model.outputs.push(out);
        }
        let mut app = App::for_test(Some(model));
        app.tab = Tab::IoDevice;
        let top = screen_text(&render_to_buffer(&app, 95, 30));
        assert!(top.contains("↓ ") && top.contains(" more"), "{top}");
        let last = app.io_rows().len() - 1;
        app.io_cursor = last;
        let bottom = screen_text(&render_to_buffer(&app, 95, 30));
        let label = app.io_rows()[last].label.clone();
        assert!(bottom.contains(&truncate(&label, IO_LABEL_W)), "{bottom}");
    }

    /// While the pop-up is open no key reaches the tab: Space on the 48V row
    /// arms nothing, digits switch no tab. An armed action is cancelled by `a`,
    /// which then opens the pop-up. In the route picker `a` is a letter.
    #[test]
    fn agent_popup_swallows_other_keys_and_follows_armed_and_picker_rules() {
        let mut app = io_app_on_phantom();
        let before = control_values(&app);
        press(&mut app, KeyCode::Char('a'));
        for k in [' ', '3', 'm', '+', 'f', '?', 'r'] {
            press(&mut app, KeyCode::Char(k));
            assert!(app.agent_popup.is_some(), "{k:?} leaves it open");
        }
        assert!(app.armed.is_none(), "Space did not arm 48V");
        assert_eq!(app.tab, Tab::IoDevice);
        assert!(!app.show_help);
        assert_eq!(before, control_values(&app));
        press(&mut app, KeyCode::Esc);
        assert!(app.take_clipboard().is_some());
        assert!(
            app.take_clipboard().is_none(),
            "swallowed keys wrote nothing"
        );

        // Armed 48V: `a` cancels it, then opens the pop-up.
        press(&mut app, KeyCode::Char(' '));
        assert!(armed_action(&app).is_some(), "Space arms 48V once closed");
        press(&mut app, KeyCode::Char('a'));
        assert!(app.armed.is_none(), "a cancelled the armed 48V");
        assert_eq!(app.agent_popup, Some(true));
        press(&mut app, KeyCode::Esc);
        assert!(app.take_clipboard().is_some());

        // Route picker: `a` types into the filter, no pop-up.
        app.tab = Tab::Routing;
        press(&mut app, KeyCode::Enter);
        assert!(app.route_picker.is_some());
        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(app.agent_popup, None);
        assert_eq!(
            app.route_picker.as_ref().map(|p| p.filter.as_str()),
            Some("a")
        );
        assert!(app.take_clipboard().is_none());
    }
}
