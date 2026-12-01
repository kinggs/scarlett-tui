//! Test-only reader for `alsactl store` state files.
//!
//! The files in `tests/fixtures/alsa-state/` are dumps of real devices from
//! alsa-scarlett-gui's `demo/` directory (see the README there). This module
//! turns one into the `Vec<AlsaControl>` that `AlsaCard::enumerate` would
//! return for that device, so `ScarlettModel::build` and the `--json`
//! snapshot run on every supported model without hardware.
//!
//! Only the subset of the alsa-lib configuration syntax that `alsactl store`
//! writes is handled: `key value`, `key { ... }`, single- or double-quoted
//! strings, `#` comments, and optional `=`, `;` and `,` separators.

use crate::alsa_ctl::{AlsaControl, CardEntry, ControlKind, StreamRateInfo, focusrite_generation};
use crate::model::ScarlettModel;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// One `state.<id> { ... }` block: the controls of one card.
#[derive(Debug)]
pub(crate) struct StateBlock {
    pub card_id: String,
    pub controls: Vec<AlsaControl>,
    /// Names of controls whose type the live code skips (BYTES, IEC958, ...).
    pub skipped: Vec<String>,
}

#[derive(Debug, PartialEq)]
enum Tok {
    Open,
    Close,
    Word(String),
}

#[derive(Debug)]
enum Node {
    Leaf(String),
    Tree(Vec<(String, Node)>),
}

impl Node {
    fn tree(&self) -> Option<&[(String, Node)]> {
        match self {
            Node::Tree(t) => Some(t),
            Node::Leaf(_) => None,
        }
    }
}

fn tokenize(text: &str) -> Result<Vec<Tok>, String> {
    let mut toks = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        match c {
            c if c.is_whitespace() || c == '=' || c == ';' || c == ',' => {
                chars.next();
            }
            '#' => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '{' => {
                chars.next();
                toks.push(Tok::Open);
            }
            '}' => {
                chars.next();
                toks.push(Tok::Close);
            }
            '\'' | '"' => {
                let quote = c;
                chars.next();
                let mut s = String::new();
                loop {
                    match chars.next() {
                        None => return Err("unterminated quoted string".into()),
                        Some(c) if c == quote => break,
                        Some('\\') => match chars.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some('r') => s.push('\r'),
                            Some(d @ '0'..='7') => {
                                let mut v = d.to_digit(8).unwrap_or(0);
                                for _ in 0..2 {
                                    match chars.peek().and_then(|c| c.to_digit(8)) {
                                        Some(n) => {
                                            v = v * 8 + n;
                                            chars.next();
                                        }
                                        None => break,
                                    }
                                }
                                s.push(char::from_u32(v).unwrap_or('?'));
                            }
                            Some(other) => s.push(other),
                            None => return Err("dangling escape".into()),
                        },
                        Some(c) => s.push(c),
                    }
                }
                toks.push(Tok::Word(s));
            }
            _ => {
                let mut s = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_whitespace() || "{}'\"#=;,".contains(c) {
                        break;
                    }
                    s.push(c);
                    chars.next();
                }
                toks.push(Tok::Word(s));
            }
        }
    }
    Ok(toks)
}

fn parse_tree(toks: &[Tok], pos: &mut usize, top: bool) -> Result<Vec<(String, Node)>, String> {
    let mut out = Vec::new();
    loop {
        let Some(tok) = toks.get(*pos) else {
            return if top {
                Ok(out)
            } else {
                Err("missing closing brace".into())
            };
        };
        *pos += 1;
        let key = match tok {
            Tok::Close if !top => return Ok(out),
            Tok::Close => return Err("unexpected closing brace".into()),
            Tok::Open => return Err("brace where a key was expected".into()),
            Tok::Word(k) => k.clone(),
        };
        match toks.get(*pos) {
            Some(Tok::Open) => {
                *pos += 1;
                out.push((key, Node::Tree(parse_tree(toks, pos, false)?)));
            }
            Some(Tok::Word(v)) => {
                *pos += 1;
                out.push((key, Node::Leaf(v.clone())));
            }
            _ => return Err(format!("key '{key}' has no value")),
        }
    }
}

