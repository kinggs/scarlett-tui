# AUR packages

Two packages for the [Arch User Repository](https://aur.archlinux.org/),
drafted for `v0.1.0` and now at `v0.1.2`:

| Package | What it installs |
|---|---|
| [`scarlett-tui/PKGBUILD`](scarlett-tui/PKGBUILD) | Built from the tag's source tarball with Cargo (`--locked`, `--release`), tests run in `check()` |
| [`scarlett-tui-bin/PKGBUILD`](scarlett-tui-bin/PKGBUILD) | The release archive for `x86_64` or `aarch64`, as built and attested by the release workflow; `provides` and `conflicts` `scarlett-tui` |

Both install `/usr/bin/scarlett-tui`, the licence, the docs and a plain
`Terminal=true` desktop entry, never the Omarchy one (the PKGBUILDs say
why). The Omarchy bar panel is not packaged: `omarchy plugin add`
installs it.

**Beside the release's own Arch package.** From the version after 0.1.2
each GitHub release carries a built package, installed with `pacman -U`
([docs/RELEASING.md](../../docs/RELEASING.md#the-arch-package)). It is
named `scarlett-tui`, as the source recipe here is, on purpose:

- With `scarlett-tui-bin` it conflicts, in both directions, through that
  recipe's own `conflicts`: `pacman -U` asks before it replaces one with
  the other, and the two are never installed together (seen on
  31 December 2026 in an Arch container).
- With `scarlett-tui` it is one package to pacman, so the higher version
  replaces the lower. Once the recipe is on the AUR, an AUR helper takes
  over updating a package that came from a release.
- ⚠ Until these recipes are on the AUR, nothing there called
  `scarlett-tui` or `scarlett-tui-bin` is this project's, and an AUR helper
  would still offer it as an update to the release's package.

These files are the source of truth; the AUR repositories hold copies.
Both carry the real checksums of `v0.1.2` (31 December 2026), and must
never be published with `SKIP`.

**CI builds both** (`.github/workflows/packaging.yml`), on a pull request
or push to `main` that touches `packaging/`, and by hand: in a clean
`archlinux:base-devel` container pinned by digest, `makepkg` as an
unprivileged user, the `-bin` sums against the release's `SHA256SUMS`,
the aarch64 archive downloaded and verified (`CARCH=aarch64 makepkg
--verifysource`; not built: the runner is x86_64), `namcap` (shown, not
failed on), `pacman -U`, and `scarlett-tui --version` against `pkgver`.
It publishes nothing. First passed on 8 December 2026, on the pull request
that added it (until 31 December this said it had not run yet). Bumping
both files at each release is a step of
[docs/RELEASING.md](../../docs/RELEASING.md#cutting-a-release).

**Status, 3 December 2026: built, not published.** Both were built against
the published `v0.1.0` on one x86_64 Arch machine: `scarlett-tui-bin` with
`makepkg -f` (its binary byte for byte the release's), `scarlett-tui` with
`makepkg -f -d` and `RUSTUP_TOOLCHAIN` set to the installed toolchain
(Cargo there comes from rustup), its tests passing. Neither name was taken
on the AUR. Publishing waits on an AUR account: new registrations were
closed that day ("temporarily closed", for everyone), with updates promised
on the aur-general list and the Arch news feed. ⚠ Then `namcap` had not
run (CI runs it now); neither was built for `aarch64`. On 8 December 2026
both `v0.1.1` files passed `makepkg --verifysource` on one x86_64 Arch
machine, the `-bin` one for both architectures; neither was built there. No `.SRCINFO` is kept here: it is generated from the
PKGBUILD on the day.

## The maintainer's steps, once a release is published

Needs an AUR account with an SSH key, `base-devel`, `pacman-contrib`
(`updpkgsums`) and, for the source package, `rust` (or `rustup` with a
`stable` toolchain). `namcap` is worth installing for the check.

For each of `scarlett-tui-bin` and `scarlett-tui`:

```sh
git clone ssh://aur@aur.archlinux.org/scarlett-tui-bin.git
cp <checkout>/packaging/aur/scarlett-tui-bin/PKGBUILD scarlett-tui-bin/
cd scarlett-tui-bin
updpkgsums                          # the real SHA-256 (packaging/aur/ already has them)
makepkg --printsrcinfo > .SRCINFO
makepkg -f                          # builds; add -s for missing build deps
namcap PKGBUILD
namcap scarlett-tui-bin-0.1.2-1-*.pkg.tar.zst
git add PKGBUILD .SRCINFO
git commit -m "scarlett-tui-bin 0.1.2"
git push
```

Then the same with `scarlett-tui` in place of `scarlett-tui-bin`.

Before the push:

- No `SKIP` is left: `grep -n SKIP PKGBUILD .SRCINFO` prints nothing.
- For `-bin`, both sums match the release's `SHA256SUMS`
  (`gh release download v0.1.2 -R kinggs/scarlett-tui -p SHA256SUMS -O -`).
  `updpkgsums` fetches both architectures' archives.
- The built package runs: `bsdtar -xOf <package> usr/bin/scarlett-tui > /tmp/st && chmod +x /tmp/st && /tmp/st --version`
  prints `scarlett-tui 0.1.2`.
- Back in this repository, copy the updated PKGBUILDs (with their sums)
  into `packaging/aur/` by pull request into `main`.

For a later release: bump `pkgver`, reset `pkgrel=1`, and repeat. A change
to the packaging alone bumps `pkgrel`.
