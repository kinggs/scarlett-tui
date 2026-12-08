#!/usr/bin/env bash
# The release workflow's refusals, shown on its own logic (scripts/release.sh):
# the files it reads are copied to a scratch folder, one fault is planted at a
# time, and each must be refused with its reason, after the unplanted copy has
# passed. `make check-release` (part of `make check` and `make test`) and every
# dry run of .github/workflows/release.yml run this. No network, no device.
#
#   release-test.sh
#
# The glibc check reads target/debug/scarlett-tui (built by `cargo test`), or
# the binary named by RELEASE_TEST_BIN.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/.." && pwd)
scratch=$(mktemp -d)
trap 'rm -rf -- "${scratch:?}"' EXIT
n=0

run() { RELEASE_ROOT="$scratch/root" bash "$here/release.sh" "$@"; }
pass() { # <what> <command...>
  local what=$1
  shift
  "$@" >"$scratch/out" 2>&1 || {
    echo "release-test: $what was refused, and should pass:"
    cat "$scratch/out"
    exit 1
  }
  n=$((n + 1))
}
refused() { # <what> <words the refusal must say> <command...>
  local what=$1 words=$2
  shift 2
  if "$@" >"$scratch/out" 2>&1; then
    echo "release-test: $what passed, and should be refused:"
    cat "$scratch/out"
    exit 1
  fi
  grep -qF -- "$words" "$scratch/out" || {
    echo "release-test: $what was refused, but not for \"$words\":"
    cat "$scratch/out"
    exit 1
  }
  n=$((n + 1))
  echo "  refused, $what: $(grep -F -- "$words" "$scratch/out" | sed -n 1p | sed 's/^release: //')"
}
# Replace the first line matching <regex> in <file> with <line>.
plant() { # <file> <regex> <line>
  awk -v re="$2" -v line="$3" '!done && $0 ~ re { print line; done = 1; next } { print }' "$1" >"$scratch/p"
  mv "$scratch/p" "$1"
}

fresh() {
  rm -rf -- "${scratch:?}/root" "${scratch:?}/dist"
  mkdir -p "$scratch/root/scripts" "$scratch/dist"
  cp "$repo/Cargo.toml" "$repo/Cargo.lock" "$repo/manifest.json" \
    "$repo/LICENSE" "$repo/README.md" "$repo/CREDITS.md" "$scratch/root/"
  v=$(run version)
  # A changelog of its own, so no check here depends on what the real file
  # holds today: a line under Unreleased and a released section below it.
  printf '%s\n' "# Changelog" "" "## [Unreleased]" "" "### Added" "- A planted unreleased line." "" \
    "## [$v] - 2026-12-03" "" "### Added" "- A planted released line." "" \
    "[Unreleased]: https://example.invalid/compare" >"$scratch/root/CHANGELOG.md"
}
# The state just after the fold: Unreleased left empty.
empty_unreleased() {
  awk '/^## \[Unreleased\]/ { print; print ""; skip = 1; next } /^## \[/ { skip = 0 } !skip { print }' \
    "$scratch/root/CHANGELOG.md" >"$scratch/c"
  mv "$scratch/c" "$scratch/root/CHANGELOG.md"
}

# A check on what a command printed reads it into a variable first, never
# `cmd | grep -q`: grep -q exits at its first match, and under pipefail the
# writer then fails with "Broken pipe" whenever it had not finished writing.
# That failed CI three times in two days, each time passing on a re-run.
echo "release-test: the unplanted copy passes"
fresh
pass "the version" run version
pass "the tag v$v" run tag "v$v"
pass "the tag v$v-rc.1" run tag "v$v-rc.1"
out=$(run tag "v$v-rc.1")
grep -qx 'prerelease=true' <<<"$out" || { echo "release-test: v$v-rc.1 is not a pre-release"; exit 1; }
out=$(run tag "v$v")
grep -qx 'prerelease=false' <<<"$out" || { echo "release-test: v$v is a pre-release"; exit 1; }
out=$(run tag "v$v-rc.1")
grep -qx "section=$v" <<<"$out" || { echo "release-test: v$v-rc.1 does not take its notes from [$v]"; exit 1; }
pass "a dry run" run dry-run
out=$(run dry-run)
grep -qx 'section=Unreleased' <<<"$out" || { echo "release-test: a dry run does not take Unreleased"; exit 1; }
pass "the notes of [$v]" run notes "$v" "$scratch/notes.md"
grep -qx -- "- A planted released line." "$scratch/notes.md" || { echo "release-test: the notes miss the section's line"; exit 1; }
if grep -q 'planted unreleased' "$scratch/notes.md"; then echo "release-test: the notes of [$v] hold Unreleased's line"; exit 1; fi

