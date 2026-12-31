# AGENTS.md

Read this before working in this repository. The rules in `CONTRIBUTING.md`
apply to people and agents alike; this file is the code map, commands, and
invariants to preserve.

**The gate:** `make verify-and-fix` after every edit (seconds); `make verify`
once, before a pull request or saying the work is done; `make reload` to see
a change in the live panel. The full table is
[When to run which](#when-to-run-which).

## What this is

A Rust + Ratatui terminal UI for Focusrite Scarlett USB audio interfaces on
Linux, MIT-licensed, plus an optional bar panel (`Panel.qml`) for Omarchy
desktops. One binary (`scarlett-tui`) serves the terminal UI and an
event-driven `--daemon` JSON-lines interface.

Profile: released

This repository ships releases, so pull requests, every CI job,
squash-only merges and immutable releases apply; a settings audit reads
the line above.

**What runs where.** Say which one you mean in docs, issues and pull requests.

- The TUI and the JSON interface (`--json`, `--daemon`) are plain Linux: ALSA
  through `libasound`, optional PipeWire. Never make them depend on Omarchy.
- The panel is Omarchy-only. It is a Quickshell QML plugin, but it imports
  Omarchy's own `qs.Ui` and `qs.Commons`, so it is "the Omarchy bar panel",
  not "a Quickshell widget". `manifest.json`, `scripts/check-plugin.sh` and
  `make install-plugin` belong to it.
- Write "Omarchy" only for something that needs Omarchy. Terminal colours,
  the 95×30 size and the daemon are general; Omarchy is at most the example
  or the place a number was measured.

## The map

| Path | What it holds |
|---|---|
| `src/main.rs` | CLI parsing (`tui`, `--list [--json]`, `--json`, `--daemon`, `--meters [SECS]`, `--report [--keep-name]`, `--snapshot [--follow]`, `--snapshot-dir`, `--card N`, `--no-color`, `--ascii`, `--agent-brief`, `--json-doc`, `--version`); tests that every `scarlett-tui` command in the brief parses |
| `docs/AGENT-BRIEF.md` | The hand-written part of what `--agent-brief` prints: the safety and approval rules, the read-only commands, whose problem it is, how to report and contribute. Its marker line in section 4 is replaced by the generated TUI section. Written for an agent helping a user, not for contributors (that is this file) |
| `src/brief.rs` | Builds the brief: embeds `docs/AGENT-BRIEF.md` and `docs/JSON.md` (`--json-doc`), and generates section 4 (each tab's action keys, filtered with `Action::is_navigation`; the keys only the person presses; the person's `a` / `A`; common tasks) from `Tab::title` and `KEYMAP`; holds `AGENT_PROMPT`, which a test keeps equal to `scripts/ask-agent.sh`'s `PROMPT`; tests that every tab and each tab's non-navigation keys are there and every task key is bound |
| `tests/agent_brief.rs` | Runs the real binary as `--agent-brief` and `--json-doc` (no device): exit 0, the brief's text around its generated section, and `docs/JSON.md` byte for byte |
| `src/alsa_ctl.rs` | Safe `libasound` (`snd_ctl_*`) FFI, `/proc/asound` Focusrite discovery (`1235:*`), `/proc/asound/cardN/stream0` rate reader, USB PID generation table, and from it the mixer driver of a model (`mixer_driver`) and its `modprobe.d` line (`scarlett2_option`) |
| `src/model.rs` | Dynamic model builder (inputs, outputs, routes, `Mix A..Z` matrix, `scarlett2_ports` level-meter order, dB conversions) |
| `src/pipewire.rs` | Read-only `pw-link -l -I` parser, `pw-link -d` disconnect helper, and read-only `pw-dump` parser for the card's profile, sink volume and connected streams' volumes (fixture: `tests/fixtures/pw-dump/`) |
| `src/daemon.rs` | `--json` snapshot, `--list --json` card list, `--meters` peak report, and the event-driven JSON-lines daemon (`poll()` on stdin + ALSA control FDs + optional 20 Hz meter stream) |
| `src/log.rs` | Event log (`~/.local/state/scarlett-tui/scarlett-tui.log`, `SCARLETT_TUI_LOG=off\|info\|debug`): size cap with one rotated copy, repeat counting, std-only UTC timestamps, the privacy scan test |
| `src/report.rs` | `--report [--keep-name]`: the plain-text bug report, `alsactl store` under a timeout, and the `Name` blanking |
| `src/snapshot.rs` | `--snapshot [--follow]`, `--snapshot-dir`: `state.json`, `meters.json` and `pipewire.json` in `snapshot/` beside the log, for an agent whose sandbox cannot read the device; the `pw-top` and `pw-metadata` parsers, `findings` (quantum mismatch, idle client, driver errors), the serial, home, user and host scrub, atomic 0600 writes (fixtures: `tests/fixtures/pw-top/`, `tests/fixtures/pw-metadata/`) |
| `tests/snapshot_cli.rs` | Runs the real binary as `--snapshot --card 999` and `--snapshot --follow` in a temporary state folder (no device): the files, their modes and `updated`, no USB serial of any card on the machine in them, a refresh, and exit 0 on stdin EOF and on SIGTERM |
| `src/ui/mod.rs` | The 5-tab Ratatui TUI, which uses standard ANSI terminal colours: `App` and its state, `Tab`, connecting and rescanning the card, the event loop and key dispatch, the armed 48V and unity confirms, the frame layout, the terminal guard and the panic hook (they share one `TerminalState`, so the terminal is restored once, before a panic's message is printed; a debug build panics after its first frame when `SCARLETT_TUI_TEST_PANIC` is set, a release build has no such code), the window title (`WINDOW_TITLE`, set only when stdout is a terminal, pushed and popped on xterm's title stack; the panel's **TUI** button and the desktop entry find the window by it), and the OSC 52 copy (`a` or `A`) of the agent prompt (hand-written base64, written by the event loop only when stdout is a terminal). Each tab's file below holds its state, keys, drawing and tests |
| `src/ui/overview.rs` | Tab 1, Overview: the meters, peak hold, clip latches, the input tags, the body shown when the card cannot be opened, and the fix steps when it has no mixer controls (`no_mixer_help`; `render_no_mixer` is what tabs 2 to 4 show then) |
| `src/ui/io_device.rs` | Tab 2, I/O: the board's rows (`io_rows`), its keys and its drawing |
| `src/ui/routing.rs` | Tab 3, Device routing: the routing table and the source picker |
| `src/ui/matrix.rs` | Tab 4, Matrix: the mix grid, its cells and the output each mix feeds |
| `src/ui/pw_graph.rs` | Tab 5, PipeWire graph: the link list, the `pw-dump` profile and volumes, and the page shown when PipeWire cannot be asked |
| `src/ui/chrome.rs` | What frames every tab: header, tab bar, footer (with the fixed `a agent prompt` tail before `? help`), the `?` overlay, the "Ask an agent" pop-up `a` opens (its words are consts here), the too-small message |
| `src/ui/style.rs` | Shared styles (`secondary`, `decoration`, `badge`), `--no-color` and `--ascii` (`RenderOpts`, `ascii_for`), `truncate`, `window_start` |
| `src/ui/tests.rs` | Tests that span tabs, the shared test helpers, the README demo (`demo_app`), the screenshot check, the hex-colour scan of `src/ui/`, and the ignored `capture_device_screens` |
| `src/keys.rs` | The keymap: one `KEYMAP` table of scope, key and action drives the event loop, the footer hints and the `?` overlay, so they cannot drift; `a` and `A` (`CopyPrompt`) are global and work in the overlay, the pop-up they open has its own modal scope (`Agent`), and `tail_hint` gives the footer its fixed tail |
| `src/alsa_state.rs` | Test-only `alsactl store` parser (state file → `Vec<AlsaControl>`) and the `FIXTURES` expectation table that builds every supported model, its `--json` snapshot and every TUI tab offline |
| `tests/fixtures/alsa-state/` | 20 verbatim `alsactl store` dumps of real devices from `alsa-scarlett-gui` `demo/`. Data, never edited: its README records the upstream commit, their status and what each multi-block file holds; read it before adding one |
| `tests/daemon_stdio.rs` | Spawns the real binary as `--daemon --card 999` (no device needed) and checks the disconnected snapshot, a `refresh` split across pipe writes, a stale `set` rejected with an `error`, and exit 0 on stdin EOF; that its event log records those, that `--json` and `SCARLETT_TUI_LOG=off` write none, `--report` without a card, and that no mode but the TUI writes an escape sequence |
| `tests/tui_panic.rs` | Runs the real binary as the TUI in a pseudo-terminal (`openpty` through `libc`; no device, no `script`) and makes it panic: the message comes after the alternate screen was left, the cursor is shown, the screen and the title are given back once, the terminal's settings are as before. Ignored in a release-profile test run, whose binary has no trigger |
| `src/screenshot_svg.rs` | Test-only SVG painter for the README screenshots; the only file with RGB colours |
| `manifest.json` | Omarchy plugin manifest (`id: io.github.kinggs.scarlett-tui`) at repo root for marketplace compatibility |
| `Service.qml` | Omarchy `service` entry point, loaded once for the whole shell: owns the one `scarlett-tui --daemon` process, all device state, the version handshake (`requiredProtocol`), the commands, the count of open panels (meters stream while one is open), and the daemon's states (starting, running, restarting with backoff, not installed, stopped after repeated failures) |
| `Panel.qml` | Omarchy bar widget + `KeyboardPanel` popup using `qs.Ui` and `qs.Commons`: a view of `Service.qml`, read through `bar.shell.serviceFor(...)`, one per monitor |
| `scripts/reload-panel.sh` | Used by `make reload` and `make install-plugin`: reloads the shell's plugins (`reloadPlugins`, else `rescanPlugins` on a shell without it) when only the binary changed, restarts the shell when the QML, manifest or plugin link did |
| `scripts/ask-agent.sh` | Omarchy only: the panel's **Ask agent** launcher. Starts the default agent with a fixed prompt in an ask-first mode this project chooses, one fixed row per allow-listed agent (Codex, Claude Code, Copilot when its settings ask first, Antigravity), in Omarchy's terminal (`omarchy-launch-tui`), in the agent's own folder (`~/Work/scarlett-tui-agent`, else `~/scarlett-tui-agent`) and with the account Omarchy selected; any other agent gets the prompt on the clipboard. `--agent` for the panel's probe (agent, `launch` or `clipboard`, display name and folder, tab-separated), `--print [NAME]` for a dry run |
| `scripts/check-plugin.sh` | Static verification for `manifest.json` (both entry points), every root `*.qml` file's `Text.PlainText` safety, `Style.duration(...)` motion, `ask-agent.sh` (exactly the allow-listed ask-first rows with the fixed prompt, Copilot's settings cases, the clipboard for any other agent, the agent's own folder, never `omarchy-agent` or `omarchy-agent-prompt` and no bypass flag or value, also in its `--print` output), that the panel downloads nothing (no installer script; no `curl`, `wget` or release-download address in the QML or scripts; **Copy install steps** has separate lines, `gh attestation verify` among them, and no pipe into a shell or `tar` and no `sudo`), no privilege escalation (`sudo`, `pkexec`, `doas`, `run0` or `su` run from `src/**/*.rs`, as a literal given to `Command::new`, `.arg` or `.args`, or at a command's position in any file in `scripts/`, comments stripped first; the root QML may not mention the first four at all), the "update available" check (manifest version is three numbers, `versionNewer` in `Service.qml` lists its cases, and runs them in Qt's `qml` tool when installed), the README headings live links depend on (`## Install`, which shipped panels open as `#install`, and `### Event log and bug reports`, linked from `docs/JSON.md`), `shellcheck` when installed, and `omarchy plugin validate` |
| `docs/DESIGN.md` | Design rules for both surfaces: rulings, semantic state table, glyphs, meter zones, keymap, layout |
| `design/tui-*.svg`, `design/tui-*.png` | README screenshots, rendered from the `model_demo` fixture by `make screenshots`. The SVGs are the checked source; the PNGs are what the README shows |
| `design/panel.png` | README picture of the bar panel: a screen capture from a live shell, updated by hand (`make screenshots` cannot render QML) |
| `preview.png` | The same picture at the repository root, where the Omarchy plugin marketplace looks for a preview. A copy, never a symlink: `omarchy plugin validate` rejects a folder that contains one. Replace both files together |
| `scripts/render-screenshots.sh` | Converts `design/tui-*.svg` to PNG for `make screenshots` |
| `docs/JSON.md` | The JSON interface: every field of `--json`, `--list --json`, `--meters` and each `--daemon` message, the stdin commands and exit codes. `json_doc_matches_every_message_shape` in `src/daemon.rs` fails when the output drifts from its field lists |
| `docs/RELEASING.md` | The release, run for two candidates (`v0.1.0-rc.1`, `rc.2`); a published release is final, so a fault is fixed in the next version and a release is tagged only from a commit a candidate has proven: the `stable` branch plugin users follow, what the workflow refuses and why it is built so, the maintainer's steps for a release candidate and a release, the checks after, versioning |
| `docs/PANEL.md` | Omarchy only, for the person using the bar panel: its requirements, every state it shows when a piece is missing (with the ⚠ notes), that it installs nothing (its install steps, and the dated correction for the one-click install it had), updating it, binding a key to it. The README keeps the short version |
| `docs/TROUBLESHOOTING.md` | For everyone: each README troubleshooting entry in full, one heading each (the README links them), including the PipeWire quantum entry with its ⚠ and upstream links |
| `docs/DISTROS.md` | For everyone: which distributions it works on, system by system: the kernel, whether the Scarlett mixer driver is on by default, the install route and the sound server, each row marked run (in a virtual machine with a real interface passed through), read from the distribution's source, or guessed from a version; which kernel knows which model; what works without PipeWire; the faults found in a release. Update it when a release is tested on another system, with the date |
| `docs/LISTING.md` | Omarchy only: the plugin marketplace submission as drafted for `v0.1.0`: each form field and its value, the maintainer notes, and what the marketplace's structure check and Automated Security Baseline say about this repository, with how the scanner was run |
| `docs/RELEASE-DAY.md` | The checklist used for `v0.1.0`, each step marked maintainer or agent; a record, and the pattern for the next release's day |
| `packaging/aur/` | The AUR packages `scarlett-tui` (from the release's source) and `scarlett-tui-bin` (the release archive), and the maintainer's steps to publish them. Neither local gate reads them; `.github/workflows/packaging.yml` builds both in CI |
| `packaging/rpm/`, `.copr/Makefile` | The Fedora Copr build from source: the spec (its `@...@` words filled in by `.copr/Makefile`, so it does not build alone), the `srpm` target Copr runs (the tree at `HEAD` and every crate vendored, because the RPM build has no network; the version from `Cargo.toml`, a candidate's suffix from its tag), and the maintainer's steps. ⚠ No Copr project exists yet |
| `.github/workflows/packaging.yml` | CI for `packaging/aur/`, `packaging/rpm/` and `.copr/`, on a pull request or push to `main` that touches them, and by hand. Job `makepkg`: `makepkg` as an unprivileged user in an `archlinux:base-devel` container pinned by digest, the `-bin` sums against the release's `SHA256SUMS` (the aarch64 archive verified, not built), `namcap`, `pacman -U`, `--version` against `pkgver`. Job `copr`: the source RPM from `.copr/Makefile`, rebuilt offline with its tests in a `fedora:45` container on both architectures, installed, started and removed. Publishes nothing. Its own file, not a job in `ci.yml`, whose jobs are required checks; the digests are refreshed by hand (`docs/RELEASING.md`) |
| `docs/AGENT-SANDBOXES.md` | Per coding agent: whether its default sandbox sees `/dev/snd` and PipeWire, whether it can ask to leave the sandbox, and the setting that lets it; each answer marked verified or ⚠ guess |
| `docs/ASK-AGENT.md` | Omarchy only: the strategy behind the panel's **Ask agent** button: the philosophy (consent enforced by the agent's own permission system, not promised by a prompt), the history of the three rulings, Kenny's live tests of each started agent, the agents not started and why (from vendor documentation, ⚠ untested), how to add an agent, and the agent's own folder |
| `docs/HARDWARE-TESTING.md` | Agent-first, read-only playbook for verifying new Scarlett / Clarett / Vocaster hardware and submitting fixture PRs |
| `deny.toml` | `cargo deny check` (CI job `deny`): the licence allow-list for the real dependency graph, advisories, sources. A new licence fails CI until it is added here, and in `scripts/about.toml` |
| `.github/workflows/release.yml` | The release, on a `v*` tag: refusals first, then both Linux targets built natively in an `ubuntu:22.04` container (glibc floor 2.35), the `.deb`, the `.rpm` and (x86_64) the Arch package of that binary (`nfpm`) and the archive, every file installed, started and removed in clean Debian, Ubuntu, Fedora, AlmaLinux, openSUSE and Arch containers (job `packages`, pinned by digest), `SHA256SUMS`, attestations, the GitHub release created as a draft, downloaded again and compared with the files built, and only then published, a fast-forward of `stable` for a full release, and last the crate on crates.io through Trusted Publishing, with no stored token (job `crates-io`: a full release publishes, a candidate only proves the token; a failure there leaves the release standing). A dry run on pull requests that touch release files and on a run by hand. `docs/RELEASING.md` has the steps |
| `scripts/release.sh` | Every decision the release workflow makes: the one version, the tag and its `CHANGELOG.md` section, the tag on `main`, `stable` fast-forward only, the glibc floor and linked libraries, the licence file (`cargo-about`), the archive (its name held to `Cargo.toml`'s `cargo-binstall` templates), the `.deb`, the `.rpm` and the Arch package (`packages`: their versions and file names, x86_64 only for Arch, the glibc they ask for read from the binary, no package's name where the `.rpm` and the Arch package ask for a library, one `nfpm` version in `mise.toml` and the workflow), exactly the seven files and `SHA256SUMS`, which tags publish the crate (`crate=` from `tag`) and whether crates.io already has the version (`on-crates`), and the draft's downloaded files against the ones built (`same`) |
| `nfpm.yaml` | The `.deb`, the `.rpm` and the Arch package of a release, one file for all: the binary, the packaged desktop entry, the licences and the documents; the `.deb` depends on `libasound2 (>= 1.0.16)`, the `.rpm` on sonames (`libasound.so.2()(64bit)`) and the Arch package on pacman's (`libasound.so=2-64`), never a package's name (but `glibc`, on Arch), all on the glibc the binary asks for (not the floor); the optional tools only suggested; no maintainer script, service or configuration file. Built only by `scripts/release.sh packages`, which sets every `${...}` in it |
| `scripts/package-test.sh` | One file of a release (`deb`, `rpm`, `pkg` or `archive`), installed, started and removed as root in a throwaway container, with `apt`, `dnf`, `zypper` or `pacman`: the file list, `ldd`, `--version`, `--list`, `--json` with no card (exit 1), a PTY start and quit, removal, and the person's event log still there. Refuses to run outside a container |
| `packaging/scarlett-tui.desktop` | The packaged app-launcher entry (plain `Terminal=true`), installed as `Scarlett TUI.desktop` by `nfpm.yaml`, the flake and the Copr spec. `make install` still writes its own per-user entry, which depends on the machine |
| `flake.nix`, `flake.lock` | The Nix flake: `packages` and `apps` for both Linux architectures, built with nixpkgs' `rustc` (not the pin) from a source filter that lists every file the build and its tests read; a file removed from that list's paths stops the evaluation, so update it in the same pull request. `flake.lock` is made by Nix, never by hand |
| `.github/workflows/nix.yml` | CI for the flake, on a pull request or push to `main` that touches it, `Cargo.*`, `src/` or the desktop entry, and by hand: `nix flake check`, `nix build` in the sandbox on both architectures, the built binary started. Its own file, not a required check |
| `packaging/nix/` | How to run and build with Nix, how the maintainer refreshes `flake.lock`, and why no nixpkgs pull request is opened yet |
| `scripts/release-test.sh` | Plants each refusal of `release.sh` in a scratch copy (and a scratch git repository) and shows it refused; `make check-release` |
| `scripts/about.toml`, `scripts/about.hbs` | `cargo-about` configuration and template for `THIRD-PARTY-LICENSES.txt` in each release archive; `accepted` is `deny.toml`'s allow list |
| `Makefile` | `help` (the default), `verify-and-fix`, `verify` (= `check`), `build`, `test` (`cargo-test`), `lint` (`fmt-check`, `clippy`), `fmt`, `check-toolchain`, `check-versions` (`Cargo.toml` and `manifest.json` versions match), `check-plugin`, `check-workflows` (`scripts/check-workflows.sh`), `check-release` (`scripts/release-test.sh`), `screenshots`, `install`, `install-plugin`, `reload`, `watch`, `uninstall`, `clean`. Each public target carries a `## description` that `make help` prints |
| `scripts/changed.sh` | What `make verify-and-fix` runs: the areas a change touches (`rust`, `plugin`, `release`, `workflows`, `all` or `none`), asked of git against `BASE`; its header lists which files each check reads (`scripts/ask-agent.sh` runs the Rust tests too) |
| `scripts/step.sh` | Times each step of both gates, keeps its output in `target/steps/`, prints the slowest-first table and the closing banner |
| `rustfmt.toml` | `style_edition = "2024"` only, so a toolchain bump never reformats the tree |
| `scripts/check-workflows.sh` | `make check-workflows`: `actionlint` and `zizmor` (offline) over `.github/workflows/`, at `mise.toml`'s versions; a linter not installed is skipped and said, except in CI (`CI=true`), where that fails |
| `.github/workflows/ci.yml` | CI: `make verify` and a staged install, `cargo deny`, the MSRV build, and the refusal of a pull request into `stable`. The linters (`actionlint`, `zizmor`, ShellCheck) and `nfpm` come from `mise.toml` through `jdx/mise-action`; Rust stays with rustup. Actions pinned by full commit SHA, the version in a comment |

## Invariants — do not break these

- **Never hardcode ALSA `numid`s or device channel counts.** `numid`s shift
  between models and firmware versions. Always discover controls by name, type,
  and range via `snd_ctl_elem_list` / `snd_ctl_elem_info`.
- **Never open ALSA PCM streams (`snd_pcm_open`).** Only open the ALSA control
  interface (`snd_ctl_open("hw:N")`). Opening PCM directly claims the device
  exclusively and breaks PipeWire playback.
- **Keep `libasound` FFI opaque-pointer-only.** Allocate every `snd_ctl_*_t` via
  `snd_ctl_*_malloc` and free in `Drop`. Never mirror private ALSA struct
  layouts in Rust.
- **No GPL/LGPL source copied.** Link `libasound` dynamically at runtime. Read
  upstream kernel source (`sound/usb/mixer_scarlett2.c`) for protocol facts and
  cite it in `CREDITS.md`, never copy C code from it.
- **Omarchy plugin UI safety (`Panel.qml`, `Service.qml`, and any other
  QML file at the root; `scripts/check-plugin.sh` checks them all):**
  - One daemon for the whole shell: only `Service.qml` starts
    `scarlett-tui --daemon`. `Panel.qml` never starts a process that talks
    to the device; it reads the service with `bar.shell.serviceFor(...)`
    and never reaches into the shell's private maps (issue #51).
  - Every `Text { ... }` element MUST set `textFormat: Text.PlainText` (enforced
    by `scripts/check-plugin.sh`).
  - Never use bare `duration: <ms>` in QML animations; wrap every duration in
    `Style.duration(<ms>)` (enforced by `scripts/check-plugin.sh`).
  - Never call `sudo` or `pkexec` (nor `doas`, `run0` or `su`) from the
    plugin or binary (enforced by `scripts/check-plugin.sh`: no mention in
    the root QML, and no invocation in `src/**/*.rs` or `scripts/`, after
    comments are stripped; issue #90).
  - `scripts/ask-agent.sh` starts the agent in an ask-first mode this
    project chooses, so a state-changing step needs the person's approval
    in the agent itself (Kenny's ruling, 7 December 2026; enforced by
    `scripts/check-plugin.sh`). It never launches through Omarchy's
    `omarchy-agent` or `omarchy-agent-prompt`. The prompt stays a fixed
    string; nothing read from the device goes into any command line.
    - **An allow-list of fixed rows.** Only agents with an ask-first
      launch read from their own `--help` and seen asking in a live test
      are started (Codex, Claude Code, Copilot, Antigravity with
      `toolPermission` `strict`), each with exactly its row; any other
      agent gets the prompt on the clipboard and a notification, and the
      button reads `Copy prompt for <Agent>`. Copilot's settings can
      switch its asking off in a way no flag overrides, so it is started
      only when they leave `defaultPermissionMode` unset or `manual`, and
      gets the clipboard otherwise, an unreadable file included.
      History: that day Copilot was first left off for that reason, and
      Antigravity for want of a confirmed ask-first mode; Kenny's live
      tests put both on (7 December 2026).
      A new or changed row is a ruling for the maintainer, with its
      evidence in
      [docs/AGENT-SANDBOXES.md](docs/AGENT-SANDBOXES.md#correction-7-december-2026-ask-agent-starts-agents-in-an-ask-first-mode).
      The reasoning, the live tests and the steps to propose a row are
      in [docs/ASK-AGENT.md](docs/ASK-AGENT.md#how-to-add-an-agent).
    - **Say `starts <agent> in its ask-first mode`**, never "it asks before
      every change": agents run what they class as read-only without
      asking, and approvals the person saved earlier still apply. The
      brief's section 1 stays the second safeguard: never weaken it.
    - **The agent's own folder.** Every agent the button starts opens in
      `~/Work/scarlett-tui-agent` (`~/scarlett-tui-agent` without
      `~/Work`), made at a press with mode 0700, and the script writes
      nothing else in it: an agent's remembered folder trust then covers
      nothing else, and these sessions' files stay together (Kenny's
      ruling, 7 December 2026). Never `$HOME`, never `~/Work` itself, and
      never `~/Work/scarlett-tui`, where a build from source clones this
      repository. `--print` shows it.
    - **This project owns the flags now**, so an Omarchy update no longer
      changes them; an agent update can still change what a flag means.
    - History: from 2 to 7 December 2026 the rule was to start the agent
      exactly as Omarchy does, only through `omarchy-agent-prompt`, with no
      flag of its own (Kenny's ruling, 2 December 2026). The agent could
      then act without a permission prompt: Omarchy starts most agents in
      their "do not stop to ask" mode, and the brief's section 1 was the
      only brake. A marketplace review on 7 December 2026 led to the
      present ruling.
    - History: until 2 December the rule was no permission flag, and never
      `omarchy-agent` or `omarchy-agent-prompt` (Kenny's ruling, issue
      #40), and an ask-first flag "was not shown to help" (issue #56). A
      real session on 2 December 2026 showed the cost: Codex, started plain
      in a folder it did not trust, could read nothing live and could not
      ask ([docs/AGENT-SANDBOXES.md](docs/AGENT-SANDBOXES.md)).
  - **The panel downloads and installs nothing** (Kenny's ruling,
    7 December 2026). While `scarlett-tui` is missing, too old or older
    than the panel, it shows plain text, **Open install page** (the
    README's `#install`) and **Copy install steps**, which puts the
    README's release-archive route on the clipboard with `wl-copy`, one
    step a line: never a pipe into a shell or `tar`, never `sudo`, and
    `gh attestation verify` among them. It runs none of the steps. No
    installer script, and no `curl`, `wget` or release-download address
    in the QML or the plugin's scripts. Enforced by
    `scripts/check-plugin.sh`. A package is the long-term route.
    - Correction (7 December 2026): until then the rule was the one-click
      install (Kenny's ruling, issue #52): `scripts/install-binary.sh`
      downloaded only on the panel's **Install TUI** / **Update TUI**
      click, only over HTTPS from this repository's releases, installed
      only after the SHA-256 check passed (the build attestation only when
      `gh` was logged in), and wrote only `~/.local/bin/scarlett-tui`.
      After a marketplace review that day, Kenny replaced it: a checksum
      from the same release as the archive checks integrity, not origin.
      The script, its test and `make check-install` were removed
      ([docs/RELEASING.md](docs/RELEASING.md#what-the-one-click-install-checks)
      keeps the old trust table).
  - Keep `manifest.json`, `Panel.qml` and `Service.qml` at the repository root, and no
    symlinks anywhere in the repository. `omarchy plugin add <git URL>` and
    the Omarchy plugin marketplace (`omacom/omarchy-plugin-marketplace`,
    plugins.omarchy.org) both need one plugin with its manifest at the
    root, and `omarchy plugin validate` rejects a folder containing a
    symlink.
  - `requiredProtocol` in `Service.qml` is the lowest JSON protocol the panel
    needs. Raise it in the same pull request that makes the panel use a
    field or command added under a higher `JSON_PROTOCOL`
    (`src/daemon.rs`, docs/JSON.md "Version and protocol"); a test fails if
    it is above the binary's.
- **ANSI palette colours only in `src/ui/`.** Avoid hardcoded RGB hex colours
  in the TUI so it follows whichever terminal theme is active.
- **DarkGray is decoration only.** Use `Color::DarkGray` for borders, the empty
  meter track and `·`, never for text a user must read; secondary text is
  `Color::Reset` + `Modifier::DIM`. Themes often make ANSI bright-black very
  faint: Omarchy's terminal themes map it to `muted`, measured at 1.9:1
  contrast ([docs/DESIGN.md](docs/DESIGN.md)).
- **No state by colour alone.** Every state pairs its colour with a glyph, a
  word, a modifier or a badge, because yellow and magenta are 2.3:1 in light
  themes. The state table is in [docs/DESIGN.md](docs/DESIGN.md), which wins
  over any drawing.
- **Stable Rust only, one pin and one minimum.** `rust-toolchain.toml` and
  `mise.toml` name the same stable version, used for development and CI.
  `rust-version` in `Cargo.toml` is the minimum supported Rust version
  (MSRV): the lowest version the CI `msrv` job builds and tests on, never
  newer than the pin (`make check-toolchain` checks both). Raise it only
  when a dependency or the code needs it, and find the new floor by running
  `cargo test --locked` on older toolchains through mise
  (`mise x rust@1.88.0 -- cargo test --locked`).
  - Correction (Kenny's ruling, 1 December 2026, issue #5): this rule first
    said all three must name the same version. With `rust-version` at the
    pin (1.100.0), Cargo refused to build on Debian, whose `rustc` (1.99.1
    in unstable, 1.85.1 in trixie) was older, and for anyone whose
    toolchain was a few weeks old. The MSRV found by building was 1.88.0,
    where `let` chains became stable. `ratatui` and this code both use
    them: 1.87.0 stops in `ratatui-widgets` (and first stopped in `time`,
    before `ratatui`'s unused calendar widget was turned off).
- **Screenshots follow the code.** After any change that alters what the TUI
  draws, run `make screenshots` and commit `design/` in the same pull request.
  `make test` fails when `design/tui-*.svg` are stale, because a README that
  shows an old UI misleads users. To show a new state, change the `model_demo`
  fixture in `src/model.rs` or `demo_app` in `src/ui/tests.rs`, never edit the
  images. The demo must stay a plausible real device: real control names, no
  invented features.
- **Privacy & cleanliness:** Never commit device serial numbers, `/home/<user>`
  paths, or machine hostnames in source, fixtures, or documentation.
- **The event log holds events, not data.** Never log meter data or anything
  at a steady rate, paths, serial numbers, hostnames, usernames, BYTES control
  values (the Gen 4 `Name`), or PipeWire application names at `info`. Log the
  card index and model name. Logging must never fail the program or write to
  stdout; one-shot commands log only at `debug`.
- **Facts vs. unverified claims:** Mark anything not verified on real hardware
  with `⚠`.

## Commands

### When to run which

| The moment | What to run |
|---|---|
| After every edit | `make verify-and-fix` |
| Before you say the work is done, or open a pull request | `make verify`, once; paste its last line (the banner) into the pull request |
| In the middle of the work | Never the full gate |
| After a pull, a merge or an edit you want to see in the live panel | `make reload` (nothing reloads by itself) |
| The TUI changed visibly | `make screenshots`, commit `design/` |
| The TUI changed what it shows on a device | the ignored hardware capture, on the device (pull request flow, step 4) |
| The format check failed | `make verify-and-fix`; never lay out Rust by hand |
| Clippy found something | Fix it; allow a lint only with its reason, once (`#[allow(clippy::x, reason = "...")]`) |

### Where each check runs

| Check | `make verify-and-fix` | `make verify` (= `make check`) | CI |
|---|---|---|---|
| Pins and versions (`check-toolchain`, `check-versions`) | always | yes | yes (`make verify`) |
| Formatting | `cargo fmt` rewrites, names each file | `fmt-check`, fixes nothing | yes |
| Clippy, `cargo test`, release refusals | when `src/`, `tests/`, `docs/JSON.md`, `docs/AGENT-BRIEF.md`, `design/tui-*` or `Service.qml` changed | yes | yes |
| Plugin check (QML, manifest, `ask-agent.sh`, no privilege escalation, README headings, ShellCheck, `omarchy plugin validate`) | when the QML, `manifest.json`, `README.md`, a script or `src/` changed | yes | yes, without `qmllint` and `omarchy` |
| Workflow lint (`check-workflows`: `actionlint`, `zizmor` offline) | when `.github/workflows/` (which runs everything) or `scripts/check-workflows.sh` changed | yes; skipped and said when a linter is not installed | yes, and a missing linter fails |
| Release build | no | yes | yes, then a staged install |
| `cargo deny`, the MSRV build | no | no | yes (jobs `deny`, `msrv`; need the network) |
| The AUR packages (`makepkg`, install, start) and the Copr source RPM (built offline, install, start) | no | no | yes, in `packaging.yml`, when `packaging/`, `.copr/` or that workflow changes, and by hand; not a required check |
| The `.deb`, the `.rpm` and the Arch package built (`nfpm`) | no | yes, in `check-release`; placeholders, and said, when `nfpm` is not installed | yes |
| The packages and the archive installed in distro containers (`scripts/package-test.sh`: Debian, Ubuntu, Fedora, AlmaLinux, openSUSE, Arch) | no | no | yes, in `release.yml`: on a tag, on a pull request that touches release files, and by hand |
| The crate packages (`cargo publish --dry-run --locked`) | no | no | yes, in `release.yml` (job `crate`), on the same three; by hand only with a `CARGO_TARGET_DIR` of its own ([why](docs/RELEASING.md#publishing-the-crate-by-hand)) |
| The Nix flake (`nix build`, the tests in its sandbox) | no | no | yes, in `nix.yml`, when the flake, `Cargo.*`, `src/` or the desktop entry changes; not a required check |
| Hardware capture, the live panel | no | no | no: on a device, by hand |

- **Why two speeds.** The fast path runs in seconds, so it can run after
  every edit; the full gate adds the release build and every check the
  change does not touch. An agent running the full gate after every edit is
  the usual reason a repository feels slow (issue #63, measured in Pocket
  Instruments).
- **How the fast path chooses.** `scripts/changed.sh` asks git for the change
  against `BASE` (default `origin/main`): every file that differs from where
  the branch left it, plus files not yet added. It maps each path to an
  area; a path it does not name, a deleted or renamed file, the `Makefile`,
  Cargo's files, the pins and CI run everything. Its header lists which
  files each check reads; keep it true when a test starts reading a new one.
- **Every step is timed** (`scripts/step.sh`): quiet on success, its output
  in `target/steps/<step>.log`, printed when it fails. Both gates end with
  the steps slowest first, the wall time and a banner naming the commit. A
  skipped step is listed as skipped, never as passed.
- **Clippy's own target folder** (`target/clippy`) lets it run beside the
  test and release builds instead of waiting for their lock.

### All commands

Run from the repository root (`mise.toml` pins Rust, ShellCheck,
`actionlint`, `zizmor` and `nfpm` automatically inside this folder). `make help` lists every target.

| Command | What it does |
|---|---|
| `mise install` | Install the pinned Rust toolchain, ShellCheck, `actionlint`, `zizmor` and `nfpm` once |
| `make verify-and-fix` | The everyday loop: pins, `cargo fmt`, then only the checks the change touches, side by side and timed (`BASE=<ref>` to compare against something other than `origin/main`) |
| `make verify` | The full gate: pins, then `fmt-check`, Clippy, the plugin check, the workflow lint, `cargo test`, the release refusals and the release build, side by side and timed; fixes nothing |
| `make check` | The same as `make verify` (kept for habits and documents that name it) |
| `make help` | List the targets, one line each (also plain `make`) |
| `make test` | Check toolchain pin and versions, check plugin & QML safety, run `cargo test --locked`, then the release refusals (`make check-release`) |
| `make check-release` | Every refusal of the release workflow, planted and shown refused (`scripts/release-test.sh`; no network, no device) |
| `make lint` | Check toolchain pin and versions, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `scripts/check-plugin.sh`, `scripts/check-workflows.sh` |
| `make check-workflows` | `actionlint` and `zizmor --offline` over `.github/workflows/`; skipped and said when a linter is not installed (`mise install`), a failure in CI |
| `make screenshots` | Re-render the README screenshots from the demo fixture (needs `rsvg-convert` and the JetBrainsMono Nerd Font for the PNGs) |
| `make build` | Build stripped release binary (`target/release/scarlett-tui`) |
| `make install` | Install binary to `~/.local/bin/scarlett-tui` and write `Scarlett TUI.desktop` (the only place it is written). On Omarchy it opens a floating window of class `TUI.float` titled `io.github.kinggs.scarlett-tui`, and focuses that window by its title, so other `TUI.float` programs never take its launcher (issue #60; the `Makefile` says why the class stays shared) |
| `make install-plugin` | Run `make install`, symlink repo into `~/.config/omarchy/plugins/io.github.kinggs.scarlett-tui`, load it as `make reload` does, and enable it if it is not enabled yet (an enabled widget keeps its place on the bar) |
| `make reload` | Run `make install`, then reload the plugin's service (which restarts the daemon on the new binary), or restart the shell when the QML, manifest or plugin link changed. Run it after every pull, merge or edit to see the change in the live panel |
| `make watch` | Run `make reload` on every save to `Panel.qml`, `Service.qml`, `manifest.json`, `scripts/` or `src/` (needs `inotifywait`) |
| `make uninstall` | Disable plugin and remove symlink, binary, and desktop file |

### Seeing a change in the live panel

Run `make reload` after any change; nothing reloads by itself.

- **Why.** Omarchy reloads a plugin when a file under
  `~/.config/omarchy/plugins/` changes, but it watches with `inotifywait -r`,
  which does not traverse symbolic links. `make install-plugin` links this
  repository in, so its saves are never seen. A Rust change also needs the
  binary rebuilt and installed, and the daemon restarted, which no file
  watcher does.
- **What each change needs.** A Rust-only change: a plugin reload
  (`omarchy-shell shell reloadPlugins`) is enough, because it unloads the
  plugin services and creates `Service.qml` again, and the new service
  starts the newly installed binary. On a shell without `reloadPlugins`
  (it answers "Function not found.") the script falls back to
  `rescanPlugins` and says so. A QML or manifest change, or a link
  repointed at another checkout, needs the shell restarted
  (`omarchy-restart-shell`): a rescan or reload reuses the components the
  shell already compiled. `make reload` picks the right one
  (`scripts/reload-panel.sh`).
- Correction (7 December 2026, issue #86): this bullet first said a plugin
  rescan (`omarchy-shell shell rescanPlugins`) is enough, because it
  destroys and recreates `Service.qml` (seen on 1 December: the old
  daemon's process ended and the new one ran the new file). On Omarchy
  4.6.0 `rescanPlugins` only re-reads the plugin list
  (`pluginRegistry.rescan()` in the shell's `shell.qml`) and leaves running
  plugins alone: the daemon kept its pid after 15 s, twice.
  `reloadPlugins` unloads panels, plugin services and widgets, then
  rescans, and the daemon came back with a new pid. ⚠ Seen on one
  machine; whether Omarchy before 4.6 has `reloadPlugins` is not known.
- Correction (issue #51): this section first said `make reload` (then a
  plugin rescan only) shows every change. In the Quickshell seen (0.3.2,
  distributed by Omarchy) the shell's reload calls `Qt.clearComponentCache`
  only when it exists, and it does not, so after a rescan an edited
  `Service.qml` still ran its old code, and after `make install-plugin`
  from a worktree the old checkout's `Panel.qml` kept running and the new
  `Service.qml` failed with "File name case mismatch". Both reproduced in a
  separate `qs` instance; a shell restart loaded the new files each time.
- **Editing in a loop:** `make watch`.
- **Trying a branch that lives in another checkout or worktree:** run
  `make install-plugin` there. It repoints the plugin link, installs that
  checkout's binary and restarts the shell. Run it again in the main
  checkout to switch back. `make reload` tells you when the panel is
  loaded from a different checkout.
- ⚠ Observed on one Omarchy machine with two monitors, 1 December 2026.

## Running inside an agent sandbox

- Run `scarlett-tui --list`, `--json`, `--daemon`, `--meters` and
  `amixer -c N` inside the sandbox where it exposes `/dev/snd`; they need
  `/dev/snd` and `/proc/asound`. Where `/dev/snd` is hidden, `--list --json`
  still finds the card (`control_open: false`) and `--json` exits 3 with
  `control_error: "device_missing"`: run them outside. Which agents expose
  it: [docs/AGENT-SANDBOXES.md](docs/AGENT-SANDBOXES.md).
- Correction (1 December 2026, issue #56): this rule first said they work
  inside agent sandboxes ("⚠ Observed working in standard agent terminal
  sandboxes on one machine"). That held for Claude Code and Antigravity on
  one machine; Codex's `workspace-write` sandbox there hid `/dev/snd` while
  `/proc/asound` stayed visible.
- `scarlett-tui --report` needs the same, plus read access to the log folder
  (`~/.local/state/scarlett-tui/`). Its `alsactl store` step is a subprocess
  on the control interface; where the sandbox blocks it, the report says so
  and still prints. ⚠ Not checked inside a sandbox that restricts it.
- `pw-link`, `wpctl`, `pw-dump` and `pactl` need the session's PipeWire
  socket. Whether a sandbox exposes it varies by agent as well as by
  machine: where it does they run inside; where it hides it they fail and
  must run outside. `--json` reports `pipewire_available: false` when
  `pw-link` fails. ⚠ On one machine on 1 December 2026 they ran inside the
  standard sandbox of one agent (issue #38) and failed inside another
  agent's with "Host is down" (issue #46).
- Correction: this rule first said these commands must always leave the
  sandbox. That came from one earlier session's observation, and a later
  session on the same machine ran all four inside it. A third session, in
  a different agent, then saw them fail inside: neither observation holds
  for every agent.
- Where the sandbox hides `/dev/snd` or PipeWire and the agent cannot ask
  to leave it, `scarlett-tui --snapshot --follow` in the person's own
  terminal writes the live readings to files the agent can read
  (`scarlett-tui --snapshot-dir`; docs/JSON.md "`--snapshot`"). Verified on
  2 December 2026 inside `bwrap --tmpfs /dev/snd` and `codex sandbox` on
  one machine: the files were readable and two seconds fresh while
  `--json` exited 3.
- Make each command that leaves the sandbox one plain command, with no `&&`
  chains, inline interpreter blobs or environment prefixes, so the approval
  prompt stays readable.

## Pull request flow

1. Branch from `main`. Never commit directly to `main`. Never delete, move
   or reuse a release tag: published releases are immutable, and a fault is
   fixed in the next version ([docs/RELEASING.md](docs/RELEASING.md)). `stable` (once it
   exists) is never a pull request target ([docs/RELEASING.md](docs/RELEASING.md));
   CI fails one that is. Agents never push a tag, move `stable` or publish:
   the maintainer pushes release tags, and the release workflow does the rest.
   - **Every pull request has `main` as its base** (`gh pr create --base
     main`). Once `stable` is the default branch, GitHub and `gh` aim at it
     unless told otherwise
     ([docs/RELEASING.md](docs/RELEASING.md#what-the-default-branch-changes-on-github)).
   - **Close the issue when its pull request merges** (`gh issue close N`
     with a link to the pull request): "Closes #N" stops working once
     `stable` is the default branch (Kenny's ruling, 1 December 2026).
   - **A release has a marketplace step, and it shapes when to release.**
     The Omarchy plugin marketplace lists one checked commit. Each full
     release moves `stable`, and the listing shows "Update unverified"
     until the maintainer files the marketplace's verification form with
     the new commit's hash. While a first listing is awaiting approval,
     no full release is cut. So: group fixes into a release, run the
     marketplace's scanner on the candidate's commit before the release
     tag, and say in the pull request when a change adds an install or
     package-manager command to the README (it changes what the scanner
     reports). Agents prepare the form's values; only the maintainer
     files it
     ([docs/RELEASING.md](docs/RELEASING.md#the-omarchy-marketplace-and-each-release)).
     - Correction (Kenny's ruling, 31 December 2026): no listing is
       awaiting approval. Kenny withdrew the first submission that day,
       because the panel is moving to its own repository
       (`kinggs/omarchy-scarlett-panel`, not yet public) and will be
       submitted from there. So `v0.1.2` may be released, and until a
       plugin from this repository is listed, a release here has no
       marketplace step. The rule above is kept for what it says about a
       submission that is open.
2. Add or update unit tests in `src/model.rs`, `src/pipewire.rs`, or
   `src/daemon.rs` for any parsing, routing, or model change. A model change
   must keep every row of `FIXTURES` in `src/alsa_state.rs` passing; change a
   row only when the state file or the kernel's port table says it is wrong.
3. Run `make verify-and-fix` after every edit, and `make verify` once
   before pushing. `make verify` covers `make test`, `make lint` and
   `make build`; its banner is what the pull request template asks for.
4. If you changed what the TUI shows on a device, run the hardware-only test
   with a Scarlett attached and look at `target/device-shots/tui-*.svg`:
   `cargo test --locked -- --ignored capture_device_screens`. It is read-only
   and skipped by `make test`, because CI has no device.
5. If the TUI changed visibly, run `make screenshots` and commit `design/`.
6. Fill in `.github/PULL_REQUEST_TEMPLATE.md`, noting which hardware model (if
   any) you verified on and marking anything untested with `⚠`.
