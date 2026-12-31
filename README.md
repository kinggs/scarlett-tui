# scarlett-tui

[![CI](https://github.com/kinggs/scarlett-tui/actions/workflows/ci.yml/badge.svg)](https://github.com/kinggs/scarlett-tui/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Built With Ratatui](https://img.shields.io/badge/Built_With_Ratatui-000?logo=ratatui&logoColor=fff)](https://ratatui.rs/)

A keyboard-first terminal UI (TUI) for **Focusrite Scarlett, Clarett and
Vocaster** USB audio interfaces on Linux: input switches, 48V, output levels,
hardware routing, the mix matrix and live hardware level meters, in one
terminal window. Written in Rust with Ratatui, it talks straight to the
mainline Linux kernel's `scarlett2` / FCP ALSA driver through `libasound`.

**Install:** `mise use -g github:kinggs/scarlett-tui` on any distro, a
`.deb`, `.rpm` or Arch package from the
[latest release](https://github.com/kinggs/scarlett-tui/releases/latest),
`cargo binstall`, Nix, or a checkout: every route is under
[Install](#install).

The terminal UI runs on any Linux distro, in any terminal. An optional bar
panel is included for [Omarchy](https://omarchy.org) desktops. One compiled
binary powers both. No Electron or GTK toolkit, no `sudo`, and no hardcoded
ALSA `numid`s. Not affiliated with Focusrite ([What it is not](#what-it-is-not)).
It is [built on Geoffrey Bennett's work](#built-on-geoffrey-bennetts-work):
his kernel driver. If you want a window instead, use his `alsa-scarlett-gui`
([how they compare](#compared-with-alsamixer-amixer-and-alsa-scarlett-gui)).

| Part | Runs on | Needs |
|---|---|---|
| Terminal UI (`scarlett-tui`) | Any Linux | A supported interface, a kernel with its mixer driver on ([which distributions](docs/DISTROS.md)) and `alsa-lib`. PipeWire is optional (tab 5). |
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

The screenshots are the real TUI drawing a demo Scarlett 4i4 Gen 3, set up
to show 48V, a latched clip, muted headphones and a worked mix, not a
capture of a session ([how they are made](CONTRIBUTING.md#screenshots)).

## What it does

- **Tab 1, Overview:** live hardware meters with peak hold and a clip latch.
- **Tab 2, I/O:** input switches, 48V, output levels and mutes.
- **Tab 3, Device routing:** the hardware router, with resolved signal chains.
- **Tab 4, Matrix:** the mix grid, each mix naming the output it feeds.
- **Tab 5, PipeWire graph:** the software links to the card, and volumes.
- **JSON** for bars and scripts (`--json`, `--daemon`, `--meters`), and a
  bug report in one command (`--report`). Details: [Using the TUI](#using-the-tui).
- **On Omarchy only, a bar panel** with meters, input chips, 48V and mutes
  ([The bar panel](#the-bar-panel-omarchy-only)).
- **Not yet:** preset save and load, and PipeWire sample-rate or quantum
  switching ([What this does not do (yet)](#what-this-does-not-do-yet)).

## Supported hardware

`scarlett-tui` discovers controls, routing, the mix matrix and level meters
from `libasound` (`snd_ctl_*`) at run time; no model is hardcoded. Each model
sits in one of three tiers. **Verified by the maintainer on hardware:** every
tab used on a real device. **Reported working:** a named tester ran it on
their device and said it worked. **Built offline from a state file** ⚠: the
tests build the model, the `--json` snapshot and every TUI tab from a real
device's `alsactl store` dump
([tests/fixtures/alsa-state](tests/fixtures/alsa-state/README.md)); that
checks control names and counts, not the hardware. Meters and writes need
no per-model check ([why](docs/HARDWARE-TESTING.md#step-1--try-it)).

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

**Try it on your Focusrite model (humans and agents).** The maintainer owns
only a Scarlett 4i4 (3rd Gen). If you (or your coding agent) have another
Scarlett, Clarett or Vocaster on Linux, follow the read-only, privacy-safe playbook in
**[docs/HARDWARE-TESTING.md](docs/HARDWARE-TESTING.md)** and open a
[Device support](https://github.com/kinggs/scarlett-tui/issues/new?template=device-support.yml)
issue with what you tried and what happened. **Agents are first-class testers
here** — point your agent at `AGENTS.md` and `docs/HARDWARE-TESTING.md`.

## Install

### Before you install

- **A kernel with the Scarlett mixer driver on.** Linux 6.7 and newer have
  it on, and so do the kernels of Debian 12, Ubuntu 22.04 desktop and
  24.04, Fedora, RHEL / AlmaLinux / Rocky 9 and 10 and Arch. Ubuntu 22.04's
  server and cloud kernel (5.15) and Linux Mint 21 have it switched off:
  one line switches it on
  ([how](docs/TROUBLESHOOTING.md#mixer-unavailable-on-an-older-kernel)).
  The system by system table, with what was run and what was only read,
  is [docs/DISTROS.md](docs/DISTROS.md).
  - History: until 31 December 2026 this said "Linux kernel 6.7+". That
    is where mainline switched the driver on; distributions with older
    kernels have carried the change since.
- **A kernel that knows your model.** 3rd Gen needs 5.14, Clarett USB 6.7,
  4th Gen Solo, 2i2 and 4i4 need 6.8, Vocaster 6.10
  ([the table](docs/DISTROS.md#the-kernel-is-the-driver-on-and-does-it-know-your-model)).
- **Large Scarlett Gen 4 (`16i16`, `18i16`, `18i20`):** require Linux `6.14+`
  FCP support and the userspace **`fcp-server`** daemon running so ALSA mixer
  controls exist. Without `fcp-server`, `scarlett-tui` detects the USB card and
  reports *Mixer unavailable* until controls appear.
- **Runtime:** `alsa-lib` (`libasound.so.2`). Optional: `pipewire` (`pw-link`,
  `pw-dump`) for Tab 5. The bar panel additionally needs an Omarchy 4 desktop
  ([its requirements](#requirements-for-the-panel)); nothing else in this
  project does.

### Install the binary

Pick one route. Each puts one `scarlett-tui` on your `PATH`, and
`scarlett-tui --version` prints the version you have. The release builds
are for `x86_64` and `aarch64` Linux with glibc 2.34 or newer (RHEL 9,
Debian 12, Ubuntu 22.04, openSUSE Leap 16 and later, and every current
Fedora). None of these routes waits for a distribution to accept a
package.

| Route | Where | Root | What you get |
|---|---|---|---|
| [`mise`](#mise-any-distro-no-root) | Any distro | No | The release archive, in mise's own folder |
| [`.deb`](#debian-and-ubuntu-the-deb) | Debian 12+, Ubuntu 22.04+ and their relatives | Yes | A system package, from 0.1.2 |
| [`.rpm`](#fedora-rhel-and-opensuse-the-rpm) | Fedora; RHEL, AlmaLinux and Rocky 9+; openSUSE | Yes | A system package: from 0.1.2, on RHEL 9 and openSUSE from the version after it |
| [`cargo binstall`, `cargo install`](#cargo) | Any distro with Rust's `cargo` | No | The release archive, or a build, from 0.1.2 |
| [Nix](#nix) | NixOS, or Nix on any distro | No | A build from source |
| [Arch package](#arch-and-omarchy-the-package) | Arch, Omarchy and relatives, `x86_64` only | Yes | A pacman package, from the version after 0.1.2; no automatic updates |
| [Arch `PKGBUILD`](#arch-the-pkgbuild) | Arch and its relatives | Yes | A pacman package you build |
| [The release archive, by hand](#the-release-archive-by-hand) | Any distro | No | The binary in `~/.local/bin` |
| [From source](#from-source) | Any distro | No | A build from a checkout |

Every file of a release (the archives, the packages and
`SHA256SUMS`) has a build attestation: `gh attestation verify <file> --repo
kinggs/scarlett-tui` passes only for a file this repository's release
workflow built. Each package was installed, started and removed in clean
containers before the release was published: the `.deb` on Debian 12 and
Ubuntu 24.04, the `.rpm` on Fedora and, after 0.1.2, on AlmaLinux 9 and
openSUSE Leap, the Arch package on Arch ([docs/RELEASING.md](docs/RELEASING.md)). The packages
carry no GPG signature.

#### mise (any distro, no root)

```sh
mise use -g github:kinggs/scarlett-tui
scarlett-tui --version
```

[mise](https://mise.jdx.dev) downloads the release archive for your
machine and puts `scarlett-tui` on your `PATH`; `mise upgrade` takes a
newer release. Omarchy ships mise, and its shell already has mise's
folder on `PATH`, so the bar panel finds the program too ⚠ (one machine,
Omarchy 4.6, 30 December 2026). It needs `alsa-lib`, as every route here
does.

#### Debian and Ubuntu: the `.deb`

From version 0.1.2. Download `scarlett-tui_<version>_amd64.deb` (or
`_arm64.deb`) from the
[latest release](https://github.com/kinggs/scarlett-tui/releases/latest),
then, in that folder:

```sh
sudo apt install ./scarlett-tui_*.deb
scarlett-tui --version
```

It installs `/usr/bin/scarlett-tui`, an app-launcher entry and the
licences, and depends on `libasound2`. `pipewire-bin` and `alsa-utils`
are only suggested: tab 5 and `--report` use them when they are there.
`sudo apt remove scarlett-tui` removes it. A newer release is the same
two steps again; there is no apt repository to follow.

#### Fedora, RHEL and openSUSE: the `.rpm`

From version 0.1.2; on openSUSE and on RHEL, AlmaLinux and Rocky 9 from
the version after it (the 0.1.2 `.rpm` does not install there). Download `scarlett-tui-<version>-1.x86_64.rpm` (or
`.aarch64.rpm`) from the
[latest release](https://github.com/kinggs/scarlett-tui/releases/latest),
then, in that folder:

```sh
sudo dnf install ./scarlett-tui-*.rpm                            # Fedora, RHEL, AlmaLinux, Rocky
sudo zypper install --allow-unsigned-rpm ./scarlett-tui-*.rpm    # openSUSE
scarlett-tui --version
```

`zypper` stops at a file with no GPG signature unless it is told;
`gh attestation verify`, above, is the check of where the file came from.
The package installs the same files as the `.deb` and depends on ALSA's
library (`alsa-lib`; `libasound2` on openSUSE). The tools for tab 5
(`pipewire-utils`; `pipewire-tools` on openSUSE) and for `--report`
(`alsa-utils`) are only suggested. `sudo dnf remove scarlett-tui` or
`sudo zypper remove scarlett-tui` removes it. A Copr repository, which
would bring updates through `dnf`, is prepared but not set up
([packaging/rpm](packaging/rpm/README.md)).

#### cargo

From version 0.1.2, on
[crates.io](https://crates.io/crates/scarlett-tui):

```sh
cargo binstall scarlett-tui          # the release archive, nothing compiled
cargo install scarlett-tui --locked  # or build it: needs the ALSA headers, as "From source" below
```

[`cargo binstall`](https://github.com/cargo-bins/cargo-binstall) installs
the same archive as the other routes into `~/.cargo/bin`.

#### Nix

```sh
nix run github:kinggs/scarlett-tui
```

The flake builds from source with the Rust of the nixpkgs revision it
pins; there is no binary cache, so the first run compiles
([packaging/nix](packaging/nix/README.md)). `nix profile add
github:kinggs/scarlett-tui` keeps it. Not in nixpkgs.

#### Arch and Omarchy: the package

From the version after 0.1.2, `x86_64` only. In a new, empty folder, with
the GitHub CLI (`github-cli`), logged in (`gh auth login`):

```sh
gh release download --repo kinggs/scarlett-tui --pattern "scarlett-tui-*.pkg.tar.zst"
gh attestation verify scarlett-tui-*.pkg.tar.zst --repo kinggs/scarlett-tui
sudo pacman -U ./scarlett-tui-*.pkg.tar.zst
scarlett-tui --version
```

Without `gh`, download the file from the
[latest release](https://github.com/kinggs/scarlett-tui/releases/latest)
in a browser and start at the `pacman` line; its origin is then not
checked. The package installs the same files as the `.deb` and brings
`alsa-lib`; `pipewire` (tab 5) and `alsa-utils` (`--report`) are optional
dependencies.

It is one file, not a repository: `pacman -Syu` does not update it. To
update, take the same steps again in a new folder. `sudo pacman -R
scarlett-tui` removes it. It is not on the AUR, where new accounts cannot
be registered (31 December 2026).

#### Arch: the `PKGBUILD`

Two tested recipes are in [packaging/aur](packaging/aur/README.md):
`scarlett-tui-bin` installs the release archive, `scarlett-tui` builds
from the release's source. Neither is on the AUR. In a checkout:

```sh
cd packaging/aur/scarlett-tui-bin
makepkg -si
```

On Omarchy the `mise` route above is one line and needs no root.

#### The release archive, by hand

- **The release archive, with its origin checked.** In a new, empty
  folder, with the GitHub CLI (`gh`), logged in (`gh auth login`):

  ```sh
  gh release download --repo kinggs/scarlett-tui --pattern "scarlett-tui-$(uname -m)-*" --pattern SHA256SUMS
  gh attestation verify scarlett-tui-*.tar.gz --repo kinggs/scarlett-tui
  sha256sum -c --ignore-missing SHA256SUMS
  tar -xzf scarlett-tui-*.tar.gz
  install -Dm755 scarlett-tui-*/scarlett-tui ~/.local/bin/scarlett-tui
  scarlett-tui --version
  ```

  `gh attestation verify` is the check of where the file came from: it
  passes only for an archive this repository's release workflow built.
  `sha256sum -c` alone checks only that the download is whole and matches
  the release's own `SHA256SUMS`, which come from the same place as the
  archive; it says nothing about who made either. The panel's **Copy
  install steps** puts these lines on the clipboard; `gh` is the
  `github-cli` package on Arch and Omarchy, which does not install it by
  default ⚠ (Omarchy 4.6, read from its package list).
- **The release archive, without `gh`.** From the
  [latest release](https://github.com/kinggs/scarlett-tui/releases/latest),
  download in a browser, into a new, empty folder, the archive for your
  machine (`scarlett-tui-x86_64-unknown-linux-gnu-v<version>.tar.gz` or the
  `aarch64` one; `uname -m` names yours) and `SHA256SUMS`. Then, in that
  folder:

  ```sh
  sha256sum -c --ignore-missing SHA256SUMS
  tar -xzf scarlett-tui-*.tar.gz
  install -Dm755 scarlett-tui-*/scarlett-tui ~/.local/bin/scarlett-tui
  scarlett-tui --version
  ```

  This checks only that the download is whole, not where it came from:
  `SHA256SUMS` comes from the same release page as the archive. The check
  of origin is `gh attestation verify` (the route above), or building from
  source (below).
#### From source

- **From source**, the route that runs only code you can read: a checkout,
  built with the pinned Rust. It needs Rust 1.88 or
  newer (the minimum, `rust-version` in `Cargo.toml`, tested in CI;
  development uses the pin in `rust-toolchain.toml` and `mise.toml`), a C
  linker, and the ALSA development headers: `alsa-lib` on Arch,
  `libasound2-dev` on Debian and Ubuntu, `alsa-lib-devel` on Fedora and
  openSUSE.

  ```sh
  git clone https://github.com/kinggs/scarlett-tui.git
  cd scarlett-tui
  mise install      # optional: installs the pinned Rust
  make install      # release build -> ~/.local/bin/scarlett-tui, plus a desktop entry
  ```

  `make install` also writes `Scarlett TUI.desktop`: a plain
  `Terminal=true` entry, or Omarchy's floating terminal window where
  `omarchy-launch-or-focus` exists. `PREFIX=/some/dir` installs elsewhere.

To update, take the same route again: `mise upgrade`, a newer package or
archive, or `git pull` and `make install` in the same checkout. Use one
route at a time: a copy in `~/.local/bin` comes before a package's
`/usr/bin/scarlett-tui` where `~/.local/bin` is first on `PATH`. The panel
updates separately ([Update the panel](#update-the-panel)).

### Run the TUI (any Linux distro)

```sh
scarlett-tui
```

The TUI uses the 16 standard ANSI terminal colours, so it inherits your
terminal's theme automatically. It is designed for a 95×30 window and shows a
"terminal too small" message under 80×24.

### Add the panel

Omarchy only:

```sh
omarchy plugin add https://github.com/kinggs/scarlett-tui.git --enable
omarchy bar move io.github.kinggs.scarlett-tui --before omarchy.audio   # optional: next to the volume icon
```

The panel needs the program, and does not download or install it:
[install the binary](#install-the-binary) yourself, before or after adding
the panel. While it is missing, the panel says so, links to this section
(**Open install page**) and copies its steps (**Copy install steps**); it
runs none of them, and starts the program on its own once it is on `PATH`.

A binary installed from a release archive gets no app-launcher
entry (only `make install` writes one). Omarchy's own wizard makes one:
`omarchy-tui-install "Scarlett TUI" scarlett-tui float audio-card`. It opens
the TUI floating at 113×35 ⚠ (one Omarchy machine, 3 December 2026).

## Using the TUI

### The tabs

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
  first (toggle `f` for all nodes) so software loopbacks stand out beside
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

### What this does not do (yet)

- **No preset save/load yet** inside the TUI (`alsactl store` / `restore` works alongside it).
- **No PipeWire sample-rate / quantum switching** (intentionally focused on the hardware interface and routing visibility; PipeWire clock stays under PipeWire/WirePlumber).

### Keybindings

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
| `f` | Show all PipeWire links (Tab 5; `a` until 0.1.1) |
| `C` | Clear clip latches |
| `c` | Switch card (when multiple Focusrite interfaces are connected) |
| `r` | Rescan ALSA & PipeWire state |
| `?` | Help overlay |
| `a` / `A` | Copy the agent prompt and show it ([Ask an agent](#ask-an-agent)) |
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
source pickers, and the full TUI one key away. To add it, see
[Add the panel](#add-the-panel). Everything else about the panel, including
how to bind a key to it, is in [docs/PANEL.md](docs/PANEL.md).

### Requirements for the panel

- **The Omarchy 4 shell**, which the panel's QML imports.
- **`scarlett-tui` on the shell's `PATH`**, from any route under
  [Install the binary](#install-the-binary). The panel does not install it.
- **A binary as new as the panel.**

When a piece is missing, the panel says so instead of showing controls,
and shows the fix ([every state](docs/PANEL.md#when-a-piece-is-missing)).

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
| `r` | Refresh from the interface; while the binary is too old or older than the panel, start it again, so one updated by hand is picked up |
| `T` | Open the full TUI in Omarchy's floating terminal |
| `A` | Ask your default agent ([Ask an agent](#ask-an-agent)); only while one is set |
| `I` | **Copy install steps** to the clipboard (it runs nothing); only while `scarlett-tui` is missing, too old, or older than the panel |
| `O` | Open the README's install section; at the same times |
| `Tab` / `Shift+Tab` | Move to the next or previous panel on the bar |
| `?` | Show or hide the key list |
| `Esc` | Close an open output's sources, then close the panel |

With the mouse, left-click on the bar icon opens the panel and right-click
(or middle-click) opens the TUI. Scrolling over the icon does nothing
([below](#deliberately-absent-from-the-panel)).

### Deliberately absent from the panel

- **System volume, the default output device and per-app volumes:** Omarchy's
  built-in Audio panel (`omarchy.audio`) does these for every sound card.
- **The mix matrix, full routing, changing output levels and PipeWire
  links:** the TUI (`T`). The panel shows each output's level but does not
  change it. The panel's source picker lists the common sources and says how
  many more the TUI has.
- **Scroll to change a level:** never (Kenny's ruling), so a stray scroll
  cannot raise a monitor level.

### Update the panel

The panel and the binary update separately:

```sh
omarchy plugin update io.github.kinggs.scarlett-tui   # the panel
```

The panel follows the `stable` branch, which moves only at a release, so it
can be newer than the binary. It then shows a small `↑` and the install
steps; update the binary the way you installed it, then press `r` in the
panel. After a panel update, restart the shell
(`omarchy-restart-shell`). Package managers, plugin reloads and the details:
[docs/PANEL.md](docs/PANEL.md#update-the-panel).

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

In the TUI, `a` (or `A`) copies that prompt for you to paste into an agent you
start yourself, and opens a small pop-up that shows it. It starts nothing.
It sends the prompt to the terminal's clipboard (the OSC 52 escape), which
some terminals ignore, so the pop-up's text can also be selected.

On Omarchy, the bar panel's **Ask agent** button (or `A`) starts Omarchy's
default agent in a terminal with that prompt, **in the agent's ask-first
mode**, chosen by this project rather than by Omarchy's agent key (which
starts most agents in their "do not stop to ask" mode):

- **Codex, Claude Code, GitHub Copilot and Antigravity are started**, each
  with one fixed command: `codex --sandbox read-only --ask-for-approval
  on-request`, `claude --permission-mode manual`, `copilot` with no allow
  flag, and `agy --settings '{"toolPermission":"strict"}'`. A change, or a
  read outside the agent's sandbox, then waits for your yes in the agent.
- **Copilot only when its settings ask first.** If `~/.copilot/settings.json`
  sets `defaultPermissionMode` to anything but `manual` (such as
  `allow-all`), no flag can undo it, so the button copies the prompt
  instead and says why.
- **Any other agent is not started.** The button reads **Copy prompt for**
  and the agent's name: it puts the prompt on the clipboard, and a
  notification says to start the agent and paste it (Ctrl+Shift+V).
- **In a folder of its own:** `~/Work/scarlett-tui-agent` (or
  `~/scarlett-tui-agent` when there is no `~/Work`), made at the first
  press. The trust an agent remembers for it covers nothing else, and the
  files a session leaves are there. The button's tooltip names it.
- **Ask-first is not "asks before everything".** Each agent runs the
  commands it classes as read-only without asking, and any approval you
  saved earlier ("don't ask again", an allow rule in its settings) still
  applies.
- **The brief is the second safeguard.** It tells the agent to ask in the
  conversation before each change and never to switch on 48V or raise a
  level itself.
- The button is hidden while no default agent is set
  (`omarchy default agent <name>`).

Some agents' sandboxes hide the sound devices. Why the button starts agents
this way, how each command was checked, and what is known for each agent,
is in
[docs/AGENT-SANDBOXES.md](docs/AGENT-SANDBOXES.md#correction-7-december-2026-ask-agent-starts-agents-in-an-ask-first-mode);
the reasoning and the live tests are in [docs/ASK-AGENT.md](docs/ASK-AGENT.md).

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
at, which can leave that application silent
([every field](docs/JSON.md#--snapshot-files-for-an-agent-in-a-sandbox)).

## Troubleshooting

Each entry in full: [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md).

- **"No Focusrite USB interfaces found."** Check `scarlett-tui --list` and
  `cat /proc/asound/cards`
  ([more](docs/TROUBLESHOOTING.md#no-focusrite-usb-interfaces-found)).
- **"Scarlett found, but its controls cannot be opened".** Usually a
  sandbox hiding `/dev/snd`: run it outside
  ([more](docs/TROUBLESHOOTING.md#scarlett-found-but-its-controls-cannot-be-opened)).
- **"Mixer unavailable" on a Scarlett 16i16, 18i16 or 18i20 4th Gen.** Start
  `fcp-server` ([more](docs/TROUBLESHOOTING.md#mixer-unavailable-on-a-large-4th-gen-scarlett)).
- **"Mixer unavailable" on an older kernel.** The kernel's Scarlett mixer
  driver may be switched off (Ubuntu 22.04's server kernel, Linux Mint 21):
  tab 1 shows the one line to add
  ([more](docs/TROUBLESHOOTING.md#mixer-unavailable-on-an-older-kernel)).
- **The panel says "scarlett-tui is not installed" or "Update scarlett-tui".**
  Install or update the binary yourself ([Install the binary](#install-the-binary);
  the panel's **Copy install steps** copies them), then press `r`
  ([more](docs/TROUBLESHOOTING.md#the-panel-says-scarlett-tui-is-not-installed-or-to-update-it)).
- **An application on PipeWire's JACK (seen with VCV Rack) is silent or
  will not start playing.** A quantum mismatch, not a fault of the
  interface: `scarlett-tui --snapshot` names it, and
  `pw-metadata -n settings 0 clock.force-quantum 256` fixes it for now
  ([more](docs/TROUBLESHOOTING.md#an-application-on-pipewires-jack-is-silent)).
- **Something else.** Run `scarlett-tui --report > scarlett-report.txt`,
  read it, and attach it to an issue (below).

### Event log and bug reports

The TUI and the daemon keep a small event log at
`~/.local/state/scarlett-tui/scarlett-tui.log` (or under `$XDG_STATE_HOME`).
It records events, never meter data: card connects and disconnects, failed
writes and readbacks, rebuilds, PipeWire becoming unavailable and answering
again, failed `pw-link` disconnects, daemon starts and stops, clip latches.
It is about 256 KB with one rotated copy (`.1`), and stays on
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

## What this touches

No root and no system files: `scarlett-tui` and its panel run nothing as
root (no `sudo`, no `pkexec`), install no system package, and write
nothing under `/etc` or `~/.config/pipewire`. A `.deb`, `.rpm` or pacman
package is the one route that writes outside your home folder, and your
package manager does that, when you ask it to. This is every file
`scarlett-tui`, its panel and its packages write:

| Path | Written by | What |
|---|---|---|
| `~/.local/bin/scarlett-tui` | `make install`, or you, from a release archive (the panel writes no binary) | The binary |
| `~/.local/share/applications/Scarlett TUI.desktop` | `make install` | The launcher entry |
| `/usr/bin/scarlett-tui`, `/usr/share/applications/Scarlett TUI.desktop`, `/usr/share/doc/scarlett-tui/`, `/usr/share/licenses/scarlett-tui/` | A `.deb`, `.rpm` or pacman package, if you install one | The binary, the launcher entry, the licences and this README; no service, no configuration file, no script run at install or removal |
| mise's own folder (`~/.local/share/mise/`) | `mise use`, if you install that way | The release archive, unpacked |
| `~/.local/state/scarlett-tui/` (or `$XDG_STATE_HOME/scarlett-tui/`) | The TUI and the daemon | The event log, about 256 KB with one rotated copy ([Event log](#event-log-and-bug-reports)) |
| `~/.local/state/scarlett-tui/snapshot/` | `scarlett-tui --snapshot`, only when you run it | Three small JSON files of live readings for a coding agent, serial numbers blanked ([When the agent cannot read the interface](#when-the-agent-cannot-read-the-interface)) |
| `~/.config/omarchy/plugins/io.github.kinggs.scarlett-tui` | `omarchy plugin add`, or `make install-plugin` | The panel: a checkout, or a link to yours |

Mixer settings live on the interface itself, and ALSA's
`alsa-restore.service` restores them where it is enabled. The panel's daemon
runs while the panel is loaded and reads meters only while the panel is
open; the TUI runs no background process.

### Remove

From a checkout, `make uninstall` removes the binary, the desktop entry and
a plugin link made by `make install-plugin`. A panel added with
`omarchy plugin add` is removed with:

```sh
omarchy plugin remove io.github.kinggs.scarlett-tui
```

A package is removed by the tool that installed it (`sudo apt remove
scarlett-tui`, `sudo dnf remove scarlett-tui`, `sudo zypper remove
scarlett-tui`, `sudo pacman -R
scarlett-tui-bin`), and a mise install with `mise uninstall
github:kinggs/scarlett-tui`. None of them touches the event log.

By hand:

```sh
rm -f ~/.local/bin/scarlett-tui "$HOME/.local/share/applications/Scarlett TUI.desktop"
rm -rf ~/.local/state/scarlett-tui    # the event log, if you want it gone
```

Uninstalling changes no setting on the interface.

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
- **No privilege escalation** ([What this touches](#what-this-touches)).

## Contributing

Contributions from people and coding agents are welcome under the same rules.
Read [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md) before
starting. Building, testing, developing the panel and how the pieces fit
together are in [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE). Copyright (c) 2026 Kenny Inggs and the scarlett-tui
contributors. Third-party credits and licences are listed in
[CREDITS.md](CREDITS.md).

Why MIT: anyone — including other Omarchy plugin authors, Linux audio
maintainers, or Focusrite — should be able to reuse any part of this
without licensing friction. All `libasound` calls use the public C ABI
dynamically linked at runtime; no GPL driver or GUI source code is copied
into this repository.