echo "release-test: the versions"
fresh
plant "$scratch/root/manifest.json" '^  "version"' '  "version": "9.9.9",'
refused "manifest.json differs from Cargo.toml" "manifest.json says 9.9.9" run version
refused "a tag, when the versions differ" "manifest.json says 9.9.9" run tag "v$v"
fresh
# The version line under scarlett-tui's own entry, not a dependency's.
awk 'mine { print "version = \"9.9.9\""; mine = 0; next } /^name = "scarlett-tui"$/ { mine = 1 } { print }' \
  "$scratch/root/Cargo.lock" >"$scratch/p"
mv "$scratch/p" "$scratch/root/Cargo.lock"
refused "Cargo.lock differs from Cargo.toml" "Cargo.lock says 9.9.9" run version
fresh
plant "$scratch/root/Cargo.toml" '^version = ' "version = \"$v-rc.1\""
plant "$scratch/root/manifest.json" '^  "version"' "  \"version\": \"$v-rc.1\","
refused "a pre-release version in Cargo.toml" "is not MAJOR.MINOR.PATCH" run version

echo "release-test: the tag"
fresh
refused "a tag for another version" "is not v$v or v$v-<pre-release>" run tag "v9.9.9"
refused "a tag without its v" "is not v$v" run tag "$v"
refused "a tag with build metadata" "is not SemVer" run tag "v$v-rc.1+build"
refused "a tag with an empty pre-release part" "is not SemVer" run tag "v$v-rc..1"
refused "a tag with only a hyphen" "is not SemVer" run tag "v$v-"

echo "release-test: the changelog"
fresh
printf '%s\n' "# Changelog" "" "## [Unreleased]" "" "- A planted unreleased line." >"$scratch/root/CHANGELOG.md"
refused "a release with no section" "no section \"## [$v]\"" run tag "v$v"
refused "a release candidate with no section" "no section \"## [$v-rc.1]\" or \"## [$v]\"" run tag "v$v-rc.1"
fresh
printf '%s\n' "# Changelog" "" "## [Unreleased]" "" "## [$v] - 2026-12-03" "" "## [0.0.9] - 2026-11-01" "- Old." >"$scratch/root/CHANGELOG.md"
refused "a release with an empty section" "no section \"## [$v]\" with a line in it" run tag "v$v"
fresh
printf '%s\n' "# Changelog" "" "## [Unreleased]" "" "## [$v.1] - 2026-12-03" "- A line for another version." >"$scratch/root/CHANGELOG.md"
refused "a section whose name only starts with the version" "no section \"## [$v]\"" run tag "v$v"
fresh
empty_unreleased
pass "a dry run just after the fold" run dry-run
out=$(run dry-run)
grep -qx "section=$v" <<<"$out" || { echo "release-test: a dry run after the fold does not take [$v]"; exit 1; }
printf '%s\n' "# Changelog" "" "## [Unreleased]" "" >"$scratch/root/CHANGELOG.md"
refused "a dry run with nothing to say" "nothing for a dry run" run dry-run

echo "release-test: main and stable"
# A repository of its own, away from the person's git configuration (signing,
# hooks, default branch).
g() {
  GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 git -C "$scratch/root" \
    -c user.name=release-test -c user.email=release-test@example.invalid "$@"
}
fresh
g init -q -b main
g commit -q --allow-empty -m one
g commit -q --allow-empty -m two
g branch stable HEAD~1
g commit -q --allow-empty -m three
g tag "v$v"
g checkout -q -b side HEAD~2
g commit -q --allow-empty -m elsewhere
g tag side-tag
g branch diverged
g checkout -q main
pass "a tag on main" run on-main "v$v" main
refused "a tag off main" "is not on main" run on-main side-tag main
pass "stable fast-forwards" run stable "v$v" stable
out=$(run stable "v$v" stable)
grep -q '^fast-forward:' <<<"$out" || { echo "release-test: stable does not say fast-forward"; exit 1; }
pass "stable is created" run stable "v$v" -
pass "stable already at the tag" run stable "v$v" "v$v"
refused "stable cannot fast-forward" "cannot fast-forward" run stable "v$v" diverged
refused "a tag that does not exist" "no commit v9.9.9" run stable "v9.9.9" stable

