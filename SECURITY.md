# Security Policy

## Reporting a vulnerability

Report security issues privately using GitHub's **Security** tab →
**Report a vulnerability**. Do not open a public issue.

Include what you ran, what happened, your kernel / Omarchy / ALSA versions, and
minimal reproduction steps (scrub any personal paths or serial numbers).

## Supported versions

- **The latest release is supported.** It is what the `stable` branch
  points at, and what users of the bar panel follow.
- **`main` is development.** Fixes land there first.
- **A fix ships in the next version.** Published releases are immutable, so
  an old release is never patched; update to the newest
  ([docs/RELEASING.md](docs/RELEASING.md#a-published-release-is-final)).

## Trust boundary

**What it trusts.**

- The person's own login session. The binary and the panel run as that
  user, with that user's access to the card's control device. Nothing needs
  root: neither runs `sudo`, `pkexec`, `doas`, `run0` or `su`
  (`make check-plugin` checks `src/` and `scripts/`).
- The kernel's ALSA driver and the interface, reached through `libasound`'s
  control interface only, never a PCM stream.
- The programs found on `PATH`: `pw-link`, `pw-dump`, `pw-top`,
  `pw-metadata`, `alsactl`, and for the panel `scarlett-tui` itself.
- Whatever writes to the daemon's stdin. In the panel that is `Service.qml`,
  which started it.

**What it defends against.**

- Text from the device or PipeWire is data. Control names and PipeWire
  names never reach a command line or a shell: every subprocess gets fixed
  arguments (`pw-link -d` gets the link's number only) and runs under a
  timeout. The panel shows all text as plain text (`Text.PlainText`); the
  TUI draws through Ratatui, which drops control characters.
- The daemon takes five fixed commands, ignores anything else and drops a
  line over 8192 bytes. A `set` writes one value to a single-value
  switch, number or choice the card lists as writable, after checking its
  live name and type, clamped to its live range.
- Nothing is downloaded or installed. The panel shows install steps and can
  copy them; it runs none of them.
- Private data stays out of what it writes. The event log and `--report`
  hold no serial number, home path, username or hostname by design, and
  `--report` blanks the Gen 4 `Name`; snapshot files scrub all four. Log
  and snapshot files are 0600.
- **Ask agent** passes one fixed prompt, nothing read from the device, and
  starts a listed agent in its ask-first mode, in a folder of its own.

**What risk remains.**

- Any process running as the same user can do what this program does,
  including writing controls through ALSA directly. The TUI and the panel
  want a second press before switching 48V on; the daemon's `set` does not.
- An agent started by **Ask agent** acts under its own permission system:
  it runs what it classes as read-only without asking, and approvals saved
  earlier still apply.
- `a` or `A` in the TUI sends the fixed prompt to the terminal's
  clipboard (OSC 52); the terminal decides whether to honour it.
- The panel runs inside the desktop shell's process, unsandboxed.

## What counts as a security issue here

- Memory safety bugs (out-of-bounds access, use-after-free, invalid FFI pointer
  handling) in the `libasound` bindings (`src/alsa_ctl.rs`).
- Command injection or unexpected process execution from crafted ALSA control
  names, PipeWire port names, or JSON daemon messages.
- Rich-text / markup injection or untrusted resource loading in `Panel.qml`
  (which runs inside Omarchy's unsandboxed Quickshell process).
- Anything that breaks a promise in [Trust boundary](#trust-boundary): a
  daemon command doing more than docs/JSON.md says, a download or install,
  a privilege escalation, or private data in the log, a snapshot or a report.

Broken routing, missing controls for a specific Scarlett model, or layout bugs
are normal bugs — please use the bug report template for those.

## What to expect

- One person maintains this project in spare time; replies may be slow.
- There is no bug bounty.
- Fixes are credited to the reporter if desired.
