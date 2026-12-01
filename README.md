# scarlett-tui

[![CI](https://github.com/kinggs/scarlett-tui/actions/workflows/ci.yml/badge.svg)](https://github.com/kinggs/scarlett-tui/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A keyboard-first terminal mixer, routing matrix and live hardware level meter
for **Focusrite Scarlett** USB audio interfaces on Linux — written in Rust,
talking straight to the mainline Linux kernel's `scarlett2` / FCP ALSA driver
through `libasound`.

The terminal UI runs on any Linux distro, in any terminal. An optional bar
panel is included for [Omarchy](https://omarchy.org) desktops. One compiled
binary powers both. No background daemon when unused, no Electron or GTK
toolkit, no `sudo`, and no hardcoded ALSA `numid`s.

| Part | Runs on | Needs |
|---|---|---|
| Terminal UI (`scarlett-tui`) | Any Linux | A supported interface, kernel 6.7+ and `alsa-lib`. PipeWire is optional (tab 5). |
| JSON interface (`--json`, `--daemon`) | Any Linux | The same. Any bar, script or widget can read it. |
| Bar panel (`Panel.qml`) | Omarchy only | The Omarchy shell. It is a Quickshell QML plugin that imports Omarchy's own `qs.Ui` and `qs.Commons` libraries, so a plain Quickshell setup cannot load it as it stands ⚠ (not tested). |

<p align="center">
  <img src="design/tui-overview.png" alt="Overview tab at 95×30: a one-line header with Locked, 48.0 kHz, red 48V and CLIP badges and the model; every meter on a dB scale with peak ticks, each row naming its source; two muted headphone outputs and one latched clip" width="49%">
  &nbsp;
  <img src="design/tui-matrix.png" alt="Mix matrix tab: mixes A to F across, each naming the output it feeds; quiet dots for −∞; a +3 dB boost in yellow; the cursor cell reversed" width="49%">
</p>

<p align="center">
  <img src="design/tui-io.png" alt="I/O tab as a board: one row per channel with Line/Inst, Air and Pad across; 48V live in its own section; each output's volume and mute on one row; device switches" width="49%">
  &nbsp;
  <img src="design/tui-help.png" alt="The ? overlay: this tab's keys, safety keys, global keys and an About block with model, USB id, firmware and card" width="49%">
</p>

<p align="center"><em>The TUI at 95×30 cells, on a Scarlett 4i4 Gen 3:
overview, mix matrix, I/O, and the <code>?</code> key overlay.</em></p>

The screenshots are the real TUI drawing a demo state: a Scarlett 4i4 Gen 3
fixture with the control names a real one has, set up to show 48V, a latched
clip, muted headphones and a worked mix. They are not a capture of a session.
They are painted in the Tokyo Night palette (the TUI itself uses only the 16
ANSI colours, so it follows whatever theme your terminal has). `make screenshots` regenerates
them without hardware, and `make test` fails when they fall behind the code.
The bar panel's picture is a capture instead (below).

## Why this exists

The mainline Linux kernel already exposes everything inside modern Focusrite
Scarlett interfaces — input switches, 48V phantom power, output volumes and
mutes, the internal routing patchbay, the `Mix A–F` mixer matrix, and real-time
12-bit hardware level meters.

The reference GUI ([`alsa-scarlett-gui`](https://github.com/geoffreybennett/alsa-scarlett-gui))
is great, and `alsamixer` works in a pinch, but if you live in the terminal
there was no dedicated TUI that shows the routing matrix, mix faders, live
meters, and active PipeWire software links together in one place.

### Built on Geoffrey Bennett's work

None of this would be possible without **Geoffrey D. Bennett**. He
reverse-engineered Focusrite's USB protocols, wrote and maintains the Linux
kernel's Scarlett2 and FCP drivers that `scarlett-tui` talks to, and builds
[`alsa-scarlett-gui`](https://github.com/geoffreybennett/alsa-scarlett-gui),
[`fcp-support`](https://github.com/geoffreybennett/fcp-support) (`fcp-server`)
and the [`scarlett2`](https://github.com/geoffreybennett/scarlett2) firmware
tool. `scarlett-tui` uses his driver's public ALSA controls and copies none of
his code ([CREDITS.md](CREDITS.md)). If this project is useful to you, consider
thanking him through
[the donation links in his README](https://github.com/geoffreybennett/alsa-scarlett-gui#donations).

## Status and hardware support

`scarlett-tui` discovers controls, routing, the mix matrix and level meters
from `libasound` (`snd_ctl_*`) at run time; no model is hardcoded. Each model
sits in one of three tiers:

- **Verified by the maintainer on hardware:** every tab used on a real device.
- **Reported working:** a named tester ran it on their device and said it
  worked.
- **Built offline from a state file** ⚠: the tests build the model, the
  `--json` snapshot and every TUI tab from a real device's `alsactl store`
  dump ([tests/fixtures/alsa-state](tests/fixtures/alsa-state/README.md)).
  That checks control names and counts, not the hardware.

On `scarlett2` models the meters need no hardware check: the driver puts them
in routing order before userspace reads them (Geoffrey Bennett, by email,
November 2026). Writes need none either: a write to a control the driver
marks writable works on every model, and one that fails is a driver bug.

| Model family | Linux driver | Status |
|---|---|---|
| **Scarlett 4i4 (3rd Gen)** (`1235:8212`, fw `1605`) | `scarlett2` | **Verified by the maintainer on hardware**: all 5 tabs, live 18-channel meters, 6×8 matrix, Omarchy bar panel |
| **Scarlett 18i8 (2nd Gen)** (`1235:8204`) | `scarlett2` | **Reported working** by Geoffrey Bennett, November 2026: a brief test, scope not detailed. Also built offline from a state file |
| **Scarlett Gen 2** (`6i6`, `18i20`) | `scarlett2` | ⚠ Built offline from a state file |
| **Scarlett Gen 3** (`Solo`, `2i2`, `8i6`, `18i8`, `18i20`) | `scarlett2` | ⚠ Built offline from a state file |
| **Scarlett Gen 4** (`Solo`, `2i2`, `4i4`) | `scarlett2` | ⚠ Built offline from a state file |
| **Scarlett Gen 4 large** (`16i16`, `18i16`, `18i20`) | `fcp` + `fcp-server` | ⚠ Built offline from a state file. Meter order is unconfirmed, so meters keep neutral `Meter NN` labels. |
| **Clarett+** (`2Pre`, `4Pre`, `8Pre`) | `scarlett2` | ⚠ Built offline from a state file |
| **Vocaster** (`One`, `Two`) | `scarlett2` | ⚠ Built offline from a state file |
| **Clarett USB** (`2Pre`, `4Pre`, `8Pre`) | `scarlett2` | ⚠ Control names audited against the driver; no state file |
| **Scarlett Gen 1** (`6i6`, `8i6`, `18i6`, `18i8`, `18i20`) | `mixer_scarlett` | **Not supported** — uses an older, different ALSA control schema (`Master 1L`, `Matrix 01`) |

### Call to action: try it on your Focusrite model (humans & agents)

The maintainer owns only a Scarlett 4i4 (3rd Gen). If you (or your coding
agent) have another Scarlett, Clarett or Vocaster on Linux, try `scarlett-tui`
on it and say what happened. The read-only, privacy-safe playbook is
**[docs/HARDWARE-TESTING.md](docs/HARDWARE-TESTING.md)**.

Open a [Device support](https://github.com/kinggs/scarlett-tui/issues/new?template=device-support.yml)
issue with what you tried and what happened. **Agents are first-class testers
here** — point your agent at `AGENTS.md` and `docs/HARDWARE-TESTING.md`.

### What this does today

The terminal UI, on any Linux:

- **Tab 1 — Overview:** a read-only meters tab. Real-time 12-bit hardware
  `Level Meter` bars with peak hold, a latched clip badge and dBFS readouts
  (mapped in `scarlett2_ports` destination order); each row names the source
  feeding it. The header shows clock sync, sample rate and a 48V badge.
- **Tab 2 — I/O:** a board with one row per channel. `Line/Inst`, `Air`
  (handles both Gen 3 boolean switches and Gen 4 3-state enums), `Pad`, digital
  `Gain` / `Clip Safe` / `Link` (where present), `48V` phantom power in its own
  section (two key presses to enable), `Line 01..NN` hardware volumes with
  their mutes, `Direct Monitor`, and `Standalone` switches.
- **Tab 3 — Device routing:** full hardware router for `Analogue Outputs`,
  `S/PDIF`, `ADAT`, `Mixer Inputs`, `DSP Inputs`, and `PC Capture (Rec)`,
  showing resolved signal chains (e.g. `Mix A ← PCM 1 + Analogue 2 (-6.0 dB)`).
- **Tab 4 — Matrix:** dynamic 2D dB grid (`Mix A..Z × In 01..NN`); each mix
  column names the output it feeds.
- **Tab 5 — PipeWire graph:** live `pw-link` view filtered to Scarlett nodes
  first (toggle `a` for all nodes) so software loopbacks stand out beside
  hardware routing, with `x` to disconnect. These links are software and are
  not stored on the interface. With `pw-dump` available, the tab also names
  the card's PipeWire profile and shows any software volume that is not
  100%: the Scarlett's sink, and each stream playing to or recording from it.
  Above 100% gets a `▲` caution, since it can clip. Read-only.
- **JSON for your own bar or scripts:** `--json` prints one state snapshot;
  `--daemon` is an event-driven JSON-lines interface on stdin/stdout;
  `--meters [SECS]` prints each meter's peak over one read or `SECS` seconds,
  with the same clip latch as the TUI, and exits. Every field, command and
  exit code is in [docs/JSON.md](docs/JSON.md).
- **A bug report in one command:** `--report` prints a plain-text bundle for
  an issue, and a small event log keeps what happened
  ([Event log and bug reports](#event-log-and-bug-reports)).

On Omarchy only:

- **Bar panel (`io.github.kinggs.scarlett-tui`):** a compact bar widget in the
  style of Omarchy's built-in `omarchy.audio` panel — one block per channel
  with live meters while open, input chips, a two-step `48V` switch, output
  mutes and source pickers, and `T` or right-click to open `scarlett-tui` in
  Omarchy's floating terminal window. **Ask agent** starts your default
  coding agent ([Ask an agent](#ask-an-agent)).

### What this does not do (yet)

- **No preset save/load yet** inside the TUI (`alsactl store` / `restore` works alongside it).
- **No PipeWire sample-rate / quantum switching** (intentionally focused on the hardware interface and routing visibility; PipeWire clock stays under PipeWire/WirePlumber).

## Ask an agent

A coding agent can help set up an interface or find out why it is silent.
Tell it to run `scarlett-tui --agent-brief` and follow it. The brief, in
[docs/AGENT-BRIEF.md](docs/AGENT-BRIEF.md), tells the agent to:

- read controls, meters and PipeWire freely, and ask before each change,
  naming every write it needs and the keys that undo it;
- never enable 48V, raise an output level or unmute by itself, but tell you
  which key to press;
- fix a machine setup problem locally, and report only a `scarlett-tui` bug,
  showing you the draft and filing it only after you say yes.

The brief is instructions, not enforcement. Your agent's own permission
prompts are the first brake.

On Omarchy, the bar panel's **Ask agent** button (or `A`) starts Omarchy's
default agent in a terminal with that prompt. It starts the agent with your
own permission settings, not Omarchy's unattended mode: the button adds no
"do not stop to ask" flag, so the agent asks before it acts as you have set
it to. The button is hidden while no default agent is set
(`omarchy default agent <name>`). Claude Code, Codex and Antigravity get the
prompt directly; any other agent opens with the prompt on the clipboard to
paste. ⚠ Not yet started for real from the button for any agent; the commands
are checked by a dry run only.

## What it is not

- **Not affiliated with or endorsed by Focusrite Audio Engineering Ltd.**
  Focusrite, Scarlett, Clarett, and Vocaster are trademarks of Focusrite Audio
  Engineering Ltd., used here only to identify supported hardware.
- **No firmware flashing.** Firmware flashing is a feature `scarlett-tui`
  chooses not to implement. One model's firmware flashed onto another will
  almost certainly brick it. To update firmware, use Geoffrey Bennett's
  [`scarlett2`](https://github.com/geoffreybennett/scarlett2) tool.
- **No proprietary firmware, drivers, or assets** are included in this repository.
- **No privilege escalation:** `scarlett-tui` never runs `sudo` or `pkexec`,
  never installs system packages, and never writes under `/etc` or
  `~/.config/pipewire`.

## How it fits together

```mermaid
flowchart LR
  hw["Focusrite Scarlett USB\n(kernel snd_usb_audio / scarlett2)"]
  pw["PipeWire graph\n(pw-link -l -I)"]

  subgraph bin["scarlett-tui (single Rust binary)"]
    alsa["alsa_ctl.rs\nlibasound snd_ctl_* FFI\n+ event poll()"]
    model["model.rs\ndynamic control, matrix\n& meter model"]
    tui["ui.rs\n5-tab Ratatui TUI\n(ANSI theme colours)"]
    daemon["daemon.rs\n--json / --meters / --daemon\nJSON-lines protocol"]
  end

  plugin["Panel.qml\nOmarchy bar panel (optional)\n(Quickshell + qs.Ui)"]

  hw <--> alsa
  alsa --> model
  model --> tui
  model --> daemon
  pw --> tui
  pw --> daemon
  daemon <-->|"stdin/stdout JSON-lines"| plugin
  plugin -. "T / right-click\nomarchy-launch-or-focus-tui" .-> tui
```

## Requirements

- **Linux kernel 6.7+** (mainline `snd_usb_audio` enables the `scarlett2` mixer
  driver automatically without module options; older kernels require
  `options snd_usb_audio vid=0x1235 pid=0x<pid> device_setup=1`).
- **Large Scarlett Gen 4 (`16i16`, `18i16`, `18i20`):** require Linux `6.14+`
  FCP support and the userspace **`fcp-server`** daemon running so ALSA mixer
  controls exist. Without `fcp-server`, `scarlett-tui` detects the USB card and
  reports *Mixer unavailable* until controls appear.
- **Runtime:** `alsa-lib` (`libasound.so.2`). Optional: `pipewire` (`pw-link`,
  `pw-dump`) for Tab 5. The bar panel additionally needs an Omarchy 4 desktop; nothing
  else in this project does.
- **Build:** Rust `1.100.0` (pinned in `rust-toolchain.toml`, `mise.toml`, and
  `Cargo.toml`), `libasound` linker library (`alsa-lib` / `libasound2-dev`),
  and a C linker.

## Install

### Standalone TUI (any Linux distro)

```sh
git clone https://github.com/kinggs/scarlett-tui.git
cd scarlett-tui
mise install      # optional: installs the pinned Rust 1.100.0
make install      # builds release binary -> ~/.local/bin/scarlett-tui + portable Terminal=true desktop entry
```

Run it in any terminal with:

```sh
scarlett-tui
```

The TUI uses the 16 standard ANSI terminal colours, so it inherits your
terminal's theme automatically. It is designed for a 95×30 window and shows a
"terminal too small" message under 80×24.

### With the bar panel (Omarchy only)

```sh
git clone https://github.com/kinggs/scarlett-tui.git
cd scarlett-tui
make install-plugin
```

This builds and installs `~/.local/bin/scarlett-tui`, updates the desktop entry
for `omarchy-launch-or-focus-tui`, validates `manifest.json` and `Panel.qml`,
links the repository into `~/.config/omarchy/plugins/io.github.kinggs.scarlett-tui`,
and enables the bar widget on the right section of the Omarchy bar.

After a `git pull` or an edit, run `make reload`: it rebuilds, installs the
binary and reloads the panel. The shell does not notice changes in a linked
plugin by itself. `make watch` does the same on every save.

<p align="center">
  <img src="design/panel.png" alt="The bar panel, 400 px wide: model name and Locked · 48 kHz · Gen 3, with the Ask agent and TUI buttons; INPUTS with Line, Air and Pad chips and a meter per input; 48V off and Remember 48V; OUTPUTS with each line's source, meter, level and MUTE button; the key line at the foot" width="335">
</p>

<p align="center"><em>The bar panel in a running Omarchy shell, on a Scarlett
4i4 Gen 3. A screen capture, not rendered from the demo fixture, so update it
by hand when the panel's look changes.</em></p>

*(If you added the repository via `omarchy plugin add https://github.com/kinggs/scarlett-tui.git`,
run `cd ~/.config/omarchy/plugins/io.github.kinggs.scarlett-tui && make install`
once to build the Rust binary. To remove a marketplace checkout, use
`omarchy plugin remove io.github.kinggs.scarlett-tui`.)*

### Remove

```sh
cd /path/to/scarlett-tui
make uninstall
```

Or manually:

```sh
omarchy plugin disable io.github.kinggs.scarlett-tui
rm -f ~/.config/omarchy/plugins/io.github.kinggs.scarlett-tui \
      ~/.local/bin/scarlett-tui \
      "$HOME/.local/share/applications/Scarlett TUI.desktop"
```

Hardware settings live on the Scarlett itself (and ALSA's `alsa-restore.service`
if enabled); uninstalling removes no system configs or saved audio state. The
event log stays in `~/.local/state/scarlett-tui/`; delete that folder to
remove it.

## Keybindings

A key means one thing on every tab; the full table is in
[docs/DESIGN.md](docs/DESIGN.md#keymap), and `?` shows it in the app.

| Key | Action |
|---|---|
| `1`–`5` / `Tab` / `Shift+Tab` | Switch tabs |
| `h`/`j`/`k`/`l` or arrows | Move the cursor; never changes a value |
| `-` / `+` | Level −/+ 1 dB, or previous / next choice |
| `{` / `}` | Level −/+ 6 dB |
| `0` | Unity (`0.0 dB`); press twice if the rise is over +6 dB |
| `m` | Mute an output or a matrix cell; again restores |
| `Space` | Toggle a switch; 48V needs `Space` twice |
| `Enter` | Open the route picker; set the source |
| `x` | Disconnect: route off, or remove a PipeWire link |
| `a` | Show all PipeWire links (Tab 5) |
| `C` | Clear clip latches |
| `c` | Switch card (when multiple Focusrite interfaces are connected) |
| `r` | Rescan ALSA & PipeWire state |
| `?` | Help overlay |
| `q` / `Ctrl+C` | Quit |

### CLI modes

```sh
scarlett-tui [--card N]           # Interactive TUI
scarlett-tui --no-color           # TUI without colour (also NO_COLOR=1 or TERM=dumb)
scarlett-tui --ascii              # TUI with ASCII glyphs and borders
scarlett-tui --list [--json]      # List detected Focusrite USB cards (a JSON array with --json)
scarlett-tui --json [--card N]    # Print current state snapshot as JSON
scarlett-tui --daemon [--card N]  # Event-driven JSON-lines daemon (used by Panel.qml)
scarlett-tui --meters [SECS] [--card N]  # Meter peaks as JSON: one read, or 20 Hz for SECS (max 3600)
scarlett-tui --report [--card N] [--keep-name]  # Plain-text bug report on stdout
scarlett-tui --agent-brief        # Print the brief for a coding agent (docs/AGENT-BRIEF.md and the TUI's keys)
scarlett-tui --json-doc           # Print docs/JSON.md
```

The JSON fields, daemon commands and exit codes are in
[docs/JSON.md](docs/JSON.md), which `--json-doc` prints.

### Event log and bug reports

The TUI and the daemon keep a small event log at
`~/.local/state/scarlett-tui/scarlett-tui.log` (or under `$XDG_STATE_HOME`).
It records events, never meter data: card connects and disconnects, failed
writes and readbacks, rebuilds, `pw-link` errors, daemon starts and stops,
clip latches. It is about 256 KB with one rotated copy (`.1`), and stays on
your machine unless you attach it. `SCARLETT_TUI_LOG=off` turns it off;
`SCARLETT_TUI_LOG=debug` also records every write. One-shot commands such as
`--json` log only at `debug`.

For a bug report, run:

```sh
scarlett-tui --report > scarlett-report.txt
```

The file holds the version, the kernel release, the card, the `--json`
snapshot, an `alsactl store` dump of every control and the last 200 log
lines. The device name of the large Gen 4 interfaces is blanked (zeros),
because it may hold part of the serial number; `--keep-name` keeps it.
Review the file before you post it.

## Build, test, and lint

```sh
make test    # toolchain pin check, plugin & QML UI-safety check, cargo test (builds every model from tests/fixtures/alsa-state)
make lint    # cargo fmt --check, cargo clippy -D warnings, plugin check
make build   # release binary (target/release/scarlett-tui)
```

## Why MIT

Anyone — including other Omarchy plugin authors, Linux audio maintainers, or
Focusrite — should be able to reuse any part of this without licensing friction.
All `libasound` calls use the public C ABI dynamically linked at runtime; no GPL
driver or GUI source code is copied into this repository.

## Contributing

Contributions from people and coding agents are welcome under the same rules.
Read [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md) before
starting.

## Licence

[MIT](LICENSE). Copyright (c) 2026 Kenny Inggs and the scarlett-tui
contributors. Third-party credits and licences are listed in
[CREDITS.md](CREDITS.md).