echo "release-test: the binary"
bin=${RELEASE_TEST_BIN:-$repo/target/debug/scarlett-tui}
if [ ! -x "$bin" ]; then
  cargo build --locked --quiet --manifest-path "$repo/Cargo.toml"
fi
pass "glibc under a high floor" run glibc "$bin" 99.0
refused "glibc above the floor" "newer than the floor 2.0" run glibc "$bin" 2.0
sh_bin=$(command -v sh)
sh_bin=$(readlink -f "$sh_bin")
refused "a binary without libasound" "does not link libasound.so.2" run glibc "$sh_bin" 99.0
printf '#!/bin/sh\necho planted\n' >"$scratch/script"
chmod +x "$scratch/script"
refused "a script, not a binary" "is not an ELF binary" run glibc "$scratch/script" 99.0

echo "release-test: the archives and SHA256SUMS"
fresh
echo "planted licences" >"$scratch/licences.txt"
for t in x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu; do
  pass "the $t archive" run archive "$t" "v$v" "$scratch/script" "$scratch/licences.txt" "$scratch/dist"
done
tar -tzf "$scratch/dist/scarlett-tui-x86_64-unknown-linux-gnu-v$v.tar.gz" |
  grep -qx "scarlett-tui-x86_64-unknown-linux-gnu-v$v/THIRD-PARTY-LICENSES.txt" ||
  { echo "release-test: the archive has no THIRD-PARTY-LICENSES.txt"; exit 1; }
refused "an unknown target" "unknown target" run archive riscv64gc-unknown-linux-gnu "v$v" "$scratch/script" "$scratch/licences.txt" "$scratch/dist"
refused "a tag without its v, for an archive" "does not start with v" run archive x86_64-unknown-linux-gnu "$v" "$scratch/script" "$scratch/licences.txt" "$scratch/dist"
refused "an archive without its licence file" "no licence file" run archive x86_64-unknown-linux-gnu "v$v" "$scratch/script" "$scratch/none.txt" "$scratch/dist"
pass "the release's files" run files "$scratch/dist" "v$v"
(cd "$scratch/dist" && sha256sum -c --quiet SHA256SUMS) || { echo "release-test: SHA256SUMS does not check"; exit 1; }
refused "the files under another tag" "are not the release's" run files "$scratch/dist" "v$v-rc.1"
cp -r "$scratch/dist" "$scratch/missing"
rm "$scratch/missing/scarlett-tui-aarch64-unknown-linux-gnu-v$v.tar.gz"
refused "a missing archive" "are not the release's" run files "$scratch/missing" "v$v"
echo extra >"$scratch/dist/extra.txt"
refused "an extra file" "are not the release's" run files "$scratch/dist" "v$v"
rm "$scratch/dist/extra.txt"

# What the publish job downloads from the draft, against what it built: a
# fresh copy each time, one fault planted in it.
echo "release-test: the draft against the files built"
got() {
  rm -rf -- "${scratch:?}/got"
  cp -r "$scratch/dist" "$scratch/got"
}
a64="scarlett-tui-aarch64-unknown-linux-gnu-v$v.tar.gz"
got
pass "the draft holds what was built" run same "$scratch/dist" "$scratch/got"
got
rm "$scratch/got/$a64"
refused "a file missing from the draft" "missing a file that was built: $a64" run same "$scratch/dist" "$scratch/got"
got
rm "$scratch/got/SHA256SUMS"
refused "SHA256SUMS missing from the draft" "missing a file that was built: SHA256SUMS" run same "$scratch/dist" "$scratch/got"
got
echo extra >"$scratch/got/extra.txt"
refused "an extra file in the draft" "a file that was not built: extra.txt" run same "$scratch/dist" "$scratch/got"
got
printf 'x' >>"$scratch/got/$a64"
refused "a changed byte in an archive" "does not match SHA256SUMS" run same "$scratch/dist" "$scratch/got"
got
# The archive and its line changed together: SHA256SUMS still checks, but it
# is not the one built.
printf 'x' >>"$scratch/got/$a64"
(cd "$scratch/got" && sha256sum -- scarlett-tui-*.tar.gz >SHA256SUMS)
refused "a differing SHA256SUMS" "SHA256SUMS differs from the one built" run same "$scratch/dist" "$scratch/got"
got
printf '\n' >>"$scratch/got/SHA256SUMS"
refused "SHA256SUMS with a byte added" "SHA256SUMS differs from the one built" run same "$scratch/dist" "$scratch/got"

echo "release-test: ok ($n checks)"
