#!/usr/bin/env bash
# Everything the release workflow decides, in one script, so `make check`
# and every dry run exercise the same lines a real tag runs
# (.github/workflows/release.yml, docs/RELEASING.md).
#
#   release.sh version                      the one version: Cargo.toml, Cargo.lock
#                                           and manifest.json agree; prints it
#   release.sh tag <tag>                    the tag is v<version> or v<version>-<pre>
#                                           and CHANGELOG.md has a section for it;
#                                           prints tag=, version=, prerelease=, section=
#                                           and crate=: publish (to crates.io) for
#                                           v<version> only, prove (the token, nothing
#                                           published) for a candidate
#   release.sh dry-run                      the same lines for a dry run: the tag
#                                           v<version>-dry-run, crate=none, notes from Unreleased if
#                                           it has a line, else the newest section
#   release.sh notes <section> <out>        the release notes: CHANGELOG.md's section
#   release.sh on-main <commit> <main>      the tag's commit is on main
#   release.sh stable <commit> <stable|->   stable can fast-forward to the commit
#                                           ("-": no stable branch yet); prints what to do
#   release.sh glibc <binary> <floor>       the binary asks glibc for nothing newer
#                                           than <floor> (2.35) and links only glibc,
#                                           libgcc_s and libasound
#   release.sh licences <out>               the third-party licence file (cargo-about)
#   release.sh archive <target> <tag> <binary> <licences> <outdir>
#                                           scarlett-tui-<target>-<tag>.tar.gz, one
#                                           top-level folder of the same name, both
#                                           as Cargo.toml's cargo-binstall templates
#                                           say
#   release.sh nfpm-pin                     mise.toml and the release workflow name
#                                           the same nfpm; prints its version
#   release.sh packages <target> <tag> <binary> <licences> <outdir>
#                                           the .deb and the .rpm of that binary, and
#                                           for x86_64 the Arch package (nfpm.yaml);
#                                           they depend on the glibc the binary asks
#                                           for, and the last two on libraries, never
#                                           on the name of the package that has them
#   release.sh name <archive|deb|rpm|pkg> <target> <tag>
#                                           the file's name in the release (pkg, the
#                                           Arch package: x86_64 only)
#   release.sh package-version <deb|rpm|pkg> <tag>
#                                           the version inside that package
#   release.sh files <dir> <tag>            exactly the release's two archives, two
#                                           .deb, two .rpm and one Arch package in
#                                           <dir>; writes and checks SHA256SUMS over
#                                           all seven
#   release.sh on-crates <version> <index>  whether crates.io has that version:
#                                           prints published or missing. <index> is
#                                           the crate's file from the sparse index;
#                                           <version> must be Cargo.toml's
#   release.sh same <built> <downloaded>    what GitHub holds is what was built:
#                                           the same file names, SHA256SUMS byte
#                                           for byte, every downloaded file passes
#                                           sha256sum -c; before a draft is published
#
# A refusal exits 1 and says why on stderr; misuse exits 2. RELEASE_ROOT names
# another tree to read (scripts/release-test.sh plants faults in a copy).
set -euo pipefail

root=${RELEASE_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}
TARGETS="aarch64-unknown-linux-gnu x86_64-unknown-linux-gnu"

refuse() {
  echo "release: $*" >&2
  exit 1
}
usage() {
  sed -n '/^#   release.sh/,/^#$/p' "$0" | sed 's/^#//' >&2
  exit 2
}

