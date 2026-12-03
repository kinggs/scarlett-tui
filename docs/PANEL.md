# The bar panel (Omarchy only)

This guide is for people who use the bar panel on an
[Omarchy](https://omarchy.org) desktop. The panel needs the Omarchy shell;
the terminal UI and the JSON interface do not, and run on any Linux. The
README has the short version: how to
[add the panel](../README.md#add-the-panel), its
[keys](../README.md#panel-keys) and what is
[deliberately absent from it](../README.md#deliberately-absent-from-the-panel).
This page has the rest.

## Requirements for the panel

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

## When a piece is missing

When a piece is missing, the panel says so instead of showing controls:

| What is missing | Bar icon | The panel says |
|---|---|---|
| `scarlett-tui` not on `PATH` | Slashed glyph, faint ring, `?` | "scarlett-tui is not installed", an **Install TUI** button where **TUI** usually is (or `I`), and **Open install page** for doing it by hand. It looks again every 3 seconds and whenever you open the panel, so installing the binary either way is enough. The **Ask agent** and **TUI** buttons are hidden until then, because the agent's first step runs `scarlett-tui`. |
| The binary is too old for the panel | Dimmed glyph, `!` | "Update scarlett-tui", the protocol it needs and the one the binary speaks ([JSON.md](JSON.md#version-and-protocol)), and **Update TUI** (or `I`) beside **Open install page**. No controls until it is updated. |
| A newer version of the binary goes with the panel | The usual glyph, plus a small `↑` | Everything works as usual, plus one line, "scarlett-tui 0.1.0 is installed; this panel is 0.1.1. Click Update TUI (or press I) to get the fixes.", and **Update TUI**. Only the two version numbers on this machine are compared; nothing asks GitHub until you click. A binary as new as the panel or newer offers nothing. |
| Installing | The same | **Installing…** (greyed) and the step it is on: "Downloading…", "Checking the SHA-256…", "Checking that it starts…", then "Installed…". If it stops, "Could not install:" and the reason in one sentence. |
| The daemon is starting | Slashed glyph, faint ring | "Starting", until its first answer. |
| The daemon stopped | Slashed glyph, faint ring | "Backend unavailable · restarting"; it starts again after 1, 2, 4, 8, then 16 seconds. |
| The daemon stopped six times in a row | Slashed glyph, faint ring, `!` | "Backend stopped", a line pointing to `scarlett-tui --report`, and **Start again** (or `r`). |
| No interface plugged in | Slashed glyph | "Not connected"; plug in to restore. |
| Interface found, no mixer controls | Dimmed glyph, `!` | "Mixer unavailable": check the driver, or `fcp-server` on a large Gen 4 ([Troubleshooting](TROUBLESHOOTING.md#mixer-unavailable-on-a-large-4th-gen-scarlett)). |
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

## Install the binary from the panel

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
protects against a bad change merged into the source and released. The
threat table, and what the release must keep for the button to work, are in
[RELEASING.md](RELEASING.md#what-the-one-click-install-checks).

The same script runs by hand from the plugin folder or a checkout:
`bash scripts/install-binary.sh --print` says what it would fetch;
`--help` lists `--version`, `--tag` (for a release candidate),
`--bin-dir` and `--force`, and its exit codes.

A checkout added with `omarchy plugin add` lives in
`~/.config/omarchy/plugins/io.github.kinggs.scarlett-tui`. Build the binary
in a separate clone, as in the README's
[Install the binary](../README.md#install-the-binary), not in that folder:
the shell watches the plugins folder recursively for changes
(`inotifywait -r` in its `PluginRegistry.qml`), and a Cargo build there
writes `target/` into it, which may make the panel reload over and over.
⚠ Read from the shell's code, not tested. The linked install under
[Developing the panel](../CONTRIBUTING.md#developing-the-panel) is not
affected, because the watcher does not follow the link.

## Update the panel

The panel and the binary update separately:

```sh
omarchy plugin update io.github.kinggs.scarlett-tui   # the panel
```

and **Update TUI** in the panel when it asks, or `git pull` with
`make install` in your binary checkout
([Install the binary](../README.md#install-the-binary)). The panel follows the default
branch, `stable`, which moves only at a release
([RELEASING.md](RELEASING.md)). So the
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

## Bind a key to the panel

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
