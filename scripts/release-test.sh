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
  mkdir -p "$scratch/root/scripts" "$scratch/root/packaging" "$scratch/root/.github/workflows" "$scratch/dist"
  cp "$repo/Cargo.toml" "$repo/Cargo.lock" "$repo/manifest.json" \
    "$repo/LICENSE" "$repo/README.md" "$repo/CREDITS.md" "$repo/nfpm.yaml" "$repo/mise.toml" "$scratch/root/"
  cp "$repo/packaging/scarlett-tui.desktop" "$scratch/root/packaging/"
  cp "$repo/.github/workflows/release.yml" "$scratch/root/.github/workflows/"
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
crate_is() { # <expected> <release.sh arguments...>: what goes to crates.io
  local want=$1 got
  shift
  got=$(run "$@" | sed -n 's/^crate=//p')
  [ "$got" = "$want" ] || { echo "release-test: $* says crate=$got, not $want"; exit 1; }
  n=$((n + 1))
}
crate_is publish tag "v$v"
crate_is prove tag "v$v-rc.1"
crate_is prove tag "v$v-1"
crate_is none dry-run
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

echo "release-test: crates.io"
fresh
index() { printf '{"name":"scarlett-tui","vers":"%s","deps":[],"yanked":%s}\n' "$@"; }
on_crates() { # <expected>
  local got
  got=$(run on-crates "$v" "$scratch/index")
  [ "$got" = "$1" ] || { echo "release-test: on-crates says $got, not $1"; exit 1; }
  n=$((n + 1))
}
index 0.0.1 false "$v" false >"$scratch/index"
on_crates published
index "$v" true >"$scratch/index"
on_crates published
# A longer version, and one with another character where the dot is.
index "${v}0" false "${v/./x}" false >"$scratch/index"
on_crates missing
refused "crates.io asked about another version" "asked crates.io about 9.9.9" run on-crates 9.9.9 "$scratch/index"
echo '<Error><Code>NoSuchKey</Code></Error>' >"$scratch/index"
refused "an answer that is not the crate's index" "is not crates.io's index" run on-crates "$v" "$scratch/index"
refused "no answer from crates.io" "is not crates.io's index" run on-crates "$v" "$scratch/none"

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
fresh_dist() { cp -r "$scratch/dist" "$scratch/kept"; fresh; rm -rf -- "${scratch:?}/dist"; mv "$scratch/kept" "$scratch/dist"; }
x64=x86_64-unknown-linux-gnu a64=aarch64-unknown-linux-gnu
to_archive() { run archive "$x64" "v$v" "$scratch/script" "$scratch/licences.txt" "$scratch/other"; }
plant "$scratch/root/Cargo.toml" '^pkg-url = ' 'pkg-url = "{ repo }/releases/download/v{ version }/{ name }-v{ version }-{ target }{ archive-suffix }"'
refused "a cargo-binstall address that is not the archive's" "cargo-binstall would download REPO/releases/download/v$v/scarlett-tui-v$v-$x64.tar.gz" to_archive
fresh_dist
plant "$scratch/root/Cargo.toml" '^bin-dir = ' 'bin-dir = "{ bin }{ binary-ext }"'
refused "a cargo-binstall path the archive does not hold" "cargo-binstall would look for scarlett-tui, which" to_archive
fresh_dist
plant "$scratch/root/Cargo.toml" '^pkg-fmt = ' 'pkg-fmt = "txz"'
refused "a cargo-binstall format that is not the archive's" "pkg-fmt is txz" to_archive
fresh_dist
plant "$scratch/root/Cargo.toml" '^pkg-url = ' ''
refused "no cargo-binstall address" "has no pkg-url" to_archive