/// `"value.3"` → `Some(3)` for prefix `"value"`.
fn indexed(key: &str, prefix: &str) -> Option<usize> {
    key.strip_prefix(prefix)?.strip_prefix('.')?.parse().ok()
}

fn leaf<'a>(tree: &'a [(String, Node)], key: &str) -> Option<&'a str> {
    tree.iter().find_map(|(k, n)| match n {
        Node::Leaf(v) if k == key => Some(v.as_str()),
        _ => None,
    })
}

fn indexed_leaves<'a>(tree: &'a [(String, Node)], prefix: &str) -> Vec<&'a str> {
    let mut m = BTreeMap::new();
    for (k, n) in tree {
        if let (Some(i), Node::Leaf(v)) = (indexed(k, prefix), n) {
            m.insert(i, v.as_str());
        }
    }
    m.into_values().collect()
}

/// `'0 - 127 (step 1)'` or `'0 - 36'` → `(0, 127)`.
fn parse_range(s: &str) -> Option<(i64, i64)> {
    let s = s.split('(').next()?.trim();
    let (lo, hi) = s.split_once(" - ")?;
    Some((lo.trim().parse().ok()?, hi.trim().parse().ok()?))
}

/// Parse every `state.<id>` block in an `alsactl store` file.
pub(crate) fn parse_state(text: &str) -> Result<Vec<StateBlock>, String> {
    let toks = tokenize(text)?;
    let mut pos = 0;
    let top = parse_tree(&toks, &mut pos, true)?;
    let mut blocks = Vec::new();
    for (key, node) in &top {
        // `state.USB { ... }` or the nested spelling `state { USB { ... } }`.
        let cards: Vec<(String, &Node)> = if let Some(id) = key.strip_prefix("state.") {
            vec![(id.to_string(), node)]
        } else if key == "state" {
            let tree = node.tree().ok_or("'state' is not a block")?;
            tree.iter().map(|(k, n)| (k.clone(), n)).collect()
        } else {
            return Err(format!("unexpected top-level key '{key}'"));
        };
        for (card_id, node) in cards {
            let tree = node
                .tree()
                .ok_or_else(|| format!("state.{card_id} is not a block"))?;
            blocks.push(parse_block(card_id, tree)?);
        }
    }
    Ok(blocks)
}

fn parse_block(card_id: String, tree: &[(String, Node)]) -> Result<StateBlock, String> {
    let mut controls = Vec::new();
    let mut skipped = Vec::new();
    for (key, node) in tree {
        // `control { 1 { ... } }` is the nested spelling of `control.1 { ... }`.
        let entries: Vec<(&str, &Node)> = if let Some(n) = key.strip_prefix("control.") {
            vec![(n, node)]
        } else if key == "control" {
            let t = node.tree().ok_or("'control' is not a block")?;
            t.iter().map(|(k, n)| (k.as_str(), n)).collect()
        } else {
            return Err(format!("state.{card_id}: unexpected key '{key}'"));
        };
        for (num, node) in entries {
            let numid: u32 = num
                .parse()
                .map_err(|_| format!("state.{card_id}: bad control number '{num}'"))?;
            let ctl = node
                .tree()
                .ok_or_else(|| format!("control.{numid} is not a block"))?;
            match parse_control(numid, ctl)
                .map_err(|e| format!("state.{card_id} control.{numid}: {e}"))?
            {
                Ok(c) => controls.push(c),
                Err(name) => skipped.push(name),
            }
        }
    }
    Ok(StateBlock {
        card_id,
        controls,
        skipped,
    })
}

