# Contributing

Contributions are welcome from people and coding agents alike. The same rules
hold for both.

One person maintains this project in spare time. Replies may be slow. A small,
tested pull request that follows the rules below gets merged soonest.

## Quick workflow

1. Open or pick an issue (especially for new Focusrite model quirks or UI
   changes).
2. Fork the repository and branch from `main`. Once the panel is listed,
   a fresh clone or fork lands on `stable`, the released code that plugin
   users follow: run `git switch main` first.
3. Make small commits with plain-English messages (one intent per commit).
4. Run `make verify-and-fix` after each edit (it formats the Rust and runs
   the checks your change touches, in seconds), and `make verify` once
   before pushing (every check and the release build). `make help` lists
   the rest; [AGENTS.md](AGENTS.md#when-to-run-which) says when to run which.
   [Build, test, and lint](#build-test-and-lint) has the commands.
5. Open a pull request into `main` with the template filled in. GitHub
   offers `stable` as the base once it is the default branch; choose `main`
   (`gh pr create --base main`). CI fails a pull request into `stable`, and
   changing its base to `main` fixes it
   ([docs/RELEASING.md](docs/RELEASING.md#the-stable-branch)).
6. CI must pass. Pull requests are squash-merged.

## Credit for your work

- **You stay the author.** The maintainer squash-merges every pull request
  into one commit, and that commit keeps you as its author. Anyone else
  whose commits are in it is kept with a `Co-authored-by` trailer.
- **You are named.** The `CHANGELOG.md` entry for your change names you
  by your GitHub handle, and the release notes, which are that version's
  changelog section, carry it. Say in the pull request if you would rather
  not be named.

## Build, test, and lint

Building needs what the README's
[From a checkout](README.md#install-the-binary) route lists: Rust 1.88 or
newer, a C linker and the ALSA development headers. Then:

```sh
make verify-and-fix  # after every edit: cargo fmt, then only the checks the change touches (seconds)
make verify          # before a pull request: every check and the release build, side by side (also: make check)
make help            # every target, one line each
```

`make test` (toolchain and version checks, the plugin & QML UI-safety
check, `cargo test`, which builds every model from
`tests/fixtures/alsa-state`), `make lint` (`cargo fmt --check`, Clippy with
warnings denied, the plugin check, the workflow lint) and `make build` (the release binary,
`target/release/scarlett-tui`) still run their parts alone.

The tests need a git checkout or a release's source tarball. The published
crate carries only the source and the files it embeds, not the state-file
fixtures, so `cargo test` does not build from it.

## How it fits together

```mermaid
flowchart LR
  hw["Focusrite Scarlett USB\n(kernel snd_usb_audio / scarlett2)"]
  pw["PipeWire graph\n(pw-link -l -I)"]

  subgraph bin["scarlett-tui (single Rust binary)"]
    alsa["alsa_ctl.rs\nlibasound snd_ctl_* FFI\n+ event poll()"]
    model["model.rs\ndynamic control, matrix\n& meter model"]
    tui["ui/\n5-tab Ratatui TUI\n(ANSI theme colours)"]
    daemon["daemon.rs\n--json / --meters / --daemon\nJSON-lines protocol"]
  end

  plugin["Service.qml + Panel.qml\nOmarchy bar panel (optional)\none daemon, a view per monitor"]

  hw <--> alsa
  alsa --> model
  model --> tui
  model --> daemon
  pw --> tui
  pw --> daemon
  daemon <-->|"stdin/stdout JSON-lines"| plugin
  plugin -. "T / right-click\nomarchy-launch-or-focus" .-> tui
```

[AGENTS.md](AGENTS.md#the-map) maps every file.

## Developing the panel

Omarchy only. `make install-plugin` in your own checkout installs the
binary, links the checkout into the plugin folder and enables the widget.
After a `git pull` or an edit, run `make reload`: it rebuilds, installs the
binary and reloads the panel, restarting the shell when the QML changed (a
plugin reload alone keeps the QML it already loaded). The shell does not
notice changes in a linked plugin by itself. `make watch` does the same on
every save. Why, and what each change needs:
[AGENTS.md](AGENTS.md#seeing-a-change-in-the-live-panel).

## Screenshots

The README's screenshots are the real TUI drawing a demo state: a Scarlett
4i4 Gen 3 fixture with the control names a real one has, set up to show
48V, a latched clip, muted headphones and a worked mix. They are not a
capture of a session. They are painted in the Tokyo Night palette (the TUI
itself uses only the 16 ANSI colours, so it follows whatever theme your
terminal has). `make screenshots` regenerates them without hardware, and
`make test` fails when they fall behind the code. The bar panel's picture
is a capture instead
([The bar panel](README.md#the-bar-panel-omarchy-only)), updated by hand.

## Rules for every change

- **Dynamic discovery over hardcoding.** Do not hardcode ALSA `numid`s or assume
  a fixed channel/mix count. Every Scarlett size (Solo through 18i20, Gen 2
  through Gen 4, Clarett, Vocaster) should degrade cleanly.
- **Control device only, never PCM.** Never call `snd_pcm_open`; touching PCM
  directly steals the interface from PipeWire.
- **Stable Rust only.** Keep `rust-toolchain.toml` and `mise.toml` in sync,
  and keep the code building on the minimum version, `rust-version` in
  `Cargo.toml` (`make check-toolchain`; CI tests on both).
- **Keep the panel's QML (`Panel.qml`, `Service.qml`) safe and native.** Every `Text` element must set
  `textFormat: Text.PlainText`, every animation duration must use
  `Style.duration(...)`, and no `sudo`/`pkexec` calls are permitted.
  `make check-plugin` enforces this.
- **Hardware vs. unit-test honesty.** Clearly separate what was verified on
  physical hardware from what was tested only against synthetic fixtures. Mark
  anything unverified with `⚠`.
- **Keep private data out of issues and fixtures.** Do not paste your hardware
  serial number, username, or local home paths into fixtures or pull requests.
- **Licence hygiene.** This project is MIT. Do not copy GPL/LGPL code (such as
  kernel driver C code or `alsa-scarlett-gui` source) into this repository.
  Credit every reference in [CREDITS.md](CREDITS.md).
- **State files are data, not code.** The `alsactl store` dumps in
  `tests/fixtures/alsa-state/` come verbatim from `alsa-scarlett-gui`'s
  `demo/` directory. Geoffrey D. Bennett confirmed by email, November 2026,
  that he considers them uncopyrightable lists of facts. Keep them verbatim;
  see that folder's README before adding one.

## Testing new Focusrite models

If you own a Scarlett, Clarett, or Vocaster model marked `⚠` in the README:

1. Try `scarlett-tui` on it: inputs, outputs, routing, the matrix and meters.
2. Open a **Device support** issue saying what you tried and what happened.
3. For a bug, attach `scarlett-tui --report > scarlett-report.txt`, reviewed
   first. [docs/HARDWARE-TESTING.md](docs/HARDWARE-TESTING.md) has the
   details and the manual `alsactl` fallback.

## AI-assisted contributions

Welcome — parts of this project were built with coding agents.

- Read [AGENTS.md](AGENTS.md) first.
- State in the pull request what was generated and what you tested yourself.
- Keep `Co-Authored-By` trailers on commits when an agent assisted.
- You are responsible for what you submit, however it was written.

## Conduct and security

- [Code of conduct](CODE_OF_CONDUCT.md)
- [Security policy](SECURITY.md): report vulnerabilities privately, not in a
  public issue.
