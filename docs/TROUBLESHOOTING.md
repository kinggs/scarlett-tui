# Troubleshooting

What to do when `scarlett-tui` or its bar panel does not work. The first
four entries and the last two are for everyone on Linux; the panel entry
is for Omarchy only. The README has a one-line summary of each
([Troubleshooting](../README.md#troubleshooting)).

## No Focusrite USB interfaces found

**"No Focusrite USB interfaces found."** Check that the interface is
plugged in and shows in `scarlett-tui --list` and `cat /proc/asound/cards`.
A Scarlett Gen 1 uses a different driver and is not supported. An
interface that is found but has no controls on an older kernel is another
case: [Mixer unavailable on an older kernel](#mixer-unavailable-on-an-older-kernel).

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

## Mixer unavailable on an older kernel

**"Mixer unavailable" on any other Scarlett, Clarett or Vocaster.** Some
older kernels ship the Scarlett mixer driver (`scarlett2`) switched off, so
there are no controls to show. The kernel log (`journalctl -k`) then has a
line with "Mixer Driver disabled", which also gives the option that switches
it on.

1. Put that option in a file in `/etc/modprobe.d/`, such as
   `/etc/modprobe.d/scarlett.conf`. For a Scarlett 4i4 3rd Gen it is:

   ```
   options snd_usb_audio vid=0x1235 pid=0x8212 device_setup=1
   ```

   `pid` is your model's. Tab 1 shows the whole line for the interface
   that is connected, and `scarlett-tui --list` shows its USB ID.
2. Restart the machine, or reload the `snd-usb-audio` module. The option
   is read only when the module loads.
   Both were tried on Ubuntu 22.04 on 31 December 2026: after either, the
   kernel log said "Mixer Driver enabled" and the mixer was there.
   Unplugging the interface and plugging it in again is not enough,
   because the module stays loaded: with the file added after the module
   had loaded, the interface was unbound and bound again (what a replug
   does) and the log still said "disabled"; a reload then enabled it.
   - History: until that test, later on 31 December 2026, this said
     "probably not enough ⚠ not tested".

**If you already have an `options snd_usb_audio` line for another sound
card**, two lines do not add up: the kernel fills `vid`, `pid` and
`device_setup` by position, and each line starts again at the first
position, so the line read last replaces the earlier one. Put both cards
on one line, in the same order in each list:

```
options snd_usb_audio vid=0x0763,0x1235 pid=0x2012,0x8212 device_setup=1,1
```

Tried on Ubuntu 22.04's 5.15 kernel on 31 December 2026 with a second,
made-up card's line: in a file read after `scarlett.conf` it left the
Scarlett's driver disabled; in a file read before, the Scarlett's line won
(and the other card's was lost); the one line above enabled it.

The option does no harm once the kernel has the driver on by default: on
Ubuntu's 6.8 kernel, with the line in place, the log said "enabled" and
the mixer was there (newer kernels ignore the value 1).

**Why the packages do not set this for you.** A file shipped in
`/etc/modprobe.d/` would be one more `options snd_usb_audio` line, and by
the rule above it could silently replace yours for another card, or be
replaced by it. The driver's author tells people to add the line by hand
or to use a newer kernel, and no distribution's package of his
`alsa-scarlett-gui` that was read (Arch, Debian, openSUSE, nixpkgs) ships
such a file. So `scarlett-tui` shows you the exact line instead, and the
`.deb` and `.rpm` install no configuration.

If the log has no such line, the kernel may be too old to know your model
at all ⚠; a newer kernel is then the way
([which kernel knows which model](DISTROS.md#the-kernel-is-the-driver-on-and-does-it-know-your-model)).

**On Ubuntu 22.04 a newer kernel is one command away**, and it has the
driver on with no option: Ubuntu's own newer kernel for 22.04 (the "HWE"
kernel). A 22.04 desktop install already runs it; a server install or a
cloud image runs the older 5.15. Ubuntu's kernel page gives the command:

```
sudo apt install --install-recommends linux-generic-hwe-22.04
```

then restart. Tried on 31 December 2026: after it the guest ran
6.8.0-163, the kernel log said "Mixer Driver enabled" with no option file
in place, and the mixer was there.

What was seen, on 31 December 2026, with `scarlett-tui` 0.1.2:

| System | Kernel | The driver | `scarlett-tui` |
|---|---|---|---|
| Debian 12 | 6.1.0-59 | On by default | Works; 88 controls, no `Firmware Version` control |
| Ubuntu 24.04 | 6.8.0-155 | On by default | Works; 90 controls |
| AlmaLinux 10.3 | 6.12.0-264 | On by default | Works; 90 controls |
| Ubuntu 22.04 | 5.15.0-208 | **Off** | "Mixer unavailable"; works after the option and a module reload, or a restart |
| Ubuntu 22.04, its HWE kernel | 6.8.0-163 | On by default | Works |
| AlmaLinux 9.9 | 5.14.0-741 | On by default | Works (0.1.2's `.rpm` refuses to install there; the binary runs) |

⚠ Seen on one machine, in virtual machines with one Scarlett 4i4 3rd Gen
passed through over USB. Other models and other kernels were not checked.
This page and the README first said "older than 6.7" needs the option;
Debian 12's 6.1 kernel does not: the change that switched the driver on
in 6.7 was also put into the 6.1 long-term kernel (from 6.1.88).
Every system, with how each was checked: [DISTROS.md](DISTROS.md).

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
