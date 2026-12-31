//! Tab 5, PipeWire graph: the software links, and the profile and volumes
//! from `pw-dump`.

use super::App;
use super::style::{decoration, secondary, title_style, truncate, window_start};
use crate::keys::Action;
use crate::pipewire::{self, PwCardState, PwError, PwLink, PwVolume, VolumeLevel};
use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table},
};

impl App {
    pub(super) fn refresh_pipewire(&mut self) {
        let card = self.model.as_ref().map(|m| m.card.clone());
        let card = card.as_ref();
        let links = pipewire::list_links_for_card(card);
        // Silent on failure: without `pw-dump` Tab 5 looks as it did before.
        let state = links
            .is_ok()
            .then(|| pipewire::query_card_state(card))
            .flatten();
        self.apply_pipewire(links, state);
    }

    /// Take one answer from PipeWire, or remember why there was none. That is
    /// a state Tab 5 and the header show, not a status message: a machine
    /// without PipeWire is normal, and the status row belongs to the tabs.
    /// The last links are dropped, so `x` cannot act on a stale one.
    pub(super) fn apply_pipewire(
        &mut self,
        links: Result<Vec<PwLink>, PwError>,
        state: Option<PwCardState>,
    ) {
        (self.pw_links, self.pw_error) = match links {
            Ok(links) => (links, None),
            Err(e) => (Vec::new(), Some(e)),
        };
        self.pw_state = state;
        let count = self.visible_pw_links().len();
        self.pw_cursor = self.pw_cursor.min(count.saturating_sub(1));
    }

    pub(super) fn visible_pw_links(&self) -> Vec<&PwLink> {
        self.pw_links
            .iter()
            .filter(|l| self.pw_show_all || l.is_scarlett)
            .collect()
    }