version() {
  local cargo manifest lock
  # The first `version =` line in Cargo.toml is [package]'s.
  cargo=$(awk -F'"' '/^version[[:space:]]*=/{print $2; exit}' "$root/Cargo.toml")
  manifest=$(awk -F'"' '/^  "version"[[:space:]]*:/{print $4; exit}' "$root/manifest.json")
  lock=$(awk -F'"' '/^name = "scarlett-tui"$/{getline; print $2; exit}' "$root/Cargo.lock")
  [ -n "$cargo" ] || refuse "no version in Cargo.toml"
  printf '%s' "$cargo" | grep -Eqx '(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)' ||
    refuse "Cargo.toml's version $cargo is not MAJOR.MINOR.PATCH (a pre-release suffix belongs on the tag only)"
  [ "$manifest" = "$cargo" ] ||
    refuse "manifest.json says ${manifest:-nothing}, Cargo.toml $cargo: one version for both (make check-versions)"
  [ "$lock" = "$cargo" ] ||
    refuse "Cargo.lock says ${lock:-nothing} for scarlett-tui, Cargo.toml $cargo (run cargo build once to update it)"
  echo "$cargo"
}

# The lines of CHANGELOG.md's "## [<section>]" up to the next "## [" or the
# link lines at the foot. Exit 3 when there is no such heading.
section_body() {
  awk -v want="## [$1]" '
    index($0, want) == 1 && (length($0) == length(want) || substr($0, length(want) + 1, 1) == " ") { on = 1; found = 1; next }
    on && (/^## \[/ || /^\[[^]]*\]: /) { on = 0 }
    on { print }
    END { exit found ? 0 : 3 }' "$root/CHANGELOG.md"
}
has_section() { # <section>: a heading with at least one non-blank line under it
  local body
  body=$(section_body "$1") || return 1
  # A here-string, not a pipe: grep -q exits at its first match, and under
  # pipefail a writer that had not finished then fails with "Broken pipe".
  grep -q '[^[:space:]]' <<<"$body"
}

# What a target is called by nfpm (Go's name, and Debian's) and by RPM.
goarch() {
  case $1 in
  x86_64-unknown-linux-gnu) echo amd64 ;;
  aarch64-unknown-linux-gnu) echo arm64 ;;
  *) refuse "unknown target $1 (expected one of: $TARGETS)" ;;
  esac
}
# The kinds of file a release holds for a target. The Arch package is x86_64
# only: Arch is, its official image is, and no file is published that the gate
# has not installed and started (docs/RELEASING.md, "The Arch package").
kinds() { # <target>
  case $1 in
  x86_64-*) echo archive deb rpm pkg ;;
  *) echo archive deb rpm ;;
  esac
}
# A file's name in the release. The packages carry the tag's own spelling
# (0.1.2-rc.1), not the package version's ~: GitHub renames an asset whose
# name has a ~, and the draft check would then miss it (docs/RELEASING.md).
file_name() { # <archive|deb|rpm|pkg> <target> <tag>
  local arch
  arch=$(goarch "$2")
  case $3 in v[0-9]*) ;; *) refuse "the tag $3 does not start with v and a version" ;; esac
  case $1 in
  archive) echo "scarlett-tui-$2-$3.tar.gz" ;;
  deb) echo "scarlett-tui_${3#v}_$arch.deb" ;;
  rpm) echo "scarlett-tui-${3#v}-1.${2%%-*}.rpm" ;;
  pkg)
    [[ " $(kinds "$2") " == *" pkg "* ]] ||
      refuse "no Arch package for $2: Arch is x86_64 only, and no install test covers another"
    echo "scarlett-tui-${3#v}-1-${2%%-*}.pkg.tar.zst"
    ;;
  *) usage ;;
  esac
}
# The packages' own version: 0.1.2 for v0.1.2, 0.1.2~rc.1 for v0.1.2-rc.1.
# dpkg and rpm sort ~ before the end of the string, so a candidate is older
# than its release. A hyphen inside the suffix becomes a dot (dry-run,
# dry.run): in every format a hyphen starts the package's revision.
# pacman gives ~ no meaning, and sorts letters straight after the number before
# the release: 0.1.2rc.1. A dot there would sort after it, and a suffix that
# starts with a digit would run into the number (0.1.2-1, 0.1.21): "pre" first.
package_version() { # <deb|rpm|pkg> <tag>
  local v=${2#v} pre sep='~'
  case $1 in
  deb | rpm) ;;
  pkg) sep= ;;
  *) usage ;;
  esac
  case $v in
  *-*)
    pre=${v#*-}
    [ "$1" = pkg ] && [[ $pre != [A-Za-z]* ]] && pre=pre$pre
    echo "${v%%-*}$sep${pre//-/.}"
    ;;
  *) echo "$v" ;;
  esac
}
# The newest glibc symbol version a binary asks for (2.34), from the version
# needs of its dynamic section; readelf reads any architecture. The floor
# check and the packages' own requirement both use it.
glibc_asked() { # <binary>
  local top
  readelf -h "$1" >/dev/null 2>&1 || refuse "$1 is not an ELF binary"
  top=$(readelf -W --version-info "$1" | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/^GLIBC_//' | sort -uV | tail -n1) || true
  [ -n "$top" ] || refuse "$1 asks for no glibc symbol version: is it a dynamically linked glibc binary?"
  echo "$top"
}
# What nfpm.yaml has one packager's package depend on, a line each.
depends_of() { # <deb|rpm|archlinux>
  awk -v want="  $1:" '
    /^[a-z]/ { all = ($0 == "overrides:") }
    /^  [a-z]/ { mine = (all && $0 == want); on = 0 }
    mine && /^    [a-z]/ { on = ($0 == "    depends:"); next }
    on && sub(/^      - /, "") { print }' "$root/nfpm.yaml"
}
nfpm_pin() {
  local mise flow
  mise=$(awk -F'"' '/^nfpm[[:space:]]*=/{print $2; exit}' "$root/mise.toml")
  flow=$(awk '$1 == "NFPM_VERSION:"{print $2; exit}' "$root/.github/workflows/release.yml")
  [ -n "$mise" ] || refuse "no nfpm in mise.toml"
  [ "$mise" = "$flow" ] ||
    refuse "the release workflow's NFPM_VERSION is ${flow:-missing}, mise.toml's nfpm $mise: one version for both, and the workflow's two hashes with it"
  echo "$mise"
}
# A value of Cargo.toml's [package.metadata.binstall], its templates filled
# in as cargo-binstall does for the release v<version>.
binstall() { # <key> <target> <version>
  local t
  t=$(awk -v key="$1" '
    /^\[/ { on = ($0 == "[package.metadata.binstall]") }
    on && index($0, key " = \"") == 1 { sub(/^[^"]*"/, ""); sub(/"[^"]*$/, ""); print; exit }' "$root/Cargo.toml")
  [ -n "$t" ] || refuse "Cargo.toml's [package.metadata.binstall] has no $1"
  printf '%s\n' "$t" | sed -e 's/{ *repo *}/REPO/g' -e 's/{ *name *}/scarlett-tui/g' \
    -e 's/{ *bin *}/scarlett-tui/g' -e "s/{ *target *}/$2/g" -e "s/{ *version *}/$3/g" \
    -e 's/{ *archive-suffix *}/.tar.gz/g' -e 's/{ *binary-ext *}//g'
}

cmd=${1:-}
[ $# -gt 0 ] && shift
case $cmd in
version)
  [ $# -eq 0 ] || usage
  version
  ;;
tag)
  [ $# -eq 1 ] || usage
  v=$(version)
  t=$1
  case $t in
  "v$v")
    pre=false crate=publish
    has_section "$v" ||
      refuse "CHANGELOG.md has no section \"## [$v]\" with a line in it: fold Unreleased into it in the commit before the tag"
    sec=$v
    ;;
  "v$v"-*)
    printf '%s' "${t#"v$v"-}" | grep -Eqx '[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*' ||
      refuse "the tag $t has a pre-release suffix that is not SemVer (dot-separated letters, digits and hyphens)"
    # Never "publish": Cargo.toml's version is the release's, so publishing a
    # candidate would use up the release's version on crates.io for good.
    pre=true crate=prove
    # A release candidate's notes: its own section if it has one, else the
    # version's.
    if has_section "${t#v}"; then
      sec=${t#v}
    elif has_section "$v"; then
      sec=$v
    else
      refuse "CHANGELOG.md has no section \"## [${t#v}]\" or \"## [$v]\" with a line in it: fold Unreleased into [$v] in the commit before the tag"
    fi
    ;;
  *) refuse "the tag $t is not v$v or v$v-<pre-release>: Cargo.toml and manifest.json say $v" ;;
  esac
  printf 'tag=%s\nversion=%s\nprerelease=%s\nsection=%s\ncrate=%s\n' "$t" "$v" "$pre" "$sec" "$crate"
  ;;
dry-run)
  [ $# -eq 0 ] || usage
  v=$(version)
  if has_section Unreleased; then
    sec=Unreleased
  else
    sec=$(awk '/^## \[/ && !/^## \[Unreleased\]/ { s = $0; sub(/^## \[/, "", s); sub(/\].*$/, "", s); print s; exit }' "$root/CHANGELOG.md")
    if [ -z "$sec" ] || ! has_section "$sec"; then
      refuse "CHANGELOG.md has nothing for a dry run: Unreleased is empty and no version is released below it"
    fi
  fi
  printf 'tag=%s\nversion=%s\nprerelease=%s\nsection=%s\ncrate=none\n' "v$v-dry-run" "$v" true "$sec"
  ;;
notes)
  [ $# -eq 2 ] || usage
  body=$(section_body "$1") || refuse "CHANGELOG.md has no section \"## [$1]\""
  # Drop the blank lines at either end.
  printf '%s\n' "$body" | awk '/[^[:space:]]/ { started = 1 } started { a[++n] = $0 } /[^[:space:]]/ { last = n } END { for (i = 1; i <= last; i++) print a[i] }' >"$2"
  [ -s "$2" ] || refuse "CHANGELOG.md's section [$1] is empty"
  ;;
on-main)
  [ $# -eq 2 ] || usage
  c=$(git -C "$root" rev-parse --verify --quiet "$1^{commit}") || refuse "no commit $1"
  m=$(git -C "$root" rev-parse --verify --quiet "$2^{commit}") || refuse "no branch $2 to check the tag against"
  git -C "$root" merge-base --is-ancestor "$c" "$m" ||
    refuse "the tag's commit ${c:0:12} is not on $2: tag a commit on main"
  echo "on main: ${c:0:12} is on $2"
  ;;
stable)
  [ $# -eq 2 ] || usage
  c=$(git -C "$root" rev-parse --verify --quiet "$1^{commit}") || refuse "no commit $1"
  if [ "$2" = - ]; then
    echo "create: stable does not exist yet; it starts at ${c:0:12}"
    exit 0
  fi
  s=$(git -C "$root" rev-parse --verify --quiet "$2^{commit}") || refuse "no branch $2"
  if [ "$s" = "$c" ]; then
    echo "unchanged: stable is already at ${c:0:12}"
  elif git -C "$root" merge-base --is-ancestor "$s" "$c"; then
    echo "fast-forward: stable ${s:0:12} -> ${c:0:12}"
  else
    refuse "stable (${s:0:12}) is not an ancestor of ${c:0:12}: it cannot fast-forward, and stable is never forced (docs/RELEASING.md). Find out how stable got there before releasing"
  fi
  ;;
glibc)
  [ $# -eq 2 ] || usage
  bin=$1 floor=$2
  [ -f "$bin" ] || refuse "no binary $bin"
  printf '%s' "$floor" | grep -Eqx '[0-9]+\.[0-9]+' || usage
  top=$(glibc_asked "$bin")
  [ "$(printf '%s\n%s\n' "$top" "$floor" | sort -V | tail -n1)" = "$floor" ] ||
    refuse "$bin asks for GLIBC_$top, newer than the floor $floor: build it in the old-glibc image (docs/RELEASING.md)"
  # Only glibc's own libraries, libgcc's unwinder and ALSA's: libasound is
  # linked dynamically, never statically (AGENTS.md).
  needed=$(readelf -d "$bin" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p')
  grep -qx 'libasound\.so\.2' <<<"$needed" || refuse "$bin does not link libasound.so.2 dynamically"
  other=$(printf '%s\n' "$needed" | grep -Evx 'lib(c|m|pthread|dl|rt)\.so\.[0-9]+|libgcc_s\.so\.1|libasound\.so\.2|ld-linux[-a-z0-9_.]*\.so\.[0-9]+' || true)
  [ -z "$other" ] || refuse "$bin links more than glibc, libgcc_s and libasound: $(echo "$other" | xargs)"
  echo "glibc ok: asks for GLIBC_$top at most (floor $floor); links $(echo "$needed" | xargs)"
  ;;
licences)
  [ $# -eq 1 ] || usage
  command -v cargo-about >/dev/null || refuse "cargo-about is not installed (mise x github:EmbarkStudios/cargo-about@0.9.3 -- ...)"
  cargo-about generate --manifest-path "$root/Cargo.toml" -c "$root/scripts/about.toml" \
    --fail -o "$1" "$root/scripts/about.hbs"
  grep -q 'MIT License' "$1" || refuse "$1 has no MIT licence text: cargo-about wrote something unexpected"
  echo "licences ok: $1 ($(grep -c '^Used by:$' "$1") licence texts)"
  ;;
archive)
  [ $# -eq 5 ] || usage
  target=$1 tag=$2 bin=$3 lic=$4 out=$5
  case " $TARGETS " in *" $target "*) ;; *) refuse "unknown target $target (expected one of: $TARGETS)" ;; esac
  case $tag in v*) ;; *) refuse "the tag $tag does not start with v" ;; esac
  [ -x "$bin" ] || refuse "no executable $bin"
  [ -s "$lic" ] || refuse "no licence file $lic"
  file=$(file_name archive "$target" "$tag")
  name=${file%.tar.gz}
  stage=$(mktemp -d)
  trap 'rm -rf -- "$stage"' EXIT
  mkdir -p "$stage/$name" "$out"
  install -m 755 "$bin" "$stage/$name/scarlett-tui"
  for f in LICENSE README.md CREDITS.md CHANGELOG.md; do install -m 644 "$root/$f" "$stage/$name/$f"; done
  install -m 644 "$lic" "$stage/$name/THIRD-PARTY-LICENSES.txt"
  # The same bytes from the same inputs: fixed order, owner and times.
  epoch=${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct 2>/dev/null || echo 0)}
  tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$epoch" \
    -C "$stage" -cf - "$name" | gzip -n >"$out/$name.tar.gz"
  # One top-level folder of the archive's name, holding the binary.
  tops=$(tar -tzf "$out/$name.tar.gz" | cut -d/ -f1 | sort -u)
  [ "$tops" = "$name" ] || refuse "$name.tar.gz does not hold exactly one top-level folder $name"
  listing=$(tar -tzf "$out/$name.tar.gz")
  grep -qx "$name/scarlett-tui" <<<"$listing" || refuse "$name.tar.gz has no $name/scarlett-tui"
  # Where cargo-binstall looks, from Cargo.toml's templates: the download's
  # address, and the binary's path inside the archive. tgz covers .tar.gz.
  fmt=$(binstall pkg-fmt "$target" "${tag#v}")
  [ "$fmt" = tgz ] || refuse "Cargo.toml's binstall pkg-fmt is $fmt, and the archive is a tgz"
  url=$(binstall pkg-url "$target" "${tag#v}")
  [ "$url" = "REPO/releases/download/$tag/$name.tar.gz" ] ||
    refuse "cargo-binstall would download $url, and the archive is REPO/releases/download/$tag/$name.tar.gz: Cargo.toml's binstall pkg-url and the archive's name must agree"
  path=$(binstall bin-dir "$target" "${tag#v}")
  grep -qxF -- "$path" <<<"$listing" ||
    refuse "cargo-binstall would look for $path, which $name.tar.gz does not hold: Cargo.toml's binstall bin-dir and the archive's folder must agree"
  echo "archive ok: $out/$name.tar.gz"
  tar -tvzf "$out/$name.tar.gz"
  ;;
