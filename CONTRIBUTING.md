# Contributing

Contributions are welcome from people and coding agents alike. The same rules
hold for both.

One person maintains this project in spare time. Replies may be slow. A small,
tested pull request that follows the rules below gets merged soonest.

## Quick workflow

1. Open or pick an issue (especially for new Focusrite model quirks or UI
   changes).
2. Fork the repository and branch from `main`. Once the panel is listed,
   a fresh clone or fork lands on `stable`, the released code that plugin
   users follow: run `git switch main` first.
3. Make small commits with plain-English messages (one intent per commit).
4. Run `make verify-and-fix` after each edit (it formats the Rust and runs
   the checks your change touches, in seconds), and `make verify` once
   before pushing (every check and the release build). `make help` lists
   the rest; [AGENTS.md](AGENTS.md#when-to-run-which) says when to run which.
5. Open a pull request into `main` with the template filled in. GitHub
   offers `stable` as the base once it is the default branch; choose `main`
   (`gh pr create --base main`). CI fails a pull request into `stable`, and
   changing its base to `main` fixes it
   ([docs/RELEASING.md](docs/RELEASING.md#the-stable-branch)).
6. CI must pass. Pull requests are squash-merged.

## Rules for every change

- **Dynamic discovery over hardcoding.** Do not hardcode ALSA `numid`s or assume
  a fixed channel/mix count. Every Scarlett size (Solo through 18i20, Gen 2
  through Gen 4, Clarett, Vocaster) should degrade cleanly.
- **Control device only, never PCM.** Never call `snd_pcm_open`; touching PCM
  directly steals the interface from PipeWire.
- **Stable Rust only.** Keep `rust-toolchain.toml` and `mise.toml` in sync,
  and keep the code building on the minimum version, `rust-version` in
  `Cargo.toml` (`make check-toolchain`; CI tests on both).
- **Keep the panel's QML (`Panel.qml`, `Service.qml`) safe and native.** Every `Text` element must set
  `textFormat: Text.PlainText`, every animation duration must use
  `Style.duration(...)`, and no `sudo`/`pkexec` calls are permitted.
  `make check-plugin` enforces this.
- **Hardware vs. unit-test honesty.** Clearly separate what was verified on
  physical hardware from what was tested only against synthetic fixtures. Mark
  anything unverified with `⚠`.
- **Keep private data out of issues and fixtures.** Do not paste your hardware
  serial number, username, or local home paths into fixtures or pull requests.
- **Licence hygiene.** This project is MIT. Do not copy GPL/LGPL code (such as
  kernel driver C code or `alsa-scarlett-gui` source) into this repository.
  Credit every reference in [CREDITS.md](CREDITS.md).
- **State files are data, not code.** The `alsactl store` dumps in
  `tests/fixtures/alsa-state/` come verbatim from `alsa-scarlett-gui`'s
  `demo/` directory. Geoffrey D. Bennett confirmed by email, November 2026,
  that he considers them uncopyrightable lists of facts. Keep them verbatim;
  see that folder's README before adding one.

## Testing new Focusrite models

If you own a Scarlett, Clarett, or Vocaster model marked `⚠` in the README:

1. Try `scarlett-tui` on it: inputs, outputs, routing, the matrix and meters.
2. Open a **Device support** issue saying what you tried and what happened.
3. For a bug, attach `scarlett-tui --report > scarlett-report.txt`, reviewed
   first. [docs/HARDWARE-TESTING.md](docs/HARDWARE-TESTING.md) has the
   details and the manual `alsactl` fallback.

## AI-assisted contributions

Welcome — parts of this project were built with coding agents.

- Read [AGENTS.md](AGENTS.md) first.
- State in the pull request what was generated and what you tested yourself.
- Keep `Co-Authored-By` trailers on commits when an agent assisted.
- You are responsible for what you submit, however it was written.

## Conduct and security

- [Code of conduct](CODE_OF_CONDUCT.md)
- [Security policy](SECURITY.md): report vulnerabilities privately, not in a
  public issue.
