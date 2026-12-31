//! Tab 1, Overview: the level meters, their peak hold and clip latches.

use super::App;
use super::style::{badge, decoration, secondary, title_style, truncate};
use crate::alsa_ctl::{
    CardEntry, ControlError, MixerDriver, Unopened, mixer_driver, scarlett2_option,
};
use crate::log::{self, Component::Tui};
use crate::model::{
    CLIP_DBFS, HOT_DBFS, MeterChannel, RouteGroup, ScarlettModel, meter_to_dbfs_with_max,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};
use std::time::{Duration, Instant};

impl App {
    /// Take one frame of raw meter values: update peak hold and clip latches.
    pub(super) fn ingest_meters(&mut self, raw: Vec<i64>, now: Instant) {
        let max = self.model.as_ref().map_or(4095, |m| m.meter_max);
        if self.meter_peak.len() != raw.len() {
            self.meter_peak = vec![-96.0; raw.len()];
            self.meter_peak_time = vec![now; raw.len()];
        }
        let dbfs: Vec<f64> = raw
            .iter()
            .map(|&v| meter_to_dbfs_with_max(v, max))
            .collect();
        for (i, &db) in dbfs.iter().enumerate() {
            if db >= self.meter_peak[i] || now.duration_since(self.meter_peak_time[i]) > PEAK_HOLD {
                self.meter_peak[i] = db;
                self.meter_peak_time[i] = now;
            }
        }
        let model = self.model.as_ref();
        let before = self.clips.as_slice().to_vec();
        if self.clips.update(&raw, max, |i| {
            model.map_or(RouteGroup::Unknown, |m| m.meter_group(i))
        }) && let Some(m) = model
        {
            log::clips_latched(Tui, &before, self.clips.as_slice(), |i| {
                log::meter_label(m, i)
            });
        }
        self.meter_raw = raw;
    }

    pub(super) fn render_overview(&self, f: &mut Frame, area: Rect) {
        let Some(ref m) = self.model else {
            let p = match &self.unopened {
                Some(u) => Paragraph::new(unopened_help(u))
                    .wrap(ratatui::widgets::Wrap { trim: false })
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title(" Controls Cannot Be Opened "),
                    ),
                None => Paragraph::new("Connect a Focusrite Scarlett interface and press 'r'.")
                    .block(Block::default().borders(Borders::ALL)),
            };
            f.render_widget(p, area);
            return;
        };

