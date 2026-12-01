#!/usr/bin/env bash
# Install the scarlett-tui binary from this repository's own GitHub release,
# for this machine, into ~/.local/bin. The bar panel's "Install TUI" and
# "Update TUI" buttons run this, and only on that click (issue #52); it also
# runs by hand. It needs bash, curl, sha256sum, tar and gzip, and never asks
# for a password: it writes one file in a folder the person owns.
#
# What it trusts (docs/RELEASING.md "What the one-click install checks"):
# the archive's SHA-256 must match the release's own SHA256SUMS, both fetched
# over HTTPS from github.com/kinggs/scarlett-tui, and, when the GitHub CLI is
# installed and logged in, the archive's build attestation must verify as
# made by this repository's release workflow for this tag. Without `gh` the
# hash guards against a broken or cut-off download, not against someone who
# can replace the release's files; the output says which was checked.
#
# Usage:
#   install-binary.sh [--print] [--version X.Y.Z | --tag vX.Y.Z[-pre]]
#                     [--bin-dir DIR] [--force]
#
#   --print        say what it would fetch and where it would install; fetch
#                  and change nothing
#   --version X    install release vX (default: this plugin's own version,
#                  from manifest.json next to this folder)
#   --tag TAG      install release TAG, a pre-release included (also
#                  SCARLETT_TUI_RELEASE_TAG); for trying a release candidate
#   --bin-dir DIR  install into DIR (also SCARLETT_TUI_BIN_DIR; default
#                  ~/.local/bin)
#   --force        replace a scarlett-tui that is newer, or that does not say
#                  its version
#
# Exit codes:
#   0  installed, or that version was already there
#   1  usage error
#   2  no release binary for this machine (not Linux on x86_64 or aarch64)
#   3  a tool it needs is not installed
#   4  the download failed
#   5  a check failed: SHA-256, attestation, archive contents, or the binary
#      did not start; nothing was installed
#   6  refused: a newer scarlett-tui, or one that does not say its version,
#      is already there (--force replaces it)
#   7  the install folder cannot be written
set -euo pipefail
umask 022

# Fixed: the one place anything is downloaded from. scripts/check-plugin.sh
# fails on any other address in this file.
readonly REPO=kinggs/scarlett-tui
readonly RELEASES=https://github.com/kinggs/scarlett-tui/releases/download
readonly WORKFLOW=kinggs/scarlett-tui/.github/workflows/release.yml
readonly MAX_ARCHIVE_BYTES=$((64 * 1024 * 1024))
readonly MAX_SUMS_BYTES=65536

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

fail() { # <exit code> <one sentence>
  printf 'install-binary: %s\n' "$2" >&2
  exit "$1"
}
say() { printf '%s\n' "$*"; }
# A path for people: ~ for the home folder.
shown() {
  case $1 in
  "$HOME"/*) printf '%s/%s' "~" "${1#"$HOME"/}" ;;
  *) printf '%s' "$1" ;;
  esac
}

print=false
force=false
version=
tag=${SCARLETT_TUI_RELEASE_TAG:-}
bin_dir=${SCARLETT_TUI_BIN_DIR:-}
while [ $# -gt 0 ]; do
  case $1 in
  --print) print=true ;;
  --force) force=true ;;
  --version)
    [ $# -ge 2 ] || fail 1 "--version needs a version, such as 0.1.0"
    version=$2
    tag=
    shift
    ;;
  --tag)
    [ $# -ge 2 ] || fail 1 "--tag needs a release tag, such as v0.1.0-rc.1"
    tag=$2
    version=
    shift
    ;;
  --bin-dir)
    [ $# -ge 2 ] || fail 1 "--bin-dir needs a folder"
    bin_dir=$2
    shift
    ;;
  -h | --help)
    sed -n '2,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d; s/^# \{0,1\}//'
    exit 0
    ;;
  *) fail 1 "unknown argument '$1' (see --help)" ;;
  esac
  shift
done

# Which release: a tag, a version, or this plugin's own version.
if [ -z "$tag" ]; then
  if [ -z "$version" ]; then
    [ -f "$here/../manifest.json" ] || fail 1 "no manifest.json beside this script; give --version"
    version=$(sed -nE 's/^  "version"[[:space:]]*:[[:space:]]*"([^"]*)".*/\1/p' "$here/../manifest.json" | head -n 1)
  fi
  [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail 1 "'$version' is not a version such as 0.1.0"
  tag=v$version
fi
[[ $tag =~ ^v([0-9]+\.[0-9]+\.[0-9]+)(-[0-9A-Za-z][0-9A-Za-z.-]*)?$ ]] ||
  fail 1 "'$tag' is not a release tag such as v0.1.0 or v0.1.0-rc.1"
# What the binary says: a release candidate's binary carries the release's
# version (Cargo.toml has no pre-release part; docs/RELEASING.md).
version=${BASH_REMATCH[1]}

[ "$(uname -s)" = Linux ] || fail 2 "there is no release binary for $(uname -s); build it from source (README, Install)"
case $(uname -m) in
x86_64 | amd64) target=x86_64-unknown-linux-gnu ;;
aarch64 | arm64) target=aarch64-unknown-linux-gnu ;;
*) fail 2 "there is no release binary for $(uname -m) machines, only x86_64 and aarch64; build it from source (README, Install)" ;;
esac