echo "release-test: the .deb, the .rpm and the Arch package"
fresh_dist
pass "one nfpm version" run nfpm-pin
plant "$scratch/root/mise.toml" '^nfpm = ' 'nfpm = "9.9.9"'
refused "another nfpm in mise.toml" "mise.toml's nfpm 9.9.9" run nfpm-pin
fresh_dist
name_is() { # <words...> <expected>
  local want=${*: -1} got
  got=$(run name "${@:1:$#-1}")
  [ "$got" = "$want" ] || { echo "release-test: release.sh name says $got, not $want"; exit 1; }
  n=$((n + 1))
}
name_is deb "$x64" v0.1.2 scarlett-tui_0.1.2_amd64.deb
name_is deb "$a64" v0.1.2 scarlett-tui_0.1.2_arm64.deb
name_is rpm "$x64" v0.1.2 scarlett-tui-0.1.2-1.x86_64.rpm
name_is rpm "$a64" v0.1.2 scarlett-tui-0.1.2-1.aarch64.rpm
name_is deb "$x64" v0.1.2-rc.1 scarlett-tui_0.1.2-rc.1_amd64.deb
name_is pkg "$x64" v0.1.2 scarlett-tui-0.1.2-1-x86_64.pkg.tar.zst
name_is pkg "$x64" v0.1.2-rc.1 scarlett-tui-0.1.2-rc.1-1-x86_64.pkg.tar.zst
refused "an Arch package for aarch64" "no Arch package for $a64" run name pkg "$a64" "v$v"
version_is() { # <kind> <tag> <expected>
  local got
  got=$(run package-version "$1" "$2")
  [ "$got" = "$3" ] || { echo "release-test: the .$1 of $2 has version $got, not $3"; exit 1; }
  n=$((n + 1))
}
version_is deb v0.1.2-rc.1 '0.1.2~rc.1'
version_is rpm v0.1.2-dry-run '0.1.2~dry.run'
version_is pkg v0.1.2 0.1.2
# pacman sorts 0.1.2~rc.1 and 0.1.2.rc.1 after 0.1.2; letters alone before.
version_is pkg v0.1.2-rc.1 0.1.2rc.1
version_is pkg v0.1.2-dry-run 0.1.2dry.run
version_is pkg v0.1.2-1 0.1.2pre1
# A package needs a real binary: what it asks glibc for goes into the package.
# sh stands in for this one's, which is large in a debug build.
to_packages() { # <target> [<tag> [<licences> [<binary>]]]
  run packages "$1" "${2:-v$v}" "${4:-$sh_bin}" "${3:-$scratch/licences.txt}" "$scratch/dist"
}
refused "a package for an unknown target" "unknown target" to_packages riscv64gc-unknown-linux-gnu
refused "a package for a tag without its v" "does not start with v" to_packages "$x64" "$v"
refused "a package without its licence file" "no licence file" to_packages "$x64" "v$v" "$scratch/none.txt"
refused "a package of a script, not a binary" "is not an ELF binary" to_packages "$x64" "v$v" "$scratch/licences.txt" "$scratch/script"
plant "$scratch/root/nfpm.yaml" '^      - libasound\\.so\\.2' '      - alsa-lib'
refused "an .rpm that depends on Fedora's alsa-lib" "depends on alsa-lib, not a library's soname" to_packages "$x64"
fresh_dist
plant "$scratch/root/nfpm.yaml" '^      - libc\\.so\\.6' '      - glibc >= 2.35'
refused "an .rpm that depends on a glibc package's version" "depends on glibc >= 2.35, not a library's soname" to_packages "$x64"
fresh_dist
plant "$scratch/root/nfpm.yaml" '^      - libgcc_s\\.so=1-64' '      - gcc-libs'
refused "an Arch package that depends on gcc-libs" "Arch package depends on gcc-libs, not a library's soname" to_packages "$x64"
fresh_dist
mkdir "$scratch/bin"
printf '#!/bin/sh\necho "GitVersion:    9.9.9"\n' >"$scratch/bin/nfpm"
chmod +x "$scratch/bin/nfpm"
other_nfpm() { # [<the package that is wrong> <its glibc> [<its Arch version>]]
  env PATH="$scratch/bin:$PATH" WRONG="${1:-}" WRONG_GLIBC="${2:-}" WRONG_VERSION="${3:-}" \
    RELEASE_ROOT="$scratch/root" bash "$here/release.sh" packages \
    "$x64" "v$v" "$sh_bin" "$scratch/licences.txt" "$scratch/dist"
}
refused "packages by another nfpm" "nfpm is 9.9.9, and the pin is" other_nfpm
# An nfpm of the pinned version that writes only what release.sh reads back,
# with one package at a time asking for another glibc than the binary, or
# an Arch package under another version.
cat >"$scratch/bin/nfpm" <<EOF
#!/usr/bin/env bash
set -e
case \$1 in --version) echo "GitVersion:    $(run nfpm-pin)"; exit ;; esac
while [ \$# -gt 0 ]; do
  case \$1 in --packager) kind=\$2 ;; --target) out=\$2 ;; esac
  shift
done
glibc=\$PKG_GLIBC version=\$PKG_VERSION
if [ "\$kind" = "\$WRONG" ]; then glibc=\$WRONG_GLIBC version=\${WRONG_VERSION:-\$version}; fi
dir=\$(mktemp -d)
trap 'rm -rf -- "\$dir"' EXIT
cd "\$dir"
case \$kind in
rpm) printf 'x\\0libc.so.6(GLIBC_%s)(64bit)\\0' "\$glibc" >"\$out" ;;
deb)
  printf 'Depends: libc6 (>= %s)\\n' "\$glibc" >control
  tar -czf control.tar.gz ./control
  rm -f -- "\$out"
  ar rc "\$out" control.tar.gz
  ;;
archlinux)
  printf '%s\\n' "pkgname = scarlett-tui" "pkgver = \$version-1" "arch = x86_64" "depend = glibc>=\$glibc" >.PKGINFO
  tar --zstd -cf "\$out" .PKGINFO
  ;;