nfpm-pin)
  [ $# -eq 0 ] || usage
  nfpm_pin
  ;;
name)
  [ $# -eq 3 ] || usage
  file_name "$@"
  ;;
package-version)
  [ $# -eq 2 ] || usage
  package_version "$@"
  ;;
packages)
  [ $# -eq 5 ] || usage
  target=$1 tag=$2 bin=$3 lic=$4 out=$5
  deb=$(file_name deb "$target" "$tag")
  rpm=$(file_name rpm "$target" "$tag")
  arch=$(goarch "$target")
  pkg=
  if [[ " $(kinds "$target") " == *" pkg "* ]]; then pkg=$(file_name pkg "$target" "$tag"); fi
  [ -x "$bin" ] || refuse "no executable $bin"
  [ -s "$lic" ] || refuse "no licence file $lic"
  top=$(glibc_asked "$bin")
  # What the .rpm requires is a library by its soname, which Fedora, RHEL and
  # openSUSE all provide; a package's name is one distribution's.
  requires=$(depends_of rpm)
  [ -n "$requires" ] || refuse "nfpm.yaml's .rpm depends on nothing"
  named=$(grep -Evx 'lib[a-z_]+\.so\.[0-9]+\([^()]*\)\(64bit\)' <<<"$requires" || true)
  [ -z "$named" ] || refuse "nfpm.yaml's .rpm depends on $(paste -sd, <<<"$named"), not a library's soname like libasound.so.2()(64bit): package names differ between Fedora and openSUSE"
  # The Arch package the same, in pacman's words; glibc has none, so its name.
  requires=$(depends_of archlinux)
  [ -n "$requires" ] || refuse "nfpm.yaml's Arch package depends on nothing"
  named=$(grep -Evx 'lib[a-z_]+\.so=[0-9]+-64|glibc>=.*' <<<"$requires" || true)
  [ -z "$named" ] || refuse "nfpm.yaml's Arch package depends on $(paste -sd, <<<"$named"), not a library's soname like libasound.so=2-64: Arch moves libraries between packages"
  pin=$(nfpm_pin)
  command -v nfpm >/dev/null || refuse "nfpm is not installed (mise install, in this folder)"
  have=$(nfpm --version | awk '$1 == "GitVersion:"{print $2}')
  [ "$have" = "$pin" ] || refuse "nfpm is ${have:-of no known version}, and the pin is $pin"
  mkdir -p "$out"
  # nfpm reads SOURCE_DATE_EPOCH for every time in the package.
  SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct 2>/dev/null || echo 0)}
  PKG_ARCH=$arch PKG_VERSION=$(package_version deb "$tag") PKG_GLIBC=$top
  PKG_BIN=$(realpath "$bin") PKG_LICENCES=$(realpath "$lic") PKG_ROOT=$(realpath "$root")
  export SOURCE_DATE_EPOCH PKG_ARCH PKG_VERSION PKG_GLIBC PKG_BIN PKG_LICENCES PKG_ROOT
  nfpm package --config "$root/nfpm.yaml" --packager deb --target "$out/$deb"
  nfpm package --config "$root/nfpm.yaml" --packager rpm --target "$out/$rpm"
  # Read back from the files, with no rpm or dpkg: an .rpm's header holds its
  # strings uncompressed, each ended by a NUL; a .deb is an ar archive.
  asks="libc.so.6(GLIBC_$top)(64bit)"
  strings=$(tr '\0' '\n' <"$out/$rpm" | grep -aFx -- "$asks" || true)
  [ -n "$strings" ] || refuse "$rpm does not require $asks, which is what the binary asks for"
  control=$(ar p "$out/$deb" control.tar.gz 2>/dev/null | tar -xzO ./control 2>/dev/null || true)
  grep -Eq "^Depends: (.*, )?libc6 \(>= ${top//./\\.}\)(,|\$)" <<<"$control" ||
    refuse "$deb does not depend on libc6 (>= $top), which is what the binary asks for"
  made="$out/$deb and $out/$rpm, version $PKG_VERSION"
  if [ -n "$pkg" ]; then
    PKG_VERSION=$(package_version pkg "$tag")
    nfpm package --config "$root/nfpm.yaml" --packager archlinux --target "$out/$pkg"
    # .PKGINFO is what pacman reads.
    command -v zstd >/dev/null || refuse "zstd is not installed: $pkg cannot be read back"
    info=$(tar --zstd -xOf "$out/$pkg" .PKGINFO 2>/dev/null || true)
    for line in "pkgname = scarlett-tui" "pkgver = $PKG_VERSION-1" "arch = ${target%%-*}" "depend = glibc>=$top"; do
      grep -qxF -- "$line" <<<"$info" || refuse "$pkg does not say \"$line\" in its .PKGINFO"
    done
    made+="; $out/$pkg, version $PKG_VERSION"
  fi
  echo "packages ok: $made, for glibc $top or newer"
  ;;