/// `Ok(Ok(control))`, `Ok(Err(name))` for a type `describe_and_read` skips,
/// or `Err` for a malformed block.
fn parse_control(
    numid: u32,
    ctl: &[(String, Node)],
) -> Result<Result<AlsaControl, String>, String> {
    let name = leaf(ctl, "name").ok_or("no name")?.to_string();
    let iface = match leaf(ctl, "iface").ok_or("no iface")? {
        // Same mapping as `describe_and_read`.
        i @ ("CARD" | "HWDEP" | "MIXER" | "PCM") => i.to_string(),
        _ => "OTHER".to_string(),
    };
    let comment = ctl
        .iter()
        .find(|(k, _)| k == "comment")
        .and_then(|(_, n)| n.tree())
        .ok_or("no comment block")?;
    let kind = match leaf(comment, "type").ok_or("no type")? {
        "BOOLEAN" => ControlKind::Bool,
        "INTEGER" => ControlKind::Int,
        "ENUMERATED" => ControlKind::Enum,
        // `describe_and_read` returns None for every other type, so
        // `enumerate` leaves them out; do the same.
        _ => return Ok(Err(name)),
    };
    let count: u32 = leaf(comment, "count")
        .ok_or("no count")?
        .parse()
        .map_err(|_| "bad count")?;

    // `access 'read write locked user'`: libasound's is_writable and
    // is_readable test the WRITE and READ bits, which these words name.
    // `locked` and `user` do not clear them.
    let access = leaf(comment, "access").ok_or("no access")?;
    let words: Vec<&str> = access.split_whitespace().collect();
    let rw = words.contains(&"write");
    let readable = words.contains(&"read");

    let items: Vec<String> = indexed_leaves(comment, "item")
        .into_iter()
        .map(str::to_string)
        .collect();

    let (min, max) = match kind {
        ControlKind::Bool => (0, 1),
        ControlKind::Int => parse_range(leaf(comment, "range").ok_or("integer without range")?)
            .ok_or("bad range")?,
        ControlKind::Enum => (0, items.len().saturating_sub(1) as i64),
    };

    // One `value` for a single channel, `value.0 ..` for several.
    let raw_values: Vec<&str> = match leaf(ctl, "value") {
        Some(v) => vec![v],
        None => indexed_leaves(ctl, "value"),
    };
    let values = raw_values
        .iter()
        .map(|v| match kind {
            ControlKind::Bool => match *v {
                "true" => Ok(1),
                "false" => Ok(0),
                other => Err(format!("bad boolean '{other}'")),
            },
            ControlKind::Int => v.parse().map_err(|_| format!("bad integer '{v}'")),
            // alsactl writes the item name, not the index ALSA reads.
            ControlKind::Enum => items
                .iter()
                .position(|it| it == v)
                .map(|i| i as i64)
                .ok_or_else(|| format!("value '{v}' is not an item")),
        })
        .collect::<Result<Vec<i64>, String>>()?;
    // A value is only "read" when the file holds one per channel, as a
    // successful `snd_ctl_elem_read` would give.
    let value_valid = readable && values.len() == count as usize;
    let values = if value_valid { values } else { Vec::new() };

    // alsactl writes `dbmin`/`dbmax` only after the control's TLV gave a dB
    // range, and `tlv` only for user controls it could restore. Either one
    // means the TLV was readable. A TLV-readable control without a dB range
    // is still TLV-readable, but the file cannot show it: that case reads as
    // `false` here.
    let db = |k: &str| leaf(comment, k).and_then(|v| v.parse::<i64>().ok());
    let tlv_readable = kind == ControlKind::Int
        && (leaf(comment, "tlv").is_some() || leaf(comment, "dbmin").is_some());
    let (db_min, db_max) = match (db("dbmin"), db("dbmax")) {
        // Same hundredths-to-dB step as `snd_ctl_get_dB_range` in
        // `describe_and_read`.
        (Some(lo), Some(hi)) if tlv_readable => (Some(lo as f64 / 100.0), Some(hi as f64 / 100.0)),
        _ => (None, None),
    };
    // `dbvalue.0` is alsactl's `snd_ctl_convert_to_dB` of channel 0: the
    // same call `describe_and_read` makes for `current_db_tlv`.
    let current_db_tlv = if value_valid && tlv_readable {
        db("dbvalue.0").map(|v| v as f64 / 100.0)
    } else {
        None
    };

    Ok(Ok(AlsaControl {
        numid,
        name,
        iface,
        kind,
        count,
        min,
        max,
        db_min,
        db_max,
        current_db_tlv,
        // The live code asks libasound to convert 0 dB back to a raw value.
        // That needs an open control handle, which a file cannot give, so
        // this is what a failed conversion leaves: None. The model then
        // falls back to `resolved_unity_raw`'s linear interpolation.
        unity_raw: None,
        tlv_readable,
        items,
        values,
        readable,
        value_valid,
        // Every item name is in the file, so nothing is missing.
        metadata_complete: true,
        rw,
    }))
}