if [ -z "$bin_dir" ]; then
  [ -n "${HOME:-}" ] || fail 1 "HOME is not set; give --bin-dir"
  bin_dir=$HOME/.local/bin
fi
case $bin_dir in
/*) ;;
*) fail 1 "--bin-dir must be an absolute path" ;;
esac
bin_dir=${bin_dir%/}
dest=$bin_dir/scarlett-tui

name=scarlett-tui-$target-$tag
asset=$name.tar.gz
url=$RELEASES/$tag/$asset
sums_url=$RELEASES/$tag/SHA256SUMS

for tool in curl sha256sum tar gzip; do
  command -v "$tool" >/dev/null 2>&1 || fail 3 "it needs $tool, which is not installed"
done
have_gh=false
if command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1; then
  have_gh=true
fi

if $print; then
  say "Would download $url"
  say "and $sums_url,"
  say "check the archive's SHA-256 against SHA256SUMS,"
  if $have_gh; then
    say "check its build attestation: gh attestation verify --repo $REPO --signer-workflow $WORKFLOW --source-ref refs/tags/$tag,"
  else
    say "not check its build attestation (gh is not installed or not logged in),"
  fi
  say "extract $name/scarlett-tui, check it prints 'scarlett-tui $version',"
  say "and install it as $(shown "$dest")."
  exit 0
fi

# What is there already. A newer binary, or one that does not say its
# version (a link, a script, something else), is never replaced silently.
installed=
if [ -L "$dest" ] || { [ -e "$dest" ] && [ ! -f "$dest" ]; }; then
  $force || fail 6 "$(shown "$dest") is a link or not a file, so it was left alone (--force replaces it)"
elif [ -e "$dest" ]; then
  out=$(timeout 10 "$dest" --version 2>/dev/null || true)
  if [[ $out =~ ^scarlett-tui\ ([0-9]+\.[0-9]+\.[0-9]+)$ ]]; then
    installed=${BASH_REMATCH[1]}
  fi
  if [ -z "$installed" ]; then
    $force || fail 6 "$(shown "$dest") does not say its version, so it was left alone (--force replaces it)"
  elif [ "$installed" = "$version" ] && ! $force; then
    say "Installed: scarlett-tui $version is already in $(shown "$bin_dir")."
    installed=same
  elif [ "$(printf '%s\n%s\n' "$installed" "$version" | sort -V | tail -n 1)" != "$version" ]; then
    $force || fail 6 "$(shown "$dest") is scarlett-tui $installed, newer than $version, so it was left alone (--force replaces it)"
  fi
fi

path_notes() {
  case ":$PATH:" in
  *":$bin_dir:"*)
    found=$(command -v scarlett-tui 2>/dev/null || true)
    if [ -n "$found" ] && [ "$found" != "$dest" ]; then
      say "Note: $(shown "$found") comes first on PATH, so that one runs, not this one."
    fi
    ;;
  *) say "Note: $(shown "$bin_dir") is not on PATH, so the panel and terminals cannot find scarlett-tui; add it to PATH and log in again." ;;
  esac
}
if [ "$installed" = same ]; then
  path_notes
  exit 0
fi

scratch=$(mktemp -d)
stage=
cleanup() {
  rm -rf -- "${scratch:?}"
  if [ -n "$stage" ]; then rm -f -- "$stage"; fi
}
trap cleanup EXIT
trap 'exit 130' INT TERM HUP

fetch() { # <url> <file> <max bytes>
  local code=0
  curl --fail --silent --show-error --location --proto =https --proto-redir =https --tlsv1.2 \
    --connect-timeout 20 --max-time 300 --retry 2 --max-filesize "$3" \
    --output "$2" "$1" 2>/dev/null || code=$?
  case $code in
  0) return 0 ;;
  6 | 7) fail 4 "the download failed: GitHub cannot be reached (is the network up?)" ;;
  22) fail 4 "the download failed: GitHub has no $(basename "$1") in release $tag (is $tag published yet?)" ;;
  18 | 56 | 92) fail 4 "the download failed: it was cut off" ;;
  28) fail 4 "the download failed: it timed out" ;;
  63) fail 4 "the download failed: the file is larger than expected" ;;
  *) fail 4 "the download failed (curl exit $code)" ;;
  esac
}

say "Downloading scarlett-tui $version for $(uname -m) from github.com/$REPO…"
fetch "$sums_url" "$scratch/SHA256SUMS" "$MAX_SUMS_BYTES"
fetch "$url" "$scratch/$asset" "$MAX_ARCHIVE_BYTES"

say "Checking the SHA-256…"
want=$(awk -v f="$asset" '$2 == f || $2 == "*" f { print $1 }' "$scratch/SHA256SUMS")
[[ $want =~ ^[0-9a-f]{64}$ ]] || fail 5 "SHA256SUMS of release $tag has no single line for $asset; nothing was installed"
got=$(sha256sum "$scratch/$asset" | awk '{ print $1 }')
[ "$got" = "$want" ] || fail 5 "the archive's SHA-256 does not match SHA256SUMS (a broken or changed download); nothing was installed"

if $have_gh; then
  say "Checking the build attestation…"
  timeout 120 gh attestation verify "$scratch/$asset" --repo "$REPO" \
    --signer-workflow "$WORKFLOW" --source-ref "refs/tags/$tag" \
    --deny-self-hosted-runners >/dev/null 2>&1 ||
    fail 5 "the archive's build attestation did not verify, or could not be fetched; nothing was installed"
else
  say "Build attestation not checked: gh is not installed or not logged in."
fi

# Only the one file, and only if it is a plain file in the archive.
member=$name/scarlett-tui
listing=$(tar -tvzf "$scratch/$asset" "$member" 2>/dev/null) ||
  fail 5 "the archive has no $member; nothing was installed"
[ "$(printf '%s\n' "$listing" | wc -l)" -eq 1 ] && [ "${listing:0:1}" = - ] ||
  fail 5 "$member in the archive is not a plain file; nothing was installed"
mkdir "$scratch/x"
tar -xzf "$scratch/$asset" -C "$scratch/x" --no-same-owner --no-same-permissions "$member" ||
  fail 5 "the archive does not extract; nothing was installed"
new=$scratch/x/$member
[ -f "$new" ] && [ ! -L "$new" ] || fail 5 "$member did not extract as a file; nothing was installed"
chmod 755 "$new"

say "Checking that it starts…"
out=$(timeout 10 "$new" --version 2>/dev/null || true)
[ "$out" = "scarlett-tui $version" ] ||
  fail 5 "the downloaded scarlett-tui does not start here or is not $version (it needs glibc 2.35 or newer and libasound); nothing was installed"

# Into place in one rename: a copy beside the target first (same file
# system), then mv, so the target is the old file or the new one, never half.
mkdir -p -- "$bin_dir" 2>/dev/null || fail 7 "cannot create $(shown "$bin_dir")"
stage=$(mktemp "$bin_dir/.scarlett-tui.install.XXXXXX" 2>/dev/null) || fail 7 "cannot write to $(shown "$bin_dir")"
{ cp -- "$new" "$stage" && chmod 755 "$stage"; } || fail 7 "cannot write to $(shown "$bin_dir")"
mv -f -T -- "$stage" "$dest" || fail 7 "cannot replace $(shown "$dest")"
stage=

if [ -n "$installed" ]; then
  say "Installed scarlett-tui $version in $(shown "$bin_dir"), replacing $installed."
else
  say "Installed scarlett-tui $version in $(shown "$bin_dir")."
fi
path_notes
