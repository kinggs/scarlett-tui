# Design rules

These rules govern how `scarlett-tui` (the Ratatui TUI in `src/ui/`) and the
Omarchy bar panel (`Panel.qml`) show state. Neither surface owns a palette, so
there is no separate design system: this file is it.

- **The TUI runs in any terminal on any Linux.** It uses only the 16 ANSI
  colours, so it follows whatever theme the terminal has. Where this file
  quotes a contrast figure or a theme name, that is where it was measured
  (Omarchy's Tokyo Night and Catppuccin Latte terminal themes), not a
  requirement.
- **The panel runs only in the Omarchy shell.** It follows the Omarchy theme
  through `Commons.Color`. The "Panel" columns and sections below apply only
  there.

**This file wins over any drawing.** The
[design canvas](https://claude.ai/artifact/VJRtcSt5woExMGJ4kzsXru) holds the
wireframes and the critique; its character counts are approximate. When a
drawing and this file disagree, follow this file and fix the drawing later.
Background: [issue #6](https://github.com/kinggs/scarlett-tui/issues/6).

The canvas is public. Each board has its own link: add
`#artboard-<board>` to the canvas URL, for example
[`#artboard-Tokens`](https://claude.ai/artifact/VJRtcSt5woExMGJ4kzsXru#artboard-Tokens)
(states), `#artboard-TUI-Narrow-IO` (95×30 I/O) or `#artboard-Panel-BarStates`
(bar icon). A pull request links the boards it implements.

## Rulings

Kenny ruled on these on 27 November 2026. Change them only with a new ruling.

| Topic | Ruling |
|---|---|
| TUI size | Design for a 95×30 terminal. Omarchy's floating TUI window (`TUI.float`, 875×600 px) holds more: measured at 113×35 cells in foot with Omarchy's default JetBrainsMono Nerd Font 9 pt, on a 1.6×-scaled display (the first estimate, ≈100×30, was low). 95×30 stays the target: it fits there with room, and is a sensible small window anywhere. Under 80×24, show a centred "terminal too small" message instead of a broken layout. |
| 48V | Enabling always takes two steps: arm, then confirm within 3 s. Same in the TUI and the panel. No setting turns this off. Disabling is one step. |
| Bar mouse | Left-click opens the panel. Right-click (and middle-click) opens the TUI. Scroll does nothing, so a stray scroll never changes a level. The tooltip says so. |
| Design system | None. Rules live here; the canvas's tokens board is the drawing. |
| Panel scope | The panel covers monitoring and common controls. The mix matrix and full routing stay in the TUI. Kenny's ruling, 1 December 2026; until then this row was a default, marked unruled. The README's "Deliberately absent" list is the detail. |

Kenny ruled on these later on 27 November 2026, after the UX, simplicity and
keys pass. Boards:
[keys](https://claude.ai/artifact/VJRtcSt5woExMGJ4kzsXru#artboard-Proposed-Keys),
[I/O board](https://claude.ai/artifact/VJRtcSt5woExMGJ4kzsXru#artboard-Proposed-IO-Board),
[Overview](https://claude.ai/artifact/VJRtcSt5woExMGJ4kzsXru#artboard-Proposed-Overview-Meters),
[panel](https://claude.ai/artifact/VJRtcSt5woExMGJ4kzsXru#artboard-Proposed-Panel-Merged).

| Topic | Ruling |
|---|---|
| Level keys | `-` / `+` are ±1 dB and `{` / `}` are ±6 dB on every tab. `h` `j` `k` `l` and the arrows only move; they never change a value. `H` / `L` are gone. |
| Mute and off | `m` is the only mute (an output on I/O, a cell on the Matrix). `x` is the only disconnect (route off, PipeWire link). `0` is only unity. Space and Enter no longer mute a matrix cell; `d` on the PipeWire tab is gone. |
| 48V keys | Only Space arms and confirms 48V. Enter, `+` and `l` do neither. |
| Overview | A read-only meters tab. The "Status & Signal Path" summary is gone. No key on this tab writes to the device. |
| Panel layout | One block per channel: name, meter, level and its controls. No separate LEVELS section. `C` clears clip latches. |

Kenny ruled on this on 1 December 2026 (issue #51).

| Topic | Ruling |
|---|---|
| Ask agent while not installed | The panel does not offer **Ask agent** while `scarlett-tui` is not installed: the button is hidden, not disabled, and `A` does nothing, because the launcher's fixed prompt starts with `scarlett-tui --agent-brief`, which needs the binary. It stays in every other state, including "Update scarlett-tui", no interface, and found but cannot be opened. |
| TUI button while not installed | The panel does not offer **TUI** while `scarlett-tui` is not installed: the button is hidden and `T` does nothing, because it started a terminal that could not run the program. Kenny's ruling, 1 December 2026, after seeing the dead button in the live panel. The one-click install (issue #52) puts an **Install TUI** button in its place, and the panel's text tells the person to click it. Correction (7 December 2026): nothing stands in its place now; see "The panel installs nothing". |
| Install TUI | While `scarlett-tui` is not installed, an **Install TUI** button (also `I`) stands where **TUI** is in every other state, and the panel's text says to click it and keeps the by-hand route (Kenny's rulings, issue #52). The click runs `scripts/install-binary.sh` through the service: one download of this repository's own release for this machine, a SHA-256 check (and the build attestation when `gh` is logged in), one file in `~/.local/bin`. Nothing downloads before the click. While it runs the button reads **Installing…**, is disabled, and cannot start a second install from any monitor; the step it is on is shown below the text; a failure shows "Could not install:" and the script's one-sentence reason (the by-hand route is already in the text above it; first it was repeated, which Kenny saw in the live panel on 1 December 2026). The existing `PATH` probe starts the daemon when it is done. While the binary is too old, **Update TUI** (also `I`) does the same beside **Open install page**, and **TUI** stays, because the old binary still runs; afterwards the service restarts the daemon on the new one. Update TUI is not a ruling by Kenny: it is offered for the maintainer to keep or drop. Correction (7 December 2026): replaced by "The panel installs nothing"; **Install TUI**, **Update TUI** and the script are gone. |
| Install link | In the "not installed" and "Update" states an **Open install page** button (also `O`) opens the README's install section with `xdg-open`. It is a button, not a link inside the sentence, because every `Text` in the panel stays `Text.PlainText`; the address is a fixed string. Kenny's request, 1 December 2026. The panel looks for the program every 3 s (first 10 s, which felt slow when Kenny installed it). Since 7 December 2026 it is offered in the "update available" state too. |
| The panel installs nothing | Kenny's ruling, 7 December 2026, after a marketplace review; it replaces "Install TUI" above (issue #52). The panel downloads nothing, installs nothing and starts no installer. While `scarlett-tui` is missing, too old or older than the panel, it shows plain text, **Copy install steps** (also `I`) and **Open install page** (also `O`). **Copy install steps** puts the README's release-archive route on the clipboard with `wl-copy` (the text as one argument, no shell), one step a line, `gh attestation verify` among them, never a pipe into a shell or `tar` and never `sudo`; a line then says it was copied. It runs none of the steps. After an update by hand, `r` starts the daemon again on the new file (while the binary is too old or older than the panel; otherwise `r` refreshes as before). Why: a checksum from the same release as the archive checks a download's integrity, not its origin, and a package is the long-term route. This also settles issue #80 (Install and Update offered over a packaged binary). |

Kenny ruled on this on 1 December 2026.

| Topic | Ruling |
|---|---|
| Update available | A local version check, and no network check. The panel compares the program's `version` (from the daemon's `state`) with its own version from `manifest.json`, which the shell hands the service. Nothing leaves the machine and no timer asks GitHub; "nothing downloads without a click" stands. When the program is older than the panel, a quiet "update available" state: a small `↑` on the bar icon, one line in the panel, and **Update TUI** (also `I`). Everything keeps working and nothing is disabled. The "too old" protocol state stays as it is and takes precedence. The click runs the same `scripts/install-binary.sh`, unchanged in what it trusts. When the program is as new as the panel or newer (a package manager can be ahead), nothing is offered. There is no dismiss. Why: the panel is updated by `omarchy plugin update` and the program separately, so a bug-fix release with an unchanged protocol prompted nobody, and a one-click install kept the old program without saying so. Correction (7 December 2026): the state stays, but it offers **Copy install steps** and **Open install page** instead of **Update TUI** ("The panel installs nothing"), and its line says to update the way the binary was installed, then press `r`. |

## Six rules

1. **Text is foreground.** Readable content uses `Color::Reset`. Secondary
   content adds `Modifier::DIM`. Coloured text is only for short status words
   that also carry a glyph.
2. **DarkGray is decoration.** Use it for borders, the empty meter track and
   `·` for −∞, never for words. ANSI bright-black maps to the theme's `muted`,
   measured at 1.9:1 contrast in Tokyo Night and Catppuccin Latte (WCAG asks
   4.5:1).
3. **Alerts are badges.** 48V live, CLIP, MUTED and errors render reversed:
   coloured background, background-coloured text, bold. Red text alone is 4.8:1
   and yellow 2.3:1 in Latte.
4. **Cursor is REVERSED; the current choice is `●`.** Reversed is the only
   focus cue that works in every palette. The current value in a list gets `●`,
   never colour alone.
5. **Device vs software.** Hardware routing uses cyan. PipeWire graph links use
   magenta. Tab 5 never borrows Tab 3's colour.
6. **No Black, no RGB.** Themes may map ANSI Black to the background, as
   Omarchy's do, which makes Black text invisible. No hex
   colours in `src/ui/` (a unit test checks); no `"#` colour literals in
   `Panel.qml`. The README screenshots need a concrete theme, so their
   painter lives apart, in the test-only `src/screenshot_svg.rs`. In the panel,
   use only `Commons.Color` roles (`foreground`, `background`, `accent`,
   `urgent`, `muted`) and blends of them.

**No state is shown by colour alone.** Every state below pairs its colour with
a glyph, a word, a modifier or a badge.

## States

| State | TUI | Panel | Notes |
|---|---|---|---|
| Normal value | `Reset`; values the user edits are `BOLD` | `Color.foreground` | Default for everything readable. |
| Secondary | `Reset + DIM` | `Util.alpha(foreground, 0.66)` | Replaces DarkGray text everywhere. |
| Cursor / focus | `REVERSED` row; focused pane title `BOLD` with a cyan border | `CursorSurface` `hasCursor` | |
| Current choice | `●` prefix, `BOLD`; others `○` DIM | `Button` `selected` | Route picker, enum chips. |
| On / active | Green word + `■` | `selected` with accent | Off is DIM `□`, not DarkGray. |
| Caution | Yellow `BOLD` + `▲`; badge form `bg Yellow` | `Qt.tint(accent, alpha(urgent, 0.5))` | Unlocked sync, armed 48V, stale picker. |
| 48V live | Badge ` 48V `: `bg Red`, fg `Reset`-bg, `BOLD`; plus a header badge while any channel is powered | Urgent-filled chip; `Style.selectedStateColor(fg, accent, urgent)`; dot on the bar icon | Two steps to enable, one to disable. |
| 48V armed | Badge ` ARM 48V? ` (`bg Yellow`) and a countdown | "Click again to enable 48V" for 3 s | Esc or timeout cancels. |
| Clipping (latched) | Badge `CLIP` (`bg Red`) until `C` | Urgent dot on the meter row and a ring on the bar icon | Panel clears on click. Outputs latch at full scale, other meters from −1 dBFS ("Meter zones"). |
| Muted output | Badge `MUTED` (`bg Red`); level bar becomes DarkGray | `MUTE` button filled urgent; live is a quiet outline | Label is always `MUTE`. |
| Read-only | `DIM` value + `⊘`; "read-only" hint on focus | `enabled: false`, opacity 0.45, tooltip "Set on device" | Replaces `[RO]`. No emoji. A disabled control gets no hover, so the panel lays a hover-only `Hint` over it for the tooltip. |
| Unknown value | `?` in Yellow `BOLD` | `—` in the control (`48V —`, `MUTE —`, `INST —`) and a "could not be read" tooltip | Control exists, value unreadable. |
| Mixer unavailable | Yellow `▲` header; Overview shows the fix steps that can apply to this model, with its exact `modprobe.d` line; tabs 2 to 4 say `▲ Mixer unavailable` and point at tab 1, never what the model lacks | Icon dim + `!` badge; panel shows fix steps | Device present, no controls. |
| Disconnected | Red `✕` header; centred empty state | Slashed glyph `󰓄`, opacity 0.45 | Distinct from backend down (panel only). |
| Found, cannot open | Red `✕` header naming the card and "controls cannot be opened"; Overview gives the reason in one sentence and what to try | Slashed glyph, opacity 0.45, `!` badge; "FOUND · CONTROLS CANNOT BE OPENED" and the daemon's sentence | The card is in `/proc/asound` but its control device does not open, often a sandbox hiding `/dev/snd` (`control_error`, [JSON.md](JSON.md#--list---json-the-cards)). Never shown as "not connected". |
| Starting (panel only) | — | Slashed glyph, faint outline; "STARTING" | The daemon is launched and has not written its first line. |
| Backend down (panel only) | — | Slashed glyph, faint outline; "BACKEND UNAVAILABLE · RESTARTING" | The daemon exited; the panel's service starts it again after 1, 2, 4, 8, then 16 s. A daemon that stays up 30 s starts the count again. |
| Backend stopped (panel only) | — | Slashed glyph, faint outline, `!` badge; "BACKEND STOPPED", one line saying it stopped after repeated failures and to run `scarlett-tui --report`, and one button, **Start again** (also `r`) | Six failed starts in a row. Nothing restarts it until asked. |
| Binary not installed (panel only) | — | Slashed glyph, faint outline, `?` badge; "SCARLETT-TUI NOT FOUND", a line saying the panel does not download it and where the steps are, **Copy install steps** and **Open install page**; no **Ask agent** or **TUI** button, and nothing in their place | The daemon could not start and `scarlett-tui` is not on `PATH`. `PATH` is looked at again every 3 s and when the panel opens; the daemon is not started until it is there. |
| No service (panel only) | — | Slashed glyph, faint outline, `!` badge; "NEEDS THE BUILT-IN BAR" and one line saying so | The widget runs under a replacement bar, which gives third-party widgets no service. ⚠ Read from the shell's code, not seen. |
| Install steps copied (panel only) | — | The state's own look, plus one line: "Copied: the install steps are on the clipboard. Paste them into a terminal, read them, and run them one at a time." | After **Copy install steps** (or `I`). The panel runs none of the steps. (Until 7 December 2026 this row was "Installing", the one-click install's progress.) |
| Binary too old (panel only) | — | Dim glyph and `!` badge; "SCARLETT-TUI TOO OLD · UPDATE IT", one line naming the fix and `r`, **Copy install steps** and **Open install page**; no controls | The `state` `protocol` is below the panel's `requiredProtocol`, or absent ([JSON.md](JSON.md#version-and-protocol)). |
| Update available (panel only) | — | Whatever the other state shows, plus a `↑` at the bar icon's lower right in the bar's foreground (a shape, not a colour, apart from the `!` and `?` badges and the 48V dot at the top right); the tooltip's first line says "Update available" with both versions, the next to open the panel for the install steps; one line in the panel, "↑ scarlett-tui X is installed; this panel is Y. Install the newer release the way you installed this one (Open install page, or O), then press r to start it.", **Copy install steps** and **Open install page**; the `?` key list gains an `I / O` row. Controls stay | The daemon's `version` is older than `manifest.json`'s: three numbers compared as numbers, a pre-release or build suffix ignored; an empty or unparseable version offers nothing (`versionNewer` in `Service.qml`). Not while "too old". Clears when the restarted daemon reports the panel's version or newer. Kenny's ruling, above. |
| PipeWire not available (TUI only) | Header `PW n/a` (Secondary; `PW 0` is an answer); Tab 5 says so, why in a few words, and that the other tabs work without it | — | `pw-link` is missing, failed or timed out. Not a caution: a machine without PipeWire is normal. Never a status message; the event log has the detail. |
| PipeWire link | Magenta type tag; loopback `⟲ loopback` | Not shown; the PipeWire graph is in the TUI | Software, not stored on the interface. |

## Glyphs

| Glyph | Meaning | ASCII fallback (`--ascii`) |
|---|---|---|
| `█` | meter fill | `#` |
| `░` | empty meter track (DarkGray) | `-` |
| `│` | peak-hold tick; column rule | `\|` |
| `●` / `○` | current / other choice; sync locked | `*` / `o` |
| `■` / `□` | on / off | `x` / `.` (a cell holds one character) |
| `▲` | caution | `!` |
| `✕` | disconnected or error | `x` |
| `⊘` | read-only | `/` |
| `·` | −∞ in the matrix and meters | `.` |
| `⟲` | PipeWire loopback | `~` |
| `◂ N` / `N ▸` | N columns hidden left / right | `< N` / `N >` |
| `↓ N more` | N rows hidden below | `v N more` |
| `─` `┌` `┐` … | box drawing | `-` and `+` |
| `−` `—` | minus, unknown | `-` |
| anything else | | `?` |

`--ascii` replaces one cell with one character, so every fallback is a
single character; `ascii_for` in `src/ui/style.rs` is the full list.

## Meter zones

Both surfaces use the same thresholds.

| Zone | Range | TUI | Panel |
|---|---|---|---|
| Signal | below −6 dBFS | Green | `Commons.Color.accent` |
| Hot | −6 to −1 dBFS | Yellow | `Qt.tint(accent, alpha(urgent, 0.5))` |
| Clip | −1 dBFS and above | Red | `Commons.Color.urgent` |

The zone colours are the same on every meter. The clip latch is not:

| Meter | Latches `CLIP` (TUI) and the clip dot (panel) |
|---|---|
| Outputs: Analogue, S/PDIF, ADAT | Only at full scale: the raw value reaches the meter maximum (0 dBFS), so a mix bus overflowed |
| Capture, mixer inputs, DSP inputs, neutral `Meter NN` rows | From −1 dBFS, as an early warning while gain can still come down |

- The peak-hold tick `│` holds for 1.5 s, then falls.
- A clip latches until cleared (`C` in the TUI, click in the panel).
- One rule decides a clip: `meter_clips` in `src/model.rs`, applied by
  `ClipLatch`. The TUI, the daemon and `--meters` use it; the panel draws the
  daemon's `clip` flags and computes none itself.
- **Why outputs differ.** Until 1 December 2026 every meter latched at
  −1 dBFS. That broke on outputs: mastered music peaks at −0.3 to −0.1 dBFS,
  so output meters latched during normal playback with nothing clipping.
  Kenny ruled on 1 December 2026 that output meters latch only at full scale
  and every other meter keeps −1 dBFS. An output at full scale means a mix
  bus overflowed; the user can act on an input by turning its gain down.
- ⚠ That an overflowing output reads exactly the meter maximum is inferred
  from the meter's range, not yet seen on hardware.
- The scale row reads −48 −24 −12 −6 −3 0.
- **Why these numbers.** Hot starts at −6 dBFS, where Focusrite's 3rd Gen
  Gain Halo turns amber
  ([Scarlett 2i2 3rd Gen user guide](https://fael-downloads-prod.focusrite.com/customer/prod/downloads/Scarlett%202i2%203rd%20Gen%20User%20Guide%20V2.pdf):
  green from −24, amber from −6, red at 0 dBFS). The halo goes red only at
  0 dBFS; on inputs and capture the clip latch fires at −1 dBFS on purpose,
  as an early warning (outputs: see above).
  Below −24 the halo is dark, but a meter still shows the level, so there is
  no separate zone for it.
- ⚠ The 4th Gen guides draw a halo scale from −42 to 0 dBFS (steps −42 −36
  −24 −18 −12 −6 0) but give no colour boundaries, so the 3rd Gen values
  stand for every model.
- ⚠ With the panel closed, the daemon reads the meters every 200 ms to latch
  clips. The kernel driver asks the device afresh on each read and holds no
  peak; nothing public says whether the device's firmware holds a peak
  between reads. If it does not, a clip shorter than 200 ms can be missed
  until the panel opens (it reads at 20 Hz while open). Not tested on
  hardware.

## Level-jump guard

`0` sets a level to unity (0 dB). A jump of more than +6 dB needs a second `0`
within 2 s; the footer states the jump ("Press 0 again: +34 dB to 0.0 dB").
Downward jumps are instant. This applies to input gain, output volume and
matrix cells.

`{` / `}` move 6 dB per press, so they never need the confirm. `m` on a muted
matrix cell restores the level it had before, without a confirm, even when
that is a rise of more than +6 dB ⚠ (left unguarded on purpose: the level was
audible a moment earlier).

## Keymap

One keymap table drives the event loop, the footer hints, the `?` overlay
and the action keys `--agent-brief` prints (movement and view keys left
out, `Action::is_navigation`), so they cannot drift. The footer has two rows: transient status and selection
context on row 1; the active tab's hints on row 2, ending in `q quit`,
then the fixed tail `A agent prompt` and `? help`. The tail is never
dropped for width; the tab's own hints, and `q quit`, take what is left,
lowest value first ([Agent prompt](#agent-prompt)). Tab, rescan and card keys are in the overlay only: the tab bar
already shows the numbers. Block titles hold names only, never hints.

**One vocabulary.** A key means one thing on every tab. The three families
never overlap: move, change a level, switch a state. A key with no meaning on
a tab does nothing there.

| Key | Action | I/O | Device routing | Matrix | PipeWire graph |
|---|---|---|---|---|---|
| `h` `j` `k` `l`, arrows | Move. Never writes. | row, and control within a row | row | cell | row |
| `-` / `+` | −/+ 1 dB, or previous / next choice | gain, volume, enum | previous / next source | cell | — |
| `{` / `}` | −/+ 6 dB | gain, volume | — | cell | — |
| `0` | Unity (confirm if > +6 dB) | gain, volume | — | cell | — |
| `m` | Mute; again restores | the row's output | — | cell to −∞ | — |
| `Space` | Toggle a switch | Air, Pad, mute, 48V (twice) | — | — | — |
| `Enter` | Open or commit | same as Space, but never 48V | open the source picker | — | — |
| `x` | Disconnect | — | route off | — | disconnect link (`Del` too) |
| `f` | All links / Scarlett only | — | — | — | toggle |

`=` is a silent alias for `+`, and `[` / `]` for `-` / `+`, so Shift makes
the same key bigger. The Matrix also has `PgUp` / `PgDn` (page rows) and
`Home` / `End` (first / last mix).

**Everywhere**

| Key | Action |
|---|---|
| `1`–`5` | Jump to tab |
| `Tab` / `Shift-Tab` | Next / previous tab |
| `r` | Rescan device |
| `c` | Switch card (2+ cards) |
| `?` | Help overlay |
| `q`, `Ctrl-C` | Quit |
| `a`, `A` | Copy the agent prompt to the terminal's clipboard and open the "Ask an agent" pop-up (also from the overlay); [Agent prompt](#agent-prompt) |

**Safety**

| Key | Action |
|---|---|
| `Space`, `Space` | Enable 48V (arm, then confirm within 3 s). No other key arms or confirms. |
| `0`, `0` | Unity when the rise is over +6 dB (confirm within 2 s) |
| `C` | Clear clip latches (any tab, and the panel) |
| `Esc` | Cancel an armed action; close an overlay |

Any other key also cancels an armed action, then acts normally.

**Route picker**

| Key | Action |
|---|---|
| `j` / `k` | Move |
| `/` | Filter sources |
| `Enter` | Set |
| `Esc` | Cancel |

**Panel**

| Key | Action |
|---|---|
| Arrows | Move |
| `Space` | Toggle a chip; 48V takes two |
| `Enter` | Open an output's sources; set |
| `m` | Mute the output under the cursor |
| `C` | Clear clip latches |
| `r` / `T` | Refresh (while the binary is too old or older than the panel: start the daemon again on the file now installed) / open the TUI |
| `A` | Ask the default coding agent (only while the button shows) |
| `I` / `O` | Copy install steps / open the install page (both while `scarlett-tui` is missing, too old, or older than the panel); neither runs anything |
| `?` | Show or hide the key list in the footer |
| `Esc` | Collapse, then close |

`h` `j` `k` `l` also move. ⚠ The shell's key catcher reports Enter and Space
as one "activate", so in the panel Enter also toggles and arms 48V.

## Layout

- **Tabs:** `1 Overview`, `2 I/O`, `3 Device routing`, `4 Matrix`,
  `5 PipeWire graph`. Tab 5's subtitle: "software links, not stored on the
  interface".
- **Chrome:** one header line, one tab line, the body, then the two footer
  rows. The header has no box; the body's own border is the rule. At 95×30
  that leaves 26 rows for the body.
- **Header priority**, left to right, kept as width shrinks: sync `●` · sample
  rate · 48V badge · clip badge · model. USB ID and firmware drop out below
  120 columns and move to the help overlay's About block.
- **Overview:** meters only, in groups (outputs, inputs, mixer inputs). A row
  ends with the state that explains its meter: `CLIP`, then for a row fed by
  an analogue input that input's ` 48V ` badge, `Inst` and `Air` (words, in
  fixed slots), then `MUTED` or `← source`. "Analogue N" in the source names
  the input; the panel finds an input's meter the same way
  (`ScarlettModel::input_meter`). With more channels than rows, the last line reads
  `↓ N more`.
- **I/O:** a board, not a table. Sections: Inputs, Phantom power, Outputs,
  Device. One row per channel with its controls across; `h` / `l` step between
  them. An output's mute sits on its volume row. 48V has its own section.
  Read-only controls show `⊘`.
- **Matrix:** the legend (`·` off, unity, boost, unrouted mix) is in the help
  overlay, not on the tab. The levels of an `off` input row, and of a mix
  that feeds no output (header `—`), are secondary (`Reset + DIM`): they
  send nothing anywhere, and a bright `0.0` there made a disconnected input
  look live at unity (issue #46). The row's `off` and the header's `—` carry
  the state; the dim only quiets it. `·` stays decoration, `?` stays
  Caution, and the cursor cell is never dimmed.
- **Help overlay About block:** model, USB, firmware, card, log, then
  `Agent  scarlett-tui --agent-brief`, so a person can hand the command to a
  coding agent. Labels are secondary (`Reset + DIM`), values `Reset`.
  Correction (7 December 2026): that day the `Agent` row was removed, when
  the overlay showed the whole prompt under `A` and the Matrix tab had to
  fit 80×24, and restored the same day, when the prompt moved to the
  "Ask an agent" pop-up and the overlay's `a A` entry became one line.
  See [Agent prompt](#agent-prompt).
- **Panel:** 400 px wide, up to 760 px tall (the shell also stops it at the screen edge; longer content scrolls). Model name on line one; status pills on line two
  (`● Locked · 48 kHz · Gen 3`); firmware in the tooltip. One `TUI` button,
  and an `Ask agent` button left of it in the same row and style, so the
  header is no taller. `Ask agent` is hidden while Omarchy has no default
  agent and while `scarlett-tui` is not installed (Rulings); its tooltip names the agent and its folder and says what a press does: start it in its ask-first mode (its brief also tells it to ask before each change), or, for an agent it does not start, copy the prompt for the person to paste. For such an agent the button reads `Copy prompt for <Agent>` instead (wider; ⚠ not seen in a live panel), and the `?` key list says "copy prompt".
  It runs `scripts/ask-agent.sh`, which starts the allow-listed agents in an
  ask-first mode this project chooses (Kenny's ruling, 7 December 2026;
  from 2 December, through Omarchy's own launcher with Omarchy's flags;
  before that, with the person's own permission settings and no flag,
  Kenny's ruling on issue #40). In the `?` key list,
  `A` shares the `r / T` row. Sections: INPUTS (meter, then chips, then the 48V row) and OUTPUTS (meter,
  level, `MUTE`, then source). The alert strip is for clips only. The footer
  is the key line, and `?` swaps it for the key list. When a model's meters
  cannot be matched to its outputs by name, a separate LEVELS list is shown
  instead. The keyboard cursor's row scrolls into view on a device taller
  than the panel ⚠ (not seen: a 4i4 fits without scrolling).
- **One backend for every monitor:** `Service.qml` owns the one daemon and
  the device state; each monitor's bar widget and panel draws it. Meters
  stream while any panel is open. Cursor, expanded output, armed 48V and
  the key list belong to each panel.

## Agent prompt

Kenny's request, 7 December 2026: "a tiny note somewhere in the main TUI
with a way to copy the prompt for an agent to interact directly with the
TUI as well. *Nothing* Omarchy-specific in there."

- **`a` and `A` copy the fixed prompt** the panel's **Ask agent** uses, on
  every tab and in the `?` overlay (key column `a A`, "copy and show the
  prompt"), and open the "Ask an agent" pop-up. They need no card and
  change nothing on one.
- **The pop-up.** Kenny, 7 December 2026: "I also feel like we should do a
  tiny 'pop-up' like window. That explains that agents can help drive and
  debug your scarlett by using the tui command lines, and showing the
  prompt that it just copied." Centred, 66 columns at most, titled "Ask an
  agent". In order: what an agent does here (through `scarlett-tui`'s own
  commands, `--agent-brief`, `--json`, `--meters`, `--report`, not this
  screen); start one yourself, in a mode that asks before it acts, and
  paste this prompt; the prompt in full, bold, indented; "Sent to the
  terminal's clipboard." and, dim, "If paste gives nothing, select the
  prompt above." (with no terminal: "Not sent: there is no terminal to
  send it to." and how to copy it by hand); then `Esc closes (also Enter,
  q, a)`. Wording rule: plain, no agent or vendor named, nothing
  Omarchy, never "copied" as a claim, and nothing promised about how the
  agent behaves; its own permission settings are the brake.
- **Its keys.** Modal, like `?`: it has its own scope (`Scope::Agent`), and
  its footer shows only `Esc close`. `Esc`, `Enter`, `q` and `a`/`A` close
  it; `q` closes rather than quits, as in `?`. `a` again closes it and
  never sends a second time. Every other key is swallowed, so a stray
  `Space` cannot reach the tab underneath. `a` in `?` closes help and
  opens the pop-up: one modal at a time. While a 48V or unity confirm is
  armed, `a` cancels it, then opens the pop-up. In the route picker `a`
  types a letter. The status line no longer repeats what the pop-up says.
  Until the pop-up (the same day) the `?` overlay showed the wrapped prompt
  under `A`, and a status line said "Agent prompt sent to the terminal's
  clipboard; ? shows it".
- **Both cases, and the PipeWire toggle moved to `f`.** Kenny's ruling,
  7 December 2026: "My gut-feeling is to be consistent, and that we should
  allow small and large A for Agent", the panel already takes both, and
  nobody depends on the old key yet. `a` had been the PipeWire graph's
  "all links / Scarlett only" toggle in 0.1.0 and 0.1.1; it is `f` (for
  filter) now. Kenny suggested `l`; it was not free: `l` is Right on the
  I/O and Matrix tabs, and a key means one thing on every tab ("One
  vocabulary"). History: that morning the key was `A` only, capital as in
  the panel, so as not to touch the PipeWire toggle.
- **A fixed footer tail on every tab:** `a agent prompt` just before
  `? help`, and like it never dropped for width. Kenny, 7 December 2026:
  with the key only in `?` it was not easy to find. Until then it had no
  footer hint. The hint comes from `KEYMAP` (`keys::tail_hint`) and shows
  only where the key works: not in the route picker, where it is not bound
  and, while filtering, types a letter; not while a 48V or unity confirm is
  armed, when the footer is the confirm prompt (`a` there cancels it, then
  copies). The help overlay keeps its own `a agent prompt`. The footer
  shows the lower case, what a person tries first.
  What it costs, with a card (without one the same): at 80 columns the
  I/O tab drops `Space toggle` and the Matrix tab drops `q quit`; at 95
  columns the I/O tab drops `q quit`. The other tabs drop nothing. The
  shorter word `agent` was weighed: it saves only `q quit` (Matrix at 80,
  I/O at 95), not `Space toggle`, and says less, so the hint keeps
  "agent prompt".
- **OSC 52, written to the terminal the TUI already draws in**, only when
  stdout is a terminal. Why: it is terminal-general (no Wayland or X11
  clipboard program, nothing Omarchy provides), it starts no helper
  process, and it needs no new crate (crossterm's `osc52` feature would
  add `base64`; the encoder is a dozen lines with RFC 4648's vectors as its
  test). Write-only: never the query form.
- **The honest limit.** Nothing tells the TUI whether the terminal honoured
  it. The pop-up says "Sent to the terminal's clipboard.", never "copied",
  and shows the text to select by hand. Seen working in foot (Kenny pasted the exact prompt, 7 December
  2026, one machine). ⚠ Other terminals not checked.

## PipeWire graph (Tab 5)

Tab 5 shows, read-only, the PipeWire state upstream of the Scarlett that
changes levels without touching the interface. Healthy state adds only the
profile line. Background: [issue #38](https://github.com/kinggs/scarlett-tui/issues/38).

Kenny ruled on these on 1 December 2026.

| Topic | Ruling |
|---|---|
| Profile | Always shown as plain text on the body's first line; never judged. Stereo and surround profiles are legitimate choices. |
| Volume | Above 100% is the Caution state with percent and dB: `▲ 107% (+1.8 dB)`. Below 100% is Secondary text: `80% (-5.8 dB)`. 100% shows nothing. |

Kenny ruled on these later on 1 December 2026, after reviewing the first
build. Each confirmed what was built; the reasons are in the notes below.

| Topic | Ruling |
|---|---|
| Mute | A muted sink or stream shows the plain word `muted` (Secondary), before any volume. |
| Which channel | The shown volume is the loudest channel. A cut on one side alone shows nothing. |
| Capture | The Scarlett's own capture (source) volume is not shown. Streams recording from it still get their tag. |
| Indirect streams | Streams that reach the Scarlett through a filter-chain or loopback node are not traced; only direct links count. |
| 100% | Judged at the whole percent shown, so 99.8% and 100.4% show nothing. |
| Channel map | No channel-map warning. Why: "No channel-map warning" below. |

At 95×30, with the sink at 80% and a stream at 107%:

```
┌ PipeWire graph · Scarlett links · software, not stored on the interface ────────────────────┐
│profile Pro Audio · sink 80% (-5.8 dB)                                                       │
│ID      Type       Output Port                    Input Port                 Volume          │
│#106    device     Example App:output_FL      →   Scarlett Out:playback_FL   ▲ 107% (+1.8 dB)│
│#107    device     Example App:output_FR      →   Scarlett Out:playback_FR   ▲ 107% (+1.8 dB)│
```

- **Where.** The profile and each Scarlett sink's volume share the body's
  first line. A stream's volume is a `Volume` column on each of its links to
  the Scarlett, playback or capture. The column appears only when a row in
  view has something to show.
- **Width.** The profile name is truncated with `…` first and the port names
  give way next, so a volume tag is never cut. A card with more than one sink
  names each one (`sink pro-output-1`).
- **Muted.** First built without a ruling, as the simplest unambiguous
  form; Kenny ruled to keep it (table above).
- **Loudest channel.** Chosen because the caution is about clipping, and the
  loudest channel is the one that clips. The cost, accepted in the ruling: a
  balance cut on one side is hidden.
- **Numbers.** PipeWire stores linear gain; `wpctl` and `pactl` show its cube
  root as the percentage. dB is 20·log10(linear), which is 60·log10(percent
  / 100). The gain is the node's `volume` times its loudest
  `channelVolumes` entry. 100% is judged at the whole percent the label
  shows, so 99.8% shows nothing. Checked on one machine: a stream at linear
  0.994406 reads `65414 / 100% / -0.05 dB` in `pactl` and `1.00` in `wpctl`,
  and these formulas give 99.8% and −0.05 dB.
- **Source.** One `pw-dump` per refresh, at the same moments as `pw-link`
  (start, entering the tab, `r`, `c`, after a disconnect), with a 1 s
  timeout. The card's PipeWire device is the one whose `api.alsa.card` is
  the ALSA card number (by Focusrite name only when no number is given); its
  nodes carry its `device.id`. Link ids are the ones `pw-link -I` prints.
  When `pw-dump` is missing, fails, times out or prints an unknown shape,
  the tab is drawn exactly as before. When `pw-link` gives no answer, the
  tab says PipeWire is not available, the last links are dropped (so `x`
  has nothing to act on), `f` does nothing, and the next refresh that
  succeeds brings everything back.
- ⚠ Volumes other than 100%, mute, a second sink and non-Pro profiles are
  tested only on edited fixtures. The live machine had Pro Audio and every
  Scarlett volume at 100%.

**No channel-map warning.** The issue asked for a caution when a stream's
channel map does not match the sink's. It was investigated on 1 December
2026 and not built, because the data cannot say when a mismatch is wrong.
Kenny accepted this the same day (rulings table above):

- A link carries no channel positions. Each one joins one mono port to one
  mono port (`mediaSubtype: "dsp"`).
- A stream's `Format` param holds the positions the application sends; its
  `PortConfig` param holds the positions it converts to for its links. When
  they differ, PipeWire's channel mixer is remixing. That is visible, but
  it is also every legitimate up- or downmix: mono to stereo, stereo to a
  4.0 sink, 5.1 to stereo. A warning would fire on all of them.
- On Pro Audio the sink's positions are `AUX0`…`AUXn`. Streams are linked to
  them in order with no remix, so a stream's `[FL, FC, FR, RC]` lands on
  outputs 1 to 4 and nothing in the graph records that as a mismatch.
- ⚠ The 4-channel case from the issue was not reproduced: doing so means
  creating a stream on a machine in use. What a stream with the wrong map
  looks like in `pw-dump` is not yet seen.

## Colour-free modes

- `NO_COLOR` (any non-empty value), `TERM=dumb` and `--no-color` drop all
  colour and keep modifiers (bold, dim, reversed), glyphs and badges' words.
- `--ascii` swaps the glyphs for the fallbacks in the table above.