/// Expected model shape for one state block, derived from the file's
/// control names and, for `scarlett2` models, the kernel's per-model
/// `port_count` table (`sound/usb/mixer_scarlett2.c`):
///
/// - routes = meters = the sum of every port type's destinations;
/// - matrix = (mix sources − `dsp_count`) × (mix destinations − `dsp_count`);
/// - inputs = analogue inputs with at least one per-input control;
/// - outputs = analogue outputs, plus the Vocaster's named speaker and
///   headphone outputs.
///
/// FCP models (Gen 4 16i16, 18i16, 18i20) take their counts from the file
/// alone: their controls come from `fcp-server`, not a kernel table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Expect {
    pub controls: usize,
    pub inputs: usize,
    pub outputs: usize,
    pub routes: usize,
    pub mixes: usize,
    pub mix_inputs: usize,
    pub meters: usize,
}

pub(crate) struct Fixture {
    /// File name in `tests/fixtures/alsa-state/`.
    pub file: &'static str,
    /// The `state.<id>` block within it.
    pub block: &'static str,
    /// USB product ID: the files carry none, so it comes from the model.
    pub pid: &'static str,
    pub expect: Expect,
}

const fn ex(
    controls: usize,
    inputs: usize,
    outputs: usize,
    routes: usize,
    (mixes, mix_inputs): (usize, usize),
    meters: usize,
) -> Expect {
    Expect {
        controls,
        inputs,
        outputs,
        routes,
        mixes,
        mix_inputs,
        meters,
    }
}

const fn fx(file: &'static str, block: &'static str, pid: &'static str, expect: Expect) -> Fixture {
    Fixture {
        file,
        block,
        pid,
        expect,
    }
}

