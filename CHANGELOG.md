# Changelog

All notable changes to this project will be documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.3] - 2026-12-31

### Added
- Each release carries an Arch package for `x86_64`,
  `scarlett-tui-<version>-1-x86_64.pkg.tar.zst`, installed with `pacman -U`:
  the same program and files as the `.deb` and the `.rpm`. It is one file,
  not a repository, so `pacman -Syu` does not update it. Before a release is
  published it is installed, started and removed in a clean Arch container.
  There is none for `aarch64`, because the official Arch image, and so the
  install test, is `x86_64` only.
- The release workflow publishes the crate to crates.io, after the GitHub
  release and with no stored token (Trusted Publishing). A candidate only
  proves that crates.io gives it a token; every run checks that the crate
  packages before anything is published. 0.1.2 was published by hand.

### Changed
- The AUR packages in `packaging/aur/` are at 0.1.2 (not yet published to
  the AUR), and the container images CI builds and tests in were
  refreshed: `archlinux:base-devel` moved to a new digest; the Debian 12,
  Ubuntu 24.04, Fedora 45 and Arch images of the install tests were
  already current.
- `packaging/nix/README.md` says the short `nix run
  github:kinggs/scarlett-tui` works since 0.1.2: `stable`, the default
  branch, now has the flake.
- The README's cargo route no longer says "when the crate is published":
  `scarlett-tui` 0.1.2 is on crates.io since 31 December 2026, and
  `cargo install scarlett-tui --locked` and `cargo binstall scarlett-tui`
  were both run against it that day (the second as a dry run).
- `docs/RELEASING.md` has the maintainer's crates.io steps, and why they
  end by deleting `target/package` and the crate's build output: after
  `cargo publish`, cargo 1.100 kept running tests against the packaged
  copy's binary in this checkout.
- `docs/DISTROS.md` is new: system by system, the kernel, whether the
  Scarlett mixer driver is on by default, the install route and the sound
  server, each marked as run on real hardware, read from the
  distribution's source, or guessed; which kernel knows which model; and
  what works without PipeWire. Run on 31 December 2026 against a Scarlett
  4i4 3rd Gen passed through to virtual machines: Debian 12, Ubuntu 22.04
  (both kernels), Ubuntu 24.04, AlmaLinux 9 and 10.
- The README no longer says "Linux kernel 6.7+": Debian 12, Ubuntu 22.04
  desktop and RHEL 9 run older kernels with the driver on. The
  troubleshooting entry for an older kernel gains Ubuntu 22.04's own newer
  kernel as a second way, what to do when another sound card already has
  an `options snd_usb_audio` line (one line for both, by position), that a
  replug is not enough, and why the packages do not set the option
  themselves. Each was tried on Ubuntu 22.04's 5.15 kernel.

### Fixed
- The `.rpm` installs on openSUSE, and on RHEL, AlmaLinux and Rocky 9. The
  0.1.2 `.rpm` does not: it asked for a package named `libgcc`, which
  openSUSE does not have, and for glibc 2.35, though the program needs only
  2.34. From 0.1.3 it asks for the libraries themselves, which
  every one of these distributions provides, and both packages ask for the
  glibc the program needs. Before a release is published, the `.rpm` is now
  also installed, started and removed on AlmaLinux 9 and openSUSE Leap 16.0.
- On a machine without PipeWire the TUI no longer shows a raw `pw-link`
  error in the status row. The PipeWire graph tab says that PipeWire is not
  available, why, and that the other tabs work without it, and the header
  shows `PW n/a` instead of `PW 0`. It returns to normal when PipeWire
  answers again (`r`, or opening the tab).
- On a machine without PipeWire the bar panel's daemon no longer adds a
  `pw-link -l failed` line to the event log every minute. The log gets one
  line when PipeWire becomes unavailable, with the reason, and one when it
  answers again.
- When the interface has no mixer controls, tab 1 shows only the advice
  that fits the model. On an older kernel with the Scarlett mixer driver
  switched off (seen on Ubuntu 22.04) that is the exact `options` line for
  your interface, where to put it, and to restart. Tabs 2, 3 and 4 now
  point there; they used to say the model has no routing or mix matrix.