        if !m.has_mixer_controls() {
            let p = Paragraph::new(no_mixer_help(&m.card)).block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" Mixer Unavailable "),
            );
            f.render_widget(p, area);
            return;
        }

        // Meters only (docs/DESIGN.md "Layout: Overview"). This tab is read-only:
        // settings live on the I/O and Device routing tabs, so the summary that
        // used to repeat them is gone and the meters get the whole body.
        let visible: Vec<&MeterChannel> = m
            .meter_channels
            .iter()
            .filter(|mc| {
                // Hide unrouted, silent channels, but never one holding a clip latch.
                !(mc.source == "Off"
                    && self.meter_raw.get(mc.meter_index).copied().unwrap_or(0) == 0
                    && !self.clips.get(mc.meter_index))
            })
            .collect();

        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Meters ")
            .border_style(decoration())
            .title_style(title_style());
        let inner = block.inner(area);
        f.render_widget(block, area);

        if visible.is_empty() {
            let p = Paragraph::new(Line::from(Span::styled(
                " No hardware level meter exposed by this model.",
                secondary(),
            )));
            f.render_widget(p, inner);
            return;
        }

        // Group the rows, then lay the groups out in one column, or in two when
        // the window is wide and one column would overflow.
        let mut groups: Vec<(RouteGroup, Vec<&MeterChannel>)> = Vec::new();
        for mc in visible {
            match groups.last_mut() {
                Some((g, rows)) if *g == mc.group => rows.push(mc),
                _ => groups.push((mc.group, vec![mc])),
            }
        }
        // Lines a column needs: the scale row, a title per group, a blank
        // between groups, and one row per channel.
        let lines_for = |gs: &[(RouteGroup, Vec<&MeterChannel>)]| {
            1 + gs.iter().map(|(_, r)| r.len() + 1).sum::<usize>() + gs.len().saturating_sub(1)
        };
        let inner_h = inner.height as usize;
        let two_cols = area.width >= 120 && groups.len() > 1 && lines_for(&groups) > inner_h;
        let columns: Vec<&[(RouteGroup, Vec<&MeterChannel>)]> = if two_cols {
            // Split at the group boundary that best balances the two columns.
            let split = (1..groups.len())
                .min_by_key(|&i| lines_for(&groups[..i]).abs_diff(lines_for(&groups[i..])))
                .unwrap_or(1);
            vec![&groups[..split], &groups[split..]]
        } else {
            vec![&groups[..]]
        };
        let col_areas = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(vec![
                Constraint::Ratio(1, columns.len() as u32);
                columns.len()
            ])
            .split(inner);

        for (col, col_area) in columns.iter().zip(col_areas.iter()) {
            // Input tags get a column only when a row in this column shows one.
            let tags_w = if col
                .iter()
                .flat_map(|(_, rows)| rows)
                .any(|mc| input_tag_spans(m, mc).is_some())
            {
                INPUT_TAGS_W
            } else {
                0
            };
            // Label (24) + bar + value (9) + CLIP badge (5) + input tags + state tag (14).
            let bar_width = col_area.width.saturating_sub(52 + tags_w as u16).max(8) as usize;
            let mut lines = vec![scale_row(bar_width)];
            let mut is_channel = vec![false];
            for (gi, (group, rows)) in col.iter().enumerate() {
                if gi > 0 {
                    lines.push(Line::from(""));
                    is_channel.push(false);
                }
                lines.push(Line::from(Span::styled(
                    format!(" {}", group.title()),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                )));
                is_channel.push(false);
                for mc in rows {
                    lines.push(self.meter_row(m, mc, bar_width, tags_w));
                    is_channel.push(true);
                }
            }
            // Never cut rows silently: show what fits, then "↓ N more".
            if lines.len() > inner_h && inner_h > 1 {
                let hidden = is_channel[inner_h - 1..].iter().filter(|&&c| c).count();
                lines.truncate(inner_h - 1);
                lines.push(Line::from(Span::styled(
                    format!(" ↓ {hidden} more (widen or heighten the window)"),
                    secondary(),
                )));
            }
            f.render_widget(Paragraph::new(lines), *col_area);
        }
    }

    /// One Overview row: label, meter, level, then only the state that explains
    /// the meter: a latched CLIP, the input's 48V / Inst / Air when an analogue
    /// input feeds it, and MUTED or the source feeding it.
    fn meter_row(
        &self,
        m: &ScarlettModel,
        mc: &MeterChannel,
        bar_width: usize,
        tags_w: usize,
    ) -> Line<'static> {
        let raw = self.meter_raw.get(mc.meter_index).copied().unwrap_or(0);
        let db = meter_to_dbfs_with_max(raw, m.meter_max);
        let peak = self
            .meter_peak
            .get(mc.meter_index)
            .copied()
            .unwrap_or(-96.0);
        let db_text = if db <= -60.0 {
            "  -∞ dB".to_string()
        } else {
            format!("{db:+5.1} dB")
        };
        let mut spans = vec![Span::raw(format!(" {:<22} ", truncate(&mc.label, 22)))];
        spans.extend(meter_bar(db, peak, bar_width));
        spans.push(Span::raw(format!(" {db_text}")));
        if self.clips.get(mc.meter_index) {
            spans.push(Span::raw(" "));
            spans.push(Span::styled("CLIP", badge(Color::Red)));
        } else {
            spans.push(Span::raw("     "));
        }
        if tags_w > 0 {
            spans.extend(
                input_tag_spans(m, mc).unwrap_or_else(|| vec![Span::raw(" ".repeat(tags_w))]),
            );
        }
        // An analogue output's meter row says when that output is muted.
        let muted = mc.group == RouteGroup::AnalogueOut
            && m.routes
                .iter()
                .find(|r| r.group == mc.group && r.label == mc.label)
                .and_then(|r| m.outputs.iter().find(|o| o.index == r.channel))
                .and_then(|o| o.mute_numid)
                .and_then(|id| m.controls.get(&id))
                .is_some_and(|c| c.bool_val());
        if muted {
            spans.push(Span::raw("  "));
            spans.push(Span::styled(" MUTED ", badge(Color::Red)));
        } else if !mc.source.is_empty() {
            spans.push(Span::styled(
                format!("  ← {}", truncate(&mc.source, 10)),
                secondary(),
            ));
        }
        Line::from(spans)
    }
}

