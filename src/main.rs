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
           scarlett-tui --list               List detected Focusrite USB cards\n  \
           scarlett-tui --help               Show this help\n\n\
         JSON fields, daemon commands and exit codes: docs/JSON.md in the source repository"
    );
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

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut mode = "tui";
    let mut card_override: Option<u32> = None;
    let mut no_color = false;
    let mut ascii = false;
    let mut meters_secs = 0.0;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_help();
                return;
            }
            "--json" => mode = "json",
            "--daemon" => mode = "daemon",
            "--list" => mode = "list",
            "--meters" => {
                mode = "meters";
                match parse_meters_secs(args.get(i + 1).map(String::as_str)) {
                    Ok(Some(secs)) => {
                        meters_secs = secs;
                        i += 1;
                    }
                    Ok(None) => {}
                    Err(msg) => {
                        eprintln!("{msg}");
                        process::exit(2);
                    }
                }
            }
            "--no-color" => no_color = true,
            "--ascii" => ascii = true,
            "--card" => {
                if let Some(val) = args.get(i + 1)
                    && let Ok(n) = val.parse::<u32>()
                {
                    card_override = Some(n);
                    i += 1;
                } else {
                    eprintln!("--card requires a numeric ALSA card index");
                    process::exit(2);
                }
            }
            other => {
                eprintln!("Unknown argument: {other}");
                process::exit(2);
            }
        }
        i += 1;
    }

    match mode {
        "list" => {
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
        "json" => process::exit(daemon::run_once_json(card_override)),
        "daemon" => process::exit(daemon::run_daemon(card_override)),
        "meters" => process::exit(daemon::run_meters(card_override, meters_secs)),
        _ => {
            let opts = ui::RenderOpts::from_env(
                no_color,
                ascii,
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
    use super::parse_meters_secs;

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
}
