//! Tab 3, Device routing: the hardware routing table and its source picker.

use super::App;
use super::matrix::mix_output;
use super::overview::render_no_mixer;
use super::style::{decoration, secondary, title_style, window_start};
use crate::keys::Action;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Clear, List, ListItem, ListState, Paragraph, Row, Table},
};

pub(super) struct RoutePicker {
    pub(super) numid: u32,
    pub(super) card_index: u32,
    pub(super) generation: u64,
    pub(super) title: String,
    pub(super) items: Vec<String>,
    /// Item index under the cursor.
    pub(super) selected: usize,
    /// Item index the hardware is set to now (marked ●).
    current: usize,
    pub(super) filter: String,
    pub(super) filtering: bool,
}

impl RoutePicker {
    /// Item indices matching the filter, grouped by source type, then in device order.
    pub(super) fn visible(&self) -> Vec<usize> {
        let needle = self.filter.to_lowercase();
        let mut v: Vec<usize> = (0..self.items.len())
            .filter(|&i| needle.is_empty() || self.items[i].to_lowercase().contains(&needle))
            .collect();
        v.sort_by_key(|&i| (source_group(&self.items[i]).0, i));
        v
    }

    pub(super) fn step(&mut self, delta: isize) {
        let v = self.visible();
        if v.is_empty() {
            return;
        }
        let pos = v.iter().position(|&i| i == self.selected);
        let next = match pos {
            Some(p) => (p as isize + delta).clamp(0, v.len() as isize - 1) as usize,
            None => 0,
        };
        self.selected = v[next];
    }

    /// Keep the cursor on a visible item after the filter changes.
    pub(super) fn snap(&mut self) {
        let v = self.visible();
        if !v.contains(&self.selected)
            && let Some(&first) = v.first()
        {
            self.selected = first;
        }
    }
}

/// Source type of a routing source name: sort key and heading.
fn source_group(name: &str) -> (u8, &'static str) {
    if name.starts_with("Mix ") {
        (0, "Mixes")
    } else if name.starts_with("PCM ") {
        (1, "From computer (PCM)")
    } else if name.starts_with("Analogue") || name.starts_with("Line") {
        (2, "Analogue")
    } else if name.contains("S/PDIF") {
        (3, "S/PDIF")
    } else if name.starts_with("ADAT") {
        (4, "ADAT")
    } else if name == "Off" {
        (6, "Off")
    } else {
        (5, "Other")
    }
}