- `docs/TROUBLESHOOTING.md` has an entry for "Mixer unavailable on an older
  kernel", with the four distributions it was checked on. The documents no
  longer say that every kernel older than 6.7 needs the option.

## [0.1.2] - 2026-12-31

### Added
- `a` or `A` in the TUI copies the fixed agent prompt (the panel's) for
  you to paste into an agent you start yourself, and opens a small "Ask an
  agent" pop-up: what an agent can do here, the prompt as text, and
  whether it was sent. Every tab's footer shows `a agent prompt` before
  `? help`. It sends the prompt to the terminal's clipboard with the OSC 52
  escape, starts nothing, and works on any terminal that honours OSC 52
  (pasted in foot; ⚠ other terminals not checked).
- Each release carries a `.deb` and an `.rpm` for `x86_64` and `aarch64`,
  built with `nfpm` from the same binary as the archive: the program, an
  app-launcher entry and the licences, depending on `libasound2` or
  `alsa-lib`; no service, no configuration file and no install script.
  Before anything is published, every file is installed, started and
  removed in clean Debian 12, Ubuntu 24.04, Fedora 45 and Arch containers
  (`scripts/package-test.sh`), and a file that fails stops the release.
  `SHA256SUMS` and the build attestations cover the packages.
- `cargo binstall scarlett-tui` finds the release archive
  (`[package.metadata.binstall]` in `Cargo.toml`); the release check
  refuses an archive name that no longer matches it. It works once the
  crate is on crates.io ⚠ (not published yet; checked with
  `cargo binstall --manifest-path . --dry-run` against v0.1.1).
- A Nix flake: `nix run github:kinggs/scarlett-tui` builds from source
  against a pinned nixpkgs and runs the tests in Nix's sandbox; its own
  workflow builds it on both architectures (`packaging/nix/README.md`).
- A Fedora Copr build from source is prepared: an RPM spec, the
  `.copr/Makefile` that makes the source package with the crates vendored,
  and a CI job that builds and installs it. ⚠ No Copr project exists yet;
  the maintainer's steps are in `packaging/rpm/README.md`.
- The README's Install section leads with the routes that need no
  distribution's approval: `mise use -g github:kinggs/scarlett-tui`
  (works with v0.1.1), the `.deb`, the `.rpm`, `cargo`, and Nix. The
  release archive, the build from source and the Arch `PKGBUILD`s stay.

### Changed
- The PipeWire graph's "all links / Scarlett only" toggle is `f`; it was
  `a` in 0.1.0 and 0.1.1, which is now the agent prompt key on every tab.
- `docs/ASK-AGENT.md`, the strategy and live tests behind **Ask agent**, is
  now linked from `AGENTS.md` (and listed in its map), `docs/PANEL.md`,
  `docs/AGENT-SANDBOXES.md` and the README.
- The plugin check (`scripts/check-plugin.sh`, run by `make verify` and CI)
  now enforces "never `sudo` or `pkexec`" beyond the QML: it fails on
  `sudo`, `pkexec`, `doas`, `run0` or `su` run from the binary's source
  (`src/**/*.rs`) or from any file in `scripts/`, and ignores comments and
  text that only mentions them. `make verify-and-fix` runs it for a change
  to `src/`.
- The GitHub Actions workflows are linted: `make check-workflows` runs
  `actionlint` and `zizmor` (offline) over `.github/workflows/`, in
  `make verify`, in CI and in `make verify-and-fix` when a workflow
  changes. Both are pinned in `mise.toml`; CI installs them, and
  ShellCheck, from it. Locally a linter that is not installed is skipped
  and said; in CI it fails.
- A release is published only after GitHub's copy is checked: the release
  workflow creates it as a draft, downloads the draft's files into an
  empty folder, and publishes only when they are exactly the files built
  (the same names, `SHA256SUMS` byte for byte, every checksum passing).
  A failed check leaves the draft unpublished for the maintainer.
  Immutability takes hold at publication, so this is the last moment a
  wrong file can be caught. ⚠ The GitHub half is proven only by the next
  release candidate.
- The AUR packages in `packaging/aur/` are at 0.1.1, and CI builds them
  (`.github/workflows/packaging.yml`): `makepkg` as an unprivileged user
  in a clean Arch container, the `-bin` sums checked against the release's
  `SHA256SUMS`, then each package installed and started. It publishes
  nothing.
- `SECURITY.md` says which versions are supported (the latest release,
  which `stable` follows; `main` gets fixes first, and a fix ships in the
  next version) instead of "the latest `main`", and has a trust boundary:
  what the program trusts, what it defends against and what risk remains.
- `CONTRIBUTING.md` says how outside work is credited: the squashed
  commit keeps its author, with `Co-authored-by` trailers for anyone else,
  and the changelog and release notes name the contributor unless they
  ask not to be.
- `.gitattributes` stores and checks out every text file with LF
  (`* text=auto eol=lf`), so a clone with `core.autocrlf=true` no longer
  turns the scripts, the QML or the `Makefile` into CRLF; the `alsactl`
  fixtures stay byte for byte. No file in the tree changed.
- CI's checkouts no longer keep the job's GitHub token in the working
  copy's git configuration (`persist-credentials: false`), as the release
  workflow's already did; no step after them needed it.
- `serde`, `serde_core` and `serde_derive` 1.0.229 to 1.0.230 in
  `Cargo.lock`: crates.io yanked 1.0.229, and the dependency check
  (`cargo deny`) refuses a yanked version. The check reported no
  advisory for it; ⚠ why it was yanked was not looked up.

- The rule "no full release while the first marketplace listing awaits
  approval" (`AGENTS.md`, `docs/RELEASING.md`, `docs/LISTING.md`) has a
  dated correction: the maintainer withdrew the submission on 31 December
  2026, because the panel is moving to its own repository and will be
  submitted from there, so this release does not wait on a listing.

### Fixed
- If the TUI crashes, its error message now stays on the screen. The
  terminal was already given back, but the message was printed to the
  TUI's own screen and vanished with it, so a crash said nothing
  (issue #71).
- `make reload` (and `make install-plugin`) restarts the panel's daemon
  again after a binary-only change: on Omarchy 4.6.0 a plugin rescan only
  re-reads the plugin list, so it now calls `omarchy-shell shell
  reloadPlugins`, and falls back to `rescanPlugins` on a shell without it
  (issue #86).

## [0.1.1] - 2026-12-07

### Added
- AUR packages `scarlett-tui` (built from the release's source) and
  `scarlett-tui-bin` (the release archive) under `packaging/aur/`, with the
  maintainer's steps. Both install `/usr/bin/scarlett-tui` and a plain
  terminal desktop entry; the Omarchy panel stays with `omarchy plugin add`.
- `docs/LISTING.md`, the Omarchy plugin marketplace listing as drafted, and
  `docs/RELEASE-DAY.md`, the release day checklist.
- `docs/RELEASING.md`: the marketplace step of each release (the
  verification form for the new commit, no release while a first listing
  awaits approval, the scan before the tag).

### Changed
- Bar panel **Ask agent** starts the agent in its ask-first mode, chosen
  by this project, and no longer through Omarchy's `omarchy-agent-prompt`
  (which starts most agents in their "do not stop to ask" mode). Codex,
  Claude Code, GitHub Copilot and Antigravity are started, each with one
  fixed command (`codex --sandbox read-only --ask-for-approval
  on-request`, `claude --permission-mode manual`, `copilot` with no allow
  flag, `agy --settings '{"toolPermission":"strict"}'`); Copilot only when
  its settings leave `defaultPermissionMode` unset or `manual`, which no
  flag can override. For any other agent the button reads **Copy prompt
  for** and the agent's name, puts the prompt on the clipboard and starts
  nothing. Every agent it starts opens in a folder of its own,
  `~/Work/scarlett-tui-agent` (or `~/scarlett-tui-agent`), so its
  remembered folder trust covers nothing else. Ask-first does not mean
  every step is asked: agents run what they class as read-only, and saved
  approvals still apply. The brief
  stays the second safeguard. Kenny's ruling, 7 December 2026, after a
  marketplace review.
- The panel no longer downloads the program; it links to the install
  steps. While `scarlett-tui` is missing, too old or older than the panel,
  it shows **Copy install steps** (`I`, the README's release-archive route
  on the clipboard, one step a line, which the panel never runs) and
  **Open install page** (`O`). After an update by hand, `r` starts the
  daemon again on the new binary (Kenny's ruling, 7 December 2026, after a
  marketplace review). This also settles issue #80, where the panel offered
  **Install TUI** and **Update TUI** over a binary a package manager had
  installed.
- README, Install: the release-archive route leads with
  `gh attestation verify`, the check of where the archive came from, and
  says that `sha256sum -c` alone checks only that the download is whole;
  building from source is the route from reviewed code.

### Removed
- The panel's **Install TUI** and **Update TUI**, `scripts/install-binary.sh`,
  `scripts/install-binary-test.sh` and `make check-install` (added in 0.1.0
  under issue #52). `scripts/check-plugin.sh` now checks that the plugin
  downloads nothing.

### Security
- `serde_json` 1.0.154 to 1.0.157 in `Cargo.lock`, for RUSTSEC-2026-0650 (a
  crafted document could overflow the stack while being parsed) and a
  second advisory on `RawValue`, which this program does not use. The
  only JSON this program parses is local: `pw-dump`'s output and its own.

## [0.1.0] - 2026-12-03

### Added
- The TUI names its terminal window `io.github.kinggs.scarlett-tui` while
  it runs, and gives the terminal its old title back on exit where the
  terminal keeps a title stack, so the panel's **TUI** button and the
  desktop entry focus a TUI opened any other way (such as Omarchy's
  `omarchy-tui-install` entry, seen opening a second window on 3 December
  2026) instead of opening another. Their pattern is now anchored (`^`),
  so a shell whose title shows the plugin's folder never matches.
- README: install routes for the release (the checked archive with
  `sha256sum -c` and `gh attestation verify`, the install script, a
  checkout), and a troubleshooting entry for an application on PipeWire's
  JACK (seen with VCV Rack) that is silent after another stream started at
  a different quantum.
- The plugin's description (`manifest.json`, shown by the Omarchy plugin
  marketplace) names the `scarlett-tui` program as its prerequisite first
  (Kenny's ruling, 1 December 2026).
- `scarlett-tui --snapshot [--follow]`: live readings in files for a
  coding agent whose sandbox cannot open `/dev/snd` or reach PipeWire
  (seen on 2 December 2026 with Codex, which could read only files).
  Run outside the sandbox, it writes `state.json` (`--json`),
  `meters.json` (one second of `--meters`) and `pipewire.json` (links,
  profile and volumes, the graph clock, `pw-top` rows and `findings`) to
  `~/.local/state/scarlett-tui/snapshot/`, every 2 seconds with
  `--follow`. Each file says when it was written. Read-only; USB serial
  numbers, the home folder, username and hostname are blanked. The
  one-shot form also prints the findings, such as a `quantum_mismatch`: an
  application asking for a smaller quantum than the graph runs at.
  `--snapshot-dir` prints the folder. JSON protocol 3. `--agent-brief`
  tells an agent to read the snapshot when it cannot read live, and what
  to ask the person when there is none.
- The TUI's source is split by tab under `src/ui/`, each tab's tests
  beside its code; no behaviour change (issue #60).
- What making `stable` the default branch changes on GitHub, and the steps
  of the switch (docs/RELEASING.md); pull requests name `main` as their
  base, Dependabot targets `main`, and issues are closed when their pull
  request merges.
- `make verify-and-fix`, the everyday loop: formats the Rust, then runs only
  the checks the change touches (`scripts/changed.sh`), side by side. And
  `make verify`, the full gate before a pull request: every check and the
  release build, side by side, nothing fixed, ending in a banner naming the
  commit. Each step is timed and quiet on success (`scripts/step.sh`).
  `make help` lists the targets and is the default goal (issue #63).
- `rustfmt.toml` pins `style_edition = "2024"`; `mise.toml` pins ShellCheck
  0.11.0.
- `make check` is now the same gate as `make verify` (it adds the release
  build); `make test`, `make lint` and `make build` are unchanged. CI's
  check job runs `make verify`. `AGENTS.md`, `CONTRIBUTING.md`, the pull
  request template and the README name the same two commands (issue #60).
- Clippy builds in `target/clippy`, so it runs beside the other builds.
- Every action in `ci.yml` is pinned by full commit SHA, as in
  `release.yml`.
- `scripts/check-plugin.sh` skipped ShellCheck silently where it was not
  installed; it now says so, and `mise install` installs it.
- `CREDITS.md`: alsa-lib is linked by the `#[link(name = "asound")]`
  attribute in `src/alsa_ctl.rs`, not a `build.rs` (issue #60).
- The desktop entry on Omarchy finds its own window: it opens a floating
  `TUI.float` window titled `io.github.kinggs.scarlett-tui` and focuses it
  by that title, so another program launched as `TUI.float` no longer takes
  its launcher (issue #60). The bar panel's **TUI** button and `T` use the
  same launcher.
- `--agent-brief` tells an agent contributing a fix to run
  `make verify-and-fix` after each edit and `make verify` before the pull
  request, in place of `make check` and `make build`.
- Published releases are immutable (a GitHub setting, on since
  `v0.1.0-rc.2`): a release's files cannot be replaced and its version is
  never reused. `docs/RELEASING.md` says how a fault is fixed forward.
- Standalone 5-tab Rust + Ratatui TUI (`scarlett-tui`):
  - Live 12-bit hardware `Level Meter` view with peak hold and dBFS readouts
    mapped in `scarlett2_ports` destination order.
  - Dynamic I/O & device controls (`Line/Inst`, Gen 3 boolean `Air` & Gen 4
    enum `Air`, `Pad`, `48V` phantom power, `Remember 48V`, `Gain`, `Clip Safe`,
    `Link`, `Direct Monitor`, `Line 01..NN` volume/mute, `Standalone`).
  - Full hardware routing patchbay (`Analogue Outputs`, `S/PDIF`, `ADAT`,
    `Mixer Inputs`, `DSP Inputs`, `PC Capture`) with resolved `Mix A..Z` signal
    chains.
  - Dynamic 2D `Mix Matrix` (`Mix A..Z × In 01..NN`) in dB with unity snap and
    mute toggles.
  - Live PipeWire links tab (`pw-link -l -I`) highlighting Scarlett links and
    software loopbacks, with disconnect support.
- Event-driven `--json` and `--daemon` JSON-lines modes backed by `libasound`
  `snd_ctl_*` FFI and `poll()`.
- JSON interface additions to `state` (additive; no field renamed):
  `matrix` (each mix, each mixer input with its source, and per cell
  `numid`, raw `value`, `db`, `muted`, `rw`), and `pipewire_available`, false when
  `pw-link` is missing, fails or times out, so 0 links no longer hides an
  unreachable PipeWire (issue #46).
- `version` and `protocol` in every `state` (`--json` and `--daemon`,
  connected or not): the binary's version and the JSON interface's
  protocol number, 1 for this release. docs/JSON.md says what bumps it.
- Bar panel version handshake: the panel declares the lowest protocol it
  needs. Below it, or with no `protocol`, it shows "Update scarlett-tui"
  and no controls; when `scarlett-tui` is not on `PATH` it says how to
  install it instead of retrying silently. ⚠ Checked by `make check`
  only, not yet seen in a running shell.
- `--version` / `-V`: prints `scarlett-tui <version>` and exits.
- Minimum supported Rust version 1.88 (`rust-version`), tested in CI,
  separate from the development pin; it was the pin, 1.100.0, which
  Debian's `rustc` could not build.
- `make check-versions`: `Cargo.toml` and `manifest.json` versions match;
  part of `make check`, `make test` and `make lint`.
- `deny.toml` and a `cargo deny check` CI job: dependency licences,
  advisories and sources.
- The published crate carries only the source and the files it embeds
  (an `include` list in `Cargo.toml`); its tests build from a checkout.
- `--meters [SECS]`: one command that reads the meters once, or at 20 Hz
  for `SECS` seconds (up to 3600), prints one JSON document of each
  channel's peak raw value, peak dBFS and clip latch, and exits. Control
  interface only; honours `--card N`.
- Event log, on by default: `~/.local/state/scarlett-tui/scarlett-tui.log`
  (or under `$XDG_STATE_HOME`), about 256 KB with one rotated copy. Events
  only, never meter data: card connects and disconnects, failed writes and
  readbacks, rebuilds, `pw-link` errors, daemon start and stop, rejected
  stale `set` commands, clip latches. `SCARLETT_TUI_LOG=off` turns it off,
  `debug` adds every write. The `?` overlay names the folder (Kenny's
  ruling on issue #31, 1 December 2026).
- `--report [--card N] [--keep-name]`: one plain-text bug report on stdout
  (version, kernel, card, the `--json` snapshot, an `alsactl store` dump and
  the last 200 log lines). The Gen 4 `Name` device name is blanked unless
  `--keep-name`. Exit codes follow `--json`. The bug template asks for it.
- `--list --json` (either order): the detected cards as one JSON array, in
  the snapshot's `card` form; `[]` when none are found. `--list` alone still
  prints text.
- `--agent-brief`: prints a brief for a coding agent helping with the
  interface (`docs/AGENT-BRIEF.md`, embedded at build time): read freely,
  ask before each write, never enable 48V, raise a level or unmute by
  itself; whose problem it is; how to report a bug and contribute a fix. The
  `?` overlay names it in its About block. Plain Linux, no device needed.
  Its TUI section (each tab's keys that change something, the keys only
  the person presses, and common tasks) is built at run time from the
  keymap and the tab titles,
  so it names what is on screen. One yes covers one stated action with all
  its writes; the agent names the keys that undo it, prefers a mute to an
  unroute, and may undo its own change (issue #46).
- `--json-doc`: prints `docs/JSON.md`, embedded at build time, so an agent
  needs no network to read the fields.
- Bar panel **Ask agent** button (`A`), Omarchy only: starts the default
  coding agent in a terminal with a fixed prompt to run `--agent-brief`.
  It starts the agent exactly as Omarchy's own agent key does, through
  `omarchy-agent-prompt`, so in Omarchy's unattended mode: for most agents
  their "do not stop to ask" setting. Started plain, Codex's sandbox hid
  the sound devices and the session could not ask to leave it, so the
  agent could read nothing live. The brief tells the agent to ask before
  each change whatever it is set to approve. Hidden while no default agent
  is set.
- Root-level Omarchy bar plugin (`io.github.kinggs.scarlett-tui`, `manifest.json`
  and `Panel.qml`, shown as "Scarlett TUI" in the bar's widget list)
  inspired by `omarchy.audio`, with live meters while open, quick
  input/48V/routing controls, and floating `TUI.float` launcher (`T` /
  right-click).
- Search words for the widget picker (`barWidget.aliases` in
  `manifest.json`): focusrite, scarlett, clarett, vocaster, audio interface,
  mixer, routing, direct monitor. ⚠ The installed Omarchy 4.0.0 alpha shell
  accepts the field (first-party manifests use it) but does not yet read it
  for plugins (issue #53).
- README: a first sentence naming the TUI, Scarlett, Clarett, Vocaster and
  Linux; "Compared with alsamixer, amixer and alsa-scarlett-gui"; the
  Built With Ratatui badge; a bar panel section with its requirements, what
  it shows when a piece is missing, updating, its keys, binding a key to
  toggle it, and what it leaves to Omarchy's Audio panel and the TUI; and
  "What this touches" (issues #53 and #54).
- README restructured for a first-time reader (Kenny's ruling,
  3 December 2026): supported hardware, then Install near the top, then
  using the TUI, the panel, asking an agent, troubleshooting and removal.
  The panel's detail moved to a new `docs/PANEL.md` (Omarchy only), each
  troubleshooting entry in full to a new `docs/TROUBLESHOOTING.md`, and
  building, testing, developing the panel and the architecture diagram to
  `CONTRIBUTING.md`. `make check-plugin` fails when `## Install` or
  `### Event log and bug reports` leaves the README: shipped panels open
  `#install`, and `docs/JSON.md` links the other.
- Offline tests for every supported model: 20 `alsactl store` dumps of real
  devices from `alsa-scarlett-gui` build each model, its `--json` snapshot
  and every TUI tab, checked against counts derived from the kernel's port
  tables.
- README support tiers: verified by the maintainer, reported working by a
  named tester (Scarlett 18i8 2nd Gen, Geoffrey Bennett), and built offline
  from a state file ⚠.
- Hardware-verified on Focusrite Scarlett 4i4 (3rd Gen) (`1235:8212`, firmware
  `1605`, Linux `7.2.15`).
- Tab 5 (PipeWire graph) reads `pw-dump` and shows the PipeWire state upstream
  of the Scarlett that changes levels: the card's profile as plain text, and
  the sink's and each connected stream's software volume when it is not
  100%. Above 100% is a `▲` caution with the dB figure (`▲ 107% (+1.8 dB)`);
  below is plain dim text (`80% (-5.8 dB)`); muted shows `muted`. Read-only,
  bounded by a 1 s timeout, and silent when `pw-dump` is missing or fails
  (Kenny's rulings, 1 December 2026; issue #38). A channel-map mismatch
  warning was investigated and not built: see `docs/DESIGN.md`.
- Release workflow (`.github/workflows/release.yml`, issue #50): a `v*`
  tag builds `x86_64` and `aarch64` Linux binaries in an Ubuntu 22.04
  container (they ask for glibc 2.35 at most) and publishes
  `scarlett-tui-<target>-v<version>.tar.gz` archives, each with a
  third-party licence file, plus `SHA256SUMS` and a build attestation for
  every file. `cargo binstall` finds the archives by its default names.
  It refuses a tag that does not match the version or has no
  `CHANGELOG.md` section, before building. A pre-release tag makes a
  pre-release; a release fast-forwards the `stable` branch plugin users
  will follow. Pull requests that touch release files get a dry run that
  publishes nothing. `make check-release` shows every refusal; CI fails a
  pull request into `stable`. ⚠ Dry runs pass on GitHub; attesting and
  publishing are first proven by `v0.1.0-rc.1`.
- **Found but cannot be opened** (JSON protocol 2, issue #56): a card in
  `/proc/asound` whose control device does not open, as in a sandbox that
  hides `/dev/snd`, is no longer reported like no card at all. `--json`,
  `--meters`, `--report` and the daemon's `state` keep `connected: false`
  and add the `card`, `control_error` (`device_missing`,
  `permission_denied` or `other`) and `control_error_message`; `--json`,
  `--meters` and `--report` exit 3. `--list --json` adds `control_open` per
  card, and `--list` notes it on the card's line. The TUI header and
  Overview, and the bar panel, say it in one sentence; the event log
  records the failed open with the reason once, then counts repeats.
  ⚠ The panel wording is checked by `make check` only, not seen in a
  running shell.
- `docs/AGENT-SANDBOXES.md`: per coding agent, whether its sandbox sees
  `/dev/snd` and PipeWire and whether it can ask to leave it. Codex's hides
  both, and in a folder it does not trust it cannot ask; the fix is the
  person's Codex setting, not a launcher flag. The **Ask agent** guard in
  `scripts/check-plugin.sh` now also refuses Codex's, Claude Code's,
  Antigravity's and Copilot's other approval and sandbox flags, with an
  allow-list that is empty; adding to it needs a ruling from Kenny
  (issue #56).
- **Bar panel: one daemon for the whole shell** (issue #51). A new
  `Service.qml`, Omarchy's `service` plugin kind, owns `scarlett-tui
  --daemon`, the device state, the version handshake and the commands;
  `Panel.qml` on each monitor is a view of it, so a two-monitor machine runs
  one daemon, not two. Meters stream while any panel is open. New states:
  "Starting" before the daemon's first answer; restarts after 1, 2, 4, 8
  and 16 s instead of every 3 s for ever; "Backend stopped" with **Start
  again** after six failures in a row; "Needs the built-in bar" under a
  replacement bar ⚠ (not tested). A missing binary is looked for on `PATH`
  every 3 s and when the panel opens, without starting it. The cursor row
  scrolls into view on tall devices ⚠ (not seen).
- **Bar panel: no Ask agent and no TUI button while scarlett-tui is not
  installed** (Kenny's rulings, 1 December 2026): both are hidden and `A`
  and `T` do nothing. The agent's first step runs `scarlett-tui
  --agent-brief`, and the TUI button started a terminal that could not run
  it.
  An **Open install page** button (or `O`) opens the README's install
  section in the browser, in the "not installed" and "Update" states; the
  address is a fixed string and every `Text` stays plain text.
- **Bar panel: one-click install** (issue #52, Kenny's rulings): while
  `scarlett-tui` is not installed, **Install TUI** (or `I`) stands where
  **TUI** is, and **Update TUI** joins **Open install page** while it is too
  old. The click runs `scripts/install-binary.sh`: it downloads this
  repository's release with the panel's own version for `x86_64` or
  `aarch64`, checks its SHA-256 against the release's `SHA256SUMS` (and
  its build attestation when `gh` is installed and logged in), checks that
  the binary starts, and renames it into `~/.local/bin` in one step. No
  password, no Rust, and nothing downloads before the click. The panel shows
  each step and, on failure, the reason in one sentence and the by-hand
  route. A newer binary already there is left alone. `make check-install`
  plants each refusal with stand-in `curl` and `uname`.
- **Bar panel: update available** (Kenny's ruling, 1 December 2026): when
  the program's `version` is older than the panel's own `manifest.json`
  version, the panel shows a small `↑` on its bar icon, one line naming
  both versions, and **Update TUI** (or `I`), and everything keeps working.
  A local comparison only: nothing asks GitHub before the click. A program
  as new as the panel or newer offers nothing, and the protocol "too old"
  state still takes precedence. `scripts/check-plugin.sh` runs the
  comparison's documented cases in Qt's `qml` tool when it is installed.
- **Bar panel:** the service shows "Starting" again when it starts the
  daemon (a lost line break had left the previous state showing until the
  daemon's first answer).
- **`make reload` and `make install-plugin`** restart the shell when the
  panel's QML, manifest or plugin link changed, and otherwise only reload
  the plugins (which restarts the daemon on the new binary). A plugin reload
  alone kept running the QML already loaded (seen with Quickshell 0.3.2).
- **Clip latch on outputs:** Analogue, S/PDIF and ADAT output meters latch
  `CLIP` only at full scale (0 dBFS); capture, mixer, DSP and neutral
  `Meter NN` meters still latch from −1 dBFS. Mastered playback peaks at
  −0.3 to −0.1 dBFS and latched outputs constantly (Kenny's ruling,
  1 December 2026). The TUI, the daemon's `clip` flags and so the bar panel
  share the rule; zone colours are unchanged.
- **JSON interface:** `firmware` and the values in `firmware_versions` from
  `--json` and `--daemon` are now strings, not numbers (`"1605"`). FCP
  devices (Gen 4 `16i16`, `18i16`, `18i20`) publish a four-part version, which
  now shows in full (`2.0.2464.0`) instead of "FW 2". Scripts that read
  `firmware` as a number must parse the string.

[Unreleased]: https://github.com/kinggs/scarlett-tui/compare/v0.1.3...HEAD
[0.1.3]: https://github.com/kinggs/scarlett-tui/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/kinggs/scarlett-tui/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/kinggs/scarlett-tui/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/kinggs/scarlett-tui/releases/tag/v0.1.0
