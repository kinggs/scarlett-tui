# JSON interface

`scarlett-tui` speaks JSON in five modes. Each is plain Linux: ALSA control
interface only, no Omarchy. Any bar, script or agent can read it.
`scarlett-tui --json-doc` prints this file.

| Mode | Writes | Exit codes |
|---|---|---|
| `--list --json` | One array of cards | 0, also when none are found (`[]`) |
| `--json [--card N]` | One `state` document | 0: snapshot printed (also when the mixer is unavailable). 1: no Focusrite card found; prints a disconnected `state`. 3: a card found whose control device cannot be opened; the disconnected `state` names it and says why (`control_error`) |
| `--meters [SECS] [--card N]` | One `meters_peak` document | 0: report printed (also when the device has no `Level Meter`; `channels` is then empty). 1: no card found (disconnected `meters_peak`), or a meter read failed (`error`). 2: `SECS` negative, not finite or over 3600. 3: as for `--json` |
| `--daemon [--card N]` | JSON lines: `state`, `meters`, `clip`, `error` | 0 when stdin reaches EOF or stdout closes |
| `--snapshot [--follow] [--card N]` | Three files in the snapshot folder ([`--snapshot`](#--snapshot-files-for-an-agent-in-a-sandbox)); stdout is text: the folder, then the findings | 0: written, also when no card is found (the files say so). 1: the folder could not be made or written. `--follow`: 0 when stopped by a signal or the end of a piped stdin |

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
JSON interface. The current protocol is **3**.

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
| 3 | `--snapshot [--follow]` and `--snapshot-dir`: the `snapshot_state`, `snapshot_meters` and `snapshot_pipewire` files, with `findings` |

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
mixer_available              boolean         required  false when the card is present but has no mixer controls (FCP without fcp-server, or a kernel with the Scarlett mixer driver switched off)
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

## `--snapshot`: files for an agent in a sandbox

Some coding agents run in a sandbox that hides `/dev/snd` and blocks the
PipeWire socket, but can read files under the home folder.
`scarlett-tui --snapshot --follow`, run outside the sandbox (in the person's
own terminal), reads the card and PipeWire every 2 seconds and writes what
it read to the snapshot folder; the agent reads the files.
`scarlett-tui --snapshot-dir` prints the folder without touching it or the
device: `snapshot/` in the event log's folder, so
`~/.local/state/scarlett-tui/snapshot/` (or
`$XDG_STATE_HOME/scarlett-tui/snapshot/`).

- `--snapshot` writes the files once and prints the folder, then the
  findings as text: `findings: N` and one `- kind: sentence` line each, or
  `findings: none`. An agent that can read the device gets the findings in
  one command.
- `--snapshot --follow` rewrites them every 2 seconds until SIGINT, SIGTERM
  or SIGHUP, or, when its stdin is a pipe, until the pipe closes. It prints
  the folder on stdout and one line for the person on stderr. The last files
  stay when it stops.
- **Fresh or stale.** Every file has `updated` (UTC, when it was written)
  and `interval_secs` (2 when following, `null` for one shot). A file whose
  `updated` is more than a few `interval_secs` old is stale: no follower is
  running.
- Each file is written to a temporary name and renamed, so a reader never
  sees half a file. The folder is mode 0700, the files 0600.
- Read-only: the control interface only, no control writes, and nothing
  that changes PipeWire. A PipeWire tool that is missing, fails or times
  out gives `"available": false` and its `error` for that part, never a
  failed run.
- **Privacy.** PipeWire node names carry the interface's USB serial number.
  Every string in every file is scrubbed: the card's serial as sysfs gives
  it, and any serial in a `usb-<vendor>_<model>_<serial>-NN` name by
  pattern (both become `XXXX`), the home folder (`~`), the username
  (`<user>`) and the hostname (`<host>`). The Gen 4 `Name` control is never
  read. Application names such as `VCV Rack` stay: they are what the agent
  needs.

### `state.json`

<!-- shape: snapshot_state -->
```text
type           string        required  Always "snapshot_state"
version        string        required  As in `state`
protocol       integer       required  As in `state`
updated        string        required  When the file was written, UTC, e.g. "2026-12-02T10:00:00.000Z"
interval_secs  integer|null  required  Seconds between rewrites while following; null for one shot
exit_code      integer       required  What `--json` would have exited with: 0, 1 or 3
state          object        required  The `--json` document, exactly: a connected `state` or a disconnected one
```

### `meters.json`

<!-- shape: snapshot_meters -->
```text
type           string        required  Always "snapshot_meters"
version        string        required
protocol       integer       required
updated        string        required  As in state.json
interval_secs  integer|null  required  As in state.json
exit_code      integer       required  What `--meters 1` would have exited with
meters         object        required  The `--meters 1` document: a `meters_peak` over about one second, or an `error`
```

### `pipewire.json`

Read `findings` first. Each finding states what was measured, in numbers
and in one sentence; the sentence says "may" for a cause.

| `kind` | When |
|---|---|
| `quantum_mismatch` | A running client in the graph the card is in asks for a smaller quantum (`pw-top`'s QUANT) than the driver runs at. The application may then wait on larger blocks than it expects and stay silent or unable to start playing; if it was also busy for under 2 µs a cycle ⚠, the sentence says so. A client that asks for more than the graph runs at is normal and is not reported. Changing the quantum is a PipeWire setting, so it is the person's to approve |
| `driver_errors` | The driver of that graph shows errors in `pw-top`'s ERR column, which may be xruns. The count is since the node started, so read it twice: only a rising count is happening now |

`nodes.rows` is the last sample of `pw-top -b -n 2`; `clock` is
`pw-metadata -n settings`; `links` is `pw-link -l -I`, filtered to the
card; `card_state` is from `pw-dump`. ⚠ The `pw-top` parser reads the
column layout of PipeWire 1.6.9; a line it cannot read is skipped.

<!-- shape: snapshot_pipewire -->
```text
type                       string        required  Always "snapshot_pipewire"
version                    string        required
protocol                   integer       required
updated                    string        required  As in state.json
interval_secs              integer|null  required  As in state.json
card                       object        optional  The card read, as in `state`; absent when none is found
card.index                 integer       optional
card.alsa_id               string        optional
card.name                  string        optional
card.usb_id                string        optional
card.generation            string        optional
findings                   array         required  [] when there is nothing to say, or pw-top did not answer
findings[]                 object        optional
findings[].kind            string        optional  "quantum_mismatch" or "driver_errors"
findings[].sentence        string        optional  What was measured, in plain words
findings[].driver_id       integer       optional  The graph driver's node id
findings[].driver_name     string        optional
findings[].driver_quantum  integer       optional  The quantum the graph runs at, in frames
findings[].node_id         integer       optional  The client the finding is about; absent for driver_errors
findings[].node_name       string        optional
findings[].node_quantum    integer       optional  The quantum the client asks for; 0 when it asks for none
findings[].node_busy_us    number        optional  The client's busy time per cycle, in µs
findings[].other_nodes     string[]      optional  quantum_mismatch only: other clients asking for the same quantum, as "name (node N)", such as the application's MIDI ports; absent when there are none
findings[].errors          integer       optional  driver_errors only: the ERR count
clock                      object        required  pw-metadata -n settings
clock.available            boolean       required
clock.error                string        optional  Why it is not available
clock.rate                 integer|null  optional
clock.quantum              integer|null  optional  The default quantum, not necessarily the one running (see nodes)
clock.min_quantum          integer|null  optional
clock.max_quantum          integer|null  optional
clock.force_quantum        integer|null  optional  0 when not forced
clock.force_rate           integer|null  optional  0 when not forced
clock.allowed_rates        string|null   optional  As PipeWire prints it, e.g. "[ 48000 ]"
nodes                      object        required  pw-top -b -n 2, last sample
nodes.available            boolean       required
nodes.error                string        optional
nodes.rows                 array         required
nodes.rows[]               object        optional
nodes.rows[].state         string        optional  "running", "idle", "suspended", "creating", "error", or pw-top's letter
nodes.rows[].id            integer       optional  Node id
nodes.rows[].quantum       integer       optional  QUANT: the driver's live quantum, or the quantum a client asks for
nodes.rows[].rate          integer       optional
nodes.rows[].wait_us       number|null   optional  null where pw-top prints ---
nodes.rows[].busy_us       number|null   optional
nodes.rows[].errors        integer       optional  ERR
nodes.rows[].format        string        optional  e.g. "S32LE 6 48000"; "" when pw-top shows none
nodes.rows[].name          string        optional  Node name, serial blanked
nodes.rows[].driver_id     integer|null  optional  The driver it follows; null for a driver or a node in no graph
links                      object        required  pw-link -l -I, the links touching the card
links.available            boolean       required
links.error                string        optional
links.items                array         required
links.items[]              object        optional
links.items[].id           integer       optional  Link id
links.items[].output_port  string        optional
links.items[].input_port   string        optional
card_state                 object        required  pw-dump: the card's profile and software volumes
card_state.available       boolean       required  false when pw-dump failed or the card's device was not found in it
card_state.profile         string|null   required  e.g. "Pro Audio"
card_state.sinks           array         required
card_state.sinks[]         object        optional
card_state.sinks[].name    string        optional  e.g. "pro-output-0"
card_state.sinks[].volume_percent  number  optional  As wpctl shows it; 100 is unity
card_state.sinks[].muted   boolean       optional
card_state.streams         array         required  Streams playing to or recording from the card
card_state.streams[]       object        optional
card_state.streams[].link_id  integer    optional  The links.items[].id it travels on
card_state.streams[].volume_percent  number  optional
card_state.streams[].muted  boolean      optional
```
