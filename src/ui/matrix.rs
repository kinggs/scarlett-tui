//! Tab 4, Matrix: the mixer's input × mix grid of levels.

use super::App;
use super::overview::render_no_mixer;
use super::style::{decoration, secondary, title_style, truncate, window_start};
use crate::alsa_ctl::AlsaControl;
use crate::keys::Action;
use crate::model::{RouteGroup, ScarlettModel};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table},
};

/// The Matrix tab's header line under the mix letters.
pub(crate) const MATRIX_FEEDS: &str = "feeds output";

impl App {
    pub(super) fn handle_matrix_key(&mut self, action: Action) {
        let Some(ref model) = self.model else { return };
        if model.matrix.is_empty() {
            return;
        }
        let n_rows = model.matrix.inputs.len();
        let n_cols = model.matrix.mixes.len();
        self.matrix_row = self.matrix_row.min(n_rows - 1);
        self.matrix_col = self.matrix_col.min(n_cols - 1);

        let mix = model.matrix.mixes[self.matrix_col];
        let input = model.matrix.inputs[self.matrix_row];
        let cell_id = model.matrix.cells.get(&(mix, input)).copied();
        let cell_ctrl = cell_id.and_then(|id| model.controls.get(&id)).cloned();
        let unity_opt = cell_id.and_then(|id| model.unity_raw_for(id));

        match action {
            Action::Up => self.matrix_row = self.matrix_row.saturating_sub(1),
            Action::Down => {
                if self.matrix_row + 1 < n_rows {
                    self.matrix_row += 1;
                }
            }
            Action::Left => self.matrix_col = self.matrix_col.saturating_sub(1),
            Action::Right => {
                if self.matrix_col + 1 < n_cols {
                    self.matrix_col += 1;
                }
            }
            Action::Inc => {
                if let Some(ref c) = cell_ctrl
                    && let Some(v) = self
                        .alsa
                        .as_ref()
                        .and_then(|a| a.step_db(c, 1.0))
                        .or_else(|| c.opt_val().map(|cur| (cur + 1).min(c.max)))
                {
                    self.write_control(c.numid, v);
                }
            }
            Action::Dec => {
                if let Some(ref c) = cell_ctrl
                    && let Some(v) = self
                        .alsa
                        .as_ref()
                        .and_then(|a| a.step_db(c, -1.0))
                        .or_else(|| c.opt_val().map(|cur| (cur - 1).max(c.min)))
                {
                    self.write_control(c.numid, v);
                }
            }
            Action::IncBig => {
                if let Some(ref c) = cell_ctrl
                    && let Some(v) = self
                        .alsa
                        .as_ref()
                        .and_then(|a| a.step_db(c, 6.0))
                        .or_else(|| c.opt_val().map(|cur| (cur + 6).min(c.max)))
                {
                    self.write_control(c.numid, v);
                }
            }
            Action::DecBig => {
                if let Some(ref c) = cell_ctrl
                    && let Some(v) = self
                        .alsa
                        .as_ref()
                        .and_then(|a| a.step_db(c, -6.0))
                        .or_else(|| c.opt_val().map(|cur| (cur - 6).max(c.min)))
                {
                    self.write_control(c.numid, v);
                }
            }
            Action::PageUp => self.matrix_row = self.matrix_row.saturating_sub(MATRIX_PAGE),
            Action::PageDown => self.matrix_row = (self.matrix_row + MATRIX_PAGE).min(n_rows - 1),
            Action::First => self.matrix_col = 0,
            Action::Last => self.matrix_col = n_cols - 1,
            Action::Unity => {
                if let Some(ref c) = cell_ctrl {
                    if let Some(unity) = unity_opt {
                        self.unity_or_arm(c, unity, format!("Mix {mix} In {input:02}"));
                    } else {
                        self.set_status(format!("No 0 dB reference for Mix {mix} In {input:02}"));
                    }
                }
            }
            Action::Mute => {
                if let Some(ref c) = cell_ctrl
                    && let Some(cur) = c.opt_val()
                {
                    if cur > c.min {
                        // Save previous level so unmute restores it instead of jumping to 0 dB.
                        self.matrix_prev_levels.insert((mix, input), cur);
                        self.write_control(c.numid, c.min);
                    } else if let Some(prev) = self.matrix_prev_levels.get(&(mix, input)).copied() {
                        self.write_control(c.numid, prev.clamp(c.min, c.max));
                    } else if let Some(unity) = unity_opt {
                        self.unity_or_arm(c, unity, format!("Mix {mix} In {input:02}"));
                    } else {
                        self.set_status(format!(
                            "No previous level or 0 dB reference for Mix {mix} In {input:02}"
                        ));
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn render_matrix(&self, f: &mut Frame, area: Rect) {
        let Some(ref m) = self.model else { return };
        if !m.has_mixer_controls() {
            return render_no_mixer(f, area, " Mix matrix ");
        }
        if m.matrix.is_empty() {
            let p = Paragraph::new("This Scarlett model has no internal Mix A–F matrix.")
                .block(Block::default().borders(Borders::ALL).title(" Mix Matrix "));
            f.render_widget(p, area);
            return;
        }

        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Mix matrix ")
            .border_style(decoration())
            .title_style(title_style());
        let inner = block.inner(area);
        f.render_widget(block, area);
        let parts = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(3),    // table (2 header rows + cells)
                Constraint::Length(1), // ↓ N more
                Constraint::Length(1), // N ▸ more mixes
            ])
            .split(inner);

        let n_rows = m.matrix.inputs.len();
        let n_cols = m.matrix.mixes.len();
        let cur_row = self.matrix_row.min(n_rows - 1);
        let cur_col = self.matrix_col.min(n_cols - 1);
        let visible_rows = parts[0].height.saturating_sub(2).max(1) as usize;
        let visible_cols =
            (parts[0].width.saturating_sub(MATRIX_LABEL_W + 5) / MATRIX_COL_W).max(1) as usize;
        let row_start = window_start(cur_row, n_rows, visible_rows);
        let col_start = window_start(cur_col, n_cols, visible_cols);
        let row_end = (row_start + visible_rows).min(n_rows);
        let col_end = (col_start + visible_cols).min(n_cols);
        let shown_mixes = &m.matrix.mixes[col_start..col_end];
        let shown_inputs = &m.matrix.inputs[row_start..row_end];
        let hidden_left = col_start;
        let hidden_right = n_cols - col_end;
        let cyan_bold = Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD);

        // Header: mix letters, then the output each mix feeds (crosshair in cyan).
        let corner_top = if hidden_left > 0 {
            format!(" mixer input  ◂ {hidden_left}")
        } else {
            " mixer input  →  mix".to_string()
        };
        let mut header_cells = vec![Cell::from(Text::from(vec![
            Line::from(Span::styled(corner_top, secondary())),
            Line::from(Span::styled(format!("        {MATRIX_FEEDS}"), secondary())),
        ]))];
        for (i, &mix) in shown_mixes.iter().enumerate() {
            let feeds = mix_output(m, mix);
            let on_cursor = col_start + i == cur_col;
            let letter_style = if on_cursor {
                cyan_bold.add_modifier(Modifier::UNDERLINED)
            } else if feeds.is_some() {
                Style::default().add_modifier(Modifier::BOLD)
            } else {
                secondary()
            };
            let feeds_style = if on_cursor {
                Style::default().fg(Color::Cyan)
            } else {
                secondary()
            };
            header_cells.push(Cell::from(Text::from(vec![
                Line::from(Span::styled(format!("{mix:^6}"), letter_style)),
                Line::from(Span::styled(
                    format!("{:^6}", feeds.unwrap_or_else(|| "—".into())),
                    feeds_style,
                )),
            ])));
        }
        if hidden_right > 0 {
            header_cells.push(Cell::from(Span::styled(
                format!("{hidden_right} ▸"),
                cyan_bold,
            )));
        }

        // A mix that feeds no output: its header letter is already secondary.
        let unheard: Vec<bool> = shown_mixes
            .iter()
            .map(|&mix| mix_output(m, mix).is_none())
            .collect();
        let rows: Vec<Row> = shown_inputs
            .iter()
            .enumerate()
            .map(|(local_r, &in_idx)| {
                let r_idx = row_start + local_r;
                let src = m.mixer_input_source(in_idx);
                let off = src == "Off";
                let label = format!(
                    " In {in_idx:02}  {}",
                    truncate(if off { "off" } else { src }, 13)
                );
                let label_style = if r_idx == cur_row {
                    cyan_bold
                } else if off {
                    secondary()
                } else {
                    Style::default()
                };
                let mut cells = vec![Cell::from(label).style(label_style)];
                for (local_c, &mix) in shown_mixes.iter().enumerate() {
                    let selected = r_idx == cur_row && col_start + local_c == cur_col;
                    let ctrl = m
                        .matrix
                        .cells
                        .get(&(mix, in_idx))
                        .and_then(|cid| m.controls.get(cid));
                    let (txt, mut style) = matrix_cell(ctrl);
                    if (off || unheard[local_c]) && !selected {
                        style = inert_cell_style(&txt, style);
                    }
                    if selected {
                        style = style.add_modifier(Modifier::REVERSED | Modifier::BOLD);
                    }
                    cells.push(Cell::from(txt).style(style));
                }
                Row::new(cells)
            })
            .collect();

        let mut widths = vec![Constraint::Length(MATRIX_LABEL_W)];
        widths.extend(
            shown_mixes
                .iter()
                .map(|_| Constraint::Length(MATRIX_COL_W - 1)),
        );
        widths.push(Constraint::Length(4));
        let table = Table::new(rows, widths)
            .header(Row::new(header_cells).height(2))
            .column_spacing(1);
        f.render_widget(table, parts[0]);

        let hidden_below = n_rows - row_end;
        if hidden_below > 0 {
            let first = m.matrix.inputs[row_end];
            let last = m.matrix.inputs[n_rows - 1];
            f.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    format!(" ↓ {hidden_below} more   In {first:02}–{last:02}   PgDn"),
                    secondary(),
                ))),
                parts[1],
            );
        }

        // The cell legend lives in the ? overlay; this row only counts the
        // mixes hidden to the right.
        if hidden_right > 0 {
            let more = vec![
                Span::styled(format!(" {hidden_right} ▸"), cyan_bold),
                Span::styled(" more mixes", secondary()),
            ];
            f.render_widget(Paragraph::new(Line::from(more)), parts[2]);
        }
    }
}

