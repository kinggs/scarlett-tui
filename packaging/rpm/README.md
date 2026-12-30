# Fedora package, built from source on Copr

[Copr](https://copr.fedorainfracloud.org/) is Fedora's build service for
packages outside Fedora itself. These files let it build `scarlett-tui`
from source, for each Fedora release against that release's own glibc and
`alsa-lib`, and give Fedora users updates through `dnf`.

⚠ **Not published yet.** No Copr project exists: it needs the maintainer's
Fedora account.

This is not the prebuilt `.rpm` on the release page, which holds the binary
the release workflow built. The two have the same name, so one replaces the
other. It is not a Fedora submission either: a Fedora reviewer would still
object to the vendored crates, which the package does not declare as
`bundled(crate(...))`, and to the missing manual page and `%changelog`.

| File | What it does |
|---|---|
| [`scarlett-tui.spec`](scarlett-tui.spec) | The package: `cargo build --release --frozen` with the distribution's Rust and Rust flags, `cargo test --frozen`, the binary, the desktop entry, the docs and the licences. Its `@…@` words are filled in by the Makefile |
| [`.copr/Makefile`](../../.copr/Makefile) | The source RPM: the tree at the commit, every crate in `Cargo.lock` as a second tarball (the RPM build has no network), and the version from `Cargo.toml` |

**The version.** Nothing is bumped here at a release. A candidate's suffix
is on its tag only, so a commit tagged `v0.1.2-rc.1` becomes `0.1.2~rc.1`,
which `dnf` replaces with `0.1.2`. An untagged commit gets `Cargo.toml`'s
version, which may already be a release's: build tags, not `main`.

**The licences.** The `License:` field lists the project's MIT and the
licence expression of each crate linked into the binary. The package
installs that list (`LICENSE.dependencies`) and the licence files each crate
ships, in `/usr/share/licenses/scarlett-tui/`. The field is written by hand:
when a dependency changes, compare it with the list the build log prints.

## The maintainer's steps, once (⚠ none done yet)

Do these after a release whose tag holds `.copr/Makefile`: `v0.1.1` and
earlier do not.

1. Make a [Fedora account](https://accounts.fedoraproject.org/) and log in
   to [Copr](https://copr.fedorainfracloud.org/) with it.
2. Create a project named `scarlett-tui`. Leave "Enable internet access
   during builds" off. Enable these chroots, each for `x86_64` and
   `aarch64`: every current Fedora release (on 30 December 2026: 44 and 45).
   EPEL is optional; see [below](#epel).
3. Add a package named `scarlett-tui`, of type **SCM**:

   | Field | Value |
   |---|---|
   | Clone URL | `https://github.com/kinggs/scarlett-tui.git` |
   | Committish | the release's tag, for example `v0.1.2` |
   | Subdirectory | empty |
   | Spec File | `packaging/rpm/scarlett-tui.spec` |
   | SRPM build method | **make srpm** |
   | Auto-rebuild | on |

4. Start the first build by hand and wait for every chroot to pass.
5. Copy the GitHub webhook address from the project's **Settings →
   Integrations** and **add the package name to its end**, because this
   repository's tags (`v0.1.2`) do not name the package:
   `https://copr.fedorainfracloud.org/webhooks/github/<ID>/<UUID>/scarlett-tui/`.
   The `<UUID>` is a secret: whoever has it can start builds. Never commit it.
6. In this repository's **Settings → Webhooks**, add that address with
   content type `application/json`, "Let me select individual events", and
   only **Branch or tag creation**. A tag builds that tag, whatever the
   Committish field says.

**Two things the webhook does.** It builds when the tag is pushed, before
the release workflow has checked anything. And it builds release
candidates: a Copr user would be offered `0.1.2~rc.1` as an update. To give
users full releases only, leave the webhook out and start each release's
build by hand (step 4, with the new tag in Committish).

## What users type (⚠ once the project exists)

`<owner>` is the Fedora account that owns the project.

```sh
sudo dnf copr enable <owner>/scarlett-tui
sudo dnf install scarlett-tui
```

`pipewire-utils` (`pw-link`, `pw-dump`, `pw-metadata`, `pw-top`) and
`alsa-utils` (`alsactl`) are only suggested, as in the release's `.rpm`:
`dnf` does not install them by itself, and `scarlett-tui` works without
them. On a Fedora desktop both are usually there already.

## Testing a change

CI does this on every pull request that touches `packaging/` or `.copr/`
(`.github/workflows/packaging.yml`, job `copr`). By hand, commit first (the
source RPM holds the commit, not the working tree), then from a normal
clone, not a linked worktree:

```sh
podman run --rm -it -v "$PWD":/src:ro,z fedora:45 bash
```

and inside the container:

```sh
dnf install -y git make 'dnf-command(builddep)'
make -f /src/.copr/Makefile srpm outdir=/tmp/srpm spec=/src/packaging/rpm/scarlett-tui.spec
dnf builddep -y /tmp/srpm/*.src.rpm
rpmbuild --rebuild /tmp/srpm/*.src.rpm
dnf install -y ~/rpmbuild/RPMS/*/scarlett-tui-[0-9]*.rpm
scarlett-tui --version
```

## EPEL

EPEL 9 and 10 are possible: AlmaLinux 9.9 and 10.3 ship Rust 1.97.1, above
the crate's minimum of 1.88, and the package built, passed its tests and ran
on both. Enabling them (`epel-9`, `epel-10`) is the maintainer's choice.
EPEL 8 was not tried.

## What was proven, 30 December 2026

All in rootless Podman containers on one x86_64 machine, from version 0.1.1:

- **Fedora 45, x86_64:** the source RPM; its rebuild and tests in a
  container with no network at all; the steps of the CI job; install,
  `--version`, `--list` and removal. Also a rebuild in `mock`
  (`fedora-45-x86_64`, simple isolation), the tool Copr builds with.
- **Fedora 44, AlmaLinux 9 and 10, x86_64:** the same source RPM rebuilt
  with its tests, installed and started.
- **The version:** a commit tagged `v0.1.1-rc.1` in a scratch clone built
  `0.1.1~rc.1`, which RPM sorts before `0.1.1`; tagged with both, `0.1.1`.
- **aarch64, Fedora 45, under QEMU:** built, installed and started, with the
  tests left out. ⚠ With them, one fails there: QEMU's user mode does not
  report a missing program to the process that starts it. CI runs them on a
  real aarch64 runner.

⚠ Not proven: anything on Copr itself (the chroots, the `make srpm` call in
its own chroot, the webhook, `dnf copr enable`), and the CI job on GitHub,
which first runs on the pull request that adds it. The webhook's behaviour
above was read from Copr's documentation and source, not seen.