/// Every block of every vendored file. Files with two blocks hold two dumps
/// of one model under different driver or firmware versions; both are kept
/// because each is a real control set. The exception is the first block of
/// `Scarlett Gen 3 Solo.state`, which is a Gen 4 Solo (firmware 2115, the
/// Gen 4 Solo's control set); it is tested as one.
///
/// PIDs are from the kernel's `scarlett2_devices` table, and match
/// `focusrite_generation`. FCP PIDs (`821b`–`821d`) are from the same table
/// in `alsa_ctl.rs`.
pub(crate) const FIXTURES: &[Fixture] = &[
    fx(
        "Clarett Plus 2Pre.state",
        "C2Pre",
        "820a",
        ex(244, 2, 4, 34, (10, 18), 34),
    ),
    fx(
        "Clarett Plus 4Pre.state",
        "C4Pre",
        "820b",
        ex(262, 4, 6, 44, (10, 18), 44),
    ),
    fx(
        "Clarett Plus 8Pre.state",
        "USB",
        "820c",
        ex(286, 8, 10, 56, (10, 18), 56),
    ),
    fx(
        "Scarlett Gen 2 6i6.state",
        "USB",
        "8203",
        ex(229, 2, 4, 30, (10, 18), 30),
    ),
    fx(
        "Scarlett Gen 2 6i6.state",
        "USB_1",
        "8203",
        ex(232, 2, 4, 30, (10, 18), 30),
    ),
    fx(
        "Scarlett Gen 2 18i8.state",
        "USB",
        "8204",
        ex(249, 4, 6, 44, (10, 18), 44),
    ),
    fx(
        "Scarlett Gen 2 18i8.state",
        "USB_1",
        "8204",
        ex(252, 4, 6, 44, (10, 18), 44),
    ),
    fx(
        "Scarlett Gen 2 18i20.state",
        "USB",
        "8201",
        ex(278, 0, 10, 56, (10, 18), 56),
    ),
    fx(
        "Scarlett Gen 3 Solo.state",
        "Gen",
        "8218",
        ex(57, 2, 2, 12, (6, 4), 12),
    ),
    fx(
        "Scarlett Gen 3 Solo.state",
        "USB_1",
        "8211",
        ex(10, 2, 0, 0, (0, 0), 0),
    ),
    fx(
        "Scarlett Gen 3 2i2.state",
        "USB",
        "8210",
        ex(10, 2, 0, 0, (0, 0), 0),
    ),
    fx(
        "Scarlett Gen 3 4i4.state",
        "USB",
        "8212",
        ex(87, 2, 4, 18, (6, 8), 18),
    ),
    fx(
        "Scarlett Gen 3 4i4.state",
        "USB_1",
        "8212",
        ex(90, 2, 4, 18, (6, 8), 18),
    ),
    fx(
        "Scarlett Gen 3 8i6.state",
        "USB",
        "8213",
        ex(111, 2, 4, 24, (8, 8), 24),
    ),
    fx(
        "Scarlett Gen 3 8i6.state",
        "USB_1",
        "8213",
        ex(114, 2, 4, 24, (8, 8), 24),
    ),
    fx(
        "Scarlett Gen 3 18i8.state",
        "USB",
        "8214",
        ex(298, 4, 8, 50, (10, 20), 50),
    ),
    fx(
        "Scarlett Gen 3 18i8.state",
        "USB_2",
        "8214",
        ex(302, 4, 8, 50, (10, 20), 50),
    ),
    fx(
        "Scarlett Gen 3 18i20.state",
        "USB",
        "8215",
        ex(441, 8, 10, 65, (12, 25), 65),
    ),
    fx(
        "Scarlett Gen 3 18i20.state",
        "USB_1",
        "8215",
        ex(443, 8, 10, 65, (12, 25), 65),
    ),
    fx(
        "Scarlett Gen 4 Solo.state",
        "Gen",
        "8218",
        ex(56, 2, 2, 12, (6, 4), 12),
    ),
    fx(
        "Scarlett Gen 4 2i2.state",
        "Gen",
        "8219",
        ex(70, 2, 2, 12, (4, 4), 12),
    ),
    fx(
        "Scarlett Gen 4 4i4.state",
        "Gen",
        "821a",
        ex(113, 2, 6, 24, (6, 10), 24),
    ),
    fx(
        "Scarlett Gen 4 4i4.state",
        "Gen_1",
        "821a",
        ex(111, 2, 6, 24, (6, 10), 24),
    ),
    fx(
        "Scarlett Gen 4 16i16.state",
        "Gen",
        "821b",
        ex(576, 2, 8, 70, (12, 34), 54),
    ),
    fx(
        "Scarlett Gen 4 18i16.state",
        "Gen",
        "821c",
        ex(609, 4, 8, 74, (12, 36), 56),
    ),
    fx(
        "Scarlett Gen 4 18i20.state",
        "Gen",
        "821d",
        ex(935, 8, 14, 111, (12, 53), 79),
    ),
    fx(
        "Vocaster One.state",
        "USB_1",
        "8216",
        ex(117, 1, 6, 23, (8, 8), 23),
    ),
    fx(
        "Vocaster Two.state",
        "USB_1",
        "8217",
        ex(206, 2, 9, 34, (10, 12), 34),
    ),
];

pub(crate) fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/alsa-state")
}

