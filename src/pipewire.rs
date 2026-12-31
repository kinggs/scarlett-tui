use crate::alsa_ctl::CardEntry;
use crate::log::{self, Component::Pipewire};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const PW_LINK_TIMEOUT: Duration = Duration::from_millis(500);
/// `pw-dump` prints the whole graph (about 300 KB on a desktop), so it gets
/// longer than `pw-link`. Measured at about 12 ms on one machine.
const PW_DUMP_TIMEOUT: Duration = Duration::from_millis(1000);

#[derive(Debug, Clone, Serialize)]
pub struct PwLink {
    pub id: u32,
    pub output_port: String,
    pub input_port: String,
    pub is_scarlett: bool,
}

/// Why a PipeWire tool gave no answer. `Display` is the full detail, for the
/// event log and `--snapshot`; the TUI words the kinds itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PwError {
    /// The program is not installed (or not on `PATH`).
    NotFound(String),
    TimedOut(String),
    /// It could not be started or waited for, or it ended with an error.
    Failed(String),
}

impl std::fmt::Display for PwError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (Self::NotFound(s) | Self::TimedOut(s) | Self::Failed(s)) = self;
        f.write_str(s)
    }
}

fn run_bounded(program: &str, args: &[&str], timeout: Duration) -> Result<String, PwError> {
    let mut child = Command::new(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            let detail = format!("failed to run {program}: {e}");
            match e.kind() {
                std::io::ErrorKind::NotFound => PwError::NotFound(detail),
                _ => PwError::Failed(detail),
            }
        })?;

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();

    let out_thread = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut s) = stdout_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });
    let err_thread = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut s) = stderr_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_thread.join();
                    let _ = err_thread.join();
                    return Err(PwError::TimedOut(format!("{program} timed out")));
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = out_thread.join();
                let _ = err_thread.join();
                return Err(PwError::Failed(format!("{program} wait failed: {e}")));
            }
        }
    };

    let stdout = out_thread.join().unwrap_or_default();
    let stderr = err_thread.join().unwrap_or_default();
    if !status.success() {
        return Err(PwError::Failed(
            String::from_utf8_lossy(&stderr).trim().to_string(),
        ));
    }
    Ok(String::from_utf8_lossy(&stdout).into_owned())
}

/// Whether the last `pw-link -l` of this process got no answer.
static UNAVAILABLE: AtomicBool = AtomicBool::new(false);

/// The links, asked of `pw-link`. The daemon asks every few seconds for as
/// long as it runs, and a machine without PipeWire is normal, so the event
/// log gets a line when PipeWire stops answering and one when it answers
/// again, not one for each failure.
pub fn list_links_for_card(card: Option<&CardEntry>) -> Result<Vec<PwLink>, PwError> {
    list_links_with("pw-link", &UNAVAILABLE, card)
}

fn list_links_with(
    program: &str,
    unavailable: &AtomicBool,
    card: Option<&CardEntry>,
) -> Result<Vec<PwLink>, PwError> {
    let answer = run_bounded(program, &["-l", "-I"], PW_LINK_TIMEOUT);
    let was_unavailable = unavailable.swap(answer.is_err(), Ordering::Relaxed);
    match &answer {
        Err(e) if !was_unavailable => {
            let why = match e {
                PwError::NotFound(_) => "pw-link not found".into(),
                PwError::TimedOut(_) => "pw-link timed out".into(),
                PwError::Failed(detail) => format!("pw-link failed: {detail}"),
            };
            log::warn(Pipewire, &format!("PipeWire not available: {why}"));
        }
        Ok(_) if was_unavailable => log::info(Pipewire, "PipeWire answers again"),
        _ => {}
    }
    Ok(parse_pw_links_for_card(&answer?, card))
}

