# JSON interface

`scarlett-tui` speaks JSON in four modes. Each is plain Linux: ALSA control
interface only, no Omarchy. Any bar, script or agent can read it.
`scarlett-tui --json-doc` prints this file.

| Mode | Writes | Exit codes |
|---|---|---|
| `--list --json` | One array of cards | 0, also when none are found (`[]`) |
| `--json [--card N]` | One `state` document | 0: snapshot printed (also when the mixer is unavailable). 1: no Focusrite card found; prints a disconnected `state`. 3: a card found whose control device cannot be opened; the disconnected `state` names it and says why (`control_error`) |
| `--meters [SECS] [--card N]` | One `meters_peak` document | 0: report printed (also when the device has no `Level Meter`; `channels` is then empty). 1: no card found (disconnected `meters_peak`), or a meter read failed (`error`). 2: `SECS` negative, not finite or over 3600. 3: as for `--json` |
| `--daemon [--card N]` | JSON lines: `state`, `meters`, `clip`, `error` | 0 when stdin reaches EOF or stdout closes |

`--report [--card N] [--keep-name]` is not JSON: it prints one plain-text
bug report (the version, the kernel, the card, the `--json` snapshot, an
`alsactl store` dump and the last log lines; see the
[README](../README.md#event-log-and-bug-reports)). Its exit codes follow
`--json`: 0 when a card was read, 1 when none was found, 3 when one was
found but its control device cannot be opened. The
report still prints and says so. A missing or failing `alsactl` is noted in
the report and does not change the exit code.

**Found but cannot be opened.** A card can be in `/proc/asound` while its
control device, `/dev/snd/controlCN`, cannot be opened: a sandbox that hides
`/dev/snd` (`device_missing`), a user without access to it
(`permission_denied`), or anything else (`other`, ALSA's own error is in
the log). `--list --json` then says `control_open: false`, and `--json`,
`--meters`, `--report` and the daemon's `state` say `connected: false` with
the `card`, a `control_error` and a `control_error_message` sentence.
`connected` stays false because nothing on the card can be read or set;
a reader that knows only `connected` sees a disconnected card, as before.
Never read `connected: false` as "no interface" without checking
`control_error` or the exit code.

Every mode exits 2 with a message on stderr for an unknown argument or a
`--card` that is not a number. `--keep-name` without `--report` is such an
argument. Each document is one line of compact JSON;
pipe it through `jq` to read it.

**How to read the field lists.** Each line is `path type required|optional
description`. `a.b` is key `b` inside object `a`; `a[]` is each element of
array `a`. `optional` means the key may be absent. A type such as
`integer|null` means the key is present and may be `null`. `integer` is a
whole number, `number` may have a fraction. A test in `src/daemon.rs`
(`json_doc_matches_every_message_shape`) reads these lists and fails when the
program writes a field that is not listed, a type that is not allowed, or
never writes a required field. Change the list in the same pull request as
the code.

`numid`s identify ALSA controls for this device and boot only. Never store
them; read them from the latest `state`.

## Version and protocol

Every `state`, connected or not, carries `version` (the binary's version,
as `scarlett-tui --version` prints it) and `protocol`, an integer for this
JSON interface. The current protocol is **2**.

`protocol` goes up by one with every change a reader could notice: a field,
message or stdin command added, removed or renamed, or a field's type or
meaning changed. Fixes that leave every field's type and meaning alone do
not bump it. Every change before the first release is protocol 1. A reader
needs only one check: refuse a `protocol` lower than the lowest that has
what it uses, or a `state` without `protocol` (a binary from before it
existed). A new optional field that a reader shows when present and does
without when absent is not something it needs, so it does not raise the
reader's minimum. The bar panel does this and asks for an update instead of
showing controls. A change that removes, renames or re-types a field is
also breaking for older readers, so it also bumps the minor version while
the project is 0.x, and the changelog names it.

| Protocol | Added |
|---|---|
| 1 | Everything before the first release |
| 2 | `control_open` in `--list --json`; `card`, `control_error` and `control_error_message` in the disconnected `state` and `meters_peak`; exit code 3 (issue #56) |

## `--list --json`: the cards

Every detected Focusrite card, in the same form as the snapshot's `card`
block. The flags work in either order; `--list` alone prints text, and
`--json` alone prints the snapshot.

<!-- shape: list -->
```text
[]              object   optional  One card; the array is [] when none are found
[].index        integer  optional  ALSA card number (`--card N`)
[].alsa_id      string   optional  ALSA card ID, e.g. "USB"
[].name         string   optional  e.g. "Scarlett 4i4 USB"
[].usb_id       string   optional  "1235:PPPP"
[].generation   string   optional  e.g. "Gen 3", "Gen 4 (FCP)", "Clarett+", "Vocaster"
[].control_open  boolean  optional  Its control device opened (it is closed again at once); false: see "Found but cannot be opened"
[].control_error  string  optional  Only when control_open is false: "device_missing", "permission_denied" or "other"
[].control_error_message  string  optional  Only when control_open is false: one plain sentence naming the card and the reason
```

## `state`: the snapshot

Written by `--json`, and by `--daemon` on connect and after every change.
`firmware` and the values in `firmware_versions` are **strings**, not
numbers (`"1605"`, or `"2.0.2464.0"` on FCP devices).

<!-- shape: state -->
```text
type                         string          required  Always "state"
version                      string          required  The binary's version, e.g. "0.1.0" (see "Version and protocol")
protocol                     integer         required  The JSON interface's protocol number (see "Version and protocol")
connected                    boolean         required  true here; see the disconnected form below
mixer_available              boolean         required  false when the card is present but has no mixer controls (FCP without fcp-server)
generation                   integer         required  Bumps on every structural change; pass it to `set` to reject stale writes
card                         object          required  The card this snapshot describes
card.index                   integer         required  ALSA card number (`--card N`)
card.alsa_id                 string          required  ALSA card ID, e.g. "USB"
card.name                    string          required  e.g. "Scarlett 4i4 USB"
card.usb_id                  string          required  "1235:PPPP"
card.generation              string          required  e.g. "Gen 3", "Gen 4 (FCP)", "Clarett+", "Vocaster"
firmware                     string          optional  Main firmware version, as a string
firmware_versions            array           optional  Every firmware control, as [name, version] pairs; absent when there are none
firmware_versions[]          array           optional  One pair
firmware_versions[][]        string          optional  Control name, then version string
sync_status                  string          required  Device "Sync Status" label ("Locked", "Unlocked"), "Unknown", or "Mixer unavailable"
locked                       boolean         required  sync_status is "Locked"
active_rate                  integer|null    required  Sample rate of a running stream, from /proc/asound; null when idle
playback_running             boolean         required
capture_running              boolean         required
inputs                       array           required  Analogue inputs
inputs[]                     object          required
inputs[].index               integer         required  Input number, from 1
inputs[].label               string          required  "Input N"
inputs[].gain_numid          integer         optional  Gain control, when the model has one
inputs[].gain_db             number          optional  Current gain in dB
inputs[].toggles             array           required  INST, AIR, PAD, SAFE, AUTO, LINK, in that order, as the model has them
inputs[].toggles[]           object          optional
inputs[].toggles[].numid     integer         optional
inputs[].toggles[].label     string          optional  "INST", "AIR", "PAD", "SAFE", "AUTO" or "LINK"
inputs[].toggles[].kind      string          optional  "bool", "int" or "enum"
inputs[].toggles[].value     integer|null    optional  Raw value; null when unreadable
inputs[].toggles[].text      string          optional  "On", "Off", an enum label, a dB value, or "?"
inputs[].toggles[].active    boolean         optional
inputs[].toggles[].items     array           optional  Enum labels; empty for switches
inputs[].toggles[].items[]   string          optional
inputs[].toggles[].rw        boolean         optional  Writable
inputs[].meter               integer         optional  Index into meter_labels and meter frames of the meter that shows this input
phantom                      array           required  48 V switches and "Remember 48V"; same fields as a toggle
phantom[]                    object          optional
phantom[].numid              integer         optional
phantom[].label              string          optional  e.g. "48V (In 1–2)", "Remember 48V"
phantom[].kind               string          optional
phantom[].value              integer|null    optional
phantom[].text               string          optional
phantom[].active             boolean         optional
phantom[].items              array           optional
phantom[].items[]            string          optional
phantom[].rw                 boolean         optional
outputs                      array           required  Outputs with a volume or mute control
outputs[]                    object          required
outputs[].index              integer         required
outputs[].label              string          required  e.g. "Line 01 (Monitor L)", "Headphones"
outputs[].volume_numid       integer|null    required
outputs[].volume_rw          boolean         required
outputs[].db                 number|null     required  Volume in dB
outputs[].mute_numid         integer|null    required
outputs[].mute_rw            boolean         required
outputs[].muted              boolean         required
outputs[].mute_unknown       boolean         optional  Present (true) only when the mute switch exists but could not be read
outputs[].route_numid        integer|null    required  The analogue output's route enum
outputs[].route_rw           boolean         required
outputs[].route              string          required  Current source label; "" without a route
outputs[].route_summary      string          required  Source with a mix resolved, e.g. "Mix A ← PCM 1 + PCM 2"
outputs[].route_items        array           required  Source labels; the index is the value for `set`
outputs[].route_items[]      string          optional
outputs[].route_val          integer|null    required
routes                       array           required  Every routing enum
routes[]                     object          required
routes[].numid               integer         required
routes[].group               string          required  "Analogue Outputs", "S/PDIF Outputs", "ADAT Outputs", "Mixer Inputs", "DSP Inputs" or "PC Capture (Rec)"
routes[].label               string          required
routes[].current             string          required  Current source label
routes[].summary             string          required  Source with a mix resolved
routes[].items               array           required
routes[].items[]             string          required
routes[].val                 integer|null    required
routes[].rw                  boolean         required
has_matrix                   boolean         required  The device has a Mix A..Z matrix
matrix_size                  string          required  "mixes×inputs", e.g. "6×8"; "" without a matrix
matrix                       object          required  The Matrix tab (tab 4) as data; see "The matrix" below
matrix.mixes                 array           required  Mix letters in column order; [] without a matrix
matrix.mixes[]               string          optional  "A", "B", …
matrix.inputs                array           required  One row per mixer input; [] without a matrix
matrix.inputs[]              object          optional
matrix.inputs[].index        integer         optional  Mixer input number: "In 02" on the Matrix tab, routes[].label "Mix In 02"
matrix.inputs[].source       string          optional  The input's current source, e.g. "Analogue 2"; "Off" when unrouted
matrix.inputs[].cells        array           optional  One per mix, in matrix.mixes order
matrix.inputs[].cells[]      object|null     optional  null when the model has no control for this cell
matrix.inputs[].cells[].numid  integer       optional  The cell's level control, for `set`
matrix.inputs[].cells[].value  integer|null  optional  Raw level, the value `set` takes; record it before a change to put it back. null when unreadable
matrix.inputs[].cells[].db   number|null     optional  Level in dB, to 0.01 dB; null when unreadable
matrix.inputs[].cells[].muted  boolean       optional  At the minimum (−∞, `·` on the Matrix tab)
matrix.inputs[].cells[].rw   boolean         optional  Writable
pw_scarlett_links            integer         required  PipeWire links to this card; 0 also when pipewire_available is false
pipewire_available           boolean         required  pw-link answered. false when it is missing, failed or timed out (often a sandbox without the PipeWire socket), and in `--daemon` until its first answer
meter_labels                 array           required  One per meter, in meter frame order
meter_labels[]               object          required
meter_labels[].index         integer         required
meter_labels[].label         string          required  Route label, or "Meter NN" where the meter order is unknown (FCP)
meter_labels[].source        string          required  Source feeding it; "" for "Meter NN"
meter_labels[].group         string          required  A routes[].group title, or "Meters" for "Meter NN"
```

### The matrix

`matrix.inputs[i].cells[j]` is mixer input `matrix.inputs[i].index` in mix
`matrix.mixes[j]`. A mix is heard where an output takes it as its source:
an `outputs[].route` (or a `routes[].current`) of `"Mix A"`. To silence an
input in monitoring, mute its cell in every such mix; its `source` stays, so
the row keeps its name. On the largest interface (Scarlett 18i20 4th Gen,
12×53) the matrix adds about 42 KB to a 105 KB snapshot, measured on its
`alsactl store` fixture.

### Disconnected

Written by `--json` (exit 1, or 3 with `control_error`) and by `--daemon`
while no card can be read (every 2 s while it scans).

<!-- shape: state-disconnected -->
```text
type                 string   required  "state"
version              string   required  As in the connected form
protocol             integer  required  As in the connected form
connected            boolean  required  false
mixer_available      boolean  required  false
generation           integer  required
sync_status          string   required  "Disconnected"
locked               boolean  required  false
inputs               array    required  []
phantom              array    required  []
outputs              array    required  []
routes               array    required  []
has_matrix           boolean  required  false
matrix_size          string   required  ""
matrix               object   required  {"mixes": [], "inputs": []}
matrix.mixes         array    required  []
matrix.inputs        array    required  []
pw_scarlett_links    integer  required  0
pipewire_available   boolean  required  false
meter_labels         array    required  []
card                 object   optional  Only with control_error: the card found, as in the connected form
card.index           integer  optional
card.alsa_id         string   optional
card.name            string   optional
card.usb_id          string   optional
card.generation      string   optional
control_error        string   optional  The card is found but its control device cannot be opened: "device_missing", "permission_denied" or "other"; absent when no card is found
control_error_message  string  optional  With control_error: one plain sentence, e.g. "Scarlett 4i4 USB found, but its controls cannot be opened: /dev/snd/controlC3 is not available here (a sandbox may hide /dev/snd)."
```

## `meters_peak`: `--meters [SECS]`

`--meters` reads the `Level Meter` control once. `--meters SECS` reads it at
20 Hz for `SECS` seconds (integer or decimal, 0 to 3600) and reports each
channel's peak. `clipped` uses the same latch as the TUI and the daemon:
outputs at full scale, every other meter from −1 dBFS
([DESIGN.md](DESIGN.md#meter-zones)).

<!-- shape: meters_peak -->
```text
type                  string        required  Always "meters_peak"
connected             boolean       required  false when no card could be read (exit 1, or 3 with control_error)
mixer_available       boolean       required
card                  object        optional  Same fields as the state card; absent when no card is found
card.index            integer       optional
card.alsa_id          string        optional
card.name             string        optional
card.usb_id           string        optional
card.generation       string        optional
control_error         string        optional  As in the disconnected state
control_error_message  string       optional  As in the disconnected state
seconds               number        required  Time from the first frame to the last, to 0.01 s; 0 for one read
samples               integer       required  Frames read; 0 when there is no card or no meter
meter_max             integer|null  required  Full scale of the meter (4095 or 65535); null without a meter
clip_any              boolean       required
channels              array         required  One per meter, in meter frame order; [] without a meter
channels[]            object        optional
channels[].index      integer       optional
channels[].label      string        optional  As meter_labels[].label
channels[].group      string        optional  As meter_labels[].group
channels[].source     string        optional  Absent when the snapshot names no source
channels[].peak_raw   integer       optional  Highest raw value seen
channels[].peak_dbfs  number        optional  peak_raw in dBFS, to 0.01 dB; -96 is silence
channels[].clipped    boolean       optional  Clip latch over the run
```

## `--daemon`

The daemon writes one JSON document per line on stdout and reads one command
per line on stdin.

### Commands on stdin

| Command | Effect |
|---|---|
| `meters on` | Stream `meters` frames at 20 Hz (the panel sends this while open) |
| `meters off` | Stop the stream; clips are then watched at 5 Hz and reported as `clip` |
| `refresh` | Re-read every control and write a `state` |
| `clip clear` | Clear every clip latch and write a `clip` |
| `set NUMID VALUE [GENERATION]` | Write raw `VALUE` to control `NUMID`, then write a `state`. With `GENERATION`, a write after a structural change is refused with an `error` and a fresh `state`. An unknown `NUMID` or a failed write also gives an `error` and a `state` |

Unknown lines are ignored. A line over 8192 bytes is dropped.

### When it writes

- `state`: on connect, on any ALSA control change, after `refresh` and
  `set`, and when the PipeWire link count, `pipewire_available` or the
  stream rate changes. The
  disconnected form while no card can be read.
- `meters`: every 50 ms while `meters on`.
- `clip`: when a channel newly latches while `meters off`, and after
  `clip clear`.
- `error`: when a command fails.

### `meters`

<!-- shape: meters -->
```text
type        string   required  Always "meters"
raw         array    required  Raw meter values, in meter_labels order
raw[]       integer  required
dbfs        array    required  The same values in dBFS (-96 to 0)
dbfs[]      number   required
clip        array    required  Clip latch per channel, held until `clip clear`
clip[]      boolean  required
clip_any    boolean  required
```

### `clip`

<!-- shape: clip -->
```text
type        string   required  Always "clip"
clip        array    required  As in `meters`
clip[]      boolean  required
clip_any    boolean  required
```

### `error`

<!-- shape: error -->
```text
type        string   required  Always "error"
message     string   required  Human-readable reason
```
