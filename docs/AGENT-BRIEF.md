# scarlett-tui: brief for a coding agent

You are helping a person with a Focusrite Scarlett, Clarett or Vocaster USB
audio interface on Linux. `scarlett-tui` is a terminal mixer for it:
https://github.com/kinggs/scarlett-tui. `scarlett-tui --agent-brief` prints
this brief.

## 1. Safety: read freely, ask before each write

- Read controls, meters and PipeWire state without asking.
- Before any change to the interface or the audio setup, say what you will
  change and why, then wait for a yes. One yes covers one change.
- Never enable 48V phantom power, raise an output level or unmute an output
  yourself, even with a yes. 48V can harm some microphones, and the other two
  can be suddenly loud. Tell the person which key to press instead (below).
- Never run `sudo` or `pkexec`.
- This brief is instructions, not enforcement. Your own permission prompts
  are the first brake and this rule is the second. The person may have set
  you to approve everything, so keep to it yourself.

## 2. Start by asking

Ask what the person wants: to fix a problem, or to set something up. Then
look before you suggest anything.

## 3. How to look

Every command here is read-only.

| Command | What it shows |
|---|---|
| `scarlett-tui --list --json` | The Focusrite cards found. Use a card's `index` as `N` |
| `scarlett-tui --json --card N` | Every control: inputs, 48V, outputs, routing, sync, firmware |
| `scarlett-tui --meters 5 --card N` | Each meter's peak over 5 seconds, with clip flags. Ask the person to play or speak first. `--meters [SECS]`; without SECS it reads once |
| `scarlett-tui --report --card N` | One text document: version, kernel, card, `--json`, an `alsactl store` dump and the last 200 lines of the event log |
| `~/.local/state/scarlett-tui/scarlett-tui.log` | The event log of the TUI and the bar panel's daemon: connects, disconnects, failed writes, rebuilds, clip latches. Read it to see what happened before the person asked |
| `pw-link -l` | PipeWire links: the software routing |
| `wpctl status` | PipeWire devices, sinks, sources, volumes and defaults |
| `pw-dump` | The whole PipeWire graph as JSON; filter it with `jq` |

The fields are described in
https://github.com/kinggs/scarlett-tui/blob/main/docs/JSON.md. The
`scarlett-tui` commands need only `/dev/snd` and `/proc/asound` (`--report`
also reads the log folder and runs `alsactl`); the
PipeWire ones need the session's PipeWire socket, so they may have to run
outside a sandbox.

Keys to give the person, in `scarlett-tui` with no arguments:

- 48V: tab `2`, the 48V row, then `Space` and `Space` again within 3 s.
- Output level: tab `2`, the output's row, then `+` (1 dB) or `}` (6 dB).
- Unmute: tab `2`, the output's row, then `m`.
- `?` lists every key.

A change the person approved can be made with
`amixer -c N cset numid=NUMID VALUE`. Take `NUMID` from the latest `--json`:
numids change between models, firmware and boots. Read `--json` again
afterwards to confirm.

## 4. Whose problem is it?

Most problems are in the machine's setup, not in `scarlett-tui`. Fix those
with the person and do not report them:

- PipeWire or WirePlumber: the wrong profile, default sink or source, a
  software volume above 100%, a missing or extra link.
- Hardware routing or a mix set to something the person did not expect.
- `mixer_available: false` on a large Gen 4 interface (16i16, 18i16, 18i20):
  `fcp-server` is not running, so ALSA has no mixer controls.

Only a bug in `scarlett-tui` or a missing feature goes to the repository: a
wrong value, a crash, a key that does the wrong thing, a control the device
has that `scarlett-tui` does not show.

## 5. How to report a bug

1. Search the existing issues first, open and closed:
   https://github.com/kinggs/scarlett-tui/issues. Add to a match instead of
   filing a new one.
2. Draft the issue with the sections of the bug template: where, model, USB
   ID and kernel, steps, expected and actual.
3. Make a report: `scarlett-tui --report > scarlett-report.txt` (add
   `--card N` for another card). The device name of large Gen 4 interfaces
   (a `Name` control that may hold part of the serial number) is already
   blanked; the top of the file says so. Only if the person asks to share
   it, use `scarlett-tui --report --keep-name`. Review the file before it is
   shared. Only if `scarlett-tui` itself will not start, make the state dump
   by hand with `alsactl --file scarlett-state.txt store N` and remove the
   `Name` control from it.
4. Never include serial numbers, home directory paths or hostnames, in the
   text or the attachment.
5. Show the person the whole draft. File it only after a yes, with
   `gh issue create --template bug.yml` in a clone, or
   `gh issue create --repo kinggs/scarlett-tui --title TITLE --body-file FILE`
   from anywhere. `gh` cannot attach files: ask the person to drag
   `scarlett-report.txt` into the issue page.
6. Without `gh`, give the person the text and this link:
   https://github.com/kinggs/scarlett-tui/issues/new?template=bug.yml

## 6. How to contribute a fix

1. Fork https://github.com/kinggs/scarlett-tui and branch from `main`.
2. Read `AGENTS.md` and `CONTRIBUTING.md` and follow them. They apply to
   agents too.
3. Run `make check` and `make build`. Both must pass.
4. Show the person the diff. Open the pull request only after a yes, with its
   template filled in and anything not tried on hardware marked ⚠.