files)
  [ $# -eq 2 ] || usage
  dir=$1 tag=$2
  want=$(for t in $TARGETS; do for k in $(kinds "$t"); do file_name "$k" "$t" "$tag"; done; done | sort | xargs)
  have=$(cd "$dir" && for f in *; do [ -e "$f" ] && printf '%s\n' "$f"; done | grep -vx SHA256SUMS | sort | xargs || true)
  [ "$have" = "$want" ] || refuse "the files are not the release's.
  Expected: $want
  Found:    $have"
  # shellcheck disable=SC2086 # the names have no spaces; one word each
  (cd "$dir" && sha256sum -- $want >SHA256SUMS && sha256sum -c --quiet SHA256SUMS)
  cat "$dir/SHA256SUMS"
  ;;
on-crates)
  [ $# -eq 2 ] || usage
  v=$(version)
  [ "$1" = "$v" ] || refuse "asked crates.io about $1, and Cargo.toml's version is $v"
  # A line of JSON for each version ever published, yanked ones too: neither
  # can be published again.
  grep -q '^{"name":"scarlett-tui","vers":"' "$2" 2>/dev/null ||
    refuse "$2 is not crates.io's index of scarlett-tui, so whether $v is published is not known"
  if grep -qF "{\"name\":\"scarlett-tui\",\"vers\":\"$v\"," "$2"; then echo published; else echo missing; fi
  ;;
same)
  [ $# -eq 2 ] || usage
  built=$1 got=$2
  [ -d "$built" ] || refuse "no folder $built"
  [ -d "$got" ] || refuse "no folder $got"
  names() { find "$1" -mindepth 1 -maxdepth 1 -printf '%f\n' | LC_ALL=C sort; }
  b=$(names "$built")
  g=$(names "$got")
  missing=$(LC_ALL=C comm -23 <(printf '%s\n' "$b") <(printf '%s\n' "$g") | xargs)
  extra=$(LC_ALL=C comm -13 <(printf '%s\n' "$b") <(printf '%s\n' "$g") | xargs)
  [ -z "$missing" ] || refuse "the release is missing a file that was built: $missing. Leave the draft for the maintainer; publish nothing"
  [ -z "$extra" ] || refuse "the release holds a file that was not built: $extra. Leave the draft for the maintainer; publish nothing"
  [ -f "$built/SHA256SUMS" ] || refuse "no SHA256SUMS in $built"
  cmp -s "$built/SHA256SUMS" "$got/SHA256SUMS" ||
    refuse "the release's SHA256SUMS differs from the one built. Leave the draft for the maintainer; publish nothing"
  # Every name in it, no line it cannot read; the downloaded copies, not the built.
  (cd "$got" && sha256sum -c --strict --quiet SHA256SUMS) >&2 ||
    refuse "a file in the release does not match SHA256SUMS. Leave the draft for the maintainer; publish nothing"
  echo "same ok: $(printf '%s\n' "$g" | wc -l) files, the names and SHA256SUMS as built, every checksum passes"
  ;;
*) usage ;;
esac