esac
EOF
pass "packages that ask for the binary's glibc" other_nfpm
refused "an .rpm that asks for another glibc than the binary" "does not require libc.so.6(GLIBC_" other_nfpm rpm 9.9
refused "a .deb that does not ask for the binary's glibc" "does not depend on libc6 (>= " other_nfpm deb 9.9
refused "an Arch package that asks for another glibc" 'does not say "depend = glibc>=' other_nfpm archlinux 9.9
refused "an Arch package of another version" "does not say \"pkgver = $v-1\"" other_nfpm archlinux "$(run nfpm-pin)" 9.9.9
# nfpm itself, when it is installed (mise install). Without it the files
# below are placeholders under the real names, and that is said; the release
# workflow's build job always builds the real ones.
if command -v nfpm >/dev/null 2>&1 && nfpm --version >/dev/null 2>&1; then
  for t in "$x64" "$a64"; do
    pass "the $t packages" env SOURCE_DATE_EPOCH=1700000000 RELEASE_ROOT="$scratch/root" bash "$here/release.sh" packages \
      "$t" "v$v" "$sh_bin" "$scratch/licences.txt" "$scratch/dist"
  done
  pass "the same packages again" env SOURCE_DATE_EPOCH=1700000000 RELEASE_ROOT="$scratch/root" bash "$here/release.sh" packages \
    "$x64" "v$v" "$sh_bin" "$scratch/licences.txt" "$scratch/again"
  for k in deb rpm pkg; do
    f=$(run name "$k" "$x64" "v$v")
    cmp -s "$scratch/dist/$f" "$scratch/again/$f" || { echo "release-test: two builds of $f differ"; exit 1; }
  done
else
  echo "  skipped, building the packages: nfpm is not installed (mise install); placeholders stand in for them"
  for f in "deb $x64" "deb $a64" "rpm $x64" "rpm $a64" "pkg $x64"; do
    # shellcheck disable=SC2086 # two words: the kind and the target
    echo "placeholder $f" >"$scratch/dist/$(run name $f "v$v")"
  done
fi

echo "release-test: exactly the release's files"
pass "the release's files" run files "$scratch/dist" "v$v"
(cd "$scratch/dist" && sha256sum -c --quiet SHA256SUMS) || { echo "release-test: SHA256SUMS does not check"; exit 1; }
refused "the files under another tag" "are not the release's" run files "$scratch/dist" "v$v-rc.1"
cp -r "$scratch/dist" "$scratch/missing"
rm "$scratch/missing/scarlett-tui-aarch64-unknown-linux-gnu-v$v.tar.gz"
refused "a missing archive" "are not the release's" run files "$scratch/missing" "v$v"
for f in "deb $a64" "rpm $a64" "pkg $x64"; do
  # shellcheck disable=SC2086 # two words: the kind and the target
  file=$(run name $f "v$v")
  mv "$scratch/dist/$file" "$scratch/kept"
  refused "a missing .${f%% *}" "are not the release's" run files "$scratch/dist" "v$v"
  mv "$scratch/kept" "$scratch/dist/$file"
done
echo extra >"$scratch/dist/scarlett-tui_${v}_riscv64.deb"
refused "an extra .deb" "are not the release's" run files "$scratch/dist" "v$v"
rm "$scratch/dist/scarlett-tui_${v}_riscv64.deb"
echo extra >"$scratch/dist/scarlett-tui-$v-1-aarch64.pkg.tar.zst"
refused "an Arch package for aarch64 among the files" "are not the release's" run files "$scratch/dist" "v$v"
rm "$scratch/dist/scarlett-tui-$v-1-aarch64.pkg.tar.zst"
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
deb="scarlett-tui_${v}_amd64.deb"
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
rm "$scratch/got/$deb"
refused "a .deb missing from the draft" "missing a file that was built: $deb" run same "$scratch/dist" "$scratch/got"
got
printf 'x' >>"$scratch/got/$deb"
refused "a changed byte in a .deb" "does not match SHA256SUMS" run same "$scratch/dist" "$scratch/got"
got
# As GitHub stores a name with a ~ in it.
mv "$scratch/got/$deb" "$scratch/got/renamed.deb"
refused "a renamed .deb in the draft" "missing a file that was built: $deb" run same "$scratch/dist" "$scratch/got"
got
# The archive and its line changed together: SHA256SUMS still checks, but it
# is not the one built.
printf 'x' >>"$scratch/got/$a64"
(cd "$scratch/got" && rm SHA256SUMS && sha256sum -- * >../sums && mv ../sums SHA256SUMS)
refused "a differing SHA256SUMS" "SHA256SUMS differs from the one built" run same "$scratch/dist" "$scratch/got"
got
printf '\n' >>"$scratch/got/SHA256SUMS"
refused "SHA256SUMS with a byte added" "SHA256SUMS differs from the one built" run same "$scratch/dist" "$scratch/got"

echo "release-test: ok ($n checks)"
