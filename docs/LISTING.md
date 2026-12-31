# The Omarchy plugin marketplace listing

**Correction (31 December 2026): withdrawn.** Kenny closed the submission
below that day, not approved, because the panel is moving to its own
repository (`kinggs/omarchy-scarlett-panel`, not yet public) and will be
submitted from there, under the same plugin ID. No listing is awaiting
approval, so releases of this repository no longer wait on it
([RELEASING.md](RELEASING.md#the-omarchy-marketplace-and-each-release)).
The rest of this page is the record of the first submission.

**Status: submitted by the maintainer on 3 December 2026, as
[omacom/omarchy-plugin-marketplace#16675](https://github.com/omacom/omarchy-plugin-marketplace/issues/16675);
awaiting a marketplace maintainer's review.** The tags sent were Bar,
Media and System, with Audio suggested. The bot answered within a minute:

- Validation: all five checks passed, "Quattro compatibility passed at
  commit `27f6f8b`", "Ready for listing review".
- Automated security baseline: "Manual review required", no findings, the
  capabilities `privilege`, `remote-build` and `installer`, as the local
  run below had said.

Correction (7 December 2026): after a marketplace review that day, Kenny
ruled that the panel downloads and installs nothing, replacing the one-click
install (issue #52). `scripts/install-binary.sh` and its test, the files
behind the `installer` capability, were removed, and the panel's
**Install TUI** became **Copy install steps** and **Open install page**
([PANEL.md](PANEL.md#the-panel-does-not-install-the-binary)). The draft
below describes commit `27f6f8b` as submitted, and still names the button;
the next commit sent for verification differs there. ⚠ Its scan has not
been run.

Until it is approved, no full release is cut
([RELEASING.md](RELEASING.md#the-omarchy-marketplace-and-each-release)).
The rest of this page is the draft as written before the submission. The
order of the steps is in [RELEASE-DAY.md](RELEASE-DAY.md); only the
maintainer opens the submission.

The marketplace is
[omacom/omarchy-plugin-marketplace](https://github.com/omacom/omarchy-plugin-marketplace)
(site [plugins.omarchy.org](https://plugins.omarchy.org)). Everything below
was read there on 2 December 2026, at its commit `3366124`: `SUBMISSION.md`,
`SECURITY.md` ("Automated Security Baseline"), `VERIFICATION.md`,
`.github/ISSUE_TEMPLATE/submit-plugin.yml`, `registry.json` and the scripts
they name. ⚠ The marketplace changes often; read them again on the day.

## How a listing is made

- A submission is a GitHub issue in the marketplace repository, titled
  `[Plugin]: <name>`, from the "Submit a plugin" form or `gh issue create`
  with the same six headings (`SUBMISSION.md`).
- **The form asks for no commit and no description.** The bot validates the
  repository's **default branch** at its head when the issue opens, and
  records that commit (`listingValidatedCommit`) and branch
  (`listingValidatedBranch`). The listing's public description is
  `manifest.json`'s `description` (at most 500 characters), read at that
  commit.
- Two bot comments follow on the issue: the validation (structure and
  Omarchy Quattro compatibility) and the Automated Security Baseline. A
  marketplace maintainer then reviews and applies `approved-and-verified`,
  which rescans the same commit and publishes. **If the default branch
  moves before that, the validation no longer holds** and has to run again:
  `stable` must not move between the submission and the publication.
- After publication, the catalog refresh reads the default branch's head.
  A newer commit there shows the listing as "Update unverified" until it is
  promoted through the "Plugin verification" form ("Verify and publish a
  newer upstream commit", with the full 40-character SHA). With `stable` as
  the default branch, that is once per release.

## The form, field by field

| Field | Proposed value | Why |
|---|---|---|
| Title | `[Plugin]: Scarlett TUI` | `manifest.json`'s `name` |
| Repository URL | `https://github.com/kinggs/scarlett-tui` | The root URL, no trailing slash, no `/tree/...` |
| Category | `Hardware` | The two Scarlett panels already listed use it (`davidkodar.scarlett`, `io.github.pixdevsapps.scarlett-control`) |
| Tags (one to three) | `bar`, `media`, and a third chosen by the maintainer: `quickshell` or `system` | `bar` and `media` fit. Both other Scarlett listings add `quickshell`; it is a Quickshell QML plugin, but it needs Omarchy's own `qs.Ui` and `qs.Commons`, so `quickshell` may suggest a plain Quickshell setup can load it (README: "Omarchy only") |
| Suggest a missing tag | `audio` | No allowed tag says audio; `media` is the nearest |
| Maintainer notes | The text below | The only free-text field, and the only place for prerequisites |
| Submission checklist | All five, each true (below) | |

**There is no field for requirements or prerequisites.** "Maintainer
notes" ("anything reviewers should know about installation, permissions,
or dependencies") is the nearest, and it is for the reviewers: ⚠ whether
the public listing shows it was not found in the marketplace's code read
today. The public text is `manifest.json`'s `description`.

### Kenny's ruling and where it can go

Kenny's ruling (1 December 2026): the listing names the `scarlett-tui`
binary as a prerequisite and gives clear install steps; if the form has no
such field, the prerequisite goes first in the description.

**Settled, 3 December 2026:** the description was changed before the tag
(pull request #77, proven by `v0.1.0-rc.5`), so the `v0.1.0` listing
carries the prerequisite first, as ruled. What follows is the record of
the choice as it stood on 2 December.

The description is `manifest.json`'s, at the listed commit. `v0.1.0` was
then to be tagged on `660ee17`, whose description was:

> Mixer, routing and live meters for Focusrite Scarlett, Clarett and
> Vocaster interfaces, in the bar.

So that listing could not carry the prerequisite in its description. The
choice put to the maintainer:

- **A. List `v0.1.0` now**, with the prerequisite first in Maintainer
  notes, and change `manifest.json`'s `description` in the next release,
  then promote that commit through the verification form. Until then the
  panel itself names the prerequisite: with no binary it says
  "scarlett-tui is not installed" and shows **Install TUI**.
- **B. Hold the listing until the next release** carries the new
  description.

The description proposed then, and now in `manifest.json` (298 characters;
the limit is 500):

> Needs the scarlett-tui program: the panel's Install TUI button downloads
> the release binary, checks its SHA-256 and installs it to ~/.local/bin.
> For Focusrite Scarlett, Clarett and Vocaster USB interfaces on Linux with
> the kernel's scarlett2 mixer driver. Mixer, routing and live meters in
> the bar.

### Maintainer notes, as drafted

```markdown
**Prerequisite: the `scarlett-tui` program** (MIT, Rust, released from this
repository). The panel runs `scarlett-tui --daemon` and nothing else that
talks to the device. Without the program the panel says "scarlett-tui is
not installed" and shows an **Install TUI** button. On the click, and never
before, `scripts/install-binary.sh` downloads this repository's release
binary for the machine (`x86_64` or `aarch64`) over HTTPS from
`github.com/kinggs/scarlett-tui/releases`, checks its SHA-256 against the
release's `SHA256SUMS` (and its build attestation when `gh` is logged in),
and installs it to `~/.local/bin/scarlett-tui` in one rename. No sudo, no
package installs, and it never replaces a newer binary. Other routes (the
release archive by hand, the AUR, Cargo, a checkout) are in the README's
Install section.

**Hardware:** a Focusrite Scarlett (2nd to 4th Gen), Clarett or Vocaster
USB interface on Linux with the kernel's `scarlett2` mixer driver (kernel
6.7 or newer; the large 4th Gen models use the FCP driver and
`fcp-server`).

**The baseline's capabilities:** `installer` is `scripts/install-binary.sh`
above (and its test); `remote-build` is the README's build-from-source
route, which clones this same repository; `privilege` matches README
sentences saying the project never runs sudo or pkexec, and the check
script that forbids them.

**Ask agent:** the panel's Ask agent button starts the person's default
Omarchy agent with a fixed prompt (run `scarlett-tui --agent-brief`) in
that agent's ask-first mode, with a fixed command this project chooses,
not through Omarchy's `omarchy-agent-prompt`: `codex --sandbox read-only
--ask-for-approval on-request`, `claude --permission-mode manual`,
`copilot` with no allow flag (only when its settings leave the permission
mode at `manual`), or `agy --settings '{"toolPermission":"strict"}'`, in
a folder of its own (`~/Work/scarlett-tui-agent`). For any other agent it
starts nothing and puts the prompt on the clipboard. Ask-first is the agent's own mode:
agents still run what they class as read-only, and saved approvals still
apply. The brief tells the agent to ask before each change and never to
switch on 48V or raise a level itself, as a second safeguard. The button
is hidden until a default agent is set.

**What it writes:** the program in `~/.local/bin` (only on the click), an
event log under `~/.local/state/scarlett-tui/`, and nothing under `/etc`
or `~/.config/pipewire`.
```

### The checklist, item by item

| Statement | True? |
|---|---|
| The repository is public and contains installation and removal instructions. | Yes: README "Add the panel", "Install", "Remove" |
| I have documented the plugin license and any external dependencies. | Yes: `LICENSE` (MIT), README "Requirements" and "Requirements for the panel", `CREDITS.md` |
| I confirm that I own or have permission to submit this plugin and its preview assets. | For the maintainer to confirm. `preview.png` is a screen capture of the panel |
| The plugin does not overwrite user configuration without explicit consent. | Yes: it writes `~/.local/bin/scarlett-tui` only on the **Install TUI** / **Update TUI** click and never over a newer binary ("What this touches") |
| I understand that approval is for listing and is not a security review. | For the maintainer to confirm |

## What the marketplace checks, and this repository

### Structure (the validation comment)

| Check (`SUBMISSION.md`) | This repository |
|---|---|
| Public, at a GitHub repository root URL | Yes |
| One plugin, `manifest.json` at the root | Yes (`AGENTS.md` keeps it there) |
| Root README with installation and removal | Yes |
| Root licence; external dependencies documented | Yes |
| Globally unique ID outside `omarchy.*` | `io.github.kinggs.scarlett-tui`: not in `registry.json`'s 7,217 sources nor its retired IDs (2 December 2026) |
| Optional root preview | `preview.png` |
| Omarchy Quattro compatibility | `omarchy plugin validate .` passes (exit 0, no output) on this machine; the marketplace's own check runs only on the issue ⚠ |

### The Automated Security Baseline

A static scan of the exact commit; it never runs the plugin. Outcomes:
`passed` (nothing found), `review-required` (capabilities only; a
marketplace maintainer accepts them in `approved-and-verified`),
`needs-fixes` (a finding).

**Run on `27f6f8b`, the `v0.1.0` commit:** the marketplace's own scanner
(`scripts/security-baseline.mjs` at its commit `3366124`), run on this
machine against `kinggs/scarlett-tui` at
`27f6f8b65921bbcd585e0a699f30fa412be42454`, read from GitHub. It reported
**`review-required`, no findings**, three capabilities (first run on
`660ee17` on 2 December; run again on `27f6f8b` on 3 December with the
same result). The bot's run on the issue is the one that counts. ⚠ The scanner may change before then.

| Pattern | Kind | Result on `27f6f8b` |
|---|---|---|
| `curl-pipe-shell` (a download run by a shell, or run later unverified) | Finding | Not found |
| `cargo-git-unpinned` (`cargo install --git` without a full `--rev`) | Finding | Not found |
| `remote-git-execution-unpinned` (an external repository built or run unpinned) | Finding | Not found |
| `sudoers-dangerous-passwordless-command` | Finding | Not found |
| `privileged-process-control-from-shared-temp` | Finding | Not found |
| `installer` | Capability | **Detected**: `scripts/install-binary.sh`, `scripts/install-binary-test.sh` (by name) |
| `remote-build` | Capability | **Detected**: README's `git clone https://github.com/kinggs/scarlett-tui.git` (this repository) |
| `privilege` | Capability | **Detected**: README sentences saying the project never runs `sudo` or `pkexec`, and the lines of `scripts/check-plugin.sh` that forbid them. The scanner's negation rule did not exclude these sentences |
| `package-manager` | Capability | Not on `27f6f8b`. A README line such as `cargo install --locked scarlett-tui` adds it (seen when this branch carried one, since taken out). It will apply to the first listing update after the Cargo or AUR routes go into the README |
| `bundled-executable-binary` | Capability | Not found (no ELF in the repository) |
| `service-management` | Capability | Not found |
| `sudoers-modification` | Capability | Not found |

The same scanner run over this branch's working tree (its `packaging/aur/`
PKGBUILDs are scanned too; `docs/` is not) found no finding and the four
capabilities above.

`review-required` is eligible for publication: a marketplace maintainer
accepts the exact capability set. A `passed` result would be "Verified"
without that step; reaching it would mean removing the install script,
which the panel's **Install TUI** needs (Kenny's ruling, issue #52), so it
is not proposed.

## The order on the day

1. `v0.1.0` published; `stable` created at the tag (`27f6f8b`).
2. `stable` made the default branch, and checked
   ([RELEASING.md, "The switch"](RELEASING.md#the-switch)).
3. The submission, by the maintainer. The validation comment must name
   commit `27f6f8b`.
4. `stable` does not move until the listing is published.

The full checklist is [RELEASE-DAY.md](RELEASE-DAY.md).