/// How long the peak-hold tick holds before it falls (docs/DESIGN.md).
const PEAK_HOLD: Duration = Duration::from_millis(1500);

/// Meter range drawn by the bars, in dBFS.
const METER_FLOOR_DB: f64 = -60.0;

fn zone_color(db: f64) -> Color {
    if db >= CLIP_DBFS {
        Color::Red
    } else if db >= HOT_DBFS {
        Color::Yellow
    } else {
        Color::Green
    }
}

/// Column (0-based) of `db` in a bar `width` cells wide.
fn meter_col(db: f64, width: usize) -> usize {
    let frac = ((db - METER_FLOOR_DB) / -METER_FLOOR_DB).clamp(0.0, 1.0);
    ((frac * width as f64).round() as usize).min(width)
}

/// A meter bar: filled cells coloured by zone, empty track in DarkGray, and a
/// peak-hold tick `│` inside the bar.
fn meter_bar(db: f64, peak: f64, width: usize) -> Vec<Span<'static>> {
    let filled = meter_col(db, width);
    let tick = (peak > METER_FLOOR_DB).then(|| meter_col(peak, width).saturating_sub(1));
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut push = |text: char, style: Style| match spans.last_mut() {
        Some(last) if last.style == style => last.content.to_mut().push(text),
        _ => spans.push(Span::styled(text.to_string(), style)),
    };
    for i in 0..width {
        let cell_db = METER_FLOOR_DB + (i as f64 + 0.5) / width as f64 * -METER_FLOOR_DB;
        if i < filled {
            push('█', Style::default().fg(zone_color(cell_db)));
        } else if tick == Some(i) {
            push('│', Style::default().fg(zone_color(cell_db)));
        } else {
            push('░', decoration());
        }
    }
    spans
}

/// Width of the Overview's input-tag slots: ` 48V ` badge, `Inst`, `Air`.
const INPUT_TAGS_W: usize = 16;

/// The 48V / Inst / Air tags of the analogue input feeding a meter row, in
/// fixed slots so the column lines up; `None` when no analogue input feeds
/// it or none of the three is on. 48V is a badge (it is a live alert); Inst
/// and Air are words, so no tag is colour alone.
fn input_tag_spans(m: &ScarlettModel, mc: &MeterChannel) -> Option<Vec<Span<'static>>> {
    let input = crate::model::analogue_input_number(&mc.source)?;
    let t = m.input_tags(input);
    if !(t.phantom || t.inst || t.air) {
        return None;
    }
    let word = |on: bool, w: &'static str| {
        if on {
            Span::styled(
                format!(" {w}"),
                Style::default().add_modifier(Modifier::BOLD),
            )
        } else {
            Span::raw(" ".repeat(w.len() + 1))
        }
    };
    let phantom = if t.phantom {
        Span::styled(" 48V ", badge(Color::Red))
    } else {
        Span::raw("     ")
    };
    // "  " + " 48V " + " Inst" + " Air" = 16 = INPUT_TAGS_W.
    Some(vec![
        Span::raw("  "),
        phantom,
        word(t.inst, "Inst"),
        word(t.air, "Air"),
    ])
}

