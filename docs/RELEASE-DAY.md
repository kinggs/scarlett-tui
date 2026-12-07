# Release day: v0.1.0, Thursday 3 December 2026

One checklist, in order. Each step is a command or a click, marked
**maintainer** (only the maintainer does it) or **agent may prepare** (an
agent may run the read-only parts and draft, and the maintainer acts). The
long form of each release step is in [RELEASING.md](RELEASING.md); this
page links to it rather than repeating it.

The commit is fixed: `27f6f8b` ("Restructure the README: hardware, then
Install near the top; detail to docs (#79)"), proven by `v0.1.0-rc.6`.
Nothing merges into `main` before the tag.

Correction, 3 December 2026: this page was drafted on 2 December for commit
`660ee17`, proven by `v0.1.0-rc.4`. Three changes then went in before the
tag, each proven by a further candidate: the README's install routes and
the plugin description naming its prerequisite (`rc.5`), then the TUI
naming its own window and the README restructure (`rc.6`).

## Decisions to make first

- **crates.io: yes or no.** Publishing is permanent: a published version
  can never be removed or replaced, only yanked. A separate, explicit yes.
- **The marketplace description:** settled. As drafted this was a choice
  between listing without the prerequisite or holding the listing; the
  description was changed before the tag instead
  ([LISTING.md](LISTING.md#kennys-ruling-and-where-it-can-go)).
- **The marketplace tags:** `bar`, `media`, and `quickshell` or `system`.
- **The AUR:** both packages, one, or none. The `# Maintainer:` line
  names a GitHub profile; add an e-mail if wanted.

## 1. Before the tag

1. **The commit is still `27f6f8b`** (agent may prepare):

   ```sh
   git ls-remote origin refs/heads/main
   git rev-parse 'v0.1.0-rc.6^{commit}'
   ```

   Both print `27f6f8b65921bbcd585e0a699f30fa412be42454`. If `main` moved,
   stop: the tag goes on `27f6f8b` all the same ([A published release is
   final](RELEASING.md#a-published-release-is-final)).
2. **The publish gate** (agent may prepare), on a fresh `main`:
   [RELEASING.md, Cutting a release candidate, step 4](RELEASING.md#cutting-a-release-candidate)
   (`gitleaks git .`, and `git log -p` searched for home paths, the
   attached device's serial number and the hostname).

## 2. The tag and the release

3. **The tag** (maintainer), annotated, on the proven commit:

   ```sh
   git switch main
   git pull --ff-only
   git tag -a v0.1.0 27f6f8b65921bbcd585e0a699f30fa412be42454 -m "scarlett-tui 0.1.0"
   git push origin v0.1.0
   ```

4. **Watch the run** (maintainer): Actions, Release, the run for `v0.1.0`.
   If it refuses before publishing, nothing is published
   ([RELEASING.md, step 6](RELEASING.md#cutting-a-release-candidate)).
5. **`stable` is at the tag** (agent may prepare):

   ```sh
   git ls-remote origin refs/heads/stable 'refs/tags/v0.1.0^{}'
   ```

   Both lines show `27f6f8b…`. If the `stable` job failed, move it by hand
   (maintainer): [RELEASING.md, "If the stable job fails"](RELEASING.md#cutting-a-release),
   with `bash scripts/release.sh stable v0.1.0 -` for this first release.
6. **The checks after** (agent may prepare):
   [RELEASING.md, The checks after a release](RELEASING.md#the-checks-after-a-release),
   with `v0.1.0` in place of `v0.1.0-rc.1`, plus:

   ```sh
   gh release view v0.1.0 -R kinggs/scarlett-tui --json isImmutable,isPrerelease,isDraft
   gh release view -R kinggs/scarlett-tui --json tagName
   ```

   `isImmutable: true`, not a pre-release; the second (the Latest release)
   says `v0.1.0`. Then a line in
   [issue #50](https://github.com/kinggs/scarlett-tui/issues/50) with the
   link and the model `--list` named.
7. **The README's release route, as written** (agent may prepare): in a
   new, empty folder, the five lines under README "Install the binary",
   with `install` pointed at a scratch folder instead of `~/.local/bin`.
   Without a tag, `gh release download` takes the Latest release, which
   exists only from step 4 ⚠.

## 3. The Install TUI click

Note (7 December 2026): this step is for `v0.1.0` only. The panel no
longer has **Install TUI** (Kenny's ruling that day; the panel downloads
and installs nothing,
[PANEL.md](PANEL.md#the-panel-does-not-install-the-binary)). A later
release day checks **Copy install steps** and **Open install page**
instead.

8. **The real click** (maintainer), on the Omarchy machine:

   ```sh
   mv ~/.local/bin/scarlett-tui ~/.local/bin/scarlett-tui.before
   ```

   Then restart the panel's service, or it keeps running the daemon it
   already started from the moved file and shows nothing wrong:
   `omarchy-shell shell rescanPlugins` (not `make reload`, which installs
   the binary again). Seen on 3 December 2026.

   Note (7 December 2026, issue #86): on Omarchy 4.6.0 `rescanPlugins` no
   longer restarts the service, and the old daemon keeps running from the
   moved file. Use `omarchy-shell shell reloadPlugins` there. ⚠ Seen on
   one machine.

   Open the panel: "scarlett-tui is not installed". Click **Install TUI**
   and watch "Downloading…", "Checking the SHA-256…", "Checking that it
   starts…", "Installed…"; then `scarlett-tui --version` prints
   `scarlett-tui 0.1.0` and the panel shows the interface. Note what each
   line said in issue #50 (it clears the ⚠ in README "Requirements for the
   panel"). Afterwards `rm ~/.local/bin/scarlett-tui.before`, or move it
   back and run `make reload` to return to a development build.

## 4. `stable` as the default branch

9. **The ruleset on `stable`** (maintainer): no force pushes, no deletion,
   the status check "Pull request targets main, not stable" required, and
   GitHub Actions as a bypass actor if updates are restricted
   ([RELEASING.md, Repository settings](RELEASING.md#repository-settings)).
10. **`stable` as the default branch, and its checks** (maintainer; agent
    may prepare the checks):
    [RELEASING.md, The switch](RELEASING.md#the-switch), steps 3 to 6:

    ```sh
    gh repo edit kinggs/scarlett-tui --default-branch stable
    gh repo view kinggs/scarlett-tui --json defaultBranchRef
    ```

    Then a fresh `git clone` lands on `27f6f8b`, and an open pull request
    still has `main` as its base.

## 5. crates.io (only after a separate yes)

11. **Dry run** (agent may prepare): `cargo publish --dry-run --locked`
    from a clean checkout of `v0.1.0`. It packages only the files in
    `Cargo.toml`'s `include`, and builds them.
12. **Publish** (maintainer, after the explicit yes): `cargo publish --locked`
    from that checkout. **Permanent**: the name and version can never be
    removed or reused; a fault is fixed in `0.1.1`.
13. **Try both Cargo routes** (agent may prepare), into a scratch folder:
    `cargo binstall --root <scratch> scarlett-tui` and
    `cargo install --locked --root <scratch> scarlett-tui`; each
    `<scratch>/bin/scarlett-tui --version` prints `scarlett-tui 0.1.0`.
    The first clears the `cargo binstall` ⚠ in RELEASING.md.

## 6. The AUR

14. **Both packages** (maintainer; agent may prepare the build and
    `namcap`): the steps in
    [packaging/aur/README.md](../packaging/aur/README.md). For each: clone
    the AUR repository over SSH, copy the PKGBUILD, `updpkgsums` (replaces
    the `SKIP` placeholders), `makepkg --printsrcinfo > .SRCINFO`,
    `makepkg -f`, `namcap` on the PKGBUILD and the package, commit, push.
    **No `SKIP` may be published**; for `-bin`, both sums match the
    release's `SHA256SUMS`.

## 7. Merge this branch

15. **`docs/release-day` into `main`** (maintainer merges). Squash and
    merge. Visitors see `stable`'s README until the next release.
    - Correction, 3 December 2026: as drafted, this branch also added the
      README's AUR and Cargo install routes, to be deleted here for any
      route not published. They were taken out of the branch instead: a
      route goes into the README in the pull request that follows its
      publication, with the PKGBUILDs' real sums.

## 8. The marketplace

16. **Check the state** (agent may prepare):

    ```sh
    gh repo view kinggs/scarlett-tui --json defaultBranchRef
    git ls-remote origin refs/heads/stable
    omarchy plugin validate .
    ```

    The default branch is `stable`, at `27f6f8b…`; the validate prints
    nothing and exits 0 in a checkout of `stable`.
17. **The submission** (maintainer only), with the exact title and body in
    [LISTING.md](LISTING.md): `gh issue create --repo omacom/omarchy-plugin-marketplace --title "[Plugin]: Scarlett TUI" --body-file <file>`,
    or the "Submit a plugin" form. The validation comment must name commit
    `27f6f8b`; the baseline is expected to say `review-required` with the
    capabilities `installer`, `remote-build` and `privilege`, and no
    finding (LISTING.md).
18. **Leave `stable` alone** until the listing is published: a moved head
    invalidates the validation. Answer the bot by editing the issue, never
    by opening a second one.
19. A line in [issue #5](https://github.com/kinggs/scarlett-tui/issues/5)
    for each channel done: GitHub Releases, crates.io, AUR, marketplace.

## If a step fails

- **Before the release is published:** delete the tag, fix by pull
  request, tag again ([RELEASING.md, step 6](RELEASING.md#cutting-a-release-candidate)).
- **After it is published: fix forward.** Never retag or redo `v0.1.0`.
  The fix goes into `main` by pull request, a candidate `v0.1.1-rc.1`
  proves it, then `v0.1.1`
  ([A published release is final](RELEASING.md#a-published-release-is-final)).
- **The `stable` job:** move it by hand, fast-forward only (step 5).
- **crates.io:** `cargo yank --version 0.1.0` stops new lock files from
  choosing it; the files stay. Fix in `0.1.1`.
- **The AUR:** a packaging fault is fixed with `pkgrel=2`, a program fault
  in the next release.
- **The marketplace:** fix the cause and edit the existing issue to rerun
  validation; a fault in the code needs a release, then the verification
  form ("Verify and publish a newer upstream commit").
- **The Install TUI click fails:** the panel names the reason; note it in
  issue #50. The program works by every other route meanwhile, so the
  marketplace step can wait for `v0.1.1`.

## Still unverified (⚠) on the morning

- The `aarch64` binary has never read a Focusrite interface on an arm64
  machine, and the panel has never run on arm64 Omarchy. The release
  workflow does build it, run every test and start it (`--version`,
  `--list`, `--agent-brief`) on a native arm64 runner. The `-bin` and
  source PKGBUILDs were never built for `aarch64`.
  - Correction, 3 December 2026: this first said the binary "has never run
    on real arm64 hardware, only in CI". The CI runner is real arm64
    hardware (`ubuntu-24.04-arm`); what is missing is a device.
- `cargo binstall scarlett-tui` has never been tried (the crate is not on
  crates.io yet).
- The **Install TUI** success path: cleared on 3 December 2026. The click
  installed a file byte for byte the `v0.1.0` release binary, and the panel
  showed the interface again. Kenny saw its progress lines briefly and
  they read sensibly; their exact words were not noted.
- Agents other than Codex were never started by **Ask agent** through
  Omarchy's launcher; their flags are read from `omarchy-agent`, not run
  ([AGENT-SANDBOXES.md](AGENT-SANDBOXES.md)).
  - Since 7 December 2026 the button no longer uses Omarchy's launcher.
    Kenny tested Codex and Claude Code from the panel and Antigravity's
    `strict` setting live that day; Copilot's settings check and the
    agent's own folder were not yet seen in a live panel
    ([AGENT-SANDBOXES.md](AGENT-SANDBOXES.md#correction-7-december-2026-ask-agent-starts-agents-in-an-ask-first-mode)).
- Whether the release workflow's token may create `stable` at a commit that
  changes `.github/workflows/` (RELEASING.md, "Why it is built this way").
- GitHub's default-branch behaviours in RELEASING.md's table, until
  `stable` is the default.
- `gh release download` with no tag (README's route): cleared on
  3 December 2026. Run as written after `v0.1.0` was published, it
  downloaded, checked and installed `scarlett-tui 0.1.0`.
- The AUR packages were built only against `v0.1.0-rc.4`, on one x86_64
  Arch machine: `makepkg -f` for `-bin`; `makepkg -f -d` for the source
  package (Cargo there comes from rustup, not pacman), with
  `RUSTUP_TOOLCHAIN` set to the installed 1.100.0 instead of `stable`.
  `namcap` was not installed, so it has not run.
- The packages' desktop entry: that a per-user `Scarlett TUI.desktop` (from
  `make install`) takes the place of the packaged one of the same name is
  read from the XDG rules, not tried.
- Whether the marketplace shows Maintainer notes to the public, and the
  baseline's result on the issue itself (LISTING.md ran the same scanner
  locally).