/// Fixed source colours (docs/DESIGN.md rule 5): cyan mix, green PCM, bold
/// analogue and other, dim off. The words carry the type too.
fn source_style(name: &str) -> Style {
    if name == "Off" {
        secondary()
    } else if name.starts_with("Mix ") {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else if name.starts_with("PCM ") {
        Style::default()
            .fg(Color::Green)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().add_modifier(Modifier::BOLD)
    }
}

impl App {
    pub(super) fn handle_routing_key(&mut self, action: Action) {
        let Some(ref model) = self.model else { return };
        if model.routes.is_empty() {
            return;
        }
        if self.route_cursor >= model.routes.len() {
            self.route_cursor = model.routes.len() - 1;
        }
        let route = &model.routes[self.route_cursor];
        let numid = route.numid;
        let title = route.label.clone();
        let card_index = model.card.index;
        let Some(ctrl) = model.controls.get(&numid).cloned() else {
            return;
        };

        match action {
            Action::Up => {
                self.route_cursor = self.route_cursor.saturating_sub(1);
            }
            Action::Down => {
                if self.route_cursor + 1 < model.routes.len() {
                    self.route_cursor += 1;
                }
            }
            Action::Toggle => {
                if !ctrl.is_editable() {
                    self.set_status(format!("'{}' is read-only", ctrl.name));
                    return;
                }
                self.route_picker = Some(RoutePicker {
                    numid,
                    card_index,
                    generation: self.generation,
                    title,
                    items: ctrl.items.clone(),
                    selected: ctrl.val().max(0) as usize,
                    current: ctrl.val().max(0) as usize,
                    filter: String::new(),
                    filtering: false,
                });
            }
            Action::Inc => {
                if !ctrl.is_editable() {
                    self.set_status(format!("'{}' is read-only", ctrl.name));
                    return;
                }
                if !ctrl.items.is_empty()
                    && let Some(cur) = ctrl.opt_val()
                {
                    let next = (cur + 1) % ctrl.items.len() as i64;
                    self.write_control(numid, next);
                }
            }
            Action::Dec => {
                if !ctrl.is_editable() {
                    self.set_status(format!("'{}' is read-only", ctrl.name));
                    return;
                }
                if !ctrl.items.is_empty()
                    && let Some(cur) = ctrl.opt_val()
                {
                    let len = ctrl.items.len() as i64;
                    let prev = (cur + len - 1) % len;
                    self.write_control(numid, prev);
                }
            }
            Action::Off if self.write_control(numid, 0) => {
                self.set_status(format!("{title} → Off"));
            }
            _ => {}
        }
    }

    pub(super) fn render_routing(&self, f: &mut Frame, area: Rect) {
        let Some(ref m) = self.model else { return };
        if !m.has_mixer_controls() {
            return render_no_mixer(f, area, " Routing ");
        }
        if m.routes.is_empty() {
            let p = Paragraph::new("This Scarlett model does not expose a hardware routing matrix (use Tab 2 for Direct Monitor).")
                .block(Block::default().borders(Borders::ALL).title(" Routing "));
            f.render_widget(p, area);
            return;
        }

        let cursor = self.route_cursor.min(m.routes.len() - 1);
        let visible_rows = area.height.saturating_sub(4).max(1) as usize;
        let row_start = window_start(cursor, m.routes.len(), visible_rows);
        let row_end = (row_start + visible_rows).min(m.routes.len());
        let shown_routes = &m.routes[row_start..row_end];

        let rows: Vec<Row> = shown_routes
            .iter()
            .enumerate()
            .map(|(local_i, r)| {
                let i = row_start + local_i;
                let style = if i == cursor {
                    Style::default().add_modifier(Modifier::REVERSED)
                } else {
                    Style::default()
                };
                let src_style = source_style(&r.current);
                let src_text = if r.current == "Off" {
                    "· off".to_string()
                } else {
                    r.current.clone()
                };
                Row::new(vec![
                    Cell::from(r.group.title()).style(secondary()),
                    Cell::from(r.label.clone()),
                    Cell::from(src_text).style(src_style),
                    Cell::from(r.summary.clone()),
                ])
                .style(style)
            })
            .collect();

        let table = Table::new(
            rows,
            [
                Constraint::Length(18),
                Constraint::Length(24),
                Constraint::Length(14),
                Constraint::Min(24),
            ],
        )
        .header(
            Row::new(["Group", "Destination", "Source", "Resolved Signal"]).style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
        )
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Device routing ")
                .border_style(decoration())
                .title_style(title_style()),
        );
        f.render_widget(table, area);
    }

    pub(super) fn render_route_picker(&self, f: &mut Frame, area: Rect, picker: &RoutePicker) {
        let visible = picker.visible();
        let mut rows: Vec<ListItem> = Vec::new();
        let mut cursor_row = None;
        let mut last_group = None;
        for &i in &visible {
            let name = &picker.items[i];
            let (group, heading) = source_group(name);
            if last_group != Some(group) {
                rows.push(ListItem::new(Line::from(Span::styled(
                    format!(" {heading}"),
                    secondary(),
                ))));
                last_group = Some(group);
            }
            let current = i == picker.current;
            let mut extra = String::new();
            if let Some(mix) = name.strip_prefix("Mix ").and_then(|l| l.chars().next())
                && let Some(ref m) = self.model
            {
                extra = match mix_output(m, mix) {
                    Some(o) => format!("  → {o}"),
                    None => "  unused".into(),
                };
            }
            if current {
                extra.push_str(" (current)");
            }
            rows.push(ListItem::new(Line::from(vec![
                Span::raw(if current { " ● " } else { "   " }),
                Span::styled(name.clone(), source_style(name)),
                Span::styled(extra, secondary()),
            ])));
            if i == picker.selected {
                cursor_row = Some(rows.len() - 1);
            }
        }

        let popup_w = 52.min(area.width.saturating_sub(4));
        let popup_h = (rows.len() as u16 + 4).min(area.height.saturating_sub(4));
        let rect = Rect::new(
            area.x + area.width.saturating_sub(popup_w) / 2,
            area.y + area.height.saturating_sub(popup_h) / 2,
            popup_w,
            popup_h,
        );
        f.render_widget(Clear, rect);
        let block = Block::default()
            .borders(Borders::ALL)
            .title(format!(" Source for {} ", picker.title))
            .title_style(title_style().add_modifier(Modifier::BOLD))
            .border_style(Style::default().fg(Color::Cyan));
        let inner = block.inner(rect);
        f.render_widget(block, rect);
        let parts = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Min(1),
                Constraint::Length(1),
            ])
            .split(inner);

        let filter_line = if picker.filtering || !picker.filter.is_empty() {
            Line::from(vec![
                Span::styled(" / ", secondary()),
                Span::styled(
                    picker.filter.clone(),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::styled(if picker.filtering { "▏" } else { "" }, Style::default()),
            ])
        } else {
            Line::from(Span::styled(" / to filter", secondary()))
        };
        f.render_widget(Paragraph::new(filter_line), parts[0]);

        let list = List::new(rows)
            .highlight_style(Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD));
        let mut state = ListState::default();
        state.select(cursor_row);
        f.render_stateful_widget(list, parts[1], &mut state);

        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!(
                    " {} of {} match · Enter set · Esc cancel",
                    visible.len(),
                    picker.items.len()
                ),
                secondary(),
            ))),
            parts[2],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixtures::model_4i4;
    use crate::ui::Tab;
    use crate::ui::tests::{press, render_to_buffer, screen_text};
    use crossterm::event::KeyCode;

    #[test]
    fn routing_picker_opens_on_enter_only() {
        let mut app = App::for_test(Some(model_4i4()));
        app.tab = Tab::Routing;
        press(&mut app, KeyCode::Char(' '));
        assert!(app.route_picker.is_none());
        press(&mut app, KeyCode::Enter);
        assert!(app.route_picker.is_some());
        // Space does not set the source; Esc cancels.
        press(&mut app, KeyCode::Char(' '));
        assert!(app.route_picker.is_some());
        press(&mut app, KeyCode::Esc);
        assert!(app.route_picker.is_none());
    }

    #[test]
    fn route_picker_marks_current_groups_and_filters() {
        let mut app = App::for_test(Some(model_4i4()));
        app.tab = Tab::Routing;
        press(&mut app, KeyCode::Enter);
        let picker = app.route_picker.as_ref().expect("picker opens");
        let current = picker.current;
        let screen = screen_text(&render_to_buffer(&app, 95, 30));
        let cur_name = &picker.items[current];
        assert!(screen.contains(&format!("● {cur_name}")), "{screen}");
        assert!(screen.contains("Mixes") && screen.contains("From computer (PCM)"));
        assert!(screen.contains("6 of 6 match"));

        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Char('p'));
        press(&mut app, KeyCode::Char('c'));
        let picker = app.route_picker.as_ref().unwrap();
        assert_eq!(
            picker.items[picker.selected], "PCM 1",
            "cursor snaps to a match"
        );
        let screen = screen_text(&render_to_buffer(&app, 95, 30));
        assert!(screen.contains("2 of 6 match"), "{screen}");
        // j is typed into the filter, not used to move.
        press(&mut app, KeyCode::Char('j'));
        assert!(app.route_picker.as_ref().unwrap().visible().is_empty());
        press(&mut app, KeyCode::Enter);
        assert!(
            app.route_picker.is_some(),
            "Enter with no match keeps the picker"
        );
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Down);
        let picker = app.route_picker.as_ref().unwrap();
        assert_eq!(picker.items[picker.selected], "PCM 2");
        // Esc clears the filter first, then closes.
        press(&mut app, KeyCode::Esc);
        assert!(app.route_picker.as_ref().unwrap().filter.is_empty());
        press(&mut app, KeyCode::Esc);
        assert!(app.route_picker.is_none());
    }
}
