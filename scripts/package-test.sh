#!/usr/bin/env bash
# One file of a release, installed, run and removed the way a person would,
# in a clean distribution. .github/workflows/release.yml runs it on every
# file before anything is published (docs/RELEASING.md, "The install tests").
#
#   package-test.sh <deb|rpm|pkg|archive> <file> <version>
#
# <version> is what `scarlett-tui --version` must print. Runs as root in a
# throwaway container and nowhere else: it installs and removes packages.
# By hand, from the repository, with the images release.yml pins:
#
#   podman run --rm -v "$PWD:/repo:ro" -v "$PWD/dist:/dist:ro" ubuntu:24.04 \
#     bash /repo/scripts/package-test.sh deb /dist/<file>.deb 0.1.2
#
# deb needs apt (Debian, Ubuntu), rpm needs dnf (Fedora, RHEL and its
# rebuilds) or zypper (openSUSE), pkg and archive need pacman (Arch: its
# package, and the release archive's binary). Needs the network for the
# dependencies, and jq and script(1) for the checks. No Scarlett.
set -euo pipefail

fail() {
  echo "package-test: $*" >&2
  exit 1
}
[ $# -eq 3 ] || { sed -n '/^#   package-test.sh/s/^# *//p' "$0" >&2; exit 2; }
kind=$1 file=$2 version=$3
[ -f "$file" ] || fail "no file $file"
# Podman and Docker each leave one of these; a real machine has neither.
[ -e /run/.containerenv ] || [ -e /.dockerenv ] || fail "not in a container: this installs and removes packages"
[ "$(id -u)" = 0 ] || fail "not root in the container"
file=$(realpath "$file")
# shellcheck disable=SC1091 # the container's
distro=$(. /etc/os-release && echo "$PRETTY_NAME")
echo "package-test: $(basename "$file") on $distro ($(uname -m))"

export HOME=/root DEBIAN_FRONTEND=noninteractive TERM=xterm-256color LC_ALL=C.UTF-8
work=$(mktemp -d)
desktop="/usr/share/applications/Scarlett TUI.desktop"
doc=/usr/share/doc/scarlett-tui
lic=/usr/share/licenses/scarlett-tui

# The person's event log from before: removing the package must leave it.
log="$HOME/.local/state/scarlett-tui/scarlett-tui.log"
mkdir -p "$(dirname "$log")"
echo "package-test: a line from before" >"$log"

# The package goes in before the tools the checks need, so none of their
# dependencies can stand in for one it forgot to name.
want=()
# Arch is a rolling distribution: brought up to date first, the keyring before
# the rest, as .github/workflows/packaging.yml does.
arch_update() {
  pacman -Sy --noconfirm --needed archlinux-keyring >/dev/null
  pacman -Su --noconfirm --needed "$@" >/dev/null
}

case $kind in
deb)
  apt-get update -qq
  apt-get install -y "$file"
  apt-get install -y -qq --no-install-recommends jq bsdutils >/dev/null
  bin=/usr/bin/scarlett-tui
  list=$(dpkg -L scarlett-tui)
  want=("$bin" "$desktop" "$doc/copyright" "$doc/THIRD-PARTY-LICENSES.txt")
  have=$(dpkg-query -W -f '${Version}' scarlett-tui)
  candidate="$version~*"
  older() { dpkg --compare-versions "$1" lt "$2"; }
  ;;
rpm)
  if command -v dnf >/dev/null; then
    dnf install -y "$file"
    # script(1) by its path: util-linux-script on Fedora, util-linux on RHEL.
    dnf install -y -q jq /usr/bin/script >/dev/null
  else
    # The packages carry no GPG signature (docs/RELEASING.md); zypper stops
    # for that, dnf does not for a local file.
    zypper --non-interactive install --allow-unsigned-rpm "$file"
    zypper --non-interactive --quiet install jq util-linux >/dev/null
  fi
  bin=/usr/bin/scarlett-tui
  list=$(rpm -ql scarlett-tui)
  want=("$bin" "$desktop" "$lic/LICENSE" "$lic/THIRD-PARTY-LICENSES.txt")
  have=$(rpm -q --qf '%{VERSION}' scarlett-tui)
  candidate="$version~*"
  older() { [ "$(rpm --eval "%{lua:print(rpm.vercmp('$1', '$2'))}")" = -1 ]; }
  ;;
pkg)
  arch_update
  pacman -U --noconfirm "$file"
  pacman -S --noconfirm --needed jq util-linux >/dev/null
  bin=/usr/bin/scarlett-tui
  list=$(pacman -Qlq scarlett-tui)
  want=("$bin" "$desktop" "$lic/LICENSE" "$lic/THIRD-PARTY-LICENSES.txt")
  have=$(pacman -Q scarlett-tui)
  have=${have#* } have=${have%-*}
  # pacman's order: 0.1.2rc.1 is older than 0.1.2, 0.1.2.rc.1 is not.
  candidate="${version}[A-Za-z]*"
  older() { [ "$(vercmp "$1" "$2")" = -1 ]; }
  ;;
archive)
  arch_update alsa-lib
  pacman -S --noconfirm --needed jq util-linux >/dev/null
  tar -xzf "$file" -C "$work"
  dir="$work/$(basename "$file" .tar.gz)"
  bin="$dir/scarlett-tui"
  list=$(find "$dir" -type f)
  for f in scarlett-tui LICENSE README.md CREDITS.md CHANGELOG.md THIRD-PARTY-LICENSES.txt; do want+=("$dir/$f"); done
  ;;
