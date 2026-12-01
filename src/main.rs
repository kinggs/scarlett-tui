mod alsa_ctl;
#[cfg(test)]
mod alsa_state;
mod daemon;
mod keys;
mod model;
mod pipewire;
#[cfg(test)]
mod screenshot_svg;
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
           scarlett-tui --agent-brief        Print a brief for a coding agent helping with the interface\n  \
           scarlett-tui --help               Show this help\n\n\
         JSON fields, daemon commands and exit codes: docs/JSON.md in the source repository"
    );
}

/// The brief `--agent-brief` prints: how a coding agent may look at the
/// interface, what it must ask before, and how to report a bug.
const AGENT_BRIEF: &str = include_str!("../docs/AGENT-BRIEF.md");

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
    AgentBrief,
    List,
    ListJson,
    Json,
    Daemon,
    Meters(f64),
}

#[derive(Debug, PartialEq)]
struct Cli {
    mode: Mode,
    card: Option<u32>,
    no_color: bool,
    ascii: bool,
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
    };
    let (mut list, mut json) = (false, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                cli.mode = Mode::Help;
                return Ok(cli);
            }
            "--agent-brief" => {
                cli.mode = Mode::AgentBrief;
                return Ok(cli);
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

    match cli.mode {
        Mode::Help => print_help(),
        Mode::AgentBrief => print!("{AGENT_BRIEF}"),
        Mode::List => {
            let cards = alsa_ctl::discover_focusrite_cards();
            if cards.is_empty() {
                println!("No Focusrite USB interfaces found.");
            } else {
                for c in cards {
                    println!(
                        "card {} [{}]: {} ({}, USB {})",
                        c.index, c.alsa_id, c.name, c.generation, c.usb_id
                    );
                }
            }
        }
        Mode::ListJson => process::exit(daemon::run_list_json()),
        Mode::Json => process::exit(daemon::run_once_json(card_override)),
        Mode::Daemon => process::exit(daemon::run_daemon(card_override)),
        Mode::Meters(secs) => process::exit(daemon::run_meters(card_override, secs)),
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
    use super::{AGENT_BRIEF, Mode, parse_args, parse_meters_secs};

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
        AGENT_BRIEF.split('`').skip(1).step_by(2)
    }

    /// Every `scarlett-tui ...` command the brief names, as its words.
    fn brief_commands() -> Vec<Vec<String>> {
        brief_spans()
            .filter_map(|span| span.strip_prefix("scarlett-tui"))
            .map(|rest| rest.split_whitespace().map(String::from).collect())
            .collect()
    }

    #[test]
    fn agent_brief_is_not_empty_and_names_its_commands() {
        assert!(AGENT_BRIEF.lines().count() > 20, "the brief is too short");
        let flags: Vec<String> = brief_commands().concat();
        for needed in ["--agent-brief", "--list", "--json", "--meters", "--card"] {
            assert!(
                flags.iter().any(|f| f == needed),
                "brief never runs {needed}"
            );
        }
        for text in [
            "`--meters [SECS]`",
            "`alsactl --file scarlett-state.txt store N`",
            "`gh issue create --template bug.yml`",
            "`make check`",
            "`make build`",
            "https://github.com/kinggs/scarlett-tui",
        ] {
            assert!(AGENT_BRIEF.contains(text), "brief is missing {text:?}");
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
        // Flags named on their own, such as `--meters [SECS]`.
        for span in brief_spans() {
            let mut words = span.split_whitespace();
            if let Some(flag) = words.next().filter(|w| w.starts_with("--")) {
                let mut args = vec![flag.to_string()];
                args.extend(words.filter(|w| *w == "[SECS]").map(|_| "5".to_string()));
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
        for target in ["check", "build"] {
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
    fn agent_brief_wins_over_other_flags() {
        assert_eq!(mode(&["--agent-brief"]), Ok(Mode::AgentBrief));
        assert_eq!(
            mode(&["--card", "1", "--agent-brief"]),
            Ok(Mode::AgentBrief)
        );
    }
}