/// A PipeWire port or node name belongs to a Focusrite interface, and to
/// `card` when one is given (by its model tokens, e.g. "4i4").
pub(crate) fn port_matches_focusrite(port: &str, card: Option<&CardEntry>) -> bool {
    let lower = port.to_ascii_lowercase();
    let generic_focusrite = lower.contains("focusrite")
        || lower.contains("scarlett")
        || lower.contains("clarett")
        || lower.contains("vocaster");
    if !generic_focusrite {
        return false;
    }
    let Some(card) = card else {
        return true;
    };

    // Match model tokens (e.g. "4i4", "2i2", "18i20", "clarett", "vocaster") so
    // multiple Focusrite interfaces on the same host filter to the active card.
    let norm_port = lower.replace(['-', ' '], "_");
    let tokens: Vec<String> = card
        .name
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| {
            t.len() >= 2
                && !matches!(
                    *t,
                    "usb" | "focusrite" | "audio" | "gen" | "2nd" | "3rd" | "4th"
                )
        })
        .map(String::from)
        .collect();

    if tokens.is_empty() {
        return true;
    }
    tokens.iter().all(|tok| norm_port.contains(tok))
}

fn parse_pw_links_for_card(text: &str, card: Option<&CardEntry>) -> Vec<PwLink> {
    let mut links = Vec::new();
    let mut current_port: Option<String> = None;

    for raw in text.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((left, right)) = trimmed.split_once("|->") {
            if let Some(ref src) = current_port {
                let link_id = left.trim().parse::<u32>().unwrap_or(0);
                let dst = right
                    .trim()
                    .split_once(char::is_whitespace)
                    .map(|(_, name)| name.trim().to_string())
                    .unwrap_or_else(|| right.trim().to_string());
                if link_id > 0 {
                    let is_scarlett =
                        port_matches_focusrite(src, card) || port_matches_focusrite(&dst, card);
                    links.push(PwLink {
                        id: link_id,
                        output_port: src.clone(),
                        input_port: dst,
                        is_scarlett,
                    });
                }
            }
        } else if trimmed.contains("|<-") {
            // Reverse direction duplicate of the same link; ignore.
        } else {
            // Port header line (ID may be right-aligned with leading spaces):
            // "  77 alsa_input.usb-Focusrite_..."
            let port_name = trimmed
                .split_once(char::is_whitespace)
                .map(|(_, name)| name.trim().to_string())
                .unwrap_or_else(|| trimmed.to_string());
            current_port = Some(port_name);
        }
    }

    // Sort active Focusrite card links first, then by output/input port name.
    links.sort_by(|a, b| {
        b.is_scarlett
            .cmp(&a.is_scarlett)
            .then_with(|| a.output_port.cmp(&b.output_port))
            .then_with(|| a.input_port.cmp(&b.input_port))
    });
    links
}

/// A PipeWire software volume, read from a node's `Props` param.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PwVolume {
    /// Linear amplitude gain: the node's `volume` times its loudest entry in
    /// `channelVolumes`. 1.0 is unity.
    pub linear: f64,
    pub muted: bool,
}

/// How a volume compares with 100%, already formatted for display.
#[derive(Debug, Clone, PartialEq)]
pub enum VolumeLevel {
    /// Rounds to 100%: nothing to show.
    Unity,
    /// Below 100%, e.g. `80% (-5.8 dB)`.
    Below(String),
    /// Above 100%, e.g. `107% (+1.8 dB)`. Can clip.
    Above(String),
}

impl PwVolume {
    /// The percentage `wpctl` and `pactl` show. PipeWire stores linear gain;
    /// the user-facing scale is its cube root.
    pub fn percent(&self) -> f64 {
        self.linear.max(0.0).cbrt() * 100.0
    }

    /// Gain in dB: 20·log10(linear), which equals 60·log10(percent / 100).
    pub fn db(&self) -> f64 {
        20.0 * self.linear.log10()
    }

    /// Compare with 100% at the whole-percent precision the label shows.
    pub fn level(&self) -> VolumeLevel {
        let pct = self.percent().round();
        if pct == 100.0 {
            return VolumeLevel::Unity;
        }
        let db = if self.linear > 0.0 {
            format!("{:+.1} dB", self.db())
        } else {
            "-∞ dB".to_string()
        };
        let text = format!("{pct:.0}% ({db})");
        if pct > 100.0 {
            VolumeLevel::Above(text)
        } else {
            VolumeLevel::Below(text)
        }
    }
}

