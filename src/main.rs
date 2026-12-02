mod alsa_ctl;
#[cfg(test)]
mod alsa_state;
mod brief;
mod daemon;
mod keys;
mod log;
mod model;
mod pipewire;
mod report;
#[cfg(test)]
mod screenshot_svg;
mod snapshot;
mod ui;

use std::env;
use std::process;

fn print_help() {
    println!(
        "scarlett-tui — Terminal mixer, router and live meters for Focusrite Scarlett on Linux\n\n\
         USAGE:\n  \
           scarlett-tui [--card N]           Launch interactive TUI\n  \
           scarlett-tui --no-color           TUI without colour (also NO_COLOR=1 or TERM=dumb)\n  \
           scarlett-tui --ascii              TUI with ASCII glyphs and borders\n  \
           scarlett-tui --json [--card N]    Print current hardware state as JSON and exit\n  \
           scarlett-tui --daemon [--card N]  Run JSON-lines daemon (for bars and scripts)\n  \
           scarlett-tui --meters [SECS] [--card N]\n    \
             Print meter peaks as JSON and exit: one read, or 20 Hz for SECS\n    \
             seconds (e.g. 5 or 0.5, at most 3600)\n  \
           scarlett-tui --list [--json]      List detected Focusrite USB cards (as JSON with --json)\n  \
           scarlett-tui --report [--card N] [--keep-name]\n    \
             Print a plain-text bug report (version, kernel, card, --json, an\n    \
             alsactl dump, recent log lines) and exit. The device name is\n    \
             blanked unless --keep-name. Save it: --report > scarlett-report.txt\n  \
           scarlett-tui --snapshot [--follow] [--card N]\n    \
             Write --json, a 1 s --meters and PipeWire's state (links, clock,\n    \
             pw-top, findings) to files a sandboxed agent can read, print the\n    \
             folder and exit; --follow rewrites them every 2 s until stopped\n  \
           scarlett-tui --snapshot-dir       Print the snapshot folder; touches nothing\n  \
           scarlett-tui --agent-brief        Print a brief for a coding agent helping with the interface\n  \
           scarlett-tui --json-doc           Print what every JSON field means (docs/JSON.md)\n  \
           scarlett-tui --version            Print the version (scarlett-tui X.Y.Z) and exit\n  \
           scarlett-tui --help               Show this help\n\n\
         EVENT LOG:\n  \
           ~/.local/state/scarlett-tui/scarlett-tui.log (or $XDG_STATE_HOME/scarlett-tui/),\n  \
           on by default, about 256 KB with one rotated copy. Events only, no meter data.\n  \
           SCARLETT_TUI_LOG=off turns it off; SCARLETT_TUI_LOG=debug adds every write.\n  \
           --snapshot writes to snapshot/ in the same folder.\n\n\
         JSON fields, daemon commands and exit codes: scarlett-tui --json-doc"
    );
}

/// What `--version` prints: the name and the `Cargo.toml` version.
fn version_line() -> String {
    format!("scarlett-tui {}", env!("CARGO_PKG_VERSION"))
}

/// Longest `--meters` run, in seconds.
const METERS_MAX_SECS: f64 = 3600.0;

/// The optional seconds after `--meters`. `Ok(None)`: the next argument is not
/// a number, so it belongs to the next flag and `--meters` reads once.
fn parse_meters_secs(next: Option<&str>) -> Result<Option<f64>, String> {
    let Some(secs) = next.and_then(|s| s.parse::<f64>().ok()) else {
        return Ok(None);
    };
    if !secs.is_finite() || !(0.0..=METERS_MAX_SECS).contains(&secs) {
        return Err(format!(
            "--meters takes seconds from 0 to {METERS_MAX_SECS} (got {})",
            next.unwrap_or_default()
        ));
    }
    Ok(Some(secs))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    Tui,
    Help,
    Version,
    AgentBrief,
    JsonDoc,
    List,
    ListJson,
    Json,
    Daemon,
    Meters(f64),
    Report,
    /// `--snapshot`, once or (`true`) following.
    Snapshot(bool),
    SnapshotDir,
}

#[derive(Debug, PartialEq)]
struct Cli {
    mode: Mode,
    card: Option<u32>,
    no_color: bool,
    ascii: bool,
    /// `--report --keep-name`: leave the device name in the dump.
    keep_name: bool,
}

