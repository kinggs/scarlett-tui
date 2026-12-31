# Releasing

**Status: built, not yet run (1 December 2026).** No release has been cut.
A `v*` tag pushed by the maintainer runs
[`.github/workflows/release.yml`](../.github/workflows/release.yml), which
checks the tag, builds, checks and attests every file, makes a GitHub
release and, for a full release, fast-forwards `stable`. The `stable`
branch does not exist yet; the first full release creates it. The first
release is [issue #50](https://github.com/kinggs/scarlett-tui/issues/50).
⚠ Nothing in the workflow has run on GitHub yet. Its refusals, the archive,
the checksums and the glibc check have run locally (`make check-release`);
the builds in the container, the attestation, `gh release create` and the
move of `stable` are proven only by the first dry run and the first tag.

Only the maintainer pushes a release tag.

## The `stable` branch

**Ruling.** Day-to-day work stays on `main`. A `stable` branch moves only at
a release, by fast-forward to the release tag. It becomes the repository's
default branch when the panel is listed on the Omarchy plugin marketplace.

**Why.** Plugin users get whatever the default branch holds; release tags
alone do not reach them. Read in Omarchy's own scripts on 1 December 2026:

- `omarchy plugin add` runs a plain `git clone -- "$url"`
  (`/usr/share/omarchy/bin/omarchy-plugin-add`), which checks out the
  remote's default branch.
- `omarchy plugin update` runs `git fetch origin HEAD`, the remote's default
  branch, then `git merge --ff-only FETCH_HEAD`, and gives up with "cannot
  fast-forward" otherwise (`/usr/share/omarchy/bin/omarchy-plugin-update`).

With `main` as the default branch, every merge would ship the panel to users
while the binary changes only at a release.

**Consequences.**

- Pull requests still target `main`. The CI job "Pull request targets
  main, not stable" (`.github/workflows/ci.yml`) fails any pull request
  into `stable`.
- A fresh clone lands on `stable`; contributors switch to `main`.
- `stable` only ever fast-forwards, because `omarchy plugin update` refuses
  anything else. Never rebase, reset or force-push it.

### What the default branch changes on GitHub

GitHub ties everyday behaviour to the default branch. Once that is `stable`:

| GitHub's behaviour | What this repository does about it |
|---|---|
| A new pull request, in the browser or from `gh pr create`, is aimed at the default branch | Choose `main` (`--base main`). CI fails a pull request into `stable`; changing its base to `main` fixes it. `CONTRIBUTING.md` and the pull request template say so |
| "Closes #N" closes its issue only when the commit reaches the default branch | Issues are closed when the pull request merges into `main`, by the maintainer or the agent that opened it (Kenny's ruling, 1 December 2026), so the issue list shows what is left to build, not what is left to release |
| Dependabot opens its pull requests against the default branch | `.github/dependabot.yml` names `target-branch: main` |
| Issue forms, the pull request template, `SECURITY.md` and the README a visitor sees are read from the default branch | A change to any of them takes effect at the next release. Visitors read install steps that match the published release |
| A fork or fresh clone checks out the default branch | Branch from `main` (`git switch main`). `stable` is always an ancestor of `main`, so a branch started from `stable` by mistake still merges cleanly |
| `cargo install --git` and `omarchy plugin add` take the default branch | Both get released code, which is the point |

⚠ The first four rows are GitHub's rules as documented, not yet seen on
this repository: `stable` does not exist before the first full release.

### The switch

Done once by the maintainer, after `v0.1.0` has created `stable` and before
the marketplace submission. An agent may prepare and check; the settings
are the maintainer's.

1. `stable` exists and is at the release tag (the check in
   [Cutting a release](#cutting-a-release)).
2. Add the branch ruleset on `stable`
   ([Repository settings](#repository-settings)).
3. Make `stable` the default branch (Settings, General, Default branch, or
   `gh repo edit kinggs/scarlett-tui --default-branch stable`).
4. Check: `gh repo view kinggs/scarlett-tui --json defaultBranchRef` says
   `stable`; a fresh `git clone` lands on the release commit; an open pull
   request still has `main` as its base.
   - **Check which branches each ruleset now covers.** A ruleset whose
     target is "Default" follows the default branch. On 3 December 2026
     the "Protect main" ruleset targeted it: at the switch `main` lost its
     protection, and `stable` gained "pull request required", which would
     have stopped the next release moving it. Fixed the same hour by
     targeting `main` by name.
     `gh api repos/kinggs/scarlett-tui/rules/branches/main` and the same
     for `stable` list the rules that apply: `main` has `deletion`,
     `non_fast_forward`, `pull_request` and `required_status_checks`;
     `stable` has `deletion` and `non_fast_forward` only.
5. Check Dependabot's next pull request has `main` as its base.
6. Local clones: `git remote set-head origin --auto` updates
   `origin/HEAD`. Nothing here reads it: the fast gate compares against
   `origin/main` by name.

To undo: make `main` the default branch again. Nothing else depends on it.

Done on 3 December 2026, after `v0.1.0`: the default branch is `stable`, a
fresh clone landed on the release commit, the open pull request kept
`main` as its base, and `omarchy plugin validate` passed in that clone.
⚠ Step 5 (Dependabot) waits for its next pull request.

## This may change

Following a branch is a stopgap.

- Omarchy's planned hosted registry,
  [omacom/omarchy-plugin-registry](https://github.com/omacom/omarchy-plugin-registry),
  publishes immutable, checksummed packages and would replace following a
  branch. ⚠ It has no launch date.
- The marketplace is
  [omacom/omarchy-plugin-marketplace](https://github.com/omacom/omarchy-plugin-marketplace)
  (site: [plugins.omarchy.org](https://plugins.omarchy.org)).
- The upstream manual page on shell plugins:
  [manual/32-shell-plugins.md](https://github.com/omacom/omarchy/blob/quattro/manual/32-shell-plugins.md).
- ⚠ These facts were read on 1 December 2026.

Considered and not chosen:

- Keep `main` always shippable: every merge would still reach plugin users
  before the matching binary exists.
- Release on `main` and develop on `dev`: moves every contributor and pull
  request off the branch they expect.
- A separate plugin repository: splits one interface that changes together
  across two trackers and two CIs.

## The release contract

The interface is adopted from the sister project pocket-instruments'
process, not its recipes (Kenny's ruling, 1 December 2026):

- A `v*` tag, pushed only by the maintainer, starts the release.
- The workflow refuses a tag that does not match `Cargo.toml` and
  `manifest.json`, or a `CHANGELOG.md` with no section for it.
- On pull requests that touch release files, a dry run does everything
  except publish.
- The Linux binaries are built in an old-glibc image in CI and checked for
  the glibc version they ask for.
- Every file gets a checksum and a build attestation.

### What a release holds

| File | Made by | Checked by |
|---|---|---|
| `scarlett-tui-x86_64-unknown-linux-gnu-<tag>.tar.gz` | the `build` job on `ubuntu-24.04`, in an `ubuntu:22.04` container pinned by digest | `cargo test --locked` in the same container; `release.sh glibc`: asks for nothing past `GLIBC_2.35`, links only glibc, `libgcc_s` and `libasound.so.2`; the binary from the archive prints `scarlett-tui <version>` and runs `--list` and `--agent-brief` with exit 0 |
| `scarlett-tui-aarch64-unknown-linux-gnu-<tag>.tar.gz` | the same job and image on `ubuntu-24.04-arm` | the same checks, on arm64 |
| `scarlett-tui_<version>_amd64.deb`, `scarlett-tui-<version>-1.x86_64.rpm` | the same `build` job, by `release.sh packages` (nfpm 2.49.2, `nfpm.yaml`), from the very binary the archive holds | installed, run and removed in clean containers ([The install tests](#the-install-tests)) |
| `scarlett-tui_<version>_arm64.deb`, `scarlett-tui-<version>-1.aarch64.rpm` | the same, on `ubuntu-24.04-arm` | the same checks, on arm64 |
| `scarlett-tui-<version>-1-x86_64.pkg.tar.zst` | the same, on `ubuntu-24.04` only | the same checks, on Arch ([The Arch package](#the-arch-package)) |
| `SHA256SUMS` | `release.sh files`, over exactly the two archives, two `.deb`, two `.rpm` and the Arch package | `sha256sum -c` as written |

Changed 31 December 2026: the Arch package is new, so a release holds seven
files and `SHA256SUMS`; `v0.1.2` has six. Changed 30 December 2026: until then a release held exactly the two archives
and `SHA256SUMS`; `v0.1.1` and older have no packages.

Each archive holds one folder of its own name, with `scarlett-tui`,
`LICENSE`, `README.md`, `CREDITS.md`, `CHANGELOG.md` and
`THIRD-PARTY-LICENSES.txt` (the licence texts of the Rust crates linked into
the binary, written by `cargo-about` 0.9.3 from `Cargo.lock`;
`scripts/about.toml` and `scripts/about.hbs`). For a release, `<tag>` is
`v<version>`, which is `cargo binstall`'s default
(`{ name }-{ target }-v{ version }{ archive-suffix }`, binary at
`{ name }-{ target }-v{ version }/{ bin }`). `Cargo.toml` states the same
templates in `[package.metadata.binstall]`, and `release.sh archive` refuses
when the archive's name or its folder no longer matches them. (Until
30 December 2026 this said `Cargo.toml` needs no such section, because the
default matches.) ⚠ Not tried with `cargo binstall` until the
crate is on crates.io. The archives are byte-for-byte reproducible from the
same commit and binary (fixed order, owner, times and gzip header).

Every file, `SHA256SUMS` included, has a build attestation
(`actions/attest`, which `actions/attest-build-provenance` v4 now wraps).

### The `.deb` and the `.rpm`

One file, [`nfpm.yaml`](../nfpm.yaml), describes both (and
[the Arch package](#the-arch-package)), and `release.sh packages` builds them with nfpm in the `build` job, right after
the glibc check.

- **Contents.** `/usr/bin/scarlett-tui`,
  `/usr/share/applications/Scarlett TUI.desktop`, the licences
  (`/usr/share/doc/scarlett-tui/` in the `.deb`, with `LICENSE` as
  `copyright`; `/usr/share/licenses/scarlett-tui/` in the `.rpm`) and
  `README.md`, `CHANGELOG.md` and `CREDITS.md` in
  `/usr/share/doc/scarlett-tui/`. No maintainer scripts, no services, no
  configuration files.
- **What they depend on.** `.deb`: `libasound2 (>= 1.0.16)`,
  `libc6 (>= 2.34)`, `libgcc-s1`. `.rpm`: `libasound.so.2()(64bit)`,
  `libc.so.6(GLIBC_2.34)(64bit)`, `libgcc_s.so.1()(64bit)`. The glibc
  version is the newest symbol version the binary asks for, which
  `release.sh packages` reads from the binary and then looks for in both
  files; 2.34 is 0.1.2's.
- **The `.rpm` names libraries, never packages.** These are the words
  rpmbuild writes, and the distributions' own packages provide them:
  `libasound.so.2()(64bit)` is in `alsa-lib` on Fedora and RHEL and in
  `libasound2` on openSUSE. `(64bit)` is part of the name on aarch64 too
  (read from glibc's own provides on Fedora 45, AlmaLinux 9 and Leap 16.0
  for arm64). `release.sh packages` refuses anything else in the list.
- Correction (31 December 2026): until then the `.rpm` asked for `alsa-lib`,
  `glibc >= 2.35` and `libgcc`, and the `.deb` for `libc6 (>= 2.35)`: the
  workflow's `GLIBC_FLOOR`, "so it cannot differ from the one the binary was
  checked against". The floor is the most the binary may ask for, not what it
  does ask for. The published 0.1.2 `.rpm` therefore refuses RHEL 9 (glibc
  2.34), where its binary runs, and it does not install on openSUSE, where
  nothing provides `libgcc`.
- **The version on `libasound2` matters; never drop it.** Ubuntu 24.04 has
  no package of that name: `libasound2t64` provides it with a version, and
  `liboss4-salsa-asound2` provides it without one. With a plain
  `libasound2`, `apt-get install` on `ubuntu:24.04` chose the second, `ldd`
  found every library, and the program stopped with
  `undefined symbol: snd_ctl_event_free` (seen 30 December 2026). 1.0.16 is
  the version Debian's symbols file gives for the functions the program
  calls.
- **What they only suggest.** The programs `scarlett-tui` runs when they are
  there: `pipewire-bin` and `alsa-utils` (`.deb`), `/usr/bin/pw-link` and
  `alsa-utils` (`.rpm`). The path stands for `pipewire-utils` on Fedora and
  RHEL and `pipewire-tools` on openSUSE; `dnf` and `zypper` both find the
  package by it. `alsactl` has no such path: it is in `/usr/bin` on Fedora
  45 and in `/usr/sbin` on RHEL. Suggested, not recommended, because apt and dnf
  install what is recommended, and installing a mixer must not bring
  PipeWire to a machine that runs something else.
- **A candidate's version** is `0.1.2~rc.1` inside the package: `~` sorts
  before the release in both formats, so the release upgrades it. A hyphen
  in the suffix becomes a dot (the dry run is `0.1.2~dry.run`), because a
  hyphen starts the package's revision.
- **A candidate's file name** keeps the tag's spelling
  (`scarlett-tui_0.1.2-rc.1_amd64.deb`), never a `~`. GitHub's REST
  documentation says it renames an asset whose name has special characters,
  and other projects report `~` stored as `.`; the draft check would then
  find a file missing. ⚠ Not tried on this repository.
- **Reproducible from the same binary.** nfpm takes every time from
  `SOURCE_DATE_EPOCH`, and `nfpm.yaml` fixes the `.rpm`'s build host, which
  is otherwise the machine's name. Two builds from one binary gave
  identical `.deb` and `.rpm` files, and `make check-release` compares them
  when nfpm is installed. Two x86_64 builds of
  one commit, in two fresh containers of the build image, also gave the same
  binary. ⚠ Not checked for aarch64, or between two runs on GitHub.
- **The packages are not signed** with a GPG key. The build attestation and
  `SHA256SUMS` say where a file came from. They reach no apt or dnf
  repository, so a new version is a new download.
- **nfpm's version** is in `mise.toml` and, with a SHA-256 for each
  architecture, in `release.yml`. `release.sh nfpm-pin` refuses when the two
  versions differ. To move it, change both, and take the two hashes from the
  new release's `checksums.txt`.

### The Arch package

Ruling (Kenny, 31 December 2026): each release carries a pacman package,
installed with `pacman -U`. AUR account registration has been closed
since at least 3 December 2026, with no date for its return, so Arch and Omarchy had no package
route. `release.sh packages` builds it with nfpm's `archlinux` packager,
from the same `nfpm.yaml` and binary as the other two.

- **x86_64 only.** The official `archlinux` image has no arm64, and no file
  is published that the gate has not installed and started.
  `release.sh name pkg` refuses another target.
- **Its name is `scarlett-tui`**, as the AUR source recipe's is. How it
  stands beside the two recipes is in
  [packaging/aur/README.md](../packaging/aur/README.md).
- **Contents.** The `.rpm`'s files in the `.rpm`'s folders. No install
  script.
- **What it depends on.** `libasound.so=2-64`, `libgcc_s.so=1-64` and
  `glibc>=2.34` (the version read from the binary, as above). The first two
  are the words Arch's own packages provide: `alsa-lib` and `libgcc`
  (`pacman -Si`, 31 December 2026). They outlive a move between packages:
  `libgcc_s.so.1` once came in `gcc-libs`, which today only depends on
  `libgcc`. `glibc` provides no such word, so it is named. `release.sh
  packages` refuses anything else in the list. Optional: `pipewire` and
  `alsa-utils`.
- **A candidate's version** is `0.1.2rc.1` inside the package, not
  `0.1.2~rc.1`: pacman gives `~` no meaning and sorts it after the release
  (`vercmp 0.1.3~rc.1 0.1.3` prints 1), and a hyphen is not allowed. Letters
  straight after the number sort before it. A suffix that starts with a
  digit gets `pre` in front, or `v0.1.2-1` would become `0.1.21`. The file
  name keeps the tag's spelling, as the others do.
- **It carries no signature.** pacman accepts an unsigned local file by
  default; the build attestation says where it came from. It is no
  repository, so `pacman -Syu` never updates it.
- **Its description** in `pacman -Qi` is `nfpm.yaml`'s two paragraphs on one
  line, because pacman's description is one line and nfpm joins them.

What was run on 31 December 2026: the released 0.1.2 x86_64 binary, packaged
as `v0.1.2` and as `v0.1.2-rc.1`, passed `package-test.sh` on
`archlinux:base` with rootless podman; the second upgraded to the first; with
a Scarlett 4i4 (3rd Gen) passed in, `--list` and `--json` read it. Two builds
from one binary gave the same file. ⚠ The workflow job itself is proven only
by the next dry run.

### The install tests

The `packages` job runs
[`scripts/package-test.sh`](../scripts/package-test.sh) on every file, in a
clean container, on every run, and `publish` needs it: a published release
is final, so a package that does not install must stop the run first.

| Image | File | x86_64 | aarch64 |
|---|---|---|---|
| `debian:bookworm-slim` (Debian 12, glibc 2.36) | `.deb` | yes | yes |
| `ubuntu:24.04` | `.deb` | yes | yes |
| `fedora:45` | `.rpm` | yes | yes |
| `almalinux:9` (RHEL 9's rebuild, glibc 2.34) | `.rpm` | yes | yes |
| `opensuse/leap:16.0` | `.rpm` | yes | yes |
| `archlinux:base` | the Arch package (since 31 December 2026) | yes | no: the image is amd64 only |
| `archlinux:base` | the archive's binary, no package | yes | no: the image is amd64 only |

AlmaLinux 9 and openSUSE were added on 31 December 2026. AlmaLinux 9 has the
oldest glibc a package installs on; openSUSE has other package names and
`zypper`. Leap 16.0 is the oldest supported Leap (16.1 came out in November
2026). Tumbleweed is not in the list: its repository changes every few days,
away from any pinned image, and a failure there would block a release for a
reason that is not this project's. Try it by hand.

In each: the distribution's own tool installs the file; the expected files
are in the package's list; `ldd` misses nothing; `--version` prints the
release's version; `--list` and `--list --json` exit 0; `--json` exits 1
with a disconnected `state`, which is what [JSON.md](JSON.md) gives for no
card; the TUI starts in a pseudo-terminal, ends with exit 0 on `q` and
leaves the terminal as it was; the package is removed, its files are gone,
and an event log that was in the home folder is still there.

The package is installed before the tools the checks need (`jq`, `script`),
so nothing they bring can hide a dependency the package forgot.

By hand, from the repository, with files in `dist/`:

```sh
podman run --rm -v "$PWD:/repo:ro" -v "$PWD/dist:/dist:ro" docker.io/library/ubuntu:24.04 \
  bash /repo/scripts/package-test.sh deb /dist/scarlett-tui_0.1.2_amd64.deb 0.1.2
```

With a Focusrite interface attached to that machine the container still sees
it in `/proc/asound`, and the script expects exit 3 (`device_missing`) from
`--json` instead. A binary built outside the old-glibc image asks for a
newer glibc, and apt or dnf installs it but it does not start. On an x86_64
machine that has pulled an image for arm64 before, podman may take that one:
add `--platform linux/amd64` (seen 31 December 2026; the first output line
names the architecture).

What was run on 30 December 2026, with rootless podman and a binary built in
the `ubuntu:22.04` image: all four images on x86_64, and Debian 13 and
Ubuntu 22.04 once.
The three aarch64 rows ran too, with a binary built in the same image, but
under qemu emulation on an x86_64 machine. ⚠ The `packages` job itself, and
arm64 hardware, are proven only by the first dry run on GitHub. ⚠ No package
was tried with an interface attached.

On 31 December 2026, with the released 0.1.2 binaries packaged again by the
corrected `nfpm.yaml`, all passed: on x86_64 Fedora 45, AlmaLinux 9 and 10,
openSUSE Leap 16.0 and 16.1, Tumbleweed, Debian 12, Ubuntu 22.04 and 24.04;
on aarch64, under qemu, the five package images above. On x86_64 each
package also ran `--list` and `--json` against a Scarlett 4i4 (3rd Gen)
passed into the container. ⚠ RHEL and Rocky themselves were not tried.

### What the workflow refuses

All in [`scripts/release.sh`](../scripts/release.sh). Each refusal is planted
one at a time and shown refused by
[`scripts/release-test.sh`](../scripts/release-test.sh), which
`make check-release` runs (part of `make check` and `make test`, so of CI),
and every dry run runs again with that run's own x86_64 binary.

Before anything is built:

- a tag that is not `v<version>` or `v<version>-<pre>` (a SemVer
  pre-release: dot-separated letters, digits and hyphens), where
  `<version>` is the one `Cargo.toml`, `Cargo.lock` and `manifest.json`
  all carry, as `MAJOR.MINOR.PATCH`;
- a release tag `v<version>` with no `## [<version>]` section in
  `CHANGELOG.md`, or an empty one;
- a pre-release tag with neither `## [<version>-<pre>]` nor
  `## [<version>]`: a release candidate's notes are the release's own;
- a tag whose commit is not on `main`.

After the build:

- a binary that asks glibc for a version newer than the floor, links
  `libasound` other than dynamically, or links anything beyond glibc,
  `libgcc_s` and `libasound`;
- an archive whose name or folder is not the one `Cargo.toml`'s
  `[package.metadata.binstall]` templates give;
- an `.rpm` or an Arch package that depends on anything but a library's
  soname (and `glibc`, on Arch), or any package that does not ask for exactly the glibc its binary asks for;
- packages built by an nfpm other than the pinned one, or a workflow and
  `mise.toml` that name different ones;
- an Arch package for anything but x86_64, or one whose name, version or
  architecture inside is not the release's;
- a crate that `cargo publish --dry-run --locked` does not package and build;
- a package or an archive that fails its install test
  (`scripts/package-test.sh`, a job of its own);
- any set of files but the two archives, the two `.deb`, the two `.rpm` and
  the Arch package (until 30 December 2026: but the two archives);
- a draft release whose files, downloaded again from GitHub into an empty
  folder, are not exactly the ones built: a file missing or added, a
  `SHA256SUMS` that differs by a byte, or a file that fails
  `sha256sum -c` (`release.sh same`). The run fails and the draft stays
  unpublished for the maintainer
  ([Draft, check, then publish](#draft-check-then-publish));
- moving `stable` other than by fast-forward;
- publishing the crate for any tag but `v<version>`, asking crates.io about
  another version than `Cargo.toml`'s, or going on when its answer is not
  the crate's index. These come after the release is published and do not
  undo it.

The maintainer-only rule is not checked by the workflow: anyone who can push
a tag to this repository can start a release. See "Repository settings"
below.

### Dry runs

A pull request that touches `release.yml`, `scripts/release*.sh`,
`scripts/package-test.sh`, `nfpm.yaml`, `packaging/scarlett-tui.desktop`,
`scripts/about.*`, `Cargo.toml`, `Cargo.lock` or `rust-toolchain.toml`,
or a run by hand (Actions, Release, "Run workflow"), is a dry run. It uses
the tag `v<version>-dry-run`, takes its notes from Unreleased if it has a
line and otherwise from the newest released section, builds and checks
both archives and all five packages, installs each in its containers, packages the crate (`cargo publish
--dry-run`), writes `SHA256SUMS` and the notes, runs every refusal, and
reports whether `stable` could fast-forward to the commit. It does not
attest, publish, tag or move `stable`. `CHANGELOG.md` is not in the list,
because nearly every pull request touches it; after the changelog fold,
run the dry run by hand.

The draft check runs on a dry run only on a local copy of the files it
built (`release.sh same dist <copy>`): that proves the comparison runs on
real archives, and `scripts/release-test.sh` shows each fault refused. A
dry run does **not** cover the GitHub half: creating the draft
(`gh release create --draft --verify-tag`), downloading it
(`gh release download`), publishing it (`gh release edit --draft=false`),
Latest, or the run token's access to a draft. That is proven only when
the maintainer pushes the next release-candidate tag; the candidate steps
below say what to look at.

### Why it is built this way

- **Native runners, one old image.** Each architecture builds on its own
  GitHub runner (`ubuntu-24.04` and `ubuntu-24.04-arm`) inside the same
  `ubuntu:22.04` image. No cross-compiler, no foreign-architecture ALSA
  headers, no `cross` or zig: the image's own `libasound2-dev` serves each
  architecture, and the binary links `libasound` dynamically, as
  `AGENTS.md` requires. A container, not the `ubuntu-22.04` runner image,
  so the build environment is pinned by digest and outlives GitHub's
  retirement of that runner.
- **The glibc floor is 2.35** (Ubuntu 22.04; Debian 12 has 2.36, Fedora 36
  has 2.35). The terminal UI already needs kernel 6.7 or newer, so nothing
  older is lost in practice. A local build on a current Arch asks for
  `GLIBC_2.39`, which the check refuses. The floor is a limit for the build,
  not what the packages require: 0.1.2's binaries ask for 2.34 on both
  architectures, so RHEL 9 runs them (31 December 2026). ⚠ What the container build asks
  for is measured by the first dry run (it is printed in the run's
  summary). Ubuntu 22.04's standard support ends in April 2027; moving to
  `debian:12` then raises the floor to 2.36.
- **cargo-about** writes the licence file. It is the release binary of a
  pinned version, checked against its SHA-256 in the workflow. It runs once,
  for both targets (`scripts/about.toml` names them), and its accepted
  licences are `deny.toml`'s allow list.
- **`stable` moves through the API with `force` off**, after the script's
  own fast-forward check, so GitHub refuses a non-fast-forward as well.
  ⚠ Not yet tried: whether the run's token may create or move a branch
  whose commits change `.github/workflows/` (GitHub refuses some of those
  pushes without the `workflows` permission, which the token cannot have).
  If the `stable` job fails for that reason, the release itself is already
  published; move `stable` by hand (below).
- **Actions are pinned by commit**, the version in a comment.

### Draft, check, then publish

Since 8 December 2026 (issue #90) the `publish` job no longer publishes in
one command. It attests the files, creates the release as a **draft**
(`gh release create "$TAG" dist/* --draft --verify-tag`, with the title and
notes), downloads the draft's files into a new, empty folder
(`gh release download`), and runs `release.sh same dist <folder>`: the same
file names, `SHA256SUMS` byte for byte, and `sha256sum -c` passing on the
downloaded copies. Only then does it publish
(`gh release edit "$TAG" --draft=false`, with `--latest` for a full
release, `--prerelease --latest=false` for a candidate). A release or draft
already on the tag stops the job before it creates anything.

**Why.** Immutable releases are on, and immutability takes hold at
publication: once published, a wrong file can never be replaced, only
followed by a new version. Before this, `gh release create` with files
already made a draft, uploaded and published in one command (its own
`--help` says so), with no look at what GitHub stored in between.

**If the check fails**, nothing is published and the job fails loudly
naming the fault. The draft is left for the maintainer to inspect. The
maintainer deletes **the draft release** (Releases, the draft, Delete; or
`gh release delete <tag> -R kinggs/scarlett-tui` while it is still a
draft), never the tag: `--cleanup-tag` is not used, and a tag is not
removed by deleting a draft. Then the failed jobs are re-run
(Actions, the run, "Re-run failed jobs"), which builds a new draft from
the same tag.

What was confirmed, and how (8 December 2026):

- `gh release create --help` (gh 2.x): with files, gh itself creates a
  draft, uploads and publishes in separate requests; "When release
  immutability is enabled ... its protections take effect only when the
  release is published. While the release remains a draft, users and
  workflows with the required permissions can modify it and its assets."
- GitHub's documentation on immutable releases recommends this order:
  create a draft, attach every file, publish. Publishing an immutable
  release also makes GitHub's own release attestation.
- GitHub's REST documentation: "Drafts and prereleases cannot be set as
  latest", so `--latest` is given when publishing, not on the draft; and
  only users with push access see drafts.
- gh's source (`pkg/cmd/release/shared/fetch.go`): `gh release view`,
  `download` and `edit` find a draft by its tag name through GraphQL
  (`release(tagName:)`), beside the REST lookup that returns published
  releases only.
- The build attestations name the files by their SHA-256, not by
  release, so they made before the draft still verify the published
  files, which the check has just shown to be the same bytes.

⚠ Not confirmed until the next release-candidate tag runs it:

- that the run's token (`contents: write`) finds and downloads the draft
  by its tag through gh's GraphQL lookup;
- that `--verify-tag` accepts the pushed tag for a draft;
- that `gh release edit --draft=false --latest` publishes and marks Latest
  in one request (if Latest is not set, the release is still published;
  the maintainer sets it in the release's page);
- that the published release reports `isImmutable: true` (the job prints
  it in the summary).

### Repository settings

For the maintainer, in GitHub's settings. (This list first said "none of
these exist yet". The tag ruleset, "Release tags: maintainer only", was
added on 1 December 2026 before `v0.1.0-rc.1`; the other two wait for the
first full release, which creates `stable`.)

- A tag ruleset on `v*` that lets only the maintainer create, update or
  delete tags, so the maintainer-only rule is enforced at the push. Done.
- A branch ruleset on `stable`: no force pushes, no deletion, and the
  status check "Pull request targets main, not stable" required. If the
  ruleset restricts updates, GitHub Actions needs to be a bypass actor, or
  the `stable` job cannot move it.
- `stable` becomes the default branch at the marketplace listing, not
  before: the steps are in [The switch](#the-switch).

## Cutting a release candidate

For `v0.1.0-rc.1`. In order; each step is a command or a click.

1. **The hold.** A release candidate may be cut before the hold ends
   (Kenny's ruling, 1 December 2026): it is a pre-release, and it leaves
   `stable` alone. Since immutable releases were turned on (after
   `v0.1.0-rc.1`), a published candidate is final too: see "A published
   release is final" below. The full release, crates.io, the
   AUR and the marketplace wait until the morning of Thursday 3 December
   2026 ([issue #5](https://github.com/kinggs/scarlett-tui/issues/5)).
   crates.io waits longest: a published name and version cannot be removed.
   - History: this step first said no tag at all before the hold ends.
2. **The changelog fold**, in a pull request into `main`: rename
   `## [Unreleased]` to `## [0.1.0] - <date>`, fold its "Changed" block
   into "Added" (they describe things never released), leave an empty
   `## [Unreleased]` above it, and add the links at the foot:

   ```
   [Unreleased]: https://github.com/kinggs/scarlett-tui/compare/v0.1.0...HEAD
   [0.1.0]: https://github.com/kinggs/scarlett-tui/releases/tag/v0.1.0
   ```

   `make check`, then merge.
3. **A dry run on `main`**: Actions, Release, "Run workflow" on `main`.
   It must pass, and its summary shows the notes from `[0.1.0]` and the
   glibc each binary asks for.
4. **The publish gate**, on a fresh `main`:

   ```
   git switch main
   git pull --ff-only
   gitleaks git .
   git log -p | grep -nE '/home/[a-z]'
   ```

   No secret, no home path; search `git log -p` the same way for the
   attached device's serial number and the machine's hostname.
5. **The tag**, annotated, on `main`:

   ```
   git tag -a v0.1.0-rc.1 -m "scarlett-tui 0.1.0-rc.1"
   git push origin v0.1.0-rc.1
   ```

6. **Watch the run** (Actions, Release, the run named for the tag). In
   the `publish` job's summary, look for the draft check
   (`same ok: 8 files, ...`; 7 before the Arch package came, 31 December
   2026, and 3 before the other packages, the day before) and then the published release's
   `"isDraft": false`, `"isImmutable": true`: the first candidate after
   8 December 2026 is what proves the draft, download and publish path
   ([Draft, check, then publish](#draft-check-then-publish)). If the draft
   check refuses, nothing is published: delete the draft release, never
   the tag, fix the cause, and re-run the failed jobs. If it
   refuses, nothing is published: delete the tag
   (`git push origin :refs/tags/v0.1.0-rc.1`, then
   `git tag -d v0.1.0-rc.1`), fix the cause in a pull request, and tag
   again. That holds only while nothing was published. Once the run has
   published, fix forward with the next candidate number.
   The `crates-io` job must be green too: it gets a token from crates.io and
   publishes nothing
   ([crates.io follows the release](#cratesio-follows-the-release)).
7. **The checks after**, below. A pre-release does not move `stable`:
   `git ls-remote origin refs/heads/stable` still prints nothing.

## Cutting a release

For `v0.1.0`, after the release candidate passed its checks.

### A published release is final

Immutable releases are on for this repository (Kenny's ruling, 1 December
2026; first used by `v0.1.0-rc.2`). Once a release is published its files
are locked and its tag cannot be moved.

- **Never redo a version.** A fault found after publishing is fixed in the
  next version (`v0.1.1` after `v0.1.0`, `rc.3` after `rc.2`), never by
  deleting and tagging the same number again. ⚠ A release can still be
  deleted, but whether its number could then be used again was not tested;
  treat it as gone.
- **Tag a release only from a commit a candidate has proven.** The last
  release candidate is the real thing under another name: same commit, same
  checks after. If anything changed since the last candidate, cut another
  candidate first.
- The same holds if the project is ever renamed: old releases stay as they
  are, and the new name starts with a new release.
- History: before this, the fallback for a bad release was to delete the
  release and its tag, fix, and tag the same number again.

1. Anything changed since the candidate goes into `## [0.1.0]` by pull
   request first, then another candidate and its checks.
2. The tag, on `main`, at the commit the last candidate proved (first this
   step also allowed a newer commit):

   ```
   git switch main
   git pull --ff-only
   git tag -a v0.1.0 -m "scarlett-tui 0.1.0"
   git push origin v0.1.0
   ```

3. Watch the run. It publishes the release as Latest, then creates `stable`
   at the tag (later releases fast-forward it), and last publishes the
   crate. If only that last job fails, the release stands
   ([crates.io follows the release](#cratesio-follows-the-release)).
4. `stable` is at the tag: the two lines of
   `git ls-remote origin refs/heads/stable 'refs/tags/v0.1.0^{}'` show the
   same commit.
5. The checks after, below.
6. Once the plugin is listed in the Omarchy marketplace: the maintainer
   files its verification form for the new commit
   ([The Omarchy marketplace and each release](#the-omarchy-marketplace-and-each-release)).
7. **The AUR packages follow the release** (agent, by pull request into
   `main`). In `packaging/aur/scarlett-tui-bin/PKGBUILD` and
   `packaging/aur/scarlett-tui/PKGBUILD`: `pkgver` to the new version,
   `pkgrel=1`, and the dated comments. The `-bin` sums are copied from the
   published release's `SHA256SUMS`
   (`gh release download vX.Y.Z -R kinggs/scarlett-tui -p SHA256SUMS`, in
   an empty folder outside the checkout); the source package's sum is the
   SHA-256 of `https://github.com/kinggs/scarlett-tui/archive/refs/tags/vX.Y.Z.tar.gz`,
   downloaded to such a folder and hashed, never run. In the same pull
   request, refresh the container digest in
   `.github/workflows/packaging.yml` and the six of `release.yml`'s
   `packages` job, where Arch's is written twice ([below](#the-packaging-workflows-image)).
   The pull request runs the Packaging workflow; it must pass.
8. **Run the Packaging workflow by hand on `main` after that merge**
   (maintainer: Actions, Packaging, "Run workflow"), and publish to the
   AUR as `packaging/aur/README.md` says.

### The packaging workflow's image

`.github/workflows/packaging.yml` builds in `archlinux:base-devel`, pinned
by digest, and since 30 December 2026 its `copr` job builds in `fedora:45`,
the same digest as `release.yml`'s `packages` job: change both together. Nothing refreshes that pin by itself: Dependabot's
`github-actions` ecosystem updates `uses:` references, GitHub's
documentation says nothing of `container:` images in workflows, and its
`docker` ecosystem reads Dockerfiles, Compose files and Kubernetes
manifests, not workflow files (read 8 December 2026; ⚠ not tried on this
repository). The same holds for the `ubuntu:22.04` digest in
`release.yml`, and since 30 December 2026 for the images of its
`packages` job (`debian:bookworm-slim`, `ubuntu:24.04`, `fedora:45`,
`archlinux:base`; since 31 December also `almalinux:9` and
`opensuse/leap:16.0`).

Those six are refreshed at each release too, in the same pull request
(step 7 above), and when an install test fails on a package index too new
for its image. Each digest is the index digest, which serves both
architectures: the command below with the image's name and tag, the date or
build in the line's comment. (openSUSE's is a Docker manifest list: ask for
`application/vnd.docker.distribution.manifest.list.v2+json` in the `Accept`
header.) When one of the six has changed, that pull
request touches `release.yml`, so it is a dry run and tests the new images;
when none has (31 December 2026, for `v0.1.2`), it runs no dry run. The
Fedora number moves by hand: to the newest stable Fedora when one comes
out, in the image, in the job's `distro` names and in the table above. Debian moves when bookworm is no
longer the oldest Debian supported, and Leap when 16.0 is no longer the
oldest Leap supported (October 2027). AlmaLinux stays at 9 while the
packages are meant for RHEL 9.

Arch is a rolling distribution, so the job starts with the keyring and a
full `pacman -Syu`; the image is only where it starts. An old image keeps
working while that upgrade does. When it fails (a key the old keyring
cannot verify, a package moved, a pacman too old for a new database), the
job fails loudly and publishes nothing; the fix is a new digest, not a
change to the steps. The maintainer or an agent refreshes it at each
release (step 7 above) and whenever that happens: the current index digest
of `archlinux:base-devel` is the `Docker-Content-Digest` header of

```sh
tok=$(curl -fsSL 'https://auth.docker.io/token?service=registry.docker.io&scope=repository:library/archlinux:pull' | jq -r .token)
curl -fsSI -H "Authorization: Bearer $tok" -H 'Accept: application/vnd.oci.image.index.v1+json' https://registry-1.docker.io/v2/library/archlinux/manifests/base-devel
```

(or Docker Hub's page for the tag), written into the `container:` line
with the date in its comment.

**If the `stable` job fails** and the release is published, move it by hand,
fast-forward only (never `--force`):

```
git fetch origin
bash scripts/release.sh stable v0.1.0 origin/stable
git push origin 'v0.1.0^{commit}:refs/heads/stable'
```

For the first release, when `stable` does not exist yet, the second line is
`bash scripts/release.sh stable v0.1.0 -`.

## The checks after a release

In a new, empty folder, for the tag just released:

```
gh release download v0.1.0-rc.1 -R kinggs/scarlett-tui
sha256sum -c SHA256SUMS
gh attestation verify scarlett-tui-x86_64-unknown-linux-gnu-v0.1.0-rc.1.tar.gz -R kinggs/scarlett-tui
gh attestation verify scarlett-tui-aarch64-unknown-linux-gnu-v0.1.0-rc.1.tar.gz -R kinggs/scarlett-tui
gh attestation verify scarlett-tui_0.1.0-rc.1_amd64.deb -R kinggs/scarlett-tui
gh attestation verify scarlett-tui-0.1.0-rc.1-1.x86_64.rpm -R kinggs/scarlett-tui
gh attestation verify scarlett-tui-0.1.0-rc.1-1-x86_64.pkg.tar.zst -R kinggs/scarlett-tui
gh attestation verify SHA256SUMS -R kinggs/scarlett-tui
tar -xzf scarlett-tui-x86_64-unknown-linux-gnu-v0.1.0-rc.1.tar.gz
./scarlett-tui-x86_64-unknown-linux-gnu-v0.1.0-rc.1/scarlett-tui --version
./scarlett-tui-x86_64-unknown-linux-gnu-v0.1.0-rc.1/scarlett-tui --list
```

`--list` runs with a Scarlett attached and names it. Then a line in
[issue #50](https://github.com/kinggs/scarlett-tui/issues/50) with the
release's link and the model `--list` named. (Releases up to `v0.1.1` have
no `.deb` or `.rpm`, and up to `v0.1.2` no Arch package, so those three
lines are for newer tags.) ⚠ The aarch64 archive is
started only by CI until someone runs it on an arm64 machine.

### crates.io follows the release

**From 0.1.3 the release workflow publishes the crate** (Kenny's ruling,
31 December 2026), through crates.io's
[Trusted Publishing](https://crates.io/docs/trusted-publishing): no token is
stored anywhere. A published name and version cannot be removed.

- Correction (31 December 2026): until 0.1.2 this section said the
  maintainer publishes by hand after the release's checks, with a token.
  0.1.2 was published that way. Those steps are now
  [the fallback](#publishing-the-crate-by-hand).

| Run | Job `crate`, before anything is published | Job `crates-io`, last |
|---|---|---|
| A pull request that touches release files, or a run by hand | `cargo publish --dry-run --locked` | Does not run |
| A candidate tag | The same | Gets a token from crates.io and gives it back. Publishes nothing |
| A release tag | The same; a crate that does not package stops the release | Asks crates.io for the version; publishes it, or says `published` when it is already there |

- **A failure in `crates-io` is not a failed release.** It runs after the
  GitHub release is published and `stable` has moved, and undoes neither.
  The run turns red and says so. Re-run the job (Actions, the run, "Re-run
  failed jobs"): it is safe after a publish that worked, because it asks
  crates.io first. Or publish by hand, below. If the `stable` job failed,
  `crates-io` waits: re-run both.
- **Why a candidate never publishes.** Its `Cargo.toml` already has the
  release's version; publishing it would use that version up.
  `release.sh tag` decides (`crate=publish` for `v<version>` alone).
- **Why it publishes with `--no-verify`.** That skips building the package a
  second time. The `crate` job has built it from the same commit, and a
  build here would run every dependency's build script beside the token.
- **The token** lasts 30 minutes, works for this crate only, and
  `rust-lang/crates-io-auth-action` takes it back when the job ends.
- **No GitHub environment.** Without required reviewers it would only stop a
  changed `release.yml` on a branch from getting a token, and whoever can
  push that branch today is the maintainer, who can push the tag too. ⚠
  Worth adding, limited to `v*` tags, once somebody else can push here.
- ⚠ **Not proven yet.** The token exchange needs GitHub's identity on a tag.
  The first candidate after 31 December 2026 proves that crates.io accepts
  this repository and `release.yml` and gives a token. The upload itself is
  proven only by the first release.

#### The maintainer's one-time steps on crates.io

Before the first candidate tag. (Field names read from crates.io's own
source on 31 December 2026 ⚠, not clicked through.)

1. Log in at <https://crates.io> with GitHub. The account needs a verified
   email address and must own the crate.
2. Open <https://crates.io/crates/scarlett-tui/settings>.
3. Under **Trusted Publishing**, click **Add**.
4. Fill in the form:
   - **Publisher**: `GitHub`
   - **Repository owner**: `kinggs`
   - **Repository name**: `scarlett-tui`
   - **Workflow filename**: `release.yml`
   - **Environment name (optional)**: leave it empty
5. Click **Add**. The settings page now lists
   `Repository: kinggs/scarlett-tui` and `Workflow: release.yml`.
6. Push the candidate tag. Its `crates-io` job must be green.

After the first release published this way (the crate's page shows the new
version):

7. On the same settings page, tick **Require trusted publishing for all new
   versions**. From then on crates.io refuses a publish with a token.
8. Open <https://crates.io/settings/tokens> and click **Revoke** beside the
   token made for 0.1.2.

#### Publishing the crate by hand

The fallback, for a release whose `crates-io` job cannot be made to pass.
If step 7 above is done, untick that box first and tick it again after.
From the release's own commit:

```
git switch --detach vX.Y.Z
cargo publish --dry-run --locked
cargo login                       # a token with the scope publish-update (publish-new for a first crate)
cargo publish --locked
git switch main
cargo logout
rm -rf target/package
cargo clean -p scarlett-tui
```

Then, by anyone: `cargo binstall --dry-run --no-confirm scarlett-tui`
resolves the release's archive, and `cargo install scarlett-tui --locked
--root <an empty folder>` builds a binary that prints the version.

- **Why the last two lines.** `cargo publish` and its dry run build the
  packaged copy (`target/package/scarlett-tui-X.Y.Z/`) into this checkout's
  `target/`, and with cargo 1.100 that build took the place of the
  checkout's own debug binary: cargo then called `target/debug/scarlett-tui`
  fresh whatever changed in `src/` or the embedded documents, because its
  fingerprint named the packaged files. Seen on 31 December 2026: after
  the publish, `tests/agent_brief.rs` failed on a branch that had changed
  `docs/JSON.md`, against a binary built from the package. While the
  checkout equals the package nothing shows, and a test of the binary
  could pass against old code. Deleting the packaged copy and the crate's
  build output made the next build honest. ⚠ Seen once, on one machine;
  CI builds from a fresh checkout and is not affected. To try only the dry
  run, `CARGO_TARGET_DIR=<an empty folder> cargo publish --dry-run --locked`
  leaves the checkout's `target/` alone.
- Correction (31 December 2026): a line here said trusted publishing from the
  release workflow is not set up. It is, above.

The channel plan (GitHub Releases, crates.io, AUR, the marketplace) is in
[issue #5](https://github.com/kinggs/scarlett-tui/issues/5).

The panel downloads and installs nothing (Kenny's ruling, 7 December 2026):
it links to the README's install steps and copies them
([PANEL.md](PANEL.md#the-panel-does-not-install-the-binary)). A package is
the long-term route for plugin users. Nothing in the release depends on the
panel any more.

Correction (7 December 2026): this paragraph first said "Plugin users get
the binary in one click (Kenny's ruling, 1 December 2026): a hash-checked
download of this repository's own release, behind a button in the panel
([issue #52](https://github.com/kinggs/scarlett-tui/issues/52)). It builds
on these release files." That ruling was replaced after a marketplace
review on 7 December 2026; the section below is kept as the record.

## What the one-click install checks

**History, not a current rule.** This section describes the one-click
install as it stood from 1 to 7 December 2026, in the words of that time.
On 7 December 2026 Kenny ruled that the panel downloads and installs
nothing, and `scripts/install-binary.sh` and its test were removed. The
reason is in the trust table below: the hash comes from the same release as
the archive, so without the attestation (checked only when `gh` was
installed and logged in) the button checked a download's integrity, not its
origin. The two dead links in it were made plain text.

The panel's **Install TUI** and **Update TUI** run
`scripts/install-binary.sh` (its steps, for
the person: PANEL.md, "Install the binary from the panel"). It installs
the release `v<version>`, where `<version>` is `manifest.json`'s, so the
panel and the binary agree. The release needs nothing new for it, but the
script depends on these staying as they are:

- the archive names and their one top-level folder (above);
- `SHA256SUMS` in `sha256sum`'s format, one line per archive;
- the attestation made by `.github/workflows/release.yml` in a run for the
  tag itself (`refs/tags/v<version>`).

Changing any of these breaks the button for everyone on the old panel, so
the script and `scripts/install-binary-test.sh` change in the same pull
request, and the old names keep working for one release.

**Until `v<version>` is published, the button fails** with "GitHub has no
SHA256SUMS in release v<version> (is v<version> published yet?)". Between
the merge of this button into `main` and the `v0.1.0` release, that is what
a panel following `main` shows. `stable` moves only at a release, so once it
is the default branch a panel never asks for a release that does not exist.
The "update available" state (docs/DESIGN.md) has the same window: once
`main`'s `manifest.json` names a version above the installed binary's, a
panel following `main` offers **Update TUI** before that release is
published, and the click fails with that sentence. ⚠ Read from the code,
not seen.

**Trust.** The hash comes from the release itself, fetched over HTTPS from
`github.com/kinggs/scarlett-tui` only (`--proto =https`, also on
redirects). When `gh` is installed and logged in, the archive's build
attestation must also verify:
`gh attestation verify --repo kinggs/scarlett-tui --signer-workflow kinggs/scarlett-tui/.github/workflows/release.yml --source-ref refs/tags/<tag> --deny-self-hosted-runners`.

| Threat | Hash from `SHA256SUMS` | With the attestation |
|---|---|---|
| A broken or cut-off download | Stopped | Stopped |
| A network attacker, a proxy, a wrong host | Stopped by HTTPS to GitHub, and the hash | Stopped |
| Someone who can edit this repository's releases, replacing an archive and `SHA256SUMS` | **Not stopped** | Stopped, unless they can also run the release workflow on the tag |
| A bad change merged and released by the workflow | Not stopped | Not stopped |
| GitHub itself compromised | Not stopped | Not stopped |

Considered and not chosen:

- **Hashes pinned in the repository** (`omarchy-nearby`'s
  `helper-release.env`). The strongest of the three, because the hash then
  arrives with the plugin's own reviewed `git` history, not with the file.
  But the release workflow cannot write a release's hashes into its own
  tagged commit, so it needs a second commit after every release and either
  a binary tag of its own (nearby's `helper-v1.2.9` under plugin 1.2.15)
  or `stable` moved to that commit instead of the tag. Whether binary
  releases get their own tags is still open on issue #52.
- **Trust HTTPS alone**, as `cargo binstall` does unless the crate
  publishes a signing key ⚠ (from its documentation, not re-read today).
  The `SHA256SUMS` check costs nothing and catches a broken file.

**Immutable releases are on** (1 December 2026), so the files of a
published release cannot be replaced. That narrows the "can edit releases"
row for people without `gh` to a new release, not a changed one.
`v0.1.0-rc.2` reports `isImmutable: true`; `v0.1.0-rc.1`, published before
the setting, does not.

## The Omarchy marketplace and each release

The plugin marketplace lists one checked commit of this repository, not
the repository. So a release is not finished for marketplace users until
the marketplace has checked the new commit. How the listing was first
made is in [LISTING.md](LISTING.md).

Correction (Kenny's ruling, 31 December 2026): this section does not
apply to this repository for now. Kenny withdrew the first submission
that day (the marketplace issue is closed, not approved), because the
panel is moving to its own repository (`kinggs/omarchy-scarlett-panel`,
not yet public) and will be submitted from there. So no listing is
awaiting approval, the first row of the table below no longer holds a
release back, and `v0.1.2` may be released. Its second row never came
into use here: no release was made after a listing. The section stays as
the record of what was learned about the marketplace, and for the panel's
repository to read.

⚠ Read from the marketplace's own documents on 2 December 2026 (its commit
`3366124`: `SUBMISSION.md`, `VERIFICATION.md`). The first row was seen on
3 December 2026: the submission's validation named the head of `stable`.
The second row, a release after listing, is not yet done once; correct
this section the first time it is.

| When | What happens | What to do |
|---|---|---|
| The first submission is open, not yet approved | The bot checked the head of the default branch (`stable`) when the issue opened. If `stable` moves, that check no longer holds and runs again | **Cut no full release.** Candidates (`vX.Y.Z-rc.N`) are safe: they never move `stable` |
| A full release after the plugin is listed | The release workflow moves `stable`. The marketplace shows the plugin as "Update unverified" until the new commit is checked | The maintainer files the marketplace's "Plugin verification" form, choosing "Verify and publish a newer upstream commit", with the full commit hash below |
| A candidate, a merge to `main`, a documentation change | Nothing. The marketplace reads only `stable` | Nothing |

The hash the form asks for is the release's commit, all 40 characters:

```sh
git ls-remote origin refs/heads/stable 'refs/tags/vX.Y.Z^{}'
```

Both lines print the same hash. An agent may print it and draft the form's
text; only the maintainer files it.

**Keep the cost down:**

- **One form per release**, with a wait for a marketplace maintainer each
  time. So group fixes into a release; do not cut one for a change no user
  would notice. The README visitors see is `stable`'s too, so a
  documentation fix reaches them only with a release.
- **Know the scan result before tagging.** The marketplace's Automated
  Security Baseline reads the README and scripts of the exact commit. Run
  its scanner on the candidate's commit before the release tag
  ([LISTING.md](LISTING.md#the-automated-security-baseline) says how it
  was run): a finding after the tag costs another release.
- **A new capability needs accepting again.** The listing was accepted
  with the capabilities `installer`, `remote-build` and `privilege`. A
  change that adds one (a `cargo install` or package-manager line in the
  README adds `package-manager`) is still publishable, and a marketplace
  maintainer must accept the new set. Say so in the form's notes. The
  `installer` capability came from the file names
  `scripts/install-binary.sh` and its test, removed on 7 December 2026, so
  the next scan should no longer report it ⚠ (not yet run on that commit).
- **Never move `stable` by hand to hurry a listing.** It moves only at a
  release.

## Versioning

- The first release is `v0.1.0`. Versions follow
  [SemVer](https://semver.org/spec/v2.0.0.html).
- While the project is 0.x, a breaking change to the JSON interface bumps
  the minor version.
- The JSON protocol number has its own rule:
  [docs/JSON.md, "Version and protocol"](JSON.md#version-and-protocol).