/// One of the Scarlett's PipeWire sinks.
#[derive(Debug, Clone, PartialEq)]
pub struct PwSink {
    /// The profile's name for this sink, e.g. `pro-output-0` or
    /// `analog-surround-40`; shown only when the card has more than one.
    pub name: String,
    pub volume: PwVolume,
}

/// The PipeWire software state upstream of the Scarlett that changes levels.
/// Read-only; `None` from [`query_card_state`] means "no information".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PwCardState {
    /// The card's active profile, e.g. "Pro Audio".
    pub profile: Option<String>,
    pub sinks: Vec<PwSink>,
    /// Link id → volume of the stream at the other end of a link to one of
    /// the Scarlett's nodes. Link ids are the same ones `pw-link -I` prints.
    pub stream_volumes: HashMap<u32, PwVolume>,
}

/// Run `pw-dump` with a timeout and read the Scarlett's profile and volumes.
/// Any failure (no `pw-dump`, no PipeWire, a timeout, an unknown shape)
/// returns `None`, so the caller shows nothing extra.
pub fn query_card_state(card: Option<&CardEntry>) -> Option<PwCardState> {
    let text = run_bounded("pw-dump", &[], PW_DUMP_TIMEOUT).ok()?;
    parse_pw_dump_for_card(&text, card)
}

fn props(obj: &Value) -> Option<&serde_json::Map<String, Value>> {
    obj.get("info")?.get("props")?.as_object()
}

fn prop_str<'a>(obj: &'a Value, key: &str) -> Option<&'a str> {
    props(obj)?.get(key)?.as_str()
}

/// An integer property; older PipeWire versions print some as strings.
fn prop_u64(obj: &Value, key: &str) -> Option<u64> {
    let v = props(obj)?.get(key)?;
    v.as_u64().or_else(|| v.as_str()?.trim().parse().ok())
}

fn obj_type(obj: &Value) -> &str {
    obj.get("type").and_then(Value::as_str).unwrap_or("")
}

fn obj_id(obj: &Value) -> Option<u64> {
    obj.get("id")?.as_u64()
}

fn first_param<'a>(obj: &'a Value, name: &str) -> Option<&'a Value> {
    obj.get("info")?
        .get("params")?
        .get(name)?
        .as_array()?
        .first()
}

/// The volume in a node's `Props` param. Nodes list several `Props`
/// objects; the one with `channelVolumes` is the mixer's.
fn node_volume(obj: &Value) -> Option<PwVolume> {
    let list = obj.get("info")?.get("params")?.get("Props")?.as_array()?;
    let p = list.iter().find(|p| p.get("channelVolumes").is_some())?;
    let channels: Vec<f64> = p
        .get("channelVolumes")?
        .as_array()?
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    let loudest = channels.iter().copied().reduce(f64::max)?;
    let main = p.get("volume").and_then(Value::as_f64).unwrap_or(1.0);
    let linear = main * loudest;
    if !linear.is_finite() || linear < 0.0 {
        return None;
    }
    let muted = p.get("mute").and_then(Value::as_bool).unwrap_or(false);
    Some(PwVolume { linear, muted })
}

/// Find the card's PipeWire device: by ALSA card number when PipeWire gives
/// one, else by the same Focusrite name match the link list uses. Exactly
/// one match or none, so two interfaces never get mixed up.
fn find_device<'a>(objs: &'a [Value], card: Option<&CardEntry>) -> Option<&'a Value> {
    let devices: Vec<&Value> = objs
        .iter()
        .filter(|o| obj_type(o).ends_with(":Device"))
        .filter(|o| prop_str(o, "media.class") == Some("Audio/Device"))
        .collect();
    let card_no = |d: &Value| prop_u64(d, "api.alsa.card").or_else(|| prop_u64(d, "alsa.card"));
    if let Some(c) = card {
        let by_index: Vec<&Value> = devices
            .iter()
            .copied()
            .filter(|d| card_no(d) == Some(u64::from(c.index)))
            .collect();
        if by_index.len() == 1 {
            return by_index.first().copied();
        }
        if !by_index.is_empty() {
            return None;
        }
    }
    let by_name: Vec<&Value> = devices
        .iter()
        .copied()
        .filter(|d| card.is_none() || card_no(d).is_none())
        .filter(|d| prop_str(d, "device.name").is_some_and(|n| port_matches_focusrite(n, card)))
        .collect();
    if by_name.len() == 1 {
        by_name.first().copied()
    } else {
        None
    }
}

