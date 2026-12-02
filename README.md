# scarlett-tui

[![CI](https://github.com/kinggs/scarlett-tui/actions/workflows/ci.yml/badge.svg)](https://github.com/kinggs/scarlett-tui/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Built With Ratatui](https://img.shields.io/badge/Built_With_Ratatui-000?logo=ratatui&logoColor=fff)](https://ratatui.rs/)

A keyboard-first terminal UI (TUI) for **Focusrite Scarlett, Clarett and
Vocaster** USB audio interfaces on Linux: input switches, 48V, output levels,
hardware routing, the mix matrix and live hardware level meters, in one
terminal window. Written in Rust with Ratatui, it talks straight to the
mainline Linux kernel's `scarlett2` / FCP ALSA driver through `libasound`.

**Install:** the checked binary from the
[latest release](https://github.com/kinggs/scarlett-tui/releases/latest), a
package, or a checkout: every route is under [Install](#install).

The terminal UI runs on any Linux distro, in any terminal. An optional bar
panel is included for [Omarchy](https://omarchy.org) desktops. One compiled
binary powers both. No Electron or GTK toolkit, no `sudo`, and no hardcoded
ALSA `numid`s. Not affiliated with Focusrite ([What it is not](#what-it-is-not)).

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
The bar panel's picture is a capture instead ([The bar panel](#the-bar-panel-omarchy-only)).

## Compared with alsamixer, amixer and alsa-scarlett-gui

The mainline Linux kernel already exposes everything inside these interfaces
as ALSA controls: input switches, 48V phantom power, output volumes and
mutes, the routing patchbay, the `Mix A–Z` matrix and 12-bit hardware level
meters. Three good tools already reach them:

- **`alsamixer`** (alsa-utils) is the terminal mixer every Linux system has.
  It shows the card's controls as a flat list of faders and switches; the
  routing is one choice per destination and the mix matrix one fader per
  cell, with no meters and no view of what feeds what.
- **`amixer`** (alsa-utils) reads and sets one control at a time from the
  command line, which makes it the tool for scripts. `scarlett-tui --json`
  and `--daemon` are the structured counterpart.
- **[`alsa-scarlett-gui`](https://github.com/geoffreybennett/alsa-scarlett-gui)**
  is the reference control panel, a graphical app by Geoffrey Bennett, who
  also wrote the kernel driver. It does more than `scarlett-tui`:
  drag-and-drop routing, presets, DSP controls on the Vocaster, Scarlett 1st
  Gen support and integrated firmware updates. If you want a window, use it.

`scarlett-tui` is for people who live in a terminal: the routing matrix, mix
faders, live meters and the PipeWire links to the card together in one
keyboard-driven window, plus a JSON interface for bars and scripts.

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

On Omarchy only, the **bar panel** (`io.github.kinggs.scarlett-tui`): live
meters while open, input chips, a two-step `48V` switch, output mutes and
source pickers, and the TUI one key away
([The bar panel](#the-bar-panel-omarchy-only)).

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

The brief is instructions, not enforcement. Where your agent has permission
prompts switched on, they are the first brake.

On Omarchy, the bar panel's **Ask agent** button (or `A`) starts Omarchy's
default agent in a terminal with that prompt. **It starts the agent exactly
as Omarchy's own agent key does**, through Omarchy's launcher
(`omarchy-agent-prompt`):

- **The agent runs in Omarchy's unattended mode.** For most agents that is
  their "do not stop to ask" setting (`codex --approve-for-me`,
  `claude --permission-mode auto`, and so on), so the agent may read your
  interface, and act, without a permission prompt. The button adds no flag
  of its own.
- **The brief is what makes a change yours to approve.** It tells the agent
  to ask in the conversation before each change and never to switch on 48V
  or raise a level itself, whatever it is set to approve.
- **Want a prompt before every command?** Start your agent yourself, as you
  normally do, and give it the prompt above.
- The button is hidden while no default agent is set
  (`omarchy default agent <name>`). An agent that takes no starting prompt
  opens with the prompt on the clipboard to paste.

Why it is so: started plain, Codex's sandbox hid the sound devices and the
session could not ask to leave it, so the agent could read nothing live
([docs/AGENT-SANDBOXES.md](docs/AGENT-SANDBOXES.md)). Until 2 December 2026
the button started the agent with no permission flag at all.

Some agents' sandboxes hide the sound devices. Codex's does: there the
agent must ask you to run its reads outside the sandbox, and it can ask
only when Codex trusts the folder it started in (or `approval_policy =
"on-request"` is set in `~/.codex/config.toml`). Without that it can only
tell you which keys to press. What is known for each agent is in
[docs/AGENT-SANDBOXES.md](docs/AGENT-SANDBOXES.md).

### When the agent cannot read the interface

If your agent says it cannot open the interface or PipeWire (its sandbox
hides them), run this in a terminal and leave it open while the agent
works:

```sh
scarlett-tui --snapshot --follow
```

It reads the interface, its meters and PipeWire every two seconds, read
only, and writes them to `~/.local/state/scarlett-tui/snapshot/`, which
most sandboxes can still read. USB serial numbers, your home folder,
username and hostname are blanked in every file. Ctrl-C stops it; the
agent can tell from the files' `updated` time that it has stopped.

`scarlett-tui --snapshot` (once) also prints its findings, such as an
application asking PipeWire for a different quantum than the graph runs
at, which can leave that application silent. Every field is in
[docs/JSON.md](docs/JSON.md#--snapshot-files-for-an-agent-in-a-sandbox).

## What it is not

- **Not affiliated with or endorsed by Focusrite Audio Engineering Ltd.**
  Focusrite, Scarlett, Clarett, and Vocaster are trademarks of Focusrite Audio
  Engineering Ltd., used here only to identify supported hardware.
- **No firmware updates.** Firmware updates are a feature this project
  chooses not to implement (Kenny's ruling): one model's firmware flashed
  onto another will almost certainly brick it. To update firmware, use
  Geoffrey Bennett's [`scarlett2`](https://github.com/geoffreybennett/scarlett2)
  tool or the firmware update in `alsa-scarlett-gui`.
- **No proprietary firmware, drivers, or assets** are included in this repository.
- **No privilege escalation:** `scarlett-tui` never runs `sudo` or `pkexec`,
  never installs system packages, and never writes under `/etc` or
  `~/.config/pipewire` ([What this touches](#what-this-touches)).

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

## Requirements

- **Linux kernel 6.7+** (mainline `snd_usb_audio` enables the `scarlett2` mixer
  driver automatically without module options; older kernels require
  `options snd_usb_audio vid=0x1235 pid=0x<pid> device_setup=1`).
- **Large Scarlett Gen 4 (`16i16`, `18i16`, `18i20`):** require Linux `6.14+`
  FCP support and the userspace **`fcp-server`** daemon running so ALSA mixer
  controls exist. Without `fcp-server`, `scarlett-tui` detects the USB card and
  reports *Mixer unavailable* until controls appear.
- **Runtime:** `alsa-lib` (`libasound.so.2`). Optional: `pipewire` (`pw-link`,
  `pw-dump`) for Tab 5. The bar panel additionally needs an Omarchy 4 desktop
  ([its requirements](#requirements-for-the-panel)); nothing else in this
  project does.
- **Build:** Rust 1.88 or newer (the minimum, `rust-version` in
  `Cargo.toml`, tested in CI; development uses the pin in
  `rust-toolchain.toml` and `mise.toml`), a C linker, and the ALSA
  development headers: `alsa-lib` on Arch, `libasound2-dev` on Debian and
  Ubuntu, `alsa-lib-devel` on Fedora and openSUSE.

## Install

### Install the binary

Pick one route. Each puts one `scarlett-tui` on your `PATH`, and
`scarlett-tui --version` prints the version you have. The release builds
are for `x86_64` and `aarch64` Linux with glibc 2.35 or newer.

- **The release archive, checked.** In a new, empty folder, with the
  GitHub CLI (`gh`):

  ```sh
  gh release download --repo kinggs/scarlett-tui --pattern "scarlett-tui-$(uname -m)-*" --pattern SHA256SUMS
  sha256sum -c --ignore-missing SHA256SUMS
  gh attestation verify scarlett-tui-*.tar.gz --repo kinggs/scarlett-tui
  tar -xzf scarlett-tui-*.tar.gz
  install -Dm755 scarlett-tui-*/scarlett-tui ~/.local/bin/scarlett-tui
  ```

  `sha256sum -c` checks the download against the release's checksums;
  `gh attestation verify` (needs `gh auth login`) checks that this
  repository's release workflow built it. Without `gh`, download the same
  two files from the
  [release page](https://github.com/kinggs/scarlett-tui/releases/latest)
  and run the same lines from `sha256sum` on.
- **The install script**, which does the same download and checks for you
  and is what the panel's **Install TUI** button runs
  ([what it checks](#install-the-binary-from-the-panel)):
  `bash scripts/install-binary.sh` from a checkout or the panel's plugin
  folder.
- **Arch Linux, from the AUR:**
  [`scarlett-tui-bin`](https://aur.archlinux.org/packages/scarlett-tui-bin)
  installs the release binary;
  [`scarlett-tui`](https://aur.archlinux.org/packages/scarlett-tui) builds
  it from the release's source. Both install `/usr/bin/scarlett-tui` and a
  plain desktop entry, with your AUR helper or `makepkg`.
- **With Cargo, from crates.io:** `cargo binstall scarlett-tui` fetches the
  release binary ([cargo-binstall](https://github.com/cargo-bins/cargo-binstall));
  `cargo install --locked scarlett-tui` builds it, and needs the build
  tools under [Requirements](#requirements).
- **From a checkout**, built with the pinned Rust:

  ```sh
  git clone https://github.com/kinggs/scarlett-tui.git
  cd scarlett-tui
  mise install      # optional: installs the pinned Rust
  make install      # release build -> ~/.local/bin/scarlett-tui, plus a desktop entry
  ```

  `make install` also writes `Scarlett TUI.desktop`: a plain
  `Terminal=true` entry, or Omarchy's floating terminal window where
  `omarchy-launch-or-focus` exists. `PREFIX=/some/dir` installs elsewhere.

To update, take the same route again: a newer release, your package
manager, or `git pull` and `make install` in the same checkout.

### Run the TUI (any Linux distro)

```sh
scarlett-tui
```

The TUI uses the 16 standard ANSI terminal colours, so it inherits your
terminal's theme automatically. It is designed for a 95×30 window and shows a
"terminal too small" message under 80×24.

## The bar panel (Omarchy only)

<p align="center">
  <img src="design/panel.png" alt="The bar panel, 400 px wide: model name and Locked · 48 kHz · Gen 3, with the Ask agent and TUI buttons; INPUTS with Line, Air and Pad chips and a meter per input; 48V off and Remember 48V; OUTPUTS with each line's source, meter, level and MUTE button; the key line at the foot" width="335">
</p>

<p align="center"><em>The bar panel in a running Omarchy shell, on a Scarlett
4i4 Gen 3. A screen capture, not rendered from the demo fixture, so update it
by hand when the panel's look changes.</em></p>

A compact bar widget in the style of Omarchy's built-in `omarchy.audio`
panel: one block per channel with live meters while open, input chips
(`Line/Inst`, `Air`, `Pad`), a two-step `48V` switch, output mutes and
source pickers, and the full TUI one key away.

### Requirements for the panel

- **The Omarchy 4 shell.** The panel imports Omarchy's `qs.Ui` and
  `qs.Commons`, and opens the TUI with `omarchy-launch-or-focus`.
- **`scarlett-tui` on the shell's `PATH`.** The panel runs
  `scarlett-tui --daemon` and nothing else. The panel's **Install TUI**
  button ([below](#install-the-binary-from-the-panel)) or `make install`
  puts it in `~/.local/bin`, which is on the shell's `PATH` in a default
  Omarchy install ⚠ (seen on one machine).
- **A binary as new as the panel.** The panel follows this repository's
  default branch; **Install TUI** and **Update TUI** fetch the release with
  the panel's own version, and a binary you built is whatever you last
  built.

When a piece is missing, the panel says so instead of showing controls:

| What is missing | Bar icon | The panel says |
|---|---|---|
| `scarlett-tui` not on `PATH` | Slashed glyph, faint ring, `?` | "scarlett-tui is not installed", an **Install TUI** button where **TUI** usually is (or `I`), and **Open install page** for doing it by hand. It looks again every 3 seconds and whenever you open the panel, so installing the binary either way is enough. The **Ask agent** and **TUI** buttons are hidden until then, because the agent's first step runs `scarlett-tui`. |
| The binary is too old for the panel | Dimmed glyph, `!` | "Update scarlett-tui", the protocol it needs and the one the binary speaks ([docs/JSON.md](docs/JSON.md#version-and-protocol)), and **Update TUI** (or `I`) beside **Open install page**. No controls until it is updated. |
| A newer version of the binary goes with the panel | The usual glyph, plus a small `↑` | Everything works as usual, plus one line, "scarlett-tui 0.1.0 is installed; this panel is 0.1.1. Click Update TUI (or press I) to get the fixes.", and **Update TUI**. Only the two version numbers on this machine are compared; nothing asks GitHub until you click. A binary as new as the panel or newer offers nothing. |
| Installing | The same | **Installing…** (greyed) and the step it is on: "Downloading…", "Checking the SHA-256…", "Checking that it starts…", then "Installed…". If it stops, "Could not install:" and the reason in one sentence. |
| The daemon is starting | Slashed glyph, faint ring | "Starting", until its first answer. |
| The daemon stopped | Slashed glyph, faint ring | "Backend unavailable · restarting"; it starts again after 1, 2, 4, 8, then 16 seconds. |
| The daemon stopped six times in a row | Slashed glyph, faint ring, `!` | "Backend stopped", a line pointing to `scarlett-tui --report`, and **Start again** (or `r`). |
| No interface plugged in | Slashed glyph | "Not connected"; plug in to restore. |
| Interface found, no mixer controls | Dimmed glyph, `!` | "Mixer unavailable": check the driver, or `fcp-server` on a large Gen 4 ([Troubleshooting](#troubleshooting)). |
| A replacement bar instead of Omarchy's own | Slashed glyph, faint ring, `!` | "Needs the built-in bar": other bars give the panel no service to run the daemon in. ⚠ Not tested. |

One daemon serves the bar on every monitor. The "Install" state, the
restart timing and the stop after six failures were seen in a running shell
on one two-monitor machine; the "too old" state is checked by `make check`
only ⚠. The "newer version" state's `↑` was seen on the bar there, with
the panel's version raised by hand; its panel line and tooltip were not
looked at and **Update TUI** was not clicked ⚠ (1 December 2026). The install script was run in that shell against the release
candidate `v0.1.0-rc.1`, and the panel started the downloaded binary a
second later; the **Install TUI** button itself was not clicked there, and
its progress and failure lines were not seen ⚠ (1 December 2026).

### Add the panel

```sh
omarchy plugin add https://github.com/kinggs/scarlett-tui.git --enable
omarchy bar move io.github.kinggs.scarlett-tui --before omarchy.audio   # optional: next to the volume icon
```

Then open the panel and click **Install TUI**, or
[install the binary](#install-the-binary) by hand first.

### Install the binary from the panel

Nothing is downloaded until you click **Install TUI** (or **Update TUI**).
The click runs `scripts/install-binary.sh` from the plugin's folder, which:

1. picks the build for this machine from `uname -m`: `x86_64` or `aarch64`
   (anything else gets "no release binary for this machine" and the
   by-hand route);
2. downloads, over HTTPS from
   `https://github.com/kinggs/scarlett-tui/releases/download/v<version>/`,
   the release whose version is the panel's own (`manifest.json`):
   `SHA256SUMS` and `scarlett-tui-<arch>-unknown-linux-gnu-v<version>.tar.gz`,
   into a temporary folder;
3. checks the archive's SHA-256 against `SHA256SUMS`, and, if the GitHub
   CLI (`gh`) is installed and logged in, checks the archive's build
   attestation: that this repository's release workflow built it for that
   tag (`gh attestation verify`). Without `gh` it says "Build attestation
   not checked";
4. takes only `scarlett-tui` out of the archive, checks that it runs and
   prints `scarlett-tui <version>`;
5. moves it into `~/.local/bin/scarlett-tui` in one step, so the file there
   is the old one or the new one, never half of one. A `scarlett-tui`
   already there that is newer, or that does not say its version (one you
   built yourself and changed, a link, a script), is left alone and the
   panel says so;
6. deletes the temporary folder. The panel then finds the binary on `PATH`
   and starts it.

It touches one download from GitHub and one file in `~/.local/bin`. It asks
for no password, installs no package, starts no service and needs no Rust.
If `~/.local/bin` is not on the shell's `PATH`, it says so in the panel.

**What the check protects against:** a broken, cut-off or altered download,
and a file served by anything other than GitHub for this repository.
**What it does not:** `SHA256SUMS` comes from the same release as the
archive, so someone able to replace this repository's release files could
replace both. The build attestation, checked when `gh` is there, narrows
that to someone able to run this repository's release workflow. Neither
protects against a bad change merged into the source and released.

The same script runs by hand from the plugin folder or a checkout:
`bash scripts/install-binary.sh --print` says what it would fetch;
`--help` lists `--version`, `--tag` (for a release candidate),
`--bin-dir` and `--force`, and its exit codes.

A checkout added with `omarchy plugin add` lives in
`~/.config/omarchy/plugins/io.github.kinggs.scarlett-tui`. Build the binary
in a separate clone, as above, not in that folder: the shell watches the
plugins folder recursively for changes (`inotifywait -r` in its
`PluginRegistry.qml`), and a Cargo build there writes `target/` into it,
which may make the panel reload over and over. ⚠ Read from the shell's
code, not tested. The linked install under
[Developing the panel](#developing-the-panel) is not affected, because the
watcher does not follow the link.

### Update the panel

The panel and the binary update separately:

```sh
omarchy plugin update io.github.kinggs.scarlett-tui   # the panel
```

and **Update TUI** in the panel when it asks, or `git pull` with
`make install` in your binary checkout
([Install the binary](#install-the-binary)). The panel follows the default
branch, `stable`, which moves only at a release
([docs/RELEASING.md](docs/RELEASING.md)). So the
panel can be newer than the binary. Update the plugin to get program fixes;
the panel then offers **Update TUI**, with a small `↑` on its bar icon,
whenever the binary's version is older than its own. When it needs a newer
protocol than the binary speaks, it shows "Update scarlett-tui" (above)
instead, without controls, until you update. **Update TUI** restarts the
daemon on the new binary, and the `↑` goes. A `scarlett-tui` installed by a
package manager is updated by that package manager: the panel's install
puts its copy in `~/.local/bin` and says when another one comes first on
`PATH`, and it never replaces a newer binary. A running panel
otherwise keeps the daemon it started, so after installing a new binary by
hand run `omarchy-shell shell rescanPlugins` (or restart the shell with
`omarchy-restart-shell`) to start the new one. After a panel update,
restart the shell: a rescan keeps running the panel code the shell has
already loaded. ⚠ Seen on one machine, 1 December 2026.

### Panel keys

The panel takes the keyboard while it is open. `?` shows this list in its
footer.

| Key | Action |
|---|---|
| `↑` `↓` or `k` `j` | Move between rows: inputs, 48V, outputs |
| `←` `→` or `h` `l` | Move across an input's chips, or an open output's sources |
| `Space` | Toggle the chip; 48V takes two presses within 3 seconds |
| `Enter` | Open an output's sources; again sets the highlighted source |
| `m` | Mute or unmute the output under the cursor |
| `C` | Clear clip latches |
| `r` | Refresh from the interface |
| `T` | Open the full TUI in Omarchy's floating terminal |
| `A` | Ask your default agent ([Ask an agent](#ask-an-agent)); only while one is set |
| `I` | **Install TUI** or **Update TUI**; only while `scarlett-tui` is missing, too old, or older than the panel |
| `O` | Open the README's install section; only while `scarlett-tui` is missing or too old, or after a failed update |
| `Tab` / `Shift+Tab` | Move to the next or previous panel on the bar |
| `?` | Show or hide the key list |
| `Esc` | Close an open output's sources, then close the panel |

With the mouse, left-click on the bar icon opens the panel and right-click
(or middle-click) opens the TUI. Scrolling over the icon does nothing
([below](#deliberately-absent-from-the-panel)).

### Bind a key to the panel

The panel answers to the shell's `toggle` call, the same one Omarchy's own
`Super+Ctrl+A` uses for its audio panel. Add a line to
`~/.config/hypr/bindings.lua`:

```lua
o.bind("SUPER + CTRL + ALT + A", "Scarlett", { panel = "io.github.kinggs.scarlett-tui" })
```

`Super+Ctrl+Alt+A` is free in Omarchy's default bindings; pick any key you
like. The same call from a terminal or script:

```sh
omarchy-shell shell toggle io.github.kinggs.scarlett-tui
```

⚠ The command was run against a live shell (Omarchy 4.0.0 alpha); the
`bindings.lua` line follows Omarchy's own bindings and was not loaded.

### Deliberately absent from the panel

- **System volume, the default output device and per-app volumes:** Omarchy's
  built-in Audio panel (`omarchy.audio`) does these for every sound card.
- **The mix matrix, full routing, changing output levels and PipeWire
  links:** the TUI (`T`). The panel shows each output's level but does not
  change it. The panel's source picker lists the common sources and says how
  many more the TUI has.
- **Scroll to change a level:** never (Kenny's ruling), so a stray scroll
  cannot raise a monitor level.

### Developing the panel

`make install-plugin` in your own checkout installs the binary, links the
checkout into the plugin folder and enables the widget. After a `git pull`
or an edit, run `make reload`: it rebuilds, installs the binary and reloads
the panel, restarting the shell when the QML changed (a plugin reload alone
keeps the QML it already loaded). The shell does not notice changes in a
linked plugin by itself. `make watch` does the same on every save.

## What this touches

No root and no system files: nothing runs `sudo` or `pkexec`, installs a
package, or writes under `/etc` or `~/.config/pipewire`. This is every file
`scarlett-tui` and its panel write:

| Path | Written by | What |
|---|---|---|
| `~/.local/bin/scarlett-tui` | `make install`, or the panel's **Install TUI** / **Update TUI** (`scripts/install-binary.sh`) | The binary. An AUR package puts it in `/usr/bin` instead, through your package manager |
| `~/.local/share/applications/Scarlett TUI.desktop` | `make install` | The launcher entry |
| `~/.local/state/scarlett-tui/` (or `$XDG_STATE_HOME/scarlett-tui/`) | The TUI and the daemon | The event log, about 256 KB with one rotated copy ([Event log](#event-log-and-bug-reports)) |
| `~/.local/state/scarlett-tui/snapshot/` | `scarlett-tui --snapshot`, only when you run it | Three small JSON files of live readings for a coding agent, serial numbers blanked ([When the agent cannot read the interface](#when-the-agent-cannot-read-the-interface)) |
| `~/.config/omarchy/plugins/io.github.kinggs.scarlett-tui` | `omarchy plugin add`, or `make install-plugin` | The panel: a checkout, or a link to yours |

Mixer settings live on the interface itself, and ALSA's
`alsa-restore.service` restores them where it is enabled. The panel's daemon
runs while the panel is loaded and reads meters only while the panel is
open; the TUI runs no background process.

### Remove

A package (the AUR, or `cargo install`) is removed by the tool that
installed it. From a checkout, `make uninstall` removes the binary, the
desktop entry and a plugin link made by `make install-plugin`. A panel added with
`omarchy plugin add` is removed with:

```sh
omarchy plugin remove io.github.kinggs.scarlett-tui
```

By hand:

```sh
rm -f ~/.local/bin/scarlett-tui "$HOME/.local/share/applications/Scarlett TUI.desktop"
rm -rf ~/.local/state/scarlett-tui    # the event log, if you want it gone
```

Uninstalling changes no setting on the interface.

## Troubleshooting

- **"No Focusrite USB interfaces found."** Check that the interface is
  plugged in and shows in `scarlett-tui --list` and `cat /proc/asound/cards`.
  A Scarlett Gen 1 uses a different driver and is not supported. On a kernel
  older than 6.7, the `scarlett2` driver needs the `snd_usb_audio` option
  under [Requirements](#requirements).
- **"Scarlett found, but its controls cannot be opened".** The card is in
  `/proc/asound`, but its control device in `/dev/snd` does not open. Inside
  a sandbox (a coding agent's, a container, a Flatpak) `/dev/snd` is often
  hidden: run `scarlett-tui` outside it. "Permission denied" outside a
  sandbox means your user may not use audio devices; a local login session
  or the `audio` group gives that. `--json` exits 3 and says which in
  `control_error`.
- **"Mixer unavailable" on a Scarlett 16i16, 18i16 or 18i20 4th Gen.** These
  use the FCP driver, whose mixer controls appear only while Geoffrey
  Bennett's [`fcp-server`](https://github.com/geoffreybennett/fcp-support)
  runs (Linux 6.14 or newer). `scarlett-tui` picks them up when they appear.
- **The panel says "scarlett-tui is not installed" or "Update scarlett-tui".**
  Click **Install TUI** or **Update TUI**, or see
  [Requirements for the panel](#requirements-for-the-panel). If the install
  fails, the panel gives the reason; `bash scripts/install-binary.sh` in the
  plugin folder prints the same in a terminal.
- **An application on PipeWire's JACK (seen with VCV Rack) is silent or
  will not start playing.** Another stream was already running at a
  different buffer size (quantum) when it started. In the Pro Audio profile
  PipeWire keeps a running device's period, and the application's audio
  library (RtAudio) rejects blocks of another size. This is not a fault of
  the interface or of `scarlett-tui`.
  - **See it:** `scarlett-tui --snapshot` prints a `quantum_mismatch`
    finding naming the application and the size it asks for.
  - **Fix it now:** `pw-metadata -n settings 0 clock.force-quantum 256`,
    with the size the application asks for; the same line with `0` undoes
    it. This woke Rack within seconds, without a restart.
  - **Fix it for good:** a fixed quantum in PipeWire's configuration, a
    file such as `~/.config/pipewire/pipewire.conf.d/10-fixed-quantum.conf`
    holding
    `context.properties = { default.clock.min-quantum = 256 default.clock.max-quantum = 256 }`
    (the two values the same), read when PipeWire next starts. Every
    stream then runs at that size. ⚠ Tried only as the runtime setting
    (`pw-metadata -n settings 0 clock.max-quantum 256`), not as a file.
  - **Do not** change the application's block size while it is silent:
    Rack froze.
  - Work upstream in RtAudio, both open on 2 December 2026:
    [thestk/rtaudio#454](https://github.com/thestk/rtaudio/pull/454)
    (callbacks for a changed buffer size and sample rate) and
    [thestk/rtaudio#497](https://github.com/thestk/rtaudio/pull/497)
    (JACK: `stopStream()` in step with the process callback).
  - ⚠ Seen on one machine (Scarlett 4i4 3rd Gen, PipeWire 1.6.9),
    2 December 2026.
- **Something else.** Run `scarlett-tui --report > scarlett-report.txt`,
  read it, and attach it to an issue ([Event log and bug
  reports](#event-log-and-bug-reports)).

## Keybindings

These are the TUI's keys; the panel's are under [Panel keys](#panel-keys).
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
scarlett-tui --daemon [--card N]  # Event-driven JSON-lines daemon (used by the panel's Service.qml)
scarlett-tui --meters [SECS] [--card N]  # Meter peaks as JSON: one read, or 20 Hz for SECS (max 3600)
scarlett-tui --report [--card N] [--keep-name]  # Plain-text bug report on stdout
scarlett-tui --snapshot [--follow] [--card N]   # Live readings in files for a sandboxed agent; prints the folder and findings
scarlett-tui --snapshot-dir       # Print the snapshot folder; touches nothing
scarlett-tui --agent-brief        # Print the brief for a coding agent (docs/AGENT-BRIEF.md and the TUI's keys)
scarlett-tui --json-doc           # Print docs/JSON.md
scarlett-tui --version            # Print the version (also -V)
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
make verify-and-fix  # after every edit: cargo fmt, then only the checks the change touches (seconds)
make verify          # before a pull request: every check and the release build, side by side (also: make check)
make help            # every target, one line each
```

`make test` (toolchain and version checks, the plugin & QML UI-safety
check, `cargo test`, which builds every model from
`tests/fixtures/alsa-state`), `make lint` (`cargo fmt --check`, Clippy with
warnings denied, the plugin check) and `make build` (the release binary,
`target/release/scarlett-tui`) still run their parts alone.

The tests need a git checkout or a release's source tarball. The published
crate carries only the source and the files it embeds, not the state-file
fixtures, so `cargo test` does not build from it.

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
