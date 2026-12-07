# Troubleshooting

What to do when `scarlett-tui` or its bar panel does not work. The first
three entries and the last two are for everyone on Linux; the panel entry
is for Omarchy only. The README has a one-line summary of each
([Troubleshooting](../README.md#troubleshooting)).

## No Focusrite USB interfaces found

**"No Focusrite USB interfaces found."** Check that the interface is
plugged in and shows in `scarlett-tui --list` and `cat /proc/asound/cards`.
A Scarlett Gen 1 uses a different driver and is not supported. On a kernel
older than 6.7, the `scarlett2` driver needs the `snd_usb_audio` option
under [Before you install](../README.md#before-you-install).

## Scarlett found, but its controls cannot be opened

**"Scarlett found, but its controls cannot be opened".** The card is in
`/proc/asound`, but its control device in `/dev/snd` does not open. Inside
a sandbox (a coding agent's, a container, a Flatpak) `/dev/snd` is often
hidden: run `scarlett-tui` outside it. "Permission denied" outside a
sandbox means your user may not use audio devices; a local login session
or the `audio` group gives that. `--json` exits 3 and says which in
`control_error`.

## Mixer unavailable on a large 4th Gen Scarlett

**"Mixer unavailable" on a Scarlett 16i16, 18i16 or 18i20 4th Gen.** These
use the FCP driver, whose mixer controls appear only while Geoffrey
Bennett's [`fcp-server`](https://github.com/geoffreybennett/fcp-support)
runs (Linux 6.14 or newer). `scarlett-tui` picks them up when they appear.

## The panel says scarlett-tui is not installed, or to update it

Omarchy only. **The panel says "scarlett-tui is not installed" or "Update
scarlett-tui".** The panel does not download or install the program.
Install or update it by one of the routes in the README's
[Install the binary](../README.md#install-the-binary) (the panel's **Copy
install steps** copies the release-archive route), then press `r` in the
panel: it looks for the binary again, or starts the updated one. If it
still says so, the shell's `PATH` may not include the folder you installed
into; see [Requirements for the panel](PANEL.md#requirements-for-the-panel).

## An application on PipeWire's JACK is silent

**An application on PipeWire's JACK (seen with VCV Rack) is silent or
will not start playing.** Another stream was already running at a
different buffer size (quantum) when it started. In the Pro Audio profile
PipeWire keeps a running device's period, and the application's audio
library (RtAudio) rejects blocks of another size. This is not a fault of
the interface or of `scarlett-tui`.

- **See it:** `scarlett-tui --snapshot` prints a `quantum_mismatch`
  finding naming the application and the size it asks for.
- **Fix it now:** `pw-metadata -n settings 0 clock.force-quantum 256`,
  with the size the application asks for; the same line with `0` undoes
  it. This woke Rack within seconds, without a restart.
- **Fix it for good:** a fixed quantum in PipeWire's configuration, a
  file such as `~/.config/pipewire/pipewire.conf.d/10-fixed-quantum.conf`
  holding
  `context.properties = { default.clock.min-quantum = 256 default.clock.max-quantum = 256 }`
  (the two values the same), read when PipeWire next starts. Every
  stream then runs at that size. ⚠ Tried only as the runtime setting
  (`pw-metadata -n settings 0 clock.max-quantum 256`), not as a file.
- **Do not** change the application's block size while it is silent:
  Rack froze.
- Work upstream in RtAudio, both open on 2 December 2026:
  [thestk/rtaudio#454](https://github.com/thestk/rtaudio/pull/454)
  (callbacks for a changed buffer size and sample rate) and
  [thestk/rtaudio#497](https://github.com/thestk/rtaudio/pull/497)
  (JACK: `stopStream()` in step with the process callback).
- ⚠ Seen on one machine (Scarlett 4i4 3rd Gen, PipeWire 1.6.9),
  2 December 2026.

## Something else

Run `scarlett-tui --report > scarlett-report.txt`, read it, and attach it
to an issue ([Event log and bug
reports](../README.md#event-log-and-bug-reports)).