fn parse_pw_dump_for_card(text: &str, card: Option<&CardEntry>) -> Option<PwCardState> {
    let root: Value = serde_json::from_str(text).ok()?;
    let objs = root.as_array()?;
    let device = find_device(objs, card)?;
    let device_id = obj_id(device)?;

    let profile = first_param(device, "Profile").and_then(|p| {
        p.get("description")
            .or_else(|| p.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
    });

    let nodes: HashMap<u64, &Value> = objs
        .iter()
        .filter(|o| obj_type(o).ends_with(":Node"))
        .filter_map(|o| Some((obj_id(o)?, o)))
        .collect();
    let mut card_nodes: Vec<(u64, &Value)> = nodes
        .iter()
        .filter(|(_, n)| prop_u64(n, "device.id") == Some(device_id))
        .map(|(id, n)| (*id, *n))
        .collect();
    card_nodes.sort_by_key(|(id, _)| *id);

    let sinks = card_nodes
        .iter()
        .filter(|(_, n)| prop_str(n, "media.class") == Some("Audio/Sink"))
        .filter_map(|(id, n)| {
            let name = prop_str(n, "device.profile.name")
                .map(String::from)
                .unwrap_or_else(|| format!("#{id}"));
            Some(PwSink {
                name,
                volume: node_volume(n)?,
            })
        })
        .collect();

    let is_card_node = |id: u64| card_nodes.iter().any(|(n, _)| *n == id);
    let stream_volume = |id: u64| {
        let n = nodes.get(&id)?;
        prop_str(n, "media.class")?
            .starts_with("Stream/")
            .then_some(())?;
        node_volume(n)
    };
    let mut stream_volumes = HashMap::new();
    for link in objs.iter().filter(|o| obj_type(o).ends_with(":Link")) {
        let info = link.get("info");
        let end = |key: &str| info?.get(key)?.as_u64();
        let (Some(link_id), Some(out_node), Some(in_node)) =
            (obj_id(link), end("output-node-id"), end("input-node-id"))
        else {
            continue;
        };
        let other = if is_card_node(in_node) {
            out_node
        } else if is_card_node(out_node) {
            in_node
        } else {
            continue;
        };
        if let (Ok(link_id), Some(v)) = (u32::try_from(link_id), stream_volume(other)) {
            stream_volumes.insert(link_id, v);
        }
    }

    Some(PwCardState {
        profile,
        sinks,
        stream_volumes,
    })
}

pub fn disconnect_link(link_id: u32) -> Result<(), PwError> {
    let id_str = link_id.to_string();
    // The link number only: port names can carry application names.
    match run_bounded("pw-link", &["-d", &id_str], PW_LINK_TIMEOUT) {
        Ok(_) => {
            log::info(Pipewire, &format!("disconnected link #{link_id}"));
            Ok(())
        }
        Err(e) => {
            log::warn(Pipewire, &format!("pw-link -d {link_id} failed: {e}"));
            Err(e)
        }
    }
}

pub fn short_port(port: &str) -> String {
    if let Some((node, chan)) = port.split_once(':') {
        let lower = node.to_ascii_lowercase();
        let family = if lower.contains("scarlett") {
            Some("Scarlett")
        } else if lower.contains("clarett") {
            Some("Clarett")
        } else if lower.contains("vocaster") {
            Some("Vocaster")
        } else {
            None
        };
        let short_node = if let Some(fam) = family {
            if node.starts_with("alsa_input.") {
                format!("{fam} In")
            } else if node.starts_with("alsa_output.") {
                format!("{fam} Out")
            } else {
                node.to_string()
            }
        } else if node.starts_with("alsa_output.") || node.starts_with("alsa_input.") {
            node.rsplit('.').next().unwrap_or(node).to_string()
        } else {
            node.to_string()
        };
        format!("{short_node}:{chan}")
    } else {
        port.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The daemon asks every 3 s. `true` and `false` stand in for a
    /// `pw-link` that answers and one that fails.
    #[test]
    fn the_log_gets_pipewire_going_and_returning_not_every_failure() {
        const MISSING: &str = "scarlett-tui-no-such-program";
        let unavailable = AtomicBool::new(false);
        let logged = |programs: &[&str]| {
            log::capture::start();
            for p in programs {
                let _ = list_links_with(p, &unavailable, None);
            }
            log::capture::take()
        };
        assert!(
            logged(&["true", "true"]).is_empty(),
            "answering is no event"
        );
        assert_eq!(
            logged(&[MISSING, MISSING, "false", MISSING]),
            ["WARN pipewire: PipeWire not available: pw-link not found"],
            "one line, whatever the later failures are"
        );
        assert_eq!(
            logged(&["true", "true"]),
            ["INFO pipewire: PipeWire answers again"]
        );
        let again = logged(&["false", "false"]);
        assert_eq!(again.len(), 1, "a later loss is a new event: {again:?}");
        assert!(again[0].contains("not available: pw-link failed"));
    }

    /// The kinds the TUI words, and the detail the log and `--snapshot`
    /// print, which other readers already see.
    #[test]
    fn a_tool_that_gives_no_answer_says_which_way() {
        let missing = run_bounded("scarlett-tui-no-such-program", &[], PW_LINK_TIMEOUT);
        let e = missing.unwrap_err();
        assert!(matches!(e, PwError::NotFound(_)), "{e:?}");
        assert!(
            e.to_string()
                .starts_with("failed to run scarlett-tui-no-such-program: "),
            "{e}"
        );
        let e = run_bounded("sleep", &["5"], Duration::from_millis(50)).unwrap_err();
        assert_eq!(e, PwError::TimedOut("sleep timed out".into()));
        let e = run_bounded("false", &[], Duration::from_secs(2)).unwrap_err();
        assert_eq!(e, PwError::Failed(String::new()));
    }

    #[test]
    fn parses_pw_link_l_i_output_and_filters_by_card() {
        let sample = "\
  77 alsa_input.usb-Focusrite_Scarlett_4i4_USB_TEST-00.analog-surround-21:capture_FR
 106   |->   68 alsa_output.usb-Focusrite_Scarlett_4i4_USB_TEST-00.analog-surround-40:playback_FL
 127   |->   69 alsa_output.usb-Focusrite_Scarlett_4i4_USB_TEST-00.analog-surround-40:playback_FR
  88 alsa_input.usb-Focusrite_Vocaster_Two_USB_TEST-00.analog-stereo:capture_FL
 201   |->   90 alsa_output.usb-Focusrite_Vocaster_Two_USB_TEST-00.analog-stereo:playback_FL
";
        let card_4i4 = CardEntry {
            index: 1,
            alsa_id: "USB".into(),
            name: "Scarlett 4i4 USB".into(),
            usb_id: "1235:8212".into(),
            generation: "Gen 3".into(),
        };
        let links = parse_pw_links_for_card(sample, Some(&card_4i4));
        assert_eq!(links.len(), 3);
        assert_eq!(links.iter().filter(|l| l.is_scarlett).count(), 2);
        assert_eq!(links[0].id, 106);
        assert_eq!(short_port(&links[0].output_port), "Scarlett In:capture_FR");
        assert_eq!(short_port(&links[0].input_port), "Scarlett Out:playback_FL");

        let card_vocaster = CardEntry {
            index: 2,
            alsa_id: "Vocaster".into(),
            name: "Vocaster Two USB".into(),
            usb_id: "1235:8217".into(),
            generation: "Vocaster".into(),
        };
        let v_links = parse_pw_links_for_card(sample, Some(&card_vocaster));
        assert_eq!(v_links.iter().filter(|l| l.is_scarlett).count(), 1);
        assert_eq!(
            short_port(&v_links[0].output_port),
            "Vocaster In:capture_FL"
        );
    }

    /// PipeWire node names carry the interface's USB serial (`TEST` in these
    /// samples). What the TUI shows of a link never does: a Focusrite node
    /// becomes "Scarlett In" / "Scarlett Out", any other ALSA node its profile.
    #[test]
    fn shown_port_names_drop_the_node_name_and_its_serial() {
        for port in [
            "alsa_input.usb-Focusrite_Scarlett_4i4_USB_TEST-00.analog-surround-21:capture_FR",
            "alsa_output.usb-Focusrite_Scarlett_4i4_USB_TEST-00.pro-output-0:playback_FL",
            "alsa_output.usb-Focusrite_Vocaster_Two_USB_TEST-00.analog-stereo:playback_FL",
            "alsa_output.usb-Other_Brand_DAC_TEST-00.analog-stereo:playback_FL",
        ] {
            let shown = short_port(port);
            assert!(
                !shown.contains("TEST") && !shown.contains("usb-"),
                "{port} shows as {shown}"
            );
        }
        // The `pw-dump` fixture names its nodes with `TEST` too.
        assert!(PRO_AUDIO_DUMP.contains("TEST"));
        let state = parse_pw_dump_for_card(PRO_AUDIO_DUMP, Some(&card_4i4())).unwrap();
        let shown = format!("{:?} {:?}", state.profile, state.sinks);
        assert!(!shown.contains("TEST"), "{shown}");
    }

    /// A missing, failing or hung program is an error, never empty output,
    /// so `--json` can tell "PipeWire unreachable" from "no links".
    #[test]
    fn a_missing_failing_or_hung_program_is_an_error() {
        let t = Duration::from_millis(200);
        assert!(run_bounded("scarlett-tui-no-such-program", &[], t).is_err());
        assert!(run_bounded("false", &[], Duration::from_secs(2)).is_err());
        let e = run_bounded("sleep", &["5"], t).unwrap_err();
        assert!(e.to_string().contains("timed out"), "{e}");
    }

    /// `pw-dump` from PipeWire 1.6.9 with a Scarlett 4i4 3rd Gen on Pro Audio
    /// and one browser stream playing to it, trimmed to the objects the parser
    /// reads. Scrubbed: the serial in node and device names is `TEST`, the
    /// application is `Example App`, the monitor model is neutral, and host,
    /// user, machine id, sysfs and bus paths, `device.serial` and
    /// `object.path` are dropped.
    const PRO_AUDIO_DUMP: &str = include_str!("../tests/fixtures/pw-dump/4i4-pro-audio.json");

    fn card_4i4() -> CardEntry {
        CardEntry {
            index: 1,
            alsa_id: "USB".into(),
            name: "Scarlett 4i4 USB".into(),
            usb_id: "1235:8212".into(),
            generation: "Gen 3".into(),
        }
    }

    /// The fixture with one node's mixer `Props` changed.
    fn dump_with(node_id: u64, volume: f64, channel: f64, mute: bool) -> String {
        let mut root: Value = serde_json::from_str(PRO_AUDIO_DUMP).unwrap();
        for obj in root.as_array_mut().unwrap() {
            if obj["id"] == node_id {
                let p = &mut obj["info"]["params"]["Props"][0];
                p["volume"] = volume.into();
                p["mute"] = mute.into();
                for c in p["channelVolumes"].as_array_mut().unwrap() {
                    *c = channel.into();
                }
            }
        }
        root.to_string()
    }

    #[test]
    fn reads_profile_sink_and_stream_volume_from_real_dump() {
        let state = parse_pw_dump_for_card(PRO_AUDIO_DUMP, Some(&card_4i4())).unwrap();
        assert_eq!(state.profile.as_deref(), Some("Pro Audio"));
        assert_eq!(state.sinks.len(), 1, "the HDMI sink is another card");
        assert_eq!(state.sinks[0].name, "pro-output-0");
        assert_eq!(state.sinks[0].volume.level(), VolumeLevel::Unity);
        // Both of the stream's port links, by the ids `pw-link -I` prints.
        let mut ids: Vec<u32> = state.stream_volumes.keys().copied().collect();
        ids.sort();
        assert_eq!(ids, vec![114, 154]);
        // 0.994406 linear is what pactl shows as "65414 / 100% / -0.05 dB".
        let v = state.stream_volumes[&154];
        assert!((v.percent() - 99.81).abs() < 0.01, "{}", v.percent());
        assert!((v.db() - -0.049).abs() < 0.001, "{}", v.db());
        assert_eq!(v.level(), VolumeLevel::Unity);
    }

    #[test]
    fn volume_labels_follow_the_cubic_scale() {
        let at = |pct: f64| PwVolume {
            linear: (pct / 100.0).powi(3),
            muted: false,
        };
        assert_eq!(
            at(107.0).level(),
            VolumeLevel::Above("107% (+1.8 dB)".into())
        );
        assert_eq!(at(80.0).level(), VolumeLevel::Below("80% (-5.8 dB)".into()));
        assert_eq!(at(100.0).level(), VolumeLevel::Unity);
        assert_eq!(at(100.4).level(), VolumeLevel::Unity);
        assert_eq!(at(0.0).level(), VolumeLevel::Below("0% (-∞ dB)".into()));
    }

    #[test]
    fn sink_and_stream_volumes_and_mute_come_from_props() {
        let sink_80 = dump_with(46, 1.0, 0.8f64.powi(3), true);
        let state = parse_pw_dump_for_card(&sink_80, Some(&card_4i4())).unwrap();
        assert_eq!(
            state.sinks[0].volume.level(),
            VolumeLevel::Below("80% (-5.8 dB)".into())
        );
        assert!(state.sinks[0].volume.muted);

        // `volume` multiplies `channelVolumes`.
        let stream_107 = dump_with(172, 1.07f64.powi(3), 1.0, false);
        let state = parse_pw_dump_for_card(&stream_107, Some(&card_4i4())).unwrap();
        assert_eq!(
            state.stream_volumes[&114].level(),
            VolumeLevel::Above("107% (+1.8 dB)".into())
        );
    }

    #[test]
    fn other_cards_and_unknown_shapes_give_no_information() {
        let mut other = card_4i4();
        other.index = 7;
        other.name = "Scarlett 18i20 USB".into();
        assert_eq!(parse_pw_dump_for_card(PRO_AUDIO_DUMP, Some(&other)), None);
        for junk in [
            "",
            "not json",
            "{}",
            "[]",
            "[1, \"x\", null]",
            "[{\"type\": 3}]",
        ] {
            assert_eq!(
                parse_pw_dump_for_card(junk, Some(&card_4i4())),
                None,
                "{junk}"
            );
        }
        // A truncated dump (killed by the timeout mid-write) is not JSON.
        let cut = &PRO_AUDIO_DUMP[..PRO_AUDIO_DUMP.len() / 2];
        assert_eq!(parse_pw_dump_for_card(cut, Some(&card_4i4())), None);
    }

    #[test]
    fn missing_params_mean_no_profile_and_no_volumes() {
        let mut root: Value = serde_json::from_str(PRO_AUDIO_DUMP).unwrap();
        for obj in root.as_array_mut().unwrap() {
            obj["info"].as_object_mut().map(|i| i.remove("params"));
        }
        let state = parse_pw_dump_for_card(&root.to_string(), Some(&card_4i4())).unwrap();
        assert_eq!(state.profile, None);
        assert!(state.sinks.is_empty());
        assert!(state.stream_volumes.is_empty());
    }

    #[test]
    fn device_found_by_name_when_no_card_number() {
        let mut root: Value = serde_json::from_str(PRO_AUDIO_DUMP).unwrap();
        for obj in root.as_array_mut().unwrap() {
            if let Some(p) = obj["info"]["props"].as_object_mut() {
                p.remove("alsa.card");
                p.remove("api.alsa.card");
            }
        }
        let state = parse_pw_dump_for_card(&root.to_string(), Some(&card_4i4())).unwrap();
        assert_eq!(state.profile.as_deref(), Some("Pro Audio"));
    }
}
