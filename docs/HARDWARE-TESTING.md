# Hardware Testing Playbook (Agent-First)

Try `scarlett-tui` on your interface, then say what happened. A person or a
coding agent can do this for any Focusrite Scarlett, Clarett or Vocaster in a
few minutes, without changing system audio configuration.

The tests already build every supported model offline from real `alsactl
store` dumps ([tests/fixtures/alsa-state](../tests/fixtures/alsa-state/README.md)).
What they cannot know is how the program feels on a real device. That is what
a report adds.

## Safety guarantees

- `scarlett-tui` opens only the ALSA control interface
  (`snd_ctl_open("hw:N")`), never PCM streams. It cannot disrupt PipeWire or
  JACK playback.
- Never run `sudo` or `pkexec`. Never paste raw `/proc/asound` or `lsusb -v`
  serial lines into issues or pull requests.
- For **Scarlett Gen 4 `16i16` / `18i16` / `18i20`**, start `fcp-server`
  before testing so ALSA mixer controls exist.

## Step 1 — Try it

```sh
scarlett-tui --list    # is the card found, with the right generation?
scarlett-tui           # then use it
```

Go through the five tabs and use what your model has. Note anything that is
missing, wrong, confusing or broken:

1. **Overview:** do the meters move when audio plays or you speak into an
   input, and does each row name the right source? Without the TUI,
   `scarlett-tui --meters 5` samples for five seconds while you play or
   speak and prints each meter's peak; a channel you fed should read well
   above `-96` dBFS.
2. **I/O:** do `Line/Inst`, `Air`, `Pad`, `Gain`, `48V`, output volumes and
   mutes change the hardware, and does pressing a front-panel button update
   the TUI?
3. **Routing:** can you route a source to an output and hear it?
4. **Matrix:** do mix levels change what you hear?
5. **PipeWire:** are the Scarlett's links shown?

On `scarlett2` models the meters need no hardware check: the driver puts them
in routing order before userspace reads them (Geoffrey Bennett, by email,
November 2026). Writes need no per-model check: a write to a control the driver marks
writable works on every model, and one that fails is a driver bug
(Geoffrey Bennett, by email, November 2026). Report such a failure anyway, so
it can be passed on.

## Step 2 — Say what happened

Open a
[Device support](https://github.com/kinggs/scarlett-tui/issues/new?template=device-support.yml)
issue (or `gh issue create --template device-support.yml`) with the model,
kernel and firmware, and what you tried and what happened. A short report is
useful; "it worked" from a named tester moves a model to *Reported working*
in the README.

## Step 3 — For a bug, attach a report

One command gathers what the maintainer needs to reproduce the bug:

```sh
scarlett-tui --report > scarlett-report.txt   # add --card N for another card
```

It holds the version, the kernel release, the card, the `--json` snapshot,
an `alsactl store` dump (every control's name, type, range and value, which
lets the maintainer load your device's exact state) and the last 200 lines
of the event log. Agents can read it from stdout. Attach the file to the
issue; large models' reports are too long to paste.

**Review it before posting.** The large Gen 4 interfaces store a user-set
device name in a `Name` control, which may include part of the serial
number. The report blanks it (zeros) and says so at the top; `--keep-name`
keeps it. ⚠ Whether a blanked dump still loads cleanly with `alsactl
restore` is untested. The report holds no serial number, hostname, username or home path
by design, but it does include ALSA card IDs, device names and enum strings.

### If `scarlett-tui` will not start

Make the state dump by hand:

```sh
cat /proc/asound/cards                          # the Focusrite card's number
alsactl --file scarlett-state.txt store N       # N is that number
```

Then delete the `Name` control from `scarlett-state.txt` (or replace its
value with zeros) before attaching it.

## Adding a model to the offline tests

To add a model that has no state file yet:

1. Put its `alsactl store` dump in `tests/fixtures/alsa-state/` and describe
   it in that folder's README.
2. Add a row for each of its card blocks to `FIXTURES` in
   `src/alsa_state.rs`. Derive the expected counts from the dump and the
   kernel's port tables, never from the program's output.
3. Run `make verify`, then open a pull request using
   `.github/PULL_REQUEST_TEMPLATE.md`.

Only a report from someone running the model changes its README tier.

## Notes for coding agents

- Keep the tiers apart. **Built offline from a state file** means the tests
  pass on a real device's dump. **Reported working** means a named tester ran
  the program on the device. **Verified by the maintainer on hardware** means
  the maintainer did. Mark anything below the top tier with `⚠`.
- Meter order is settled for `scarlett2` models: the driver puts meters in
  routing order before userspace reads them. The FCP models (Gen 4 `16i16`,
  `18i16`, `18i20`) are not covered by that, so their meters keep neutral
  `Meter NN` labels ⚠.
- **Scarlett Gen 1** (`mixer_scarlett.c`, USB `1235:8002/8004/800c/8012/8014`)
  uses a different ALSA control schema (`Master 1L ...`,
  `Matrix 01 Input ...`) and is out of scope unless a contributor adds a
  dedicated Gen 1 mapper.
