# Nix

`flake.nix` at the repository root builds `scarlett-tui` for `x86_64-linux`
and `aarch64-linux`. It has one input, `nixpkgs`, and `flake.lock` names the
exact revision used.

## Run or build it

These need Nix with flakes enabled
(`experimental-features = nix-command flakes` in `nix.conf`, or
`--extra-experimental-features 'nix-command flakes'` on the command line).

| Command | What it does |
|---|---|
| `nix run github:kinggs/scarlett-tui` | Build it if needed, then start the TUI |
| `nix run github:kinggs/scarlett-tui -- --list` | The same, with arguments |
| `nix profile add github:kinggs/scarlett-tui` | Keep it on the `PATH`, with its desktop entry |
| `nix build` | In a clone: build into `./result` |

- **Which version.** `github:kinggs/scarlett-tui` reads the repository's
  default branch. On 30 December 2026 that is `stable`, the last full
  release (`v0.1.1`), which has no `flake.nix`: the short form fails until a
  release that has one, or until `main` is the default branch.
  `github:kinggs/scarlett-tui/main` names the development branch, and a tag
  or commit works in its place.
  - Correction (31 December 2026): `v0.1.2` has the flake and `stable` is
    at it, so the short form now builds the last full release. Run that
    day in a `nixos/nix` container: `nix run github:kinggs/scarlett-tui --
    --version` printed `scarlett-tui 0.1.2`, locked to the release's
    commit.
- **It compiles on your machine.** No binary cache holds this package; the
  compiler and the other build tools come from `cache.nixos.org`.
- **What it does not bring.** The package holds the binary, a desktop entry
  and the licence. `pw-link`, `pw-dump` and `alsactl` are used from the
  `PATH` when they are there, as with every other install.
- The Omarchy bar panel is not part of it.

## What is checked

The build runs the crate's tests, all of them, in Nix's sandbox. Only the two
marked `#[ignore]` in the source stay out, as in `cargo test`.
[`nix.yml`](../../.github/workflows/nix.yml) builds the flake and starts the
binary on both architectures, when a file it lists changes, and by hand.

`flake.nix` lists every file the build and its tests read. When a test starts
reading a new file, or a listed file moves, change that list in the same pull
request.

On 30 December 2026 the x86_64 package was built this way in the
`nixos/nix` container (Nix 2.36.1), and its binary read a Scarlett 4i4
(Gen 3) with `--json`.
⚠ Not run yet: the aarch64 build, the workflow itself, a NixOS desktop, and
`nix run github:…` against the published repository.

## Refreshing `flake.lock`

The channel is `nixos-26.11`, the stable release when the flake was written.
Its `rustc` is 1.99.1; the crate needs at least the `rust-version` in
`Cargo.toml` (1.88.0), and edition 2024 needs 1.85.

Nothing updates the lock by itself: `.github/dependabot.yml` has no `nix`
entry. Dependabot does have a `nix` ecosystem that opens pull requests for
newer `flake.lock` inputs
([GitHub's list](https://docs.github.com/en/code-security/reference/supply-chain-security/supported-ecosystems-and-repositories#nix),
read on 30 December 2026). It does not change refs inside `flake.nix`, so
moving to a new channel stays manual.

The maintainer refreshes it:

- before a release;
- when `rust-version` rises above the channel's `rustc` (the build says so);
- when the channel reaches its end of life: change `nixos-26.11` in
  `flake.nix` to the next one, then refresh.

With Nix, run `nix flake update`. Without it, in a clean clone (a git
worktree does not work: its `.git` points outside the folder):

```sh
podman run --rm -v "$PWD":/src:Z -w /src docker.io/nixos/nix nix --extra-experimental-features 'nix-command flakes' flake update
```

Commit `flake.lock` through a pull request; `nix.yml` proves it. Never edit
it by hand.

## nixpkgs, later

No nixpkgs pull request is opened now. nixpkgs'
[`pkgs/README.md`](https://github.com/NixOS/nixpkgs/blob/master/pkgs/README.md)
says of upstream developers who submit their own projects:

> While these PRs are welcomed, this is often a sign that the package doesn't
> yet meet the userbase requirements. Consider waiting for another user of
> your project to submit it instead.

Anyone who uses it on NixOS is welcome to submit it. The package would need
its own `package.nix` in `pkgs/by-name/sc/scarlett-tui/`, with
`fetchFromGitHub` on a release tag and a `cargoHash` in place of this flake's
local source and `cargoLock.lockFile`, and a nixpkgs maintainer entry.
