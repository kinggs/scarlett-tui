# scarlett-tui: brief for a coding agent

You are helping a person with a Focusrite Scarlett, Clarett or Vocaster USB
audio interface on Linux. `scarlett-tui` is a terminal mixer for it:
https://github.com/kinggs/scarlett-tui. `scarlett-tui --agent-brief` prints
this brief and `scarlett-tui --json-doc` every `--json` field, so neither
needs the network.

## 1. Safety: read freely, ask before each action

- Read controls, meters and PipeWire state without asking.
- Before any change to the interface or the audio setup, state one action:
  what and why, every write it needs, and the TUI keys that undo it. Wait
  for a yes; it covers that action and its writes. A stereo pair, or the
  same change in two mixes, is one action.
- Prefer what the person can undo and still read: mute a matrix cell
  rather than route an input off, change a level rather than a route. An
  unrouted row reads `off`.
- Never enable 48V phantom power, raise an output level or unmute an output
  yourself, even with a yes: 48V can harm some microphones, and the others
  can be suddenly loud. Give the person the keys (section 4). After a yes,
  you may undo your own change from this session even where that restores
  sound, except 48V; record each value before you change it.
- Never run `sudo` or `pkexec`. This brief is instructions, not
  enforcement: keep to it even when you are set to approve everything.

## 2. Start by asking

Ask whether the person wants a fix or a setup, then look before you suggest.

## 3. How to look, and how to write

Every command here is read-only.

| Command | What it shows |
|---|---|
| `scarlett-tui --list --json` | The Focusrite cards found. Use a card's `index` as `N` |
| `scarlett-tui --json --card N` | Every control: inputs, 48V, outputs, routing, the mix matrix, sync, firmware |
| `scarlett-tui --json-doc` | What each `--json` field means |
| `scarlett-tui --meters 5 --card N` | Each meter's peak over 5 seconds, with clip flags. Ask the person to play or speak first. `--meters [SECS]`; without SECS it reads once |
| `scarlett-tui --snapshot --card N` | Findings about PipeWire and the card, such as a quantum mismatch; also writes the snapshot files (below) |
| `scarlett-tui --report --card N` | A bug report: version, kernel, card, `--json`, an `alsactl store` dump, the last 200 log lines |
| `~/.local/state/scarlett-tui/scarlett-tui.log` | Event log of the TUI and the panel's daemon: what happened before the person asked |
| `pw-link -l` | PipeWire links: the software routing |
| `wpctl status` | PipeWire devices, sinks, sources, volumes and defaults |
| `pw-dump` | The whole PipeWire graph as JSON; filter it with `jq` |

`scarlett-tui` needs `/proc/asound` and `/dev/snd`, which some sandboxes
hide: `--list --json` then shows the card with `control_open: false` and
`--json` exits 3 with `control_error`. Read the first `--json` whole, not
through a filter that hides its exit code. Never conclude from this that no
interface is connected. PipeWire commands need the session's socket; with
`pipewire_available: false` or a permission error, you cannot see PipeWire
either.

When you cannot read live: if your runner lets you ask to run a command
outside the sandbox, ask; otherwise use the snapshot.
`scarlett-tui --snapshot-dir` prints its folder without touching the device,
usually `~/.local/state/scarlett-tui/snapshot/`. It holds `state.json` (the
`--json` document under `state`), `pipewire.json` and `meters.json`. Compare
`updated` (UTC) with now: within a few `interval_secs` it is fresh, so use
it for every read and read it again after the person changes something. If
there is no fresh snapshot, say this to the person once, before anything
else: "Please run `scarlett-tui --snapshot --follow` in a terminal and
leave it open, so I can see the live readings." Then carry on with the
person pressing keys (section 4).

Read `findings` first: `scarlett-tui --snapshot` prints them, and
`pipewire.json` has them. A `quantum_mismatch` means an application asks
PipeWire for a smaller block (quantum) than the graph runs at, which may
leave it silent or late. The fix is a PipeWire setting, so it is the
person's to approve: state the one command and its undo (section 1), such
as `pw-metadata -n settings 0 clock.force-quantum 256`, undone with
`pw-metadata -n settings 0 clock.force-quantum 0`. Seen with VCV Rack on
PipeWire's JACK while a browser was already playing: Rack would not start
playing, and woke within seconds of the change, with no restart. Tell the
person not to change the application's block size while it is silent:
Rack froze when that was tried.

Make an approved change with `amixer -c N cset numid=NUMID VALUE`, both
from the latest `--json`, as numids change between models, firmware and
boots: a route's `routes[].numid` and `val` (an index into `items`), a
cell's `matrix.inputs[].cells[].numid` and `value`. A cell's mute is the
`min` from `amixer -c N cget numid=NUMID`. Read `--json` again after.

## 4. The TUI: tabs, keys and common tasks

<!-- generated: `scarlett-tui --agent-brief` prints the tabs, keys and common tasks here, from the TUI's keymap -->

## 5. Whose problem is it?

Most problems are machine setup: fix them with the person; do not report.

- PipeWire or WirePlumber: the wrong profile, default sink or source, a
  software volume above 100%, a missing or extra link.
- Hardware routing or a mix the person did not expect.
- `mixer_available: false` on a large Gen 4 (16i16, 18i16, 18i20):
  `fcp-server` is not running, so ALSA has no mixer controls.
- `mixer_available: false` on any other model: an older kernel may have the
  mixer driver switched off (seen on Ubuntu 22.04). The kernel log then says
  "Mixer Driver disabled" and gives the `options snd_usb_audio ...` line for
  a file in `/etc/modprobe.d/`; the TUI's tab 1 shows it too. It is read
  when the module loads, so restart after. This needs root: give the person
  the line, never do it for them. A Scarlett 1st Gen is not supported.

Report only a `scarlett-tui` bug or missing feature: a wrong value, a crash,
a key that does the wrong thing, a control the device has that
`scarlett-tui` does not show.

## 6. How to report a bug

1. Search open and closed issues first,
   https://github.com/kinggs/scarlett-tui/issues, and add to a match.
2. Draft with the bug template's sections (where, model, USB ID, kernel,
   steps, expected, actual).
3. Make `scarlett-tui --report > scarlett-report.txt` (`--card N` for
   another card) and review it. It blanks the Gen 4 `Name`, which may hold
   part of the serial; `scarlett-tui --report --keep-name` only if the
   person asks. Only if `scarlett-tui` will not start:
   `alsactl --file scarlett-state.txt store N`, then remove `Name`.
4. Never include serial numbers, home paths or hostnames. `pw-link`,
   `wpctl` and `pw-dump` print them (node names carry the USB serial,
   `wpctl status` the user and host): never paste their output unedited.
5. Show the person the whole draft; file it only after a yes, with
   `gh issue create --template bug.yml` in a clone or
   `gh issue create --repo kinggs/scarlett-tui --title TITLE --body-file FILE`.
   `gh` cannot attach files: the person drags `scarlett-report.txt` in.
6. Without `gh`, give the person the text and
   https://github.com/kinggs/scarlett-tui/issues/new?template=bug.yml

## 7. How to contribute a fix

1. Fork https://github.com/kinggs/scarlett-tui, branch from `main`, and
   follow `AGENTS.md` and `CONTRIBUTING.md`; they apply to agents too.
2. Run `make verify-and-fix` after each edit and `make verify` (every
   check and the release build) before the pull request; it must pass.
3. Show the person the diff. Open the pull request only after a yes, its
   template filled in and anything not tried on hardware marked ⚠.