/// Parse one fixture's block, panicking with context on any failure.
pub(crate) fn load_block(f: &Fixture) -> StateBlock {
    let path = fixture_dir().join(f.file);
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    parse_state(&text)
        .unwrap_or_else(|e| panic!("{}: {e}", f.file))
        .into_iter()
        .find(|b| b.card_id == f.block)
        .unwrap_or_else(|| panic!("{}: no state.{}", f.file, f.block))
}

/// The card `discover_focusrite_cards` would report for this fixture.
pub(crate) fn fixture_card(f: &Fixture) -> CardEntry {
    let usb_id = format!("1235:{}", f.pid);
    CardEntry {
        index: 0,
        alsa_id: f.block.to_string(),
        name: f.file.trim_end_matches(".state").to_string(),
        generation: focusrite_generation(&usb_id).to_string(),
        usb_id,
    }
}

pub(crate) fn fixture_model(f: &Fixture) -> ScarlettModel {
    ScarlettModel::build(
        fixture_card(f),
        StreamRateInfo::default(),
        load_block(f).controls,
    )
}

/// A label for test messages: `Scarlett Gen 3 4i4.state [USB_1]`.
pub(crate) fn fixture_label(f: &Fixture) -> String {
    format!("{} [{}]", f.file, f.block)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RouteGroup;
    use std::collections::HashSet;

    const SAMPLE: &str = r#"
# a comment
state.USB {
	control.1 {
		iface PCM
		name 'Playback Channel Map'
		value.0 0
		value.1 3
		comment {
			access read
			type INTEGER
			count 2
			range '0 - 36'
		}
	}
	control.4 {
		iface MIXER
		name 'Line In 1 Level Capture Enum'
		value Inst
		comment {
			access 'read write'
			type ENUMERATED
			count 1
			item.0 Line
			item.1 Inst
		}
	}
	control.5 {
		iface MIXER
		name "Line 01 (Monitor L) Playback Volume"
		value 115
		comment {
			access 'read write user'
			type INTEGER
			count 1
			range '0 - 127 (step 1)'
			dbmin -12700
			dbmax 0
			dbvalue.0 -1200
		}
	}
	control.6 {
		iface CARD
		name Name
		value '5363'
		comment {
			access 'read write user'
			type BYTES
			count 2
		}
	}
	control.7 {
		iface MIXER
		name 'Line In 1-2 Phantom Power Capture Switch'
		value true
		comment {
			access 'read write locked user'
			type BOOLEAN
			count 1
		}
	}
	control.8 {
		iface PCM
		name 'Level Meter'
		value.1 7
		value.0 9
		comment {
			access 'read volatile'
			type INTEGER
			count 2
			range '0 - 4095 (step 1)'
		}
	}
}
state.Other {
	control.1 {
		iface MIXER
		name 'Mute Playback Switch'
		value false
		comment { access 'read write' type BOOLEAN count 1 }
	}
}
"#;

    #[test]
    fn parses_every_field_the_live_code_fills() {
        let blocks = parse_state(SAMPLE).unwrap();
        assert_eq!(blocks.len(), 2, "both card blocks");
        let b = &blocks[0];
        assert_eq!(b.card_id, "USB");
        assert_eq!(b.skipped, vec!["Name".to_string()], "BYTES is left out");
        let by = |id| b.controls.iter().find(|c| c.numid == id).unwrap();

        let map = by(1);
        assert_eq!(
            (map.iface.as_str(), map.kind, map.count),
            ("PCM", ControlKind::Int, 2)
        );
        assert_eq!((map.min, map.max), (0, 36), "range without a step");
        assert_eq!(map.values, vec![0, 3]);
        assert!(map.readable && !map.rw && !map.tlv_readable);

        let level = by(4);
        assert_eq!(level.kind, ControlKind::Enum);
        assert_eq!(level.items, vec!["Line", "Inst"]);
        assert_eq!((level.min, level.max), (0, 1));
        assert_eq!(level.enum_label(), "Inst", "item name becomes its index");
        assert!(level.is_editable());

        let vol = by(5);
        assert_eq!(vol.name, "Line 01 (Monitor L) Playback Volume");
        assert_eq!((vol.min, vol.max), (0, 127));
        assert_eq!((vol.db_min, vol.db_max), (Some(-127.0), Some(0.0)));
        assert!(vol.tlv_readable && vol.rw);
        assert_eq!(vol.current_db(), Some(-12.0));
        assert_eq!(vol.unity_raw, None);
        assert_eq!(vol.resolved_unity_raw(), Some(127));

        let phantom = by(7);
        assert_eq!(phantom.kind, ControlKind::Bool);
        assert!(phantom.rw, "locked keeps the write bit");
        assert_eq!(phantom.opt_bool_val(), Some(true));

        let meter = by(8);
        assert_eq!(meter.values, vec![9, 7], "value.N in index order");
        assert!(meter.readable && !meter.rw);

        assert_eq!(blocks[1].card_id, "Other");
        assert_eq!(blocks[1].controls[0].opt_bool_val(), Some(false));
    }

    #[test]
    fn rejects_malformed_input() {
        for bad in [
            "state.X { control.1 { name a",
            "state.X { control.1 { iface MIXER name a value Nope comment { access read type ENUMERATED count 1 item.0 Yes } } }",
            "state.X { control.1 { iface MIXER name a value maybe comment { access read type BOOLEAN count 1 } } }",
            "state.X { control.one { } }",
            "}",
        ] {
            assert!(parse_state(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn every_vendored_block_has_a_fixture_row() {
        let mut want: Vec<(String, String)> = Vec::new();
        for entry in std::fs::read_dir(fixture_dir()).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("state") {
                continue;
            }
            let file = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&path).unwrap();
            for b in parse_state(&text).unwrap_or_else(|e| panic!("{file}: {e}")) {
                want.push((file.clone(), b.card_id));
            }
        }
        want.sort();
        let mut have: Vec<(String, String)> = FIXTURES
            .iter()
            .map(|f| (f.file.to_string(), f.block.to_string()))
            .collect();
        have.sort();
        assert_eq!(have, want);
        let files: HashSet<&str> = FIXTURES.iter().map(|f| f.file).collect();
        assert_eq!(files.len(), 20, "the 20 vendored state files");
    }

    #[test]
    fn every_model_matches_its_expectation_table() {
        let mut failures = Vec::new();
        for f in FIXTURES {
            let block = load_block(f);
            let controls = block.controls.len();
            let m = fixture_model(f);
            let meters = m
                .meter_numid
                .and_then(|id| m.controls.get(&id))
                .map_or(0, |c| c.count as usize);
            let got = Expect {
                controls,
                inputs: m.inputs.len(),
                outputs: m.outputs.len(),
                routes: m.routes.len(),
                mixes: m.matrix.mixes.len(),
                mix_inputs: m.matrix.inputs.len(),
                meters,
            };
            if got != f.expect {
                failures.push(format!(
                    "{}\n  want {:?}\n  got  {:?}",
                    fixture_label(f),
                    f.expect,
                    got
                ));
            }
        }
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }

    fn assert_unique<'a>(what: &str, f: &Fixture, labels: impl Iterator<Item = &'a str>) {
        let mut seen = HashSet::new();
        for l in labels {
            assert!(
                seen.insert(l),
                "{}: duplicate {what} label {l:?}",
                fixture_label(f)
            );
        }
    }

    #[test]
    fn every_model_keeps_the_invariants() {
        for f in FIXTURES {
            let m = fixture_model(f);
            let name = fixture_label(f);
            assert_unique("input", f, m.inputs.iter().map(|i| i.label.as_str()));
            assert_unique("output", f, m.outputs.iter().map(|o| o.label.as_str()));
            assert_unique("route", f, m.routes.iter().map(|r| r.label.as_str()));

            for r in &m.routes {
                let c = &m.controls[&r.numid];
                assert!(
                    c.items.contains(&r.current),
                    "{name}: route {} reads {:?}, not one of its items",
                    r.label,
                    r.current
                );
            }
            // Every numid the model kept points at a control it holds.
            for id in m.device_numids.iter().chain(&m.phantom_numids) {
                assert!(m.controls.contains_key(id), "{name}: stray numid {id}");
            }

            let meter_count = m.meter_numid.map_or(0, |id| m.controls[&id].count as usize);
            assert_eq!(
                m.meter_channels.len(),
                meter_count,
                "{name}: one label per meter"
            );
            if m.card.generation == "Gen 4 (FCP)" {
                // FCP meter order is unconfirmed: neutral labels only.
                for (i, mc) in m.meter_channels.iter().enumerate() {
                    assert_eq!(mc.label, format!("Meter {:02}", i + 1), "{name}");
                    assert_eq!(mc.group, RouteGroup::Unknown, "{name}");
                }
            } else {
                // scarlett2 reorders meters into route order before
                // userspace sees them, so each meter is named by its route.
                assert_eq!(meter_count, m.routes.len(), "{name}: meters = routes");
                for (mc, r) in m.meter_channels.iter().zip(&m.routes) {
                    assert_eq!((&mc.label, mc.group), (&r.label, r.group), "{name}");
                }
            }
        }
    }

    #[test]
    fn every_model_builds_a_json_snapshot() {
        for f in FIXTURES {
            let m = fixture_model(f);
            let v = crate::daemon::snapshot_json(&m);
            let name = fixture_label(f);
            assert_eq!(v["type"], "state", "{name}");
            assert_eq!(v["mixer_available"], m.has_mixer_controls(), "{name}");
            assert_eq!(
                v["routes"].as_array().unwrap().len(),
                m.routes.len(),
                "{name}"
            );
            assert_eq!(
                v["outputs"].as_array().unwrap().len(),
                m.outputs.len(),
                "{name}"
            );
            assert_eq!(
                v["meter_labels"].as_array().unwrap().len(),
                m.meter_channels.len(),
                "{name}"
            );
            assert_eq!(v["card"]["usb_id"], format!("1235:{}", f.pid), "{name}");
        }
    }

    #[test]
    fn every_dump_reports_its_sync_status() {
        for f in FIXTURES {
            let m = fixture_model(f);
            let has_sync = m.controls.values().any(|c| c.name == "Sync Status");
            if has_sync {
                assert!(
                    matches!(m.sync_status.as_str(), "Locked" | "Unlocked"),
                    "{}: {:?}",
                    fixture_label(f),
                    m.sync_status
                );
            }
        }
    }

    /// FCP models publish `Firmware Version` as four integers (here
    /// `2, 0, 2464, 0`; alsa-scarlett-gui reads them as one four-part
    /// version). The model used to keep only the first, so the TUI, `--json`
    /// and the panel showed "FW 2". `firmware` is now a string in `--json`
    /// for every model, so the type does not depend on the driver.
    #[test]
    fn fcp_firmware_version_keeps_all_four_parts() {
        let f = FIXTURES
            .iter()
            .find(|f| f.file == "Scarlett Gen 4 16i16.state")
            .unwrap();
        let m = fixture_model(f);
        let v = crate::daemon::snapshot_json(&m);
        assert_eq!(v["firmware"], "2.0.2464.0");
        assert_eq!(v["firmware_versions"][0][1], "2.0.2464.0");
        assert!(
            m.firmware_versions
                .iter()
                .any(|(n, v)| n == "ESP Firmware Version" && v == "1.0.0.364")
        );

        // A scarlett2 model keeps its single integer, as text.
        let f = FIXTURES
            .iter()
            .find(|f| f.file == "Scarlett Gen 4 2i2.state")
            .unwrap();
        let v = crate::daemon::snapshot_json(&fixture_model(f));
        assert!(v["firmware"].as_str().unwrap().parse::<u32>().is_ok());
    }
}