/// Matrix column widths: the row label, and each mix column including its gap.
const MATRIX_LABEL_W: u16 = 22;
const MATRIX_COL_W: u16 = 7;

/// The output a mix feeds, shortened for a 6-cell column header; `+N` when it
/// feeds several. `None` when no analogue output takes the mix.
pub(super) fn mix_output(m: &ScarlettModel, mix: char) -> Option<String> {
    let want = format!("Mix {mix}");
    let outs: Vec<&str> = m
        .routes
        .iter()
        .filter(|r| r.group == RouteGroup::AnalogueOut && r.current == want)
        .map(|r| r.label.as_str())
        .collect();
    let first = short_output_name(outs.first()?);
    Some(if outs.len() > 1 {
        truncate(&format!("{first}+{}", outs.len() - 1), 6)
    } else {
        first
    })
}

/// "Line 01 (Monitor L)" → "Mon L"; "Headphones 1 L" → "Phn1 L"; at most 6 characters.
fn short_output_name(label: &str) -> String {
    let name = match (label.find('('), label.rfind(')')) {
        (Some(a), Some(b)) if b > a + 1 => &label[a + 1..b],
        _ => label,
    };
    let short = name
        .replace("Monitor", "Mon")
        .replace("Headphones ", "Phn")
        .replace("Phones ", "Phn")
        .replace("Analogue Output ", "Out ")
        .replace("Line ", "Ln ");
    truncate(short.trim(), 6)
}