*) fail "unknown kind $kind (deb, rpm, pkg or archive)" ;;
esac

if [ "$kind" != archive ]; then
  want+=("$doc/README.md" "$doc/CHANGELOG.md" "$doc/CREDITS.md")
  # Compared as files: on Fedora /usr/sbin is the same folder as /usr/bin.
  [ "$(command -v scarlett-tui)" -ef "$bin" ] || fail "scarlett-tui is not $bin on PATH"
  [ "$(stat -c '%a %U' "$desktop")" = "644 root" ] || fail "$desktop is not root's with mode 644"
  # shellcheck disable=SC2053 # $candidate is a pattern
  # The release's own version, or one that sorts before it.
  [ "$have" = "$version" ] || { [[ $have == $candidate ]] && older "$have" "$version"; } ||
    fail "the package's version $have is neither $version nor a candidate older than it"
  echo "ok: the package's version is $have"
fi
for f in "${want[@]}"; do
  grep -qxF -- "$f" <<<"$list" || fail "the file list has no $f:
$list"
done
[ "$(stat -c '%a' "$bin")" = 755 ] || fail "$bin does not have mode 755"
echo "ok: ${#want[@]} expected files"

libs=$(ldd "$bin")
if grep -q 'not found' <<<"$libs"; then fail "a library is missing:
$libs"; fi
echo "ok: every library is found"

out=$("$bin" --version)
[ "$out" = "scarlett-tui $version" ] || fail "--version says '$out', not 'scarlett-tui $version'"
echo "ok: $out"

"$bin" --list >/dev/null || fail "--list exits $?"
"$bin" --list --json >"$work/list.json" || fail "--list --json exits $?"
jq -e 'type == "array"' "$work/list.json" >/dev/null || fail "--list --json is not a JSON array: $(cat "$work/list.json")"
# docs/JSON.md: 1 and a disconnected state with no Focusrite card, as in CI.
# On a developer's machine with one attached the container may still see it in
# /proc/asound while its /dev/snd is hidden: 3, and why.
no_card=1 why=null
if grep -qs '^1235:' /proc/asound/card*/usbid; then no_card=3 why='"device_missing"'; fi
rc=0
"$bin" --json >"$work/state.json" || rc=$?
[ "$rc" = "$no_card" ] || fail "--json exits $rc, not $no_card: $(cat "$work/state.json")"
jq -e ".type == \"state\" and .connected == false and .control_error == $why" "$work/state.json" >/dev/null ||
  fail "--json is not the disconnected state expected: $(cat "$work/state.json")"
echo "ok: --list, --list --json exit 0; --json exits $rc with a disconnected state"

# The TUI in a real pseudo-terminal: wait until it has taken the screen,
# press q, and look at what it leaves. The input stays open until script
# ends, which would otherwise send an end-of-file of its own.
cat >"$work/tui.sh" <<'EOF'
stty rows 30 cols 95
stty -a >"$2/before"
"$1"
rc=$?
stty -a >"$2/after"
exit "$rc"
EOF
enter=$'\e[?1049h' leave=$'\e[?1049l' show=$'\e[?25h'
: >"$work/screen"
rc=0
{
  for _ in $(seq 100); do
    if grep -qF -- "$enter" "$work/screen"; then break; fi
    sleep 0.1
  done
  sleep 1
  printf q
  for _ in $(seq 100); do
    if [ -e "$work/after" ]; then break; fi
    sleep 0.1
  done
} | timeout 30 script -qefc "bash $work/tui.sh $bin $work" "$work/screen" >/dev/null || rc=$?
[ "$rc" = 0 ] || fail "the TUI exits $rc after q (124: it did not end)"
grep -qF -- "$enter" "$work/screen" || fail "the TUI never took the screen"
tail=$(<"$work/screen")
tail=${tail##*"$enter"}
[[ $tail == *"$leave"* ]] || fail "the TUI did not give the screen back"
[[ $tail == *"$show"* ]] || fail "the TUI left the cursor hidden"
# As text: Fedora's and Arch's images have neither cmp nor diff.
before=$(<"$work/before") after=$(<"$work/after")
[ -n "$before" ] && [ "$before" = "$after" ] || fail "the TUI left the terminal's settings changed:
$before
after:
$after"
echo "ok: the TUI starts, q ends it with exit 0, the terminal is as it was"

case $kind in
deb) apt-get remove -y scarlett-tui ;;
rpm) if command -v dnf >/dev/null; then dnf remove -y scarlett-tui; else zypper --non-interactive remove scarlett-tui; fi ;;
pkg) pacman -R --noconfirm scarlett-tui ;;
archive) rm -r -- "$dir" ;;
esac
for f in "$bin" "$desktop" "$doc" "$lic"; do
  [ ! -e "$f" ] || fail "$f is still there after the removal"
done
grep -qxF "package-test: a line from before" "$log" || fail "the removal took the person's event log"
echo "ok: removed; the event log in the home folder stays"
echo "package-test: ok ($kind, $distro)"