/// The dB scale above the meters, aligned to `meter_bar` columns.
fn scale_row(width: usize) -> Line<'static> {
    let mut row = vec![' '; width];
    for mark in [-48.0, -24.0, -12.0, -6.0, -3.0, 0.0] {
        let text = if mark == 0.0 {
            "0".to_string()
        } else {
            format!("{mark:.0}")
        };
        let end = meter_col(mark, width);
        let start = end.saturating_sub(text.chars().count());
        if start == 0 && mark != 0.0 && end < text.len() {
            continue;
        }
        // Skip a label that would overwrite its right-hand neighbour.
        if row[start..end].iter().any(|&c| c != ' ') {
            continue;
        }
        for (slot, ch) in row[start..end].iter_mut().zip(text.chars()) {
            *slot = ch;
        }
    }
    Line::from(vec![
        Span::raw(" ".repeat(24)),
        Span::styled(row.into_iter().collect::<String>(), secondary()),
    ])
}

/// The Overview body when the card is found but its controls do not open:
/// the sentence, then what to try for that reason.
fn unopened_help(u: &Unopened) -> String {
    let hint = match u.error.kind {
        ControlError::DeviceMissing => {
            "- Inside a sandbox (a coding agent's, a container, a Flatpak), run \
             scarlett-tui outside it, or give the sandbox /dev/snd."
        }
        ControlError::PermissionDenied => {
            "- Check that your user may use audio devices (a local login session, \
             or the audio group), and that no sandbox blocks /dev/snd."
        }
        ControlError::Other => "- The event log has ALSA's own error.",
    };
    format!("{}\n{hint}\nPress 'r' to rescan.", u.sentence())
}

/// What to do about a card with no mixer controls: only the lines that can
/// apply to this model, or all of them when its USB ID is not in the table.
/// Names files and settings, never a command to run. Fits 80 columns.
fn no_mixer_help(card: &CardEntry) -> String {
    let driver = mixer_driver(&card.usb_id);
    let any = driver == MixerDriver::Unknown;
    let mut parts =
        vec!["The interface is connected, but it has no mixer controls yet.".to_string()];
    if any || driver == MixerDriver::Scarlett2 {
        let option = scarlett2_option(&card.usb_id);
        parts.push(format!(
            "If the kernel log says \"Mixer Driver disabled\", the driver is off:\n\
             1. Put this line in a file in /etc/modprobe.d/, such as scarlett.conf:\n\n   \
             {option}\n\n\
             2. Restart the machine, or reload the snd-usb-audio module.\n\n\
             If the log does not say that, this kernel may be too old for this model."
        ));
    }
    if driver == MixerDriver::Fcp {
        parts.push(
            "This model uses the FCP driver (Linux 6.14 or newer): its controls appear\n\
             only while the fcp-server program runs."
                .into(),
        );
    }
    if any {
        parts.push(
            "Scarlett 16i16, 18i16 and 18i20 4th Gen (FCP driver, Linux 6.14 or newer):\n\
             the controls appear only while the fcp-server program runs."
                .into(),
        );
    }
    if any || driver == MixerDriver::Gen1 {
        parts.push("Scarlett 1st Gen is not supported: its driver has different controls.".into());
    }
    if driver != MixerDriver::Gen1 {
        parts.push("Press 'r' to rescan once the mixer controls are there.".into());
    }
    parts.join("\n\n")
}