/// Parse the arguments after the program name. `Err` is the message for an
/// exit-2 usage error. `--list` with `--json`, in either order, is the card
/// list as JSON; `--json` alone stays the full snapshot.
fn parse_args(args: &[String]) -> Result<Cli, String> {
    let mut cli = Cli {
        mode: Mode::Tui,
        card: None,
        no_color: false,
        ascii: false,
        keep_name: false,
    };
    let (mut list, mut json, mut follow) = (false, false, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                cli.mode = Mode::Help;
                return Ok(cli);
            }
            "-V" | "--version" => {
                cli.mode = Mode::Version;
                return Ok(cli);
            }
            "--agent-brief" => {
                cli.mode = Mode::AgentBrief;
                return Ok(cli);
            }
            "--json-doc" => {
                cli.mode = Mode::JsonDoc;
                return Ok(cli);
            }
            "--snapshot-dir" => {
                cli.mode = Mode::SnapshotDir;
                return Ok(cli);
            }
            "--snapshot" => cli.mode = Mode::Snapshot(follow),
            "--follow" => {
                follow = true;
                if let Mode::Snapshot(_) = cli.mode {
                    cli.mode = Mode::Snapshot(true);
                }
            }
            "--json" => {
                json = true;
                cli.mode = Mode::Json;
            }
            "--daemon" => cli.mode = Mode::Daemon,
            "--list" => {
                list = true;
                cli.mode = Mode::List;
            }
            "--meters" => {
                let secs = parse_meters_secs(args.get(i + 1).map(String::as_str))?;
                if secs.is_some() {
                    i += 1;
                }
                cli.mode = Mode::Meters(secs.unwrap_or(0.0));
            }
            "--report" => cli.mode = Mode::Report,
            "--keep-name" => cli.keep_name = true,
            "--no-color" => cli.no_color = true,
            "--ascii" => cli.ascii = true,
            "--card" => match args.get(i + 1).and_then(|v| v.parse::<u32>().ok()) {
                Some(n) => {
                    cli.card = Some(n);
                    i += 1;
                }
                None => return Err("--card requires a numeric ALSA card index".into()),
            },
            other => return Err(format!("Unknown argument: {other}")),
        }
        i += 1;
    }
    if list && json {
        cli.mode = Mode::ListJson;
    }
    if follow && cli.mode != Mode::Snapshot(true) {
        return Err("--follow only applies to --snapshot".into());
    }
    if cli.keep_name && cli.mode != Mode::Report {
        return Err("--keep-name only applies to --report".into());
    }
    Ok(cli)
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let cli = match parse_args(&args) {
        Ok(cli) => cli,
        Err(msg) => {
            eprintln!("{msg}");
            process::exit(2);
        }
    };
    let card_override = cli.card;
    log::init(match cli.mode {
        Mode::Tui => log::Process::Tui,
        Mode::Daemon => log::Process::Daemon,
        Mode::Snapshot(true) => log::Process::Follower,
        _ => log::Process::OneShot,
    });

    match cli.mode {
        Mode::Help => print_help(),
        Mode::Version => println!("{}", version_line()),
        Mode::AgentBrief => print!("{}", brief::text()),
        Mode::JsonDoc => print!("{}", brief::JSON_DOC),
        Mode::List => {
            let cards = daemon::list_cards();
            if cards.is_empty() {
                println!("No Focusrite USB interfaces found.");
            } else {
                for (c, open) in cards {
                    println!("{}", daemon::list_line(&c, open.err().map(|e| e.kind)));
                }
            }
        }
        Mode::ListJson => process::exit(daemon::run_list_json()),
        Mode::Json => process::exit(daemon::run_once_json(card_override)),
        Mode::Daemon => process::exit(daemon::run_daemon(card_override)),
        Mode::Meters(secs) => process::exit(daemon::run_meters(card_override, secs)),
        Mode::Report => process::exit(report::run_report(card_override, cli.keep_name)),
        Mode::Snapshot(false) => process::exit(snapshot::run_once(card_override)),
        Mode::Snapshot(true) => process::exit(snapshot::run_follow(card_override)),
        Mode::SnapshotDir => process::exit(snapshot::run_print_dir()),
        _ => {
            let opts = ui::RenderOpts::from_env(
                cli.no_color,
                cli.ascii,
                env::var("NO_COLOR").ok().as_deref(),
                env::var("TERM").ok().as_deref(),
            );
            if let Err(e) = ui::run_tui(card_override, opts) {
                eprintln!("scarlett-tui error: {e}");
                process::exit(1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Mode, parse_args, parse_meters_secs};

    /// The brief as printed: the hand-written text and its generated section.
    fn agent_brief() -> &'static str {
        static BRIEF: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        BRIEF.get_or_init(crate::brief::text)
    }

    fn mode(args: &[&str]) -> Result<Mode, String> {
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        parse_args(&args).map(|c| c.mode)
    }

    #[test]
    fn list_json_in_either_order() {
        assert_eq!(mode(&["--list", "--json"]), Ok(Mode::ListJson));
        assert_eq!(mode(&["--json", "--list"]), Ok(Mode::ListJson));
        assert_eq!(mode(&["--list"]), Ok(Mode::List), "text list unchanged");
        assert_eq!(mode(&["--json"]), Ok(Mode::Json), "full snapshot unchanged");
        assert_eq!(mode(&[]), Ok(Mode::Tui));
    }

    #[test]
    fn meters_and_card_parse_together() {
        let args: Vec<String> = ["--meters", "--card", "1"].map(String::from).to_vec();
        let cli = parse_args(&args).unwrap();
        assert_eq!(cli.mode, Mode::Meters(0.0));
        assert_eq!(cli.card, Some(1));
        assert_eq!(
            mode(&["--meters", "0.5", "--card", "1"]),
            Ok(Mode::Meters(0.5))
        );
        assert!(mode(&["--meters", "-1"]).is_err());
        assert!(mode(&["--card", "x"]).is_err());
        assert!(mode(&["--bogus"]).is_err());
    }

    #[test]
    fn report_takes_card_and_keep_name() {
        let args: Vec<String> = ["--report", "--card", "1", "--keep-name"]
            .map(String::from)
            .to_vec();
        let cli = parse_args(&args).unwrap();
        assert_eq!(cli.mode, Mode::Report);
        assert_eq!(cli.card, Some(1));
        assert!(cli.keep_name);
        assert!(!parse_args(&["--report".to_string()]).unwrap().keep_name);
        assert!(mode(&["--keep-name"]).is_err(), "only with --report");
        assert!(mode(&["--json", "--keep-name"]).is_err());
    }

    #[test]
    fn meters_takes_optional_seconds() {
        assert_eq!(parse_meters_secs(None), Ok(None));
        assert_eq!(parse_meters_secs(Some("--card")), Ok(None), "next flag");
        assert_eq!(parse_meters_secs(Some("5")), Ok(Some(5.0)));
        assert_eq!(parse_meters_secs(Some("0.5")), Ok(Some(0.5)));
        assert_eq!(parse_meters_secs(Some("0")), Ok(Some(0.0)));
        assert_eq!(parse_meters_secs(Some("3600")), Ok(Some(3600.0)));
    }

    #[test]
    fn meters_rejects_negative_non_finite_and_absurd_seconds() {
        for bad in ["-1", "-0.5", "3600.5", "1e9", "inf", "NaN"] {
            assert!(parse_meters_secs(Some(bad)).is_err(), "{bad}");
        }
    }

    /// The inline code spans of the brief.
    fn brief_spans() -> impl Iterator<Item = &'static str> {
        agent_brief().split('`').skip(1).step_by(2)
    }

    /// Every `scarlett-tui ...` command the brief names, as its words. A
    /// shell redirection (`> scarlett-report.txt`) is not an argument, so the
    /// words stop there.
    fn brief_commands() -> Vec<Vec<String>> {
        brief_spans()
            .filter_map(|span| span.strip_prefix("scarlett-tui"))
            .map(|rest| {
                rest.split_whitespace()
                    .take_while(|w| *w != ">")
                    .map(String::from)
                    .collect()
            })
            .collect()
    }

    #[test]
    fn agent_brief_is_not_empty_and_names_its_commands() {
        assert!(agent_brief().lines().count() > 20, "the brief is too short");
        let flags: Vec<String> = brief_commands().concat();
        for needed in [
            "--agent-brief",
            "--json-doc",
            "--list",
            "--json",
            "--meters",
            "--card",
            "--report",
            "--keep-name",
            "--snapshot",
            "--follow",
            "--snapshot-dir",
        ] {
            assert!(
                flags.iter().any(|f| f == needed),
                "brief never runs {needed}"
            );
        }
        for text in [
            "`--meters [SECS]`",
            "`scarlett-tui --report > scarlett-report.txt`",
            "`alsactl --file scarlett-state.txt store N`",
            "`~/.local/state/scarlett-tui/scarlett-tui.log`",
            "`gh issue create --template bug.yml`",
            "`make verify-and-fix`",
            "`make verify`",
            "https://github.com/kinggs/scarlett-tui",
        ] {
            assert!(agent_brief().contains(text), "brief is missing {text:?}");
        }
    }

    /// Each command the brief tells an agent to run is one the parser takes,
    /// read from the brief itself so the two cannot drift. Placeholders get
    /// sample values: `N` a card number, `SECS` seconds.
    #[test]
    fn every_flag_in_the_agent_brief_parses() {
        let commands = brief_commands();
        assert!(commands.len() >= 4, "found only {commands:?}");
        for words in commands {
            let args: Vec<String> = words
                .iter()
                .map(|w| match w.as_str() {
                    "N" => "1".to_string(),
                    "SECS" | "[SECS]" => "5".to_string(),
                    w => w.to_string(),
                })
                .collect();
            assert!(
                parse_args(&args).is_ok(),
                "scarlett-tui {words:?} is rejected"
            );
        }
        // Flags named on their own, such as `--meters [SECS]` or `--card N`.
        for span in brief_spans() {
            let mut words = span.split_whitespace();
            if let Some(flag) = words.next().filter(|w| w.starts_with("--")) {
                let mut args = vec![flag.to_string()];
                args.extend(words.filter_map(|w| match w {
                    "[SECS]" => Some("5".to_string()),
                    "N" => Some("1".to_string()),
                    _ => None,
                }));
                assert!(
                    parse_args(&args).is_ok(),
                    "`{span}` in the brief is rejected"
                );
            }
        }
    }

    /// The other things the brief names exist where it says they do.
    #[test]
    fn agent_brief_make_targets_and_files_exist() {
        let makefile = include_str!("../Makefile");
        for target in ["verify-and-fix", "verify", "check", "build"] {
            assert!(
                makefile
                    .lines()
                    .any(|l| l.starts_with(&format!("{target}:"))),
                "Makefile has no {target} target"
            );
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for file in [
            ".github/ISSUE_TEMPLATE/bug.yml",
            "AGENTS.md",
            "CONTRIBUTING.md",
            "docs/JSON.md",
        ] {
            assert!(root.join(file).is_file(), "the brief names {file}");
        }
    }

    #[test]
    fn snapshot_follow_in_either_order() {
        assert_eq!(mode(&["--snapshot"]), Ok(Mode::Snapshot(false)));
        assert_eq!(mode(&["--snapshot", "--follow"]), Ok(Mode::Snapshot(true)));
        assert_eq!(mode(&["--follow", "--snapshot"]), Ok(Mode::Snapshot(true)));
        let args: Vec<String> = ["--snapshot", "--follow", "--card", "3"]
            .map(String::from)
            .to_vec();
        assert_eq!(parse_args(&args).unwrap().card, Some(3));
        assert!(mode(&["--follow"]).is_err(), "only with --snapshot");
        assert!(mode(&["--json", "--follow"]).is_err());
        assert_eq!(mode(&["--snapshot-dir"]), Ok(Mode::SnapshotDir));
        assert_eq!(
            mode(&["--card", "1", "--snapshot-dir"]),
            Ok(Mode::SnapshotDir)
        );
    }

    #[test]
    fn version_in_either_spelling_wins_over_other_flags() {
        assert_eq!(mode(&["--version"]), Ok(Mode::Version));
        assert_eq!(mode(&["-V"]), Ok(Mode::Version));
        assert_eq!(mode(&["--card", "1", "--version"]), Ok(Mode::Version));
        assert_eq!(mode(&["--version", "--bogus"]), Ok(Mode::Version));
        assert_eq!(
            super::version_line(),
            format!("scarlett-tui {}", env!("CARGO_PKG_VERSION"))
        );
    }

    #[test]
    fn agent_brief_wins_over_other_flags() {
        assert_eq!(mode(&["--agent-brief"]), Ok(Mode::AgentBrief));
        assert_eq!(mode(&["--json-doc"]), Ok(Mode::JsonDoc));
        assert_eq!(mode(&["--card", "1", "--json-doc"]), Ok(Mode::JsonDoc));
        assert_eq!(
            mode(&["--card", "1", "--agent-brief"]),
            Ok(Mode::AgentBrief)
        );
    }
}
