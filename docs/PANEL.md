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
  `scarlett-tui --daemon` and nothing else, and does not install it
  ([below](#the-panel-does-not-install-the-binary)). The README's routes
  put it in `~/.local/bin`, which is on the shell's `PATH` in a default
  Omarchy install ⚠ (seen on one machine).
- **A binary as new as the panel.** The panel follows this repository's
  default branch; a release archive is whatever release you installed, and
  a binary you built is whatever you last built.

## When a piece is missing

When a piece is missing, the panel says so instead of showing controls:

| What is missing | Bar icon | The panel says |
|---|---|---|
| `scarlett-tui` not on `PATH` | Slashed glyph, faint ring, `?` | "scarlett-tui is not installed", that the panel does not download it, **Copy install steps** (or `I`) and **Open install page** (or `O`). It looks again every 3 seconds and whenever you open the panel (or `r`), so installing the binary is enough. The **Ask agent** and **TUI** buttons are hidden until then, because the agent's first step runs `scarlett-tui`. |
| The binary is too old for the panel | Dimmed glyph, `!` | "Update scarlett-tui", the protocol it needs and the one the binary speaks ([JSON.md](JSON.md#version-and-protocol)), to install the newer release the way you installed this one, **Copy install steps** and **Open install page**, and to press `r` after. No controls until it is updated. |
| A newer version of the binary goes with the panel | The usual glyph, plus a small `↑` | Everything works as usual, plus one line, "scarlett-tui 0.1.0 is installed; this panel is 0.1.1. Install the newer release the way you installed this one (Open install page, or O), then press r to start it.", and the same two buttons. Only the two version numbers on this machine are compared; nothing asks GitHub. A binary as new as the panel or newer offers nothing. |
| After **Copy install steps** | The same | "Copied: the install steps are on the clipboard. Paste them into a terminal, read them, and run them one at a time." The steps are the README's release-archive route, one a line; the panel runs none of them. |
| The daemon is starting | Slashed glyph, faint ring | "Starting", until its first answer. |
| The daemon stopped | Slashed glyph, faint ring | "Backend unavailable · restarting"; it starts again after 1, 2, 4, 8, then 16 seconds. |
| The daemon stopped six times in a row | Slashed glyph, faint ring, `!` | "Backend stopped", a line pointing to `scarlett-tui --report`, and **Start again** (or `r`). |
| No interface plugged in | Slashed glyph | "Not connected"; plug in to restore. |
| Interface found, no mixer controls | Dimmed glyph, `!` | "Mixer unavailable": check the driver ([older kernels](TROUBLESHOOTING.md#mixer-unavailable-on-an-older-kernel)), or `fcp-server` on a large Gen 4 ([Troubleshooting](TROUBLESHOOTING.md#mixer-unavailable-on-a-large-4th-gen-scarlett)). |
| A replacement bar instead of Omarchy's own | Slashed glyph, faint ring, `!` | "Needs the built-in bar": other bars give the panel no service to run the daemon in. ⚠ Not tested. |

One daemon serves the bar on every monitor. The restart timing and the
stop after six failures were seen in a running shell on one two-monitor
machine; the "too old" state is checked by `make check` only ⚠. The "newer
version" state's `↑` was seen on the bar there, with the panel's version
raised by hand; its panel line and tooltip were not looked at ⚠ (1 December
2026). The **Copy install steps** and **Open install page** buttons, the
copied text on the clipboard (`wl-copy`), and `r` starting an updated
binary were not tried in a live shell ⚠ (7 December 2026).

## The panel does not install the binary

The panel downloads nothing and installs nothing (Kenny's ruling,
7 December 2026). While the binary is missing, too old or older than the
panel, it shows the way and leaves the doing to you:

- **Open install page** (`O`) opens the README's
  [Install the binary](../README.md#install-the-binary) in the browser.
- **Copy install steps** (`I`) puts the README's release-archive route on
  the clipboard, one step a line, to paste into a terminal and read before
  running: download with `gh`, `gh attestation verify` (the check that this
  repository's release workflow built the archive), `sha256sum -c` (the
  check that the download is whole), extract, `install -Dm755` into
  `~/.local/bin`. No step pipes into a shell and none asks for a password.
- Once the binary is on `PATH`, the panel finds it within 3 seconds and
  starts it. After an update, press `r`: the panel starts the daemon again
  on the new file.

Correction (7 December 2026): until this date the panel offered
**Install TUI** and **Update TUI** (Kenny's ruling, 1 December 2026, issue
#52): a click ran `scripts/install-binary.sh`, which downloaded the release
with the panel's own version, checked its SHA-256 against the release's
`SHA256SUMS` (and its build attestation only when `gh` was installed and
logged in) and moved one file into `~/.local/bin`. After a marketplace
review on 7 December 2026, Kenny ruled that the panel downloads and
installs nothing: a checksum from the same release as the archive checks a
download's integrity, not its origin, and a package is the long-term route.
The script and its test were removed. This also settles issue #80, where
the panel offered **Install TUI** and **Update TUI** over a binary a
package manager had installed.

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

## Ask agent

**Ask agent** (or `A`) runs `scripts/ask-agent.sh` from the plugin's
folder. It starts your default agent (`omarchy default agent <name>`) in
its ask-first mode, with one fixed prompt to run
`scarlett-tui --agent-brief`. The command is this project's, not Omarchy's
agent key's, which starts most agents without asking:

| Default agent | What a press does |
|---|---|
| Codex | Starts `codex --sandbox read-only --ask-for-approval on-request` in a terminal |
| Claude Code | Starts `claude --permission-mode manual` in a terminal |
| GitHub Copilot | Starts `copilot` with no allow flag (and `COPILOT_ALLOW_ALL` cleared) in a terminal, only when `~/.copilot/settings.json` is missing or leaves `defaultPermissionMode` unset or `manual`; otherwise copies the prompt, and the notification says why |
| Antigravity | Starts `agy --settings '{"toolPermission":"strict"}'` in a terminal: for this session only, it asks before every tool action |
| Any other | Starts nothing: the button reads **Copy prompt for** and the agent's name; a press puts the prompt on the clipboard, and a notification says `Start <Agent> in <folder> and paste it (Ctrl+Shift+V).` |

Copilot's condition is there because no flag can set its permission mode
back to `manual` once its settings change it. ⚠ An organisation policy
that makes Copilot's default Assisted cannot be seen from this machine.

**Its folder.** Every agent the button starts opens in a folder of its
own, `~/Work/scarlett-tui-agent` (or `~/scarlett-tui-agent` when there is
no `~/Work`), made at the first press with mode 0700. The trust an agent
remembers for that folder covers nothing else in `~/Work`, and the files a
session leaves stay there. The tooltip names it; the clipboard
notification tells you to start the agent there. The account is the one
Omarchy has selected for Codex or Claude Code.

**What ask-first does not promise:** each agent runs the commands it
classes as read-only without asking (Claude Code ran one in Kenny's test),
and approvals you saved before ("don't ask again", an allow rule in its
settings) still apply. The brief, which tells the agent to ask before each
change and never to switch on 48V or raise a level, is the second
safeguard.

`bash scripts/ask-agent.sh --print` shows each command and the folder
exactly, and `--print <agent>` the one for that agent. How each was
checked:
[AGENT-SANDBOXES.md](AGENT-SANDBOXES.md#correction-7-december-2026-ask-agent-starts-agents-in-an-ask-first-mode).
On 7 December 2026 Kenny tested Codex and Claude Code from the panel, and
Antigravity's `strict` setting live; each asked before acting. ⚠ Copilot with its settings
check, the folder, and the **Copy prompt for** label were not seen in a
live panel.
Why it works this way and what was tested:
[ASK-AGENT.md](ASK-AGENT.md).

## Update the panel

The panel and the binary update separately:

```sh
omarchy plugin update io.github.kinggs.scarlett-tui   # the panel
```

and the binary the way you installed it: a newer release archive, `git
pull` with `make install` in your binary checkout
([Install the binary](../README.md#install-the-binary)), or your package
manager. The panel follows the default
branch, `stable`, which moves only at a release
([RELEASING.md](RELEASING.md)). So the
panel can be newer than the binary. It then shows a small `↑` on its bar
icon and the install steps whenever the binary's version is older than its
own. When it needs a newer protocol than the binary speaks, it shows
"Update scarlett-tui" (above) instead, without controls, until you update.
A running panel keeps the daemon it started on the old file: after
updating, press `r` in the panel (or run `omarchy-shell shell
reloadPlugins`, or restart the shell with `omarchy-restart-shell`) to start
the new one, and the `↑` goes. After a panel update,
restart the shell: a plugin reload keeps running the panel code the shell
has already loaded. ⚠ Seen on one machine, 1 December 2026.

Correction (7 December 2026, issue #86): the command above was
`omarchy-shell shell rescanPlugins`. On Omarchy 4.6.0 a rescan only
re-reads the plugin list and leaves the running daemon alone;
`reloadPlugins` starts it again. On an Omarchy without `reloadPlugins`
(the shell answers "Function not found."), press `r` or restart the shell.
⚠ Seen on one machine.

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
