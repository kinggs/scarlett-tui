# Releasing

**Status: decided (Kenny, 1 December 2026), not yet built.** No release has
been cut. This file records decisions only; the release workflow and the
`stable` branch do not exist yet; building them, and the first release, is
[issue #50](https://github.com/kinggs/scarlett-tui/issues/50).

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

- Pull requests still target `main`. A CI check that refuses pull requests
  into `stable` is to be built with the release workflow.
- A fresh clone lands on `stable`; contributors switch to `main`.
- `stable` only ever fast-forwards, because `omarchy plugin update` refuses
  anything else. Never rebase, reset or force-push it.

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

## The release contract to build

To build after Thursday 3 December 2026, when the hold on publishing ends.
The interface is adopted from the sister project pocket-instruments'
process, not its recipes:

- A `v*` tag, pushed only by the maintainer, starts the release.
- The workflow refuses a tag that does not match `Cargo.toml` and
  `manifest.json` (`make check-versions` already compares those two), or a
  `CHANGELOG.md` with no section for it.
- On pull requests that touch release files, a dry run does everything
  except publish.
- The Linux binaries are built in an old-glibc image in CI and checked for
  the glibc version they ask for.
- Every file gets a checksum and a build attestation.

The channel plan (GitHub Releases, crates.io, AUR, the marketplace) is in
[issue #5](https://github.com/kinggs/scarlett-tui/issues/5).

Plugin users get the binary in one click (Kenny's ruling, 1 December 2026):
a hash-checked download of this repository's own release, behind a button
in the panel ([issue #52](https://github.com/kinggs/scarlett-tui/issues/52)).
It builds on these release files.

## Versioning

- The first release is `v0.1.0`. Versions follow
  [SemVer](https://semver.org/spec/v2.0.0.html).
- While the project is 0.x, a breaking change to the JSON interface bumps
  the minor version.
- The JSON protocol number has its own rule:
  [docs/JSON.md, "Version and protocol"](JSON.md#version-and-protocol).