/// Text and style for one matrix cell: blank when the cell does not exist,
/// `·` (decoration) for −∞, bold for unity, yellow bold with `+` for boost.
pub(super) fn matrix_cell(ctrl: Option<&AlsaControl>) -> (String, Style) {
    let Some(c) = ctrl else {
        return (String::new(), Style::default());
    };
    match c.opt_val() {
        None => (
            format!("{:>5}", "?"),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
        Some(v) if v <= c.min => (format!("{:>5}", "·"), decoration()),
        Some(v) => match c.current_db() {
            Some(db) if db > 0.25 => (
                format!("{db:+5.1}"),
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Some(db) if db.abs() < 0.25 => (
                format!("{:>5}", "0.0"),
                Style::default().add_modifier(Modifier::BOLD),
            ),
            Some(db) => (format!("{db:5.1}").replace('-', "−"), Style::default()),
            None => (format!("{v:5}"), Style::default()),
        },
    }
}

/// A level cell that sends nothing anywhere (an `off` input row, or a mix
/// that feeds no output) is secondary text, so a disconnected input never
/// looks live at unity (issue #46). The `·` of −∞ stays decoration and an
/// unknown `?` stays Caution: neither is a level.
fn inert_cell_style(txt: &str, style: Style) -> Style {
    match txt.trim() {
        "" | "·" | "?" => style,
        _ => secondary(),
    }
}

/// Rows moved by PgUp / PgDn in the matrix.
const MATRIX_PAGE: usize = 10;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alsa_ctl::ControlKind;
    use crate::model::fixtures::model_4i4;
    use crate::ui::tests::{armed_action, press, render_to_buffer, row_text};
    use crate::ui::{ArmedAction, Tab};
    use crossterm::event::KeyCode;

    #[test]
    fn matrix_space_and_enter_do_not_touch_a_cell() {
        let mut app = App::for_test(Some(model_4i4()));
        app.tab = Tab::Matrix;
        for code in [KeyCode::Char(' '), KeyCode::Enter, KeyCode::Char('x')] {
            press(&mut app, code);
            assert!(app.matrix_prev_levels.is_empty(), "{code:?} muted a cell");
            assert!(app.status_msg.is_empty(), "{code:?} did something");
        }
    }

    #[test]
    fn unity_from_silence_needs_a_second_press() {
        let mut app = App::for_test(Some(model_4i4()));
        app.tab = Tab::Matrix;
        press(&mut app, KeyCode::Char('0'));
        assert!(matches!(
            armed_action(&app),
            Some(ArmedAction::Unity {
                numid: 40,
                rise_db: None,
                ..
            })
        ));
        let buf = render_to_buffer(&app, 95, 30);
        assert!(row_text(&buf, 28).contains("Press 0 again: −∞ to 0.0 dB"));
        press(&mut app, KeyCode::Char('0'));
        assert!(app.armed.is_none());
    }

    #[test]
    fn short_output_names_fit_a_column() {
        assert_eq!(short_output_name("Line 01 (Monitor L)"), "Mon L");
        assert_eq!(short_output_name("Headphones 1 L"), "Phn1 L");
        assert_eq!(short_output_name("Analogue Output 07"), "Out 07");
        assert!(
            short_output_name("Some Very Long Output Name")
                .chars()
                .count()
                <= 6
        );
    }

    #[test]
    fn matrix_cells_use_dot_blank_and_signed_boost() {
        use crate::model::fixtures::mk_ctrl;
        assert_eq!(matrix_cell(None).0, "");
        let mut c = mk_ctrl(
            1,
            "Mix A Input 01 Playback Volume",
            ControlKind::Int,
            &[],
            0,
        );
        let (txt, style) = matrix_cell(Some(&c));
        assert_eq!(txt.trim(), "·");
        assert_eq!(style.fg, Some(Color::DarkGray));
        c.values = vec![c.max]; // +12 dB in the fixture range
        let (txt, style) = matrix_cell(Some(&c));
        assert!(txt.trim().starts_with('+'), "{txt:?}");
        assert!(style.add_modifier.contains(Modifier::BOLD));
        c.value_valid = false;
        assert_eq!(matrix_cell(Some(&c)).0.trim(), "?");
    }

    #[test]
    fn matrix_header_names_outputs_and_counts_overflow() {
        let mut model = model_4i4();
        // Route Analogue Output 01 to Mix A, and add mixes B..P with no cells.
        model.controls.get_mut(&22).unwrap().values = vec![3];
        model.recompute_derived();
        model.matrix.mixes = ('A'..='P').collect();
        let mut app = App::for_test(Some(model));
        app.tab = Tab::Matrix;
        let buf = render_to_buffer(&app, 95, 30);
        let screen: Vec<String> = (0..30).map(|y| row_text(&buf, y)).collect();
        let all = screen.join("\n");
        let feeds = mix_output(app.model.as_ref().unwrap(), 'A').expect("Mix A feeds an output");
        assert!(
            screen
                .iter()
                .any(|r| r.contains("feeds output") && r.contains(&feeds)),
            "{all}"
        );
        assert!(all.contains(" ▸"), "right overflow count shown");
        assert!(!all.contains("−∞ (off)"), "the legend is in the overlay");
        assert!(!all.contains("-∞"), "no ASCII -∞ in cells");
        // Only one real cell exists; absent cells stay blank (no em dash in the body).
        let body_row = screen.iter().find(|r| r.contains("In 01")).unwrap();
        assert_eq!(body_row.matches('·').count(), 1, "{body_row:?}");
        // Moving right past the window shows a left overflow count.
        for _ in 0..15 {
            press(&mut app, KeyCode::Char('l'));
        }
        let buf = render_to_buffer(&app, 95, 30);
        let all: String = (0..30).map(|y| row_text(&buf, y)).collect();
        assert!(all.contains("◂ "), "left overflow count shown");
    }

    /// An `off` row's levels and an unheard mix's levels are secondary text
    /// (`Reset` + DIM, never DarkGray); a live cell stays bold. The demo's
    /// `off` rows hold only −∞, so this sets two levels the screenshot lacks.
    #[test]
    fn matrix_dims_cells_that_send_nothing() {
        let mut model = crate::model::fixtures::model_demo();
        let unity = |c: &mut AlsaControl| c.values = vec![c.db_to_raw(0.0).unwrap()];
        // Mix A In 07 (In 07 is off) and Mix E In 01 (Mix E feeds no output).
        for name in [
            "Mix A Input 07 Playback Volume",
            "Mix E Input 01 Playback Volume",
        ] {
            let c = model
                .controls
                .values_mut()
                .find(|c| c.name == name)
                .unwrap();
            unity(c);
        }
        let mut app = App::for_test(Some(model));
        app.tab = Tab::Matrix;
        app.matrix_row = 3; // keep the cursor off the cells under test
        let buf = render_to_buffer(&app, 95, 30);
        let style_at = |y: u16, nth: usize| {
            let row = row_text(&buf, y);
            let (i, _) = row
                .match_indices("0.0")
                .nth(nth)
                .unwrap_or_else(|| panic!("no 0.0 #{nth} in {row:?}"));
            let x = row[..i].chars().count() as u16;
            (buf[(x, y)].fg, buf[(x, y)].modifier)
        };
        let row_of = |label: &str| {
            (0..30)
                .find(|&y| row_text(&buf, y).contains(label))
                .unwrap()
        };
        let (in01, in07) = (row_of(" In 01 "), row_of(" In 07 "));
        // In 01: Mix A (live), Mix B (live), then Mix E (unheard).
        let (fg, m) = style_at(in01, 0);
        assert!(
            m.contains(Modifier::BOLD) && !m.contains(Modifier::DIM),
            "{fg:?} {m:?}"
        );
        let (fg, m) = style_at(in01, 2);
        assert_eq!(fg, Color::Reset);
        assert!(
            m.contains(Modifier::DIM) && !m.contains(Modifier::BOLD),
            "{m:?}"
        );
        let (fg, m) = style_at(in07, 0);
        assert_eq!(fg, Color::Reset, "never DarkGray");
        assert!(m.contains(Modifier::DIM), "{m:?}");
    }
}