/// Tabs 2 to 4 while the card has no mixer controls: say that, not what the
/// model has or lacks, which nothing here can know.
pub(super) fn render_no_mixer(f: &mut Frame, area: Rect, title: &'static str) {
    let lines = vec![
        Line::from(vec![
            Span::styled(
                "▲ Mixer unavailable: ",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("the interface has no mixer controls yet."),
        ]),
        Line::from("Tab 1 says what to do (press 1)."),
    ];
    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .border_style(decoration())
        .title_style(title_style());
    f.render_widget(Paragraph::new(lines).block(block), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alsa_ctl::OpenError;
    use crate::model::fixtures::model_4i4;
    use crate::ui::Tab;
    use crate::ui::tests::{press, render_to_buffer, row_text, screen_text};
    use crossterm::event::KeyCode;

    /// docs/DESIGN.md "Layout: Overview": meters only, at every width.
    #[test]
    fn overview_is_meters_only() {
        let app = App::for_test(Some(model_4i4()));
        for (w, h) in [(95, 30), (160, 36)] {
            let screen = screen_text(&render_to_buffer(&app, w, h));
            assert!(screen.contains(" Meters "), "{screen}");
            assert!(!screen.contains("Status & Signal Path"), "{screen}");
            assert!(!screen.contains("Outputs & Routing"), "{screen}");
        }
    }

    #[test]
    fn overview_rows_carry_source_and_muted() {
        let mut model = model_4i4();
        let (route_label, mute_id) = model
            .routes
            .iter()
            .filter(|r| r.group == RouteGroup::AnalogueOut)
            .find_map(|r| {
                let out = model.outputs.iter().find(|o| o.index == r.channel)?;
                Some((r.label.clone(), out.mute_numid?))
            })
            .expect("fixture has an analogue output with a mute switch");
        model.meter_channels = vec![crate::model::MeterChannel {
            meter_index: 0,
            label: route_label.clone(),
            source: "PCM 1".into(),
            group: RouteGroup::AnalogueOut,
        }];
        let mut app = App::for_test(Some(model));
        app.meter_raw = vec![100];
        let find = |app: &App| {
            let buf = render_to_buffer(app, 95, 30);
            (0..30)
                .map(|y| row_text(&buf, y))
                .find(|r| r.contains(&truncate(&route_label, 22)))
                .expect("meter row")
        };
        let row = find(&app);
        assert!(row.contains("← PCM 1") && !row.contains("MUTED"), "{row:?}");

        app.model
            .as_mut()
            .unwrap()
            .controls
            .get_mut(&mute_id)
            .unwrap()
            .values = vec![1];
        let row = find(&app);
        assert!(row.contains("MUTED") && !row.contains("←"), "{row:?}");
    }

    #[test]
    fn overview_tags_input_rows_with_48v_inst_air() {
        let mut app = App::for_test(Some(crate::model::fixtures::model_demo()));
        app.meter_raw = vec![100; 18];
        let rows = |app: &App| {
            let buf = render_to_buffer(app, 95, 30);
            (0..30)
                .filter_map(|y| {
                    let r = row_text(&buf, y);
                    let x = r.find("48V")?;
                    // 48V is a reversed badge, not colour alone.
                    let col = r[..x].chars().count() as u16;
                    assert!(buf[(col, y)].modifier.contains(Modifier::REVERSED));
                    Some(r)
                })
                .collect::<Vec<_>>()
        };
        let tagged = rows(&app);
        // Header badge plus Mix In 1, Mix In 2, Rec 1 and Rec 2.
        assert_eq!(tagged.len(), 5, "{tagged:#?}");
        let rec1 = tagged
            .iter()
            .find(|r| r.contains("← Analogue 1") && r.contains("Rec"))
            .expect("Rec 1 row");
        assert!(rec1.contains("48V  Inst Air"), "{rec1:?}");
        let rec2 = tagged
            .iter()
            .find(|r| r.contains("← Analogue 2") && r.contains("Rec"))
            .expect("Rec 2 row");
        assert!(!rec2.contains("Inst") && !rec2.contains("Air"), "{rec2:?}");

        // 48V off: Inst and Air remain; no row but the header loses its badge.
        app.model
            .as_mut()
            .unwrap()
            .controls
            .get_mut(&20)
            .unwrap()
            .values = vec![0];
        assert!(rows(&app).is_empty());
        let screen = screen_text(&render_to_buffer(&app, 95, 30));
        assert!(screen.contains(" Inst Air  ← Analogue 1"), "{screen}");
    }

    #[test]
    fn overview_keys_never_arm_or_write() {
        let mut app = App::for_test(Some(model_4i4()));
        for code in [' ', '0', 'm', 'x', '+', '-', '{', '}', 'h', 'l', 'H', 'L'] {
            press(&mut app, KeyCode::Char(code));
            assert!(app.armed.is_none() && app.status_msg.is_empty(), "{code}");
        }
        press(&mut app, KeyCode::Enter);
        assert!(app.armed.is_none() && app.route_picker.is_none());
    }

    #[test]
    fn wide_overview_uses_two_columns_only_when_one_overflows() {
        let mut model = model_4i4();
        model.meter_channels.clear();
        for (i, group) in [RouteGroup::AnalogueOut, RouteGroup::MixerIn]
            .into_iter()
            .enumerate()
        {
            for j in 0..25 {
                model.meter_channels.push(crate::model::MeterChannel {
                    meter_index: i * 25 + j,
                    label: format!("Ch {i}-{j:02}"),
                    source: String::new(),
                    group,
                });
            }
        }
        let mut app = App::for_test(Some(model));
        app.meter_raw = vec![100; 50];
        // 160 columns: both groups fit side by side, nothing hidden.
        let wide = screen_text(&render_to_buffer(&app, 160, 36));
        assert!(
            wide.contains("Ch 0-24") && wide.contains("Ch 1-24"),
            "{wide}"
        );
        assert!(!wide.contains(" more"), "{wide}");
        let top = wide
            .lines()
            .find(|l| l.contains("Ch 0-00"))
            .expect("first row");
        assert!(top.contains("Ch 1-00"), "groups share a row: {top:?}");
        // 95 columns: one column, and the overflow is counted.
        let narrow = screen_text(&render_to_buffer(&app, 95, 30));
        assert!(
            narrow.contains("↓ ") && narrow.contains(" more"),
            "{narrow}"
        );
    }

    #[test]
    fn clip_latches_shows_badges_and_clears_with_shift_c() {
        let mut app = App::for_test(Some(model_4i4()));
        let now = Instant::now();
        app.ingest_meters(vec![4095, 0], now);
        app.ingest_meters(vec![0, 0], now);
        assert!(app.clips.get(0), "latch holds after the level drops");
        let buf = render_to_buffer(&app, 95, 30);
        assert!(row_text(&buf, 0).contains("CLIP"), "header badge");
        let screen: String = (0..30).map(|y| row_text(&buf, y)).collect();
        assert_eq!(screen.matches("CLIP").count(), 2, "header + one meter row");

        app.tab = Tab::Matrix; // C works from any tab
        press(&mut app, KeyCode::Char('C'));
        assert!(!app.clips.any());
        let buf = render_to_buffer(&app, 95, 30);
        assert!(!row_text(&buf, 1).contains("CLIP"));
    }

    #[test]
    fn output_rows_latch_only_at_full_scale() {
        // model_4i4: meter 0 is Analogue Output 1, meter 1 is Mixer Input 1.
        let mut app = App::for_test(Some(model_4i4()));
        let hot = (4095.0 * 10f64.powf(-0.5 / 20.0)).round() as i64;
        app.ingest_meters(vec![hot, hot], Instant::now());
        assert!(!app.clips.get(0), "mastered playback on an output");
        assert!(app.clips.get(1), "a mixer input keeps the −1 dBFS warning");
        let buf = render_to_buffer(&app, 95, 30);
        let screen: String = (0..30).map(|y| row_text(&buf, y)).collect();
        assert_eq!(screen.matches("CLIP").count(), 2, "header + mixer row");
        app.ingest_meters(vec![4095, 0], Instant::now());
        assert!(app.clips.get(0), "full scale on an output latches");
    }

    #[test]
    fn peak_tick_holds_inside_the_bar() {
        let spans = meter_bar(-96.0, -6.0, 40);
        let bar: String = spans.iter().map(|s| s.content.to_string()).collect();
        assert_eq!(bar.chars().count(), 40);
        let tick = bar.chars().position(|c| c == '│').expect("tick drawn");
        assert_eq!(tick, meter_col(-6.0, 40) - 1);
        assert!(!bar.contains('█'));

        // Peak hold: falls after 1.5 s, not before.
        let mut app = App::for_test(Some(model_4i4()));
        let t0 = Instant::now();
        app.ingest_meters(vec![2048, 0], t0); // about −6 dBFS
        app.ingest_meters(vec![0, 0], t0 + Duration::from_millis(1400));
        assert!(app.meter_peak[0] > -7.0);
        app.ingest_meters(vec![0, 0], t0 + Duration::from_millis(1600));
        assert!(app.meter_peak[0] < -60.0);
    }

    #[test]
    fn meter_bar_colours_by_zone_and_scale_lines_up() {
        let spans = meter_bar(0.0, -96.0, 60);
        let colours: Vec<Color> = spans.iter().filter_map(|s| s.style.fg).collect();
        assert_eq!(colours, vec![Color::Green, Color::Yellow, Color::Red]);
        let scale: String = scale_row(60).spans[1].content.to_string();
        for mark in ["-48", "-24", "-12", "-6", "-3", "0"] {
            assert!(scale.contains(mark), "{scale:?}");
        }
        assert!(scale.trim_end().ends_with('0'));
    }

    #[test]
    fn overflowing_meters_say_how_many_are_hidden() {
        let mut model = model_4i4();
        for i in 2..40 {
            model.meter_channels.push(crate::model::MeterChannel {
                meter_index: i,
                label: format!("Meter {:02}", i + 1),
                source: String::new(),
                group: RouteGroup::Unknown,
            });
        }
        let mut app = App::for_test(Some(model));
        app.meter_raw = vec![100; 40];
        let buf = render_to_buffer(&app, 95, 30);
        let screen: String = (0..30).map(|y| row_text(&buf, y)).collect();
        assert!(
            screen.contains("↓ ") && screen.contains(" more"),
            "{screen}"
        );
    }

    /// A 4i4 (or another USB ID) whose driver gives no controls, as on a
    /// kernel with the Scarlett mixer driver switched off.
    fn no_mixer_app(usb_id: &str) -> App {
        let card = CardEntry {
            usb_id: usb_id.into(),
            generation: crate::alsa_ctl::focusrite_generation(usb_id).into(),
            ..model_4i4().card
        };
        let model = ScarlettModel::build(card, Default::default(), Vec::new());
        assert!(!model.has_mixer_controls());
        App::for_test(Some(model))
    }

    #[test]
    fn mixer_unavailable_page_names_this_cards_option_line() {
        let app = no_mixer_app("1235:8212");
        // The smallest supported size too: the line must stay in one piece.
        for (w, h) in [(95, 30), (80, 24)] {
            let text = screen_text(&render_to_buffer(&app, w, h));
            for want in [
                "Mixer Unavailable",
                "\"Mixer Driver disabled\"",
                "/etc/modprobe.d/",
                "options snd_usb_audio vid=0x1235 pid=0x8212 device_setup=1",
                "Restart the machine, or reload the snd-usb-audio module.",
                "Press 'r' to rescan",
            ] {
                assert!(text.contains(want), "{want:?} at {w}x{h} in\n{text}");
            }
            // Lines for other models, the inexact version, a privilege tool.
            for no in ["fcp-server", "1st Gen", "6.7", "sudo", "pkexec"] {
                assert!(!text.contains(no), "{no:?} in\n{text}");
            }
        }
    }

    #[test]
    fn mixer_unavailable_page_shows_only_lines_that_can_apply() {
        // USB ID → whether the option, fcp-server and 1st Gen lines show.
        for (usb, option, fcp, gen1) in [
            ("1235:8219", true, false, false),
            ("1235:8217", true, false, false),
            ("1235:821d", false, true, false),
            ("1235:800c", false, false, true),
            ("1235:ffff", true, true, true), // not in the table: all of them
        ] {
            for (w, h) in [(95, 30), (80, 24)] {
                let text = screen_text(&render_to_buffer(&no_mixer_app(usb), w, h));
                assert_eq!(text.contains("device_setup=1"), option, "{usb}\n{text}");
                assert_eq!(text.contains("fcp-server program"), fcp, "{usb}\n{text}");
                assert_eq!(text.contains("not supported"), gen1, "{usb}\n{text}");
                // The last line is never cut off.
                assert_eq!(
                    text.contains("Press 'r' to rescan"),
                    !gen1 || option,
                    "{usb}\n{text}"
                );
            }
        }
    }

    /// With the driver off nothing is known about the model, so tabs 2 to 4
    /// must not say what it lacks; with the mixer there, they still do.
    #[test]
    fn tabs_2_to_4_do_not_describe_the_model_while_the_mixer_is_unavailable() {
        let claims = [
            "No I/O or device controls",
            "does not expose a hardware routing",
            "has no internal Mix",
        ];
        let mut app = no_mixer_app("1235:8212");
        for tab in [Tab::IoDevice, Tab::Routing, Tab::Matrix] {
            app.tab = tab;
            let buf = render_to_buffer(&app, 95, 30);
            let text = screen_text(&buf);
            assert!(
                row_text(&buf, 3).contains("▲ Mixer unavailable: "),
                "{text}"
            );
            assert!(text.contains("Tab 1 says what to do"), "{text}");
            for claim in claims {
                assert!(!text.contains(claim), "{claim:?} in\n{text}");
            }
        }

        let mut model = model_4i4();
        model.routes.clear();
        model.matrix.mixes.clear();
        model.matrix.inputs.clear();
        model.matrix.cells.clear();
        let mut app = App::for_test(Some(model));
        for (tab, claim) in [(Tab::Routing, claims[1]), (Tab::Matrix, claims[2])] {
            app.tab = tab;
            let text = screen_text(&render_to_buffer(&app, 95, 30));
            assert!(text.contains(claim), "{text}");
            assert!(!text.contains("Mixer unavailable"), "{text}");
        }
    }

    /// A card found but not opened (a sandbox hiding /dev/snd, issue #56):
    /// the header names it with `✕` and words, and Overview says why and
    /// what to try, instead of "connect a Scarlett".
    #[test]
    fn a_card_that_cannot_be_opened_is_named_with_the_reason() {
        let mut app = App::for_test(None);
        let card = model_4i4().card;
        app.unopened = Some(Unopened {
            card: card.clone(),
            error: OpenError {
                kind: ControlError::DeviceMissing,
                detail: String::new(),
            },
        });
        let buf = render_to_buffer(&app, 95, 30);
        let header = row_text(&buf, 0);
        assert!(
            header.contains(&format!("✕ {} found, controls cannot be opened", card.name)),
            "{header:?}"
        );
        let words = screen_text(&buf)
            .split(|c: char| c.is_whitespace() || c == '│')
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let sentence = app.unopened.as_ref().unwrap().sentence();
        assert!(words.contains(&sentence), "{words}");
        assert!(words.contains("give the sandbox /dev/snd"), "{words}");
        assert!(!words.contains("Connect a Focusrite"), "{words}");
    }
}