    pub(super) fn handle_pw_key(&mut self, action: Action) {
        match action {
            Action::Up => {
                self.pw_cursor = self.pw_cursor.saturating_sub(1);
            }
            Action::Down => {
                let len = self.visible_pw_links().len();
                if self.pw_cursor + 1 < len {
                    self.pw_cursor += 1;
                }
            }
            // With no graph to filter, a press would only show up later.
            Action::ShowAll if self.pw_error.is_none() => {
                self.pw_show_all = !self.pw_show_all;
                self.pw_cursor = 0;
            }
            Action::Disconnect => {
                let link_info = self.visible_pw_links().get(self.pw_cursor).map(|l| {
                    (
                        l.id,
                        pipewire::short_port(&l.output_port),
                        pipewire::short_port(&l.input_port),
                    )
                });
                if let Some((id, src, dst)) = link_info {
                    match pipewire::disconnect_link(id) {
                        Ok(()) => {
                            self.refresh_pipewire();
                            self.set_status(format!("Disconnected #{id}: {src} → {dst}"));
                        }
                        // The program went away since the last refresh.
                        Err(e @ PwError::NotFound(_)) => self.apply_pipewire(Err(e), None),
                        Err(e) => self.set_status(format!("Disconnect failed: {e}")),
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn render_pipewire(&self, f: &mut Frame, area: Rect) {
        let links = self.visible_pw_links();
        let title = if self.pw_show_all {
            " PipeWire graph · all links · software, not stored on the interface "
        } else {
            " PipeWire graph · Scarlett links · software, not stored on the interface "
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .title(title)
            .border_style(decoration())
            .title_style(title_style());
        let mut body = block.inner(area);
        f.render_widget(block, area);

        if let Some(ref e) = self.pw_error {
            f.render_widget(Paragraph::new(unavailable_help(e)), body);
            return;
        }

        // The card's profile and sink volume from `pw-dump`, on the body's
        // first line. Without `pw-dump` the tab is drawn exactly as before.
        if let Some(line) = self.pw_card_line(body.width as usize)
            && body.height > 1
        {
            f.render_widget(Paragraph::new(line), Rect { height: 1, ..body });
            body.y += 1;
            body.height -= 1;
        }

        if links.is_empty() {
            let p =
                Paragraph::new("No matching PipeWire links. Press 'f' to show all graph links.");
            f.render_widget(p, body);
            return;
        }

        let cursor = self.pw_cursor.min(links.len() - 1);
        let visible_rows = body.height.saturating_sub(2).max(1) as usize;
        let row_start = window_start(cursor, links.len(), visible_rows);
        let row_end = (row_start + visible_rows).min(links.len());
        let window = &links[row_start..row_end];

        // A stream's volume beside its links, only when it is not 100%.
        let tags: Vec<Vec<Span<'static>>> = window
            .iter()
            .map(|l| {
                self.pw_state
                    .as_ref()
                    .and_then(|s| s.stream_volumes.get(&l.id))
                    .map(volume_spans)
                    .unwrap_or_default()
            })
            .collect();
        let tag_width = tags.iter().map(|t| spans_width(t)).max().unwrap_or(0) as u16;

        let rows: Vec<Row> = window
            .iter()
            .zip(tags)
            .enumerate()
            .map(|(local_i, (l, tag_spans))| {
                let i = row_start + local_i;
                let style = if i == cursor {
                    Style::default().add_modifier(Modifier::REVERSED)
                } else {
                    Style::default()
                };
                let is_loopback = l.output_port.contains("alsa_input.")
                    && l.input_port.contains("alsa_output.")
                    && l.is_scarlett;
                // Software links are magenta, never the device-routing cyan (DESIGN.md rule 5).
                let (tag, tag_style) = if is_loopback {
                    (
                        "⟲ loopback",
                        Style::default()
                            .fg(Color::Magenta)
                            .add_modifier(Modifier::BOLD),
                    )
                } else if l.is_scarlett {
                    ("device", Style::default().fg(Color::Magenta))
                } else {
                    ("other", secondary())
                };
                let mut cells = vec![
                    Cell::from(format!("#{}", l.id)).style(secondary()),
                    Cell::from(tag).style(tag_style),
                    Cell::from(pipewire::short_port(&l.output_port)),
                    Cell::from("→").style(secondary()),
                    Cell::from(pipewire::short_port(&l.input_port)),
                ];
                if tag_width > 0 {
                    cells.push(Cell::from(Line::from(tag_spans)));
                }
                Row::new(cells).style(style)
            })
            .collect();

        let mut widths = vec![
            Constraint::Length(7),
            Constraint::Length(10),
            Constraint::Percentage(42),
            Constraint::Length(3),
            Constraint::Percentage(42),
        ];
        let mut header = vec!["ID", "Type", "Output Port", "", "Input Port"];
        if tag_width > 0 {
            // The port names give way, so a volume is never cut off.
            widths[2] = Constraint::Fill(1);
            widths[4] = Constraint::Fill(1);
            widths.push(Constraint::Length(tag_width.max(6)));
            header.push("Volume");
        }
        let table = Table::new(rows, widths).header(
            Row::new(header).style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
        );
        f.render_widget(table, body);
    }

    /// `profile Pro Audio · sink 80% (-5.8 dB)`: the Scarlett's PipeWire
    /// profile, always, then each sink's volume when it is not 100%. The
    /// profile name is truncated first, so a volume is never cut off.
    fn pw_card_line(&self, width: usize) -> Option<Line<'static>> {
        let state = self.pw_state.as_ref()?;
        let named = state.sinks.len() > 1;
        let mut volumes: Vec<Span<'static>> = Vec::new();
        for sink in &state.sinks {
            let spans = volume_spans(&sink.volume);
            if spans.is_empty() {
                continue;
            }
            let sep = if state.profile.is_some() || !volumes.is_empty() {
                " · "
            } else {
                ""
            };
            let label = if named {
                format!("{sep}sink {} ", sink.name)
            } else {
                format!("{sep}sink ")
            };
            volumes.push(Span::styled(label, secondary()));
            volumes.extend(spans);
        }
        let mut spans = Vec::new();
        if let Some(ref profile) = state.profile {
            let room = width
                .saturating_sub("profile ".len() + spans_width(&volumes) + 1)
                .max(8);
            spans.push(Span::styled("profile ", secondary()));
            spans.push(Span::raw(truncate(profile, room)));
        } else if volumes.is_empty() {
            return None;
        }
        spans.extend(volumes);
        Some(Line::from(spans))
    }
}

/// Tab 5 when PipeWire cannot be asked: that, why, what the tab would show,
/// and that nothing else needs it. Every line fits 80 columns.
fn unavailable_help(e: &PwError) -> Vec<Line<'static>> {
    let why = match e {
        PwError::NotFound(_) => "The pw-link program was not found.",
        PwError::TimedOut(_) => "The pw-link program did not answer in time.",
        PwError::Failed(_) => "The pw-link program could not ask it.",
    };
    vec![
        Line::from(vec![
            Span::styled(
                "PipeWire is not available here. ",
                Style::default().add_modifier(Modifier::BOLD),
            ),
            Span::raw(why),
        ]),
        Line::from(""),
        Line::from("With PipeWire, this tab shows which programs play to and record from the"),
        Line::from("interface, and their volumes."),
        Line::from("The other tabs talk to the interface directly and work without it."),
        Line::from(""),
        Line::from(Span::styled("Press 'r' to look again.", secondary())),
    ]
}

/// A PipeWire volume as Tab 5 shows it (docs/DESIGN.md, "PipeWire graph"):
/// nothing at 100%, plain secondary text below, the Caution state above, and
/// `muted` as plain text. Empty when there is nothing to say.
fn volume_spans(v: &PwVolume) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    if v.muted {
        spans.push(Span::styled("muted", secondary()));
    }
    let level = match v.level() {
        VolumeLevel::Unity => None,
        VolumeLevel::Below(t) => Some(Span::styled(t, secondary())),
        VolumeLevel::Above(t) => Some(Span::styled(
            format!("▲ {t}"),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
    };
    if let Some(level) = level {
        if !spans.is_empty() {
            spans.push(Span::styled(" ", secondary()));
        }
        spans.push(level);
    }
    spans
}

fn spans_width(spans: &[Span]) -> usize {
    spans.iter().map(|s| s.content.chars().count()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixtures::model_4i4;
    use crate::ui::Tab;
    use crate::ui::tests::{press, render_to_buffer, row_text, screen_text};
    use crossterm::event::KeyCode;
    use ratatui::buffer::Buffer;

    #[test]
    fn pipewire_loopback_rows_are_magenta_with_a_glyph() {
        let mut app = App::for_test(Some(model_4i4()));
        app.pw_links = vec![PwLink {
            id: 42,
            output_port: "alsa_input.usb-Focusrite:capture_FL".into(),
            input_port: "alsa_output.usb-Focusrite:playback_FL".into(),
            is_scarlett: true,
        }];
        app.tab = Tab::PipeWire;
        let buf = render_to_buffer(&app, 95, 30);
        let y = (0..30)
            .find(|&y| row_text(&buf, y).contains("⟲ loopback"))
            .expect("loopback tag");
        let row = row_text(&buf, y);
        let x = row[..row.find('⟲').unwrap()].chars().count() as u16;
        assert_eq!(buf[(x, y)].fg, Color::Magenta);
        assert!(screen_text(&buf).contains("not stored on the interface"));
    }

    /// Tab 5 never prints a PipeWire node name, which carries the USB serial
    /// (`TEST` here), at any width or in either link view.
    #[test]
    fn pipewire_tab_never_shows_the_node_name() {
        let mut app = pw_app(Some(pw_state(80.0, 50.0, false)));
        for all in [false, true] {
            app.pw_show_all = all;
            for (w, h) in [(95, 30), (240, 40)] {
                let text = screen_text(&render_to_buffer(&app, w, h));
                assert!(text.contains("Scarlett Out"), "{text}");
                assert!(!text.contains("TEST") && !text.contains("usb-"), "{text}");
            }
        }
    }

    /// Tab 5 with one stereo stream playing to the Scarlett (links 1106 and
    /// 1107) and the given `pw-dump` state.
    fn pw_app(state: Option<PwCardState>) -> App {
        let mut app = App::for_test(Some(model_4i4()));
        app.status_msg.clear();
        app.pw_links = ["FL", "FR"]
            .iter()
            .zip([1106, 1107])
            .map(|(ch, id)| PwLink {
                id,
                output_port: format!("Example App:output_{ch}"),
                input_port: format!(
                    "alsa_output.usb-Focusrite_Scarlett_4i4_USB_TEST-00.pro-output-0:playback_{ch}"
                ),
                is_scarlett: true,
            })
            .collect();
        app.pw_state = state;
        app.tab = Tab::PipeWire;
        app
    }

    /// A `pw-dump` state: Pro Audio, the sink at `sink_pct`, the stream at
    /// `stream_pct` (user-facing percent, so linear is its cube).
    fn pw_state(sink_pct: f64, stream_pct: f64, sink_muted: bool) -> PwCardState {
        let vol = |pct: f64, muted| PwVolume {
            linear: (pct / 100.0).powi(3),
            muted,
        };
        PwCardState {
            profile: Some("Pro Audio".into()),
            sinks: vec![pipewire::PwSink {
                name: "pro-output-0".into(),
                volume: vol(sink_pct, sink_muted),
            }],
            stream_volumes: [1106, 1107]
                .into_iter()
                .map(|id| (id, vol(stream_pct, false)))
                .collect(),
        }
    }

    /// Row `y` inside the body's side borders, trimmed.
    fn body_line(buf: &Buffer, y: u16) -> String {
        row_text(buf, y).trim_matches('│').trim().to_string()
    }

    fn row_with(buf: &Buffer, needle: &str) -> Option<(u16, String)> {
        (0..buf.area.height)
            .map(|y| (y, body_line(buf, y)))
            .find(|(_, r)| r.contains(needle))
    }

    /// Column of the first `needle` on row `y`.
    fn col_of(buf: &Buffer, y: u16, needle: &str) -> u16 {
        let row = row_text(buf, y);
        row[..row.find(needle).expect(needle)].chars().count() as u16
    }

    #[test]
    fn pipewire_tab_without_pw_dump_is_unchanged() {
        let buf = render_to_buffer(&pw_app(None), 95, 30);
        let screen = screen_text(&buf);
        // The table header is the body's first line, as before #38.
        assert!(row_text(&buf, 3).contains("ID") && row_text(&buf, 3).contains("Input Port"));
        for absent in ["profile", "sink", "Volume", "▲", "%"] {
            assert!(!screen.contains(absent), "{absent:?} in\n{screen}");
        }
    }

    #[test]
    fn pipewire_tab_healthy_shows_only_the_profile() {
        let bare = render_to_buffer(&pw_app(None), 95, 30);
        let buf = render_to_buffer(&pw_app(Some(pw_state(100.0, 100.0, false))), 95, 30);
        assert_eq!(body_line(&buf, 3), "profile Pro Audio");
        // Profile is plain text: default foreground, no caution colour.
        let x = col_of(&buf, 3, "Pro");
        assert_eq!(buf[(x, 3)].fg, Color::Reset);
        assert!(!buf[(x, 3)].modifier.contains(Modifier::BOLD));
        // The rest is the same table, one line lower.
        for y in 3..10 {
            assert_eq!(row_text(&buf, y + 1), row_text(&bare, y), "row {y}");
        }
        let screen = screen_text(&buf);
        for absent in ["sink", "Volume", "▲", "%"] {
            assert!(!screen.contains(absent), "{absent:?} in\n{screen}");
        }
    }

    #[test]
    fn pipewire_tab_sink_below_100_is_plain_secondary_text() {
        let buf = render_to_buffer(&pw_app(Some(pw_state(80.0, 100.0, false))), 95, 30);
        assert_eq!(body_line(&buf, 3), "profile Pro Audio · sink 80% (-5.8 dB)");
        let cell = &buf[(col_of(&buf, 3, "80%"), 3)];
        assert_eq!(cell.fg, Color::Reset, "never DarkGray, never yellow");
        assert!(cell.modifier.contains(Modifier::DIM));
        assert!(!screen_text(&buf).contains('▲'));
        assert!(!screen_text(&buf).contains("Volume"), "streams are at 100%");
    }

    #[test]
    fn pipewire_tab_muted_sink_says_muted() {
        let buf = render_to_buffer(&pw_app(Some(pw_state(100.0, 100.0, true))), 95, 30);
        assert_eq!(body_line(&buf, 3), "profile Pro Audio · sink muted");
    }

    #[test]
    fn pipewire_tab_stream_above_100_cautions_on_its_links() {
        let buf = render_to_buffer(&pw_app(Some(pw_state(100.0, 107.0, false))), 95, 30);
        let screen = screen_text(&buf);
        assert_eq!(body_line(&buf, 3), "profile Pro Audio", "sink is at 100%");
        assert!(row_with(&buf, "Volume").is_some(), "{screen}");
        for id in ["#1106", "#1107"] {
            let (y, row) = row_with(&buf, id).expect(id);
            assert!(row.ends_with("▲ 107% (+1.8 dB)"), "{row:?}");
            let x = col_of(&buf, y, "▲");
            assert_eq!(buf[(x, y)].fg, Color::Yellow);
            assert!(buf[(x, y)].modifier.contains(Modifier::BOLD));
        }

        let mut app = pw_app(Some(pw_state(100.0, 107.0, false)));
        app.opts.ascii = true;
        let ascii = screen_text(&render_to_buffer(&app, 95, 30));
        assert!(ascii.contains("! 107% (+1.8 dB)"), "{ascii}");
    }

    #[test]
    fn pipewire_tab_tags_fit_at_95_columns() {
        let mut state = pw_state(80.0, 107.0, true);
        state.profile = Some(
            "Analog Surround 4.0 Output + Analog Surround 2.1 Input + a long vendor suffix".into(),
        );
        let mut app = pw_app(Some(state));
        app.pw_links[0].input_port = format!("{}_and_a_long_tail", app.pw_links[0].input_port);
        let buf = render_to_buffer(&app, 95, 30);
        // The profile gives way; the sink volume is whole, with a space
        // before the border.
        let line = row_text(&buf, 3);
        assert!(line.contains('…'), "{line:?}");
        assert!(line.ends_with("· sink muted 80% (-5.8 dB) │"), "{line:?}");
        // Long port names are cut, the stream volume is not.
        for id in ["#1106", "#1107"] {
            let (_, row) = row_with(&buf, id).expect(id);
            assert!(row.ends_with("▲ 107% (+1.8 dB)"), "{row:?}");
        }
    }

    /// `pw-link` not installed, as in a server install or a minimal desktop.
    fn no_pipewire() -> PwError {
        PwError::NotFound(
            "failed to run pw-link: No such file or directory (os error 2)".to_string(),
        )
    }

    #[test]
    fn without_pipewire_the_tab_says_so_and_why() {
        let mut app = pw_app(None);
        for (error, why) in [
            (no_pipewire(), "pw-link program was not found"),
            (
                PwError::TimedOut("pw-link timed out".into()),
                "did not answer in time",
            ),
            (PwError::Failed("Host is down".into()), "could not ask it"),
        ] {
            app.apply_pipewire(Err(error), None);
            for (w, h) in [(95, 30), (80, 24)] {
                let text = screen_text(&render_to_buffer(&app, w, h));
                for want in [
                    "PipeWire is not available here.",
                    why,
                    "this tab shows which programs play to and record from",
                    "The other tabs talk to the interface directly and work without it.",
                    "Press 'r' to look again.",
                ] {
                    assert!(text.contains(want), "{want:?} at {w}x{h} in\n{text}");
                }
                for no in ["No matching", "os error", "Host is down"] {
                    assert!(!text.contains(no), "{no:?} in\n{text}");
                }
            }
        }
    }

    /// The other tabs keep the status row: their selection text is there and
    /// nothing about PipeWire is.
    #[test]
    fn without_pipewire_the_status_row_stays_free() {
        let mut app = pw_app(None);
        app.apply_pipewire(Err(no_pipewire()), None);
        assert_eq!(app.status_msg, "");
        app.tab = Tab::Routing;
        let row = row_text(&render_to_buffer(&app, 95, 30), 28);
        assert!(row.contains('←'), "{row:?}");
        assert!(!row.to_lowercase().contains("pw-link"), "{row:?}");
    }

    #[test]
    fn header_tells_no_links_from_no_pipewire_and_recovers() {
        let mut app = pw_app(None);
        let links = app.pw_links.clone();
        let header = |app: &App| {
            let row = row_text(&render_to_buffer(app, 95, 30), 0);
            row.trim_end().to_string()
        };
        app.apply_pipewire(Ok(Vec::new()), None);
        assert!(header(&app).ends_with("PW 0"));
        assert!(screen_text(&render_to_buffer(&app, 95, 30)).contains("No matching PipeWire"));
        app.apply_pipewire(Err(no_pipewire()), None);
        assert!(header(&app).ends_with("PW n/a"));
        // PipeWire answers again: the normal tab, with nothing to dismiss.
        app.apply_pipewire(Ok(links), Some(pw_state(100.0, 100.0, false)));
        assert!(header(&app).ends_with("PW 2"));
        let text = screen_text(&render_to_buffer(&app, 95, 30));
        assert!(text.contains("#1106") && text.contains("profile Pro Audio"));
        assert!(!text.contains("not available"), "{text}");
    }

    /// `x` has no stale link to act on and `f` does not flip a filter the
    /// person cannot see.
    #[test]
    fn keys_do_nothing_without_pipewire() {
        let mut app = pw_app(None);
        app.pw_cursor = 1;
        app.apply_pipewire(Err(no_pipewire()), None);
        for c in ['x', 'f', 'j', 'k'] {
            press(&mut app, KeyCode::Char(c));
        }
        assert!(app.pw_links.is_empty() && !app.pw_show_all);
        assert_eq!((app.pw_cursor, app.status_msg.as_str()), (0, ""));
    }
}
