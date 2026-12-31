# Distributions: what works where

For anyone asking "will this work on my system?". It holds what was run on
real hardware, what was only read from a distribution's packages or kernel
source, and what is a guess from a version number, each marked. Last
checked on 31 December 2026, with `scarlett-tui` 0.1.2.

## What the program needs

| Need | Why | Where it comes from |
|---|---|---|
| The kernel's Scarlett mixer driver, switched on | Every control and meter comes from it. The program writes nothing the driver does not offer | The kernel (`snd-usb-audio`). See [the kernel](#the-kernel-is-the-driver-on-and-does-it-know-your-model) |
| glibc 2.34 or newer | The release's binaries are built against an old glibc on purpose and ask for nothing newer than 2.34 | Every distribution in the table but Debian 11 |
| `libasound` (ALSA's library) | The control interface | `libasound2` on Debian, Ubuntu and openSUSE; `alsa-lib` on Fedora, RHEL and Arch |
| PipeWire | Nothing needs it. See [without PipeWire](#without-pipewire) | Optional |

A build from source (`cargo install scarlett-tui --locked`, or the Nix
flake) needs Rust 1.88 or newer and ALSA's headers instead of the glibc
floor.

## The table

"Driver" is whether the kernel's Scarlett mixer driver is on without any
setting. "Checked" says how that is known:

- **run**: `scarlett-tui` 0.1.2 was run on that system against a Scarlett
  4i4 3rd Gen, in a virtual machine with the interface passed through over
  USB, so the guest's own kernel drove it.
- **source**: read in that distribution's kernel source on 31 December
  2026. Not run.
- **version**: ⚠ a guess from the kernel's version number. Not run.

| System | Kernel | Driver | Checked | Install | Sound server |
|---|---|---|---|---|---|
| Arch, Omarchy | 7.3 | On | run (the development machine) | The Arch package with `pacman -U` (from 0.1.3, `x86_64` only; it was run on Arch's userland in a container), `mise`, archive, cargo; AUR not published | PipeWire |
| Debian 13 | 6.12 | On | version | `.deb` | PipeWire |
| Debian 12 | 6.1.0-59 | On | run | `.deb` | PipeWire with GNOME |
| Debian 11 | 5.10 | Off, and no 3rd Gen support | source | None: glibc 2.31 is too old for the binaries; support ended in August 2026 | PulseAudio |
| Ubuntu 26.04 | 7.0 | On | version | `.deb` | PipeWire |
| Ubuntu 24.04 | 6.8.0-155 | On | run | `.deb` | PipeWire |
| Ubuntu 22.04 desktop (HWE kernel) | 6.8.0-163 | On | run | `.deb` | PulseAudio |
| Ubuntu 22.04 server and cloud images (GA kernel) | 5.15.0-208 | **Off** | run | `.deb`, then [switch the driver on](TROUBLESHOOTING.md#mixer-unavailable-on-an-older-kernel) | PulseAudio |
| Linux Mint 22 | 6.8 or 6.14 | On | version | `.deb` | PipeWire |
| Linux Mint 21 | 5.15 | **Off** unless a newer kernel was installed | version | `.deb`, then switch the driver on | PulseAudio |
| Pop!_OS 22.04, 24.04 | 7.x | On | version | `.deb` | PipeWire |
| Fedora 44, 45 | 7.3 | On | version; the `.rpm` was run on Fedora 45's userland in a container | `.rpm`; Copr is prepared, not set up | PipeWire |
| AlmaLinux, Rocky, RHEL 10 | 6.12.0-264 | On | run (AlmaLinux 10.3) | `.rpm` | PipeWire |
| AlmaLinux, Rocky, RHEL 9 | 5.14.0-741 | On (off before 9.4 ⚠) | run (AlmaLinux 9.9) | `.rpm` from 0.1.3; see [below](#known-faults-in-012) | PipeWire |
| openSUSE Leap 16.0, 16.1 | 6.12 | On | source (16.0); the fixed `.rpm` was run on both userlands in containers | `.rpm` from 0.1.3 | PipeWire ⚠ |
| openSUSE Tumbleweed | 7.4 | On | version; the fixed `.rpm` was run on its userland in a container | `.rpm` from 0.1.3 | PipeWire ⚠ |
| openSUSE Leap 15.6 | 6.4 | On once updated | source | The same; support ended in April 2026 | PulseAudio |
| NixOS 26.11 | 6.18 | On | version; the flake was built and started in a Nix container | The flake | PipeWire |

`mise use -g github:kinggs/scarlett-tui`, the release archive and
`cargo binstall scarlett-tui` work on every row with glibc 2.34 or newer;
the column names the route that fits the system best.

"Run on its userland in a container" means the package was installed in
that distribution's container on the development machine, with the sound
devices passed in, and `--list` and `--json` read the interface: the
distribution's libraries and package manager, but not its kernel.

⚠ One machine and one interface stand behind every "run". The kernel and
glibc versions of the rows not run were read from each distribution's
package index on 31 December 2026 and will move.

## The kernel: is the driver on, and does it know your model?

Two separate questions.

**Is it on?** Mainline switched the Scarlett mixer driver on by default in
Linux 6.7 (commit `bc83058f5987`, "ALSA: scarlett2: Default mixer driver
to enabled"). The change was also put into the long-term kernels 6.1 (from
6.1.88) and 6.6 (from 6.6.29), which is why Debian 12 has it on. Red Hat
and SUSE put it into their own older kernels too. The 5.10 and 5.15
long-term kernels still have it off: there the kernel log says "Mixer
Driver disabled" and names the option that switches it on
([how](TROUBLESHOOTING.md#mixer-unavailable-on-an-older-kernel)).

**Does it know your model?** A driver that is on still only knows the
models it was written for:

| Family | Mainline kernel |
|---|---|
| Scarlett 2nd Gen 6i6, 18i8, 18i20 | 5.4 |
| Scarlett 3rd Gen | 5.14 |
| Clarett+ 8Pre | 6.1 |
| Clarett USB; Clarett+ 2Pre, 4Pre | 6.7 (and 6.1.88 or newer) |
| Scarlett 4th Gen Solo, 2i2, 4i4 | 6.8 |
| Vocaster One, Two | 6.10 |
| Scarlett 4th Gen 16i16, 18i16, 18i20 | 6.14, with the `fcp-server` program running |

From the driver author's own table
([geoffreybennett/scarlett-gen2](https://github.com/geoffreybennett/scarlett-gen2)).
So a 4th Gen interface on Debian 12 (6.1) has no controls although the
driver is on, and no option changes that: it needs a newer kernel.
Distribution kernels can be ahead of their number: Red Hat's 5.14 for
RHEL 9.9 carries the 4th Gen and Vocaster support ⚠ (read in CentOS
Stream 9's source, not run).

## Without PipeWire

Nothing to do. The program talks to the interface through ALSA's control
interface; PipeWire is only asked which programs are connected to the
interface, for tab 5.

| | With PipeWire | Without (PulseAudio only, JACK only, a server, a bare console) |
|---|---|---|
| Tabs 1 to 4: meters, inputs, outputs, routing, the mix matrix | Work | Work |
| `--list`, `--json`, `--meters`, `--daemon`, `--report` | Work | Work; `pipewire_available` is `false` |
| Tab 5, PipeWire graph | Shows the links to the interface | Says PipeWire is not available (from 0.1.3; 0.1.2 shows a `pw-link` error in the status row and an empty tab) |
| The header's `PW` | A count of links | `PW n/a` (from 0.1.3) |

`pw-link` and `pw-dump` are the two programs it asks; the packages only
suggest the package that holds them (`pipewire-bin` on Debian and Ubuntu,
`pipewire-utils` on Fedora and RHEL, `pipewire-tools` on openSUSE).

⚠ Seen on four systems with no PipeWire installed at all. A desktop that
runs PulseAudio with PipeWire installed beside it (Ubuntu 22.04's
desktop) was not run.

## Known faults in 0.1.2

Found on 31 December 2026, fixed in 0.1.3:

- **The `.rpm` does not install on openSUSE.** It asks for a package
  named `libgcc`, which is Fedora's name; `zypper` answers "nothing
  provides 'libgcc'" (run in Leap 15.6, Leap 16.0 and Tumbleweed
  containers). On 0.1.2: `mise`, the archive or cargo. The fixed
  package asks for the libraries themselves (`libasound.so.2`,
  `libgcc_s.so.1`), which every distribution provides under its own
  package name.
- **The `.rpm` refuses RHEL, AlmaLinux and Rocky 9.** It asks for glibc
  2.35; they have 2.34, which is all the binary needs (run on AlmaLinux
  9.9 with the dependency check switched off: `--list`, `--json` and
  `--meters` read the interface). On 0.1.2: `mise`, the archive or
  cargo. The fixed package asks for what the binary asks for, and the
  release workflow installs it on AlmaLinux 9 and openSUSE Leap 16.0
  before publishing.
- **The TUI words two states badly**: a machine without PipeWire, and the
  tabs behind "Mixer unavailable" (run on Ubuntu 22.04).
- **Without PipeWire, `--daemon` writes a `pw-link` line to its event log
  about once a minute** for as long as it runs. From 0.1.3 the log gets
  one line when PipeWire stops answering and one when it answers again.

## How the "run" rows were made

Each guest is the distribution's own cloud image under QEMU/KVM, with the
interface handed to the guest as a USB device, so its own kernel loads its
own driver. The release's `.deb` or `.rpm` is installed as the README
says, then `--list`, `--json`, `--meters 1` and `--report` are run and the
five tabs are opened in a 95×30 terminal over SSH. No control is written.

- Ubuntu's cloud images carry no USB audio driver at all; the
  distribution's own `linux-modules-extra` package was added first. A
  desktop or server install has it.
- The guests had no desktop, so no PipeWire and no PulseAudio.
- ⚠ aarch64 was not run with an interface on any system. The release
  workflow installs and starts the aarch64 packages on Debian 12, Ubuntu
  24.04, Fedora 45, AlmaLinux 9 and openSUSE Leap 16.0 before publishing,
  without a device (the last two from 0.1.3).
- ⚠ RHEL and Rocky themselves were not run; AlmaLinux stands for them.

The release workflow's own install tests (every file installed, started
and removed in clean containers before anything is published) are in
[RELEASING.md](RELEASING.md).
