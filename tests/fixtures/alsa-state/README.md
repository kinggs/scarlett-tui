# alsactl state files

These 20 files let the tests build every supported model offline. Each is an
`alsactl store` dump of a real device, copied byte for byte from the `demo/`
directory of Geoffrey D. Bennett's
[alsa-scarlett-gui](https://github.com/geoffreybennett/alsa-scarlett-gui/tree/092a3a009c2f5b43c902457be5222d47a51cf5e4/demo).

- **Upstream commit:** `092a3a009c2f5b43c902457be5222d47a51cf5e4`
  (committed 2026-06-22).
- **Copied:** 2026-12-01. Every file's git blob hash matched upstream's.
- **Included:** the Scarlett Gen 2, Gen 3 and Gen 4, Clarett+ and Vocaster
  `.state` files. That is 20 files: upstream has six Gen 3 files, not seven.
- **Left out:** the Gen 1 files (scarlett-tui does not support Gen 1), the
  `.conf` files and `vocaster-controls`.

## Status

Geoffrey Bennett confirmed by email, November 2026, that these files are
lists of facts about the devices with no creative input. He considers them
not copyrightable and free for this project to use. They are data, not
alsa-scarlett-gui source; the rule against copying GPL code still holds.

Do not edit them. `.gitattributes` marks them `-text` so git never rewrites
their line endings.

## How the tests use them

`src/alsa_state.rs` parses each file into the `Vec<AlsaControl>` that
`AlsaCard::enumerate` would return, then builds the model, the `--json`
snapshot and every TUI tab. Its `FIXTURES` table holds the expected counts
for each block. They are derived from the files' control names and the
kernel's per-model port tables, not from the code's output.

The files carry no USB product ID, so `FIXTURES` gives each one the ID from
the kernel's `scarlett2_devices` table (`sound/usb/mixer_scarlett2.c`).

## Files with more than one card block

Eight files hold two `state.<id>` blocks. The tests use every block, because
each is a real control set:

| File | Blocks | What they are |
|---|---|---|
| `Scarlett Gen 2 6i6`, `Gen 2 18i8`, `Gen 3 4i4`, `Gen 3 8i6`, `Gen 3 18i8`, `Gen 3 18i20` | `USB` and `USB_1` (or `USB_2`) | The same model dumped under two driver versions. The later block adds `Firmware Version`; the routing, mixer and meters match. |
| `Scarlett Gen 4 4i4` | `Gen` and `Gen_1` | The same model on firmware 2407 and 2089. 2407 splits the input link switch per channel and adds autogain targets. |
| `Scarlett Gen 3 Solo` | `Gen` and `USB_1` | `USB_1` is the Gen 3 Solo (firmware 1605, 10 controls, no mixer). `Gen` is a **Gen 4 Solo** on firmware 2115: its controls are the Gen 4 Solo file's plus `MSD Mode Switch`. The tests give it the Gen 4 Solo's product ID. |

alsa-scarlett-gui's demo mode loads only the first block, so its "Gen 3 Solo"
demo shows a Gen 4 Solo.

## Device names

The large Gen 4 interfaces store a user-settable device name in a `Name`
BYTES control. Decoded, the three files hold:

| File | Name |
|---|---|
| `Scarlett Gen 4 16i16.state` | `Scarlett 16i16 4th Gen-59` |
| `Scarlett Gen 4 18i16.state` | `Scarlett 18i16 4th Gen-4A` |
| `Scarlett Gen 4 18i20.state` | `Scarlett 18i20 4th Gen-46` |

The two-character suffix may be derived from the device's serial number.
Kenny ruled to keep the 16i16 file verbatim; the 18i16 and 18i20 files have
the same kind of suffix and are kept under the same ruling. The parser skips
BYTES controls, as the live code does, so the names reach no test output.

The same three files hold the `fcp-server` socket path as the `tlv` of their
`Firmware Version` control (`/run/user/0/fcp-0.sock` or
`/run/fcp-server-0/fcp-0.sock`). Neither names a user. No file holds a home
directory path or a hostname.
