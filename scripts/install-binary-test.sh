#!/usr/bin/env bash
# The one-click installer's refusals (scripts/install-binary.sh, issue #52),
# with no network and no device: `curl` and `uname` are stand-ins on a PATH of
# their own, and the "release" is a folder of planted files. Each fault is
# planted one at a time and must be refused with its exit code and reason,
# leaving nothing installed and nothing behind, after the unplanted release
# has installed. `make check-install` (part of `make check` and `make test`)
# runs this.
#
#   install-binary-test.sh
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
script=$here/install-binary.sh
scratch=$(mktemp -d)
trap 'chmod -R u+w -- "${scratch:?}" 2>/dev/null || true; rm -rf -- "${scratch:?}"' EXIT
n=0

v=$(sed -nE 's/^  "version"[[:space:]]*:[[:space:]]*"([^"]*)".*/\1/p' "$here/../manifest.json" | head -n 1)
tag=v$v
target=x86_64-unknown-linux-gnu
name=scarlett-tui-$target-$tag
bash_bin=$(command -v bash)

# A PATH of real tools, the stand-ins, and no gh: the attestation step is
# not reached here (it needs the network), and a logged-in gh must not
# change what is tested.
tools=$scratch/tools
mkdir -p "$tools"
for t in env sh cat sed head tail awk grep sort wc mktemp mkdir rm mv cp chmod dirname basename timeout tar gzip sha256sum touch ls; do
  real=$(command -v "$t") || { echo "install-binary-test: needs $t"; exit 1; }
  ln -s "$real" "$tools/$t"
done
ln -s "$bash_bin" "$tools/bash"

# curl: serves $FAKE_RELEASE/<file> for this repository's release addresses
# only, records each call, and plants faults on request.
cat >"$tools/curl" <<'EOF'
#!/usr/bin/env bash
out= url= proto=
while [ $# -gt 0 ]; do
  case $1 in
  --output) out=$2; shift ;;
  --proto) proto=$2; shift ;;
  --connect-timeout | --max-time | --retry | --max-filesize | --proto-redir) shift ;;
  -*) ;;
  *) url=$1 ;;
  esac
  shift
done
echo "$url" >>"$FAKE_LOG"
[ "$proto" = =https ] || exit 1
case $url in https://github.com/kinggs/scarlett-tui/releases/download/*) ;; *) exit 99 ;; esac
file=$FAKE_RELEASE/${url##*/}
[ -f "$file" ] || exit 22
case ${FAKE_FAULT:-}:$url in
partial:*.tar.gz) head -c 100 "$file" >"$out"; exit 18 ;;
short:*.tar.gz) head -c 100 "$file" >"$out"; exit 0 ;;
esac
cp "$file" "$out"
EOF
cat >"$tools/uname" <<'EOF'
#!/bin/sh
case $1 in -m) echo "${FAKE_MACHINE:-x86_64}" ;; *) echo "${FAKE_SYSTEM:-Linux}" ;; esac
EOF
chmod +x "$tools/curl" "$tools/uname"

# A release: one archive holding a stand-in binary (it marks that it ran),
# and SHA256SUMS. <prints> is what its --version says.
release=$scratch/release
make_release() { # [prints]
  local prints=${1:-scarlett-tui $v}
  rm -rf -- "$release" "$scratch/build"
  mkdir -p "$release" "$scratch/build/$name"
  printf '#!/bin/sh\ntouch "%s/ran"\necho "%s"\n' "$scratch" "$prints" >"$scratch/build/$name/scarlett-tui"
  chmod 755 "$scratch/build/$name/scarlett-tui"
  echo licence >"$scratch/build/$name/LICENSE"
  tar -czf "$release/$name.tar.gz" -C "$scratch/build" "$name"
  sums
}
sums() { (cd "$release" && sha256sum ./*.tar.gz | sed 's| \./| |' >SHA256SUMS); }

bin=$scratch/bin
tmp=$scratch/tmp
fresh() {
  rm -rf -- "$bin" "$tmp" "$scratch/ran"
  mkdir -p "$bin" "$tmp"
  : >"$scratch/log"
}
run() {
  env -i HOME="$scratch/home" PATH="$tools" TMPDIR="$tmp" FAKE_RELEASE="$release" FAKE_LOG="$scratch/log" \
    ${FAKE_FAULT:+FAKE_FAULT="$FAKE_FAULT"} ${FAKE_MACHINE:+FAKE_MACHINE="$FAKE_MACHINE"} \
    "$bash_bin" "$script" --bin-dir "$bin" "$@"
}
# Nothing half-done: no staged copy beside the target, no download left.
clean_after() { # <what>
  local staged
  for staged in "$bin"/.scarlett-tui.install.*; do
    if [ -e "$staged" ]; then echo "install-binary-test: $1 left a staged file in the install folder"; exit 1; fi
  done
  if [ -n "$(ls -A "$tmp")" ]; then
    echo "install-binary-test: $1 left its download behind"; exit 1
  fi
}
pass() { # <what> <args...>
  local what=$1
  shift
  run "$@" >"$scratch/out" 2>&1 || {
    echo "install-binary-test: $what was refused, and should pass:"
    cat "$scratch/out"
    exit 1
  }
  clean_after "$what"
  n=$((n + 1))
}
refused() { # <what> <exit code> <words> <args...>
  local what=$1 want=$2 words=$3 code=0
  shift 3
  run "$@" >"$scratch/out" 2>&1 || code=$?
  if [ "$code" -ne "$want" ]; then
    echo "install-binary-test: $what exited $code, and should exit $want:"
    cat "$scratch/out"
    exit 1
  fi
  grep -qF -- "$words" "$scratch/out" || {
    echo "install-binary-test: $what was refused, but not for \"$words\":"
    cat "$scratch/out"
    exit 1
  }
  clean_after "$what"
  n=$((n + 1))
  echo "  refused ($code), $what: $(grep -F -- "$words" "$scratch/out" | sed -n 1p | sed 's/^install-binary: //')"
}
not_installed() { # <what>
  if [ -e "$bin/scarlett-tui" ]; then echo "install-binary-test: $1 installed a binary"; exit 1; fi
}
never_ran() { # <what>
  if [ -e "$scratch/ran" ]; then echo "install-binary-test: $1 ran the downloaded binary"; exit 1; fi
}
says() { # <words>
  grep -qF -- "$1" "$scratch/out" || { echo "install-binary-test: output lacks \"$1\":"; cat "$scratch/out"; exit 1; }
}

echo "install-binary-test: the unplanted release installs"
make_release
fresh
pass "the release"
[ -x "$bin/scarlett-tui" ] || { echo "install-binary-test: nothing executable installed"; exit 1; }
[ "$("$bin/scarlett-tui")" = "scarlett-tui $v" ] || { echo "install-binary-test: the wrong file was installed"; exit 1; }
says "Downloading scarlett-tui $v"
says "Checking the SHA-256"
says "Build attestation not checked"
says "Installed scarlett-tui $v in"
says "is not on PATH"
grep -qx "https://github.com/kinggs/scarlett-tui/releases/download/$tag/$name.tar.gz" "$scratch/log" ||
  { echo "install-binary-test: it did not fetch the plugin's own version, $tag"; exit 1; }
pass "the same version again"
says "is already in"
: >"$scratch/log"
pass "a release candidate's tag" --tag "$tag-rc.1" --print
says "download/$tag-rc.1/scarlett-tui-$target-$tag-rc.1.tar.gz"
[ ! -s "$scratch/log" ] || { echo "install-binary-test: --print downloaded something"; exit 1; }
FAKE_MACHINE=aarch64 pass "an aarch64 machine" --print
says "scarlett-tui-aarch64-unknown-linux-gnu-$tag.tar.gz"
fresh
env -i HOME="$scratch/home" PATH="$bin:$tools" TMPDIR="$tmp" FAKE_RELEASE="$release" FAKE_LOG="$scratch/log" \
  "$bash_bin" "$script" --bin-dir "$bin" >"$scratch/out" 2>&1 || { echo "install-binary-test: on PATH, refused:"; cat "$scratch/out"; exit 1; }
if grep -q 'Note:' "$scratch/out"; then echo "install-binary-test: a note although the folder is on PATH:"; cat "$scratch/out"; exit 1; fi
n=$((n + 1))

echo "install-binary-test: the arguments"
fresh
refused "a version that is not X.Y.Z" 1 "is not a version" --version 1.2
refused "a tag that is not a release tag" 1 "is not a release tag" --tag "v$v;rm"
refused "a relative install folder" 1 "absolute path" --bin-dir relative/bin
refused "an unknown argument" 1 "unknown argument" --yes
not_installed "the arguments"

echo "install-binary-test: the machine and its tools"
fresh
FAKE_MACHINE=riscv64 refused "an unknown machine" 2 "no release binary for riscv64"
FAKE_MACHINE=riscv64 refused "an unknown machine, dry run" 2 "no release binary for riscv64" --print
rm "$tools/sha256sum"
refused "no sha256sum" 3 "needs sha256sum"
ln -s "$(command -v sha256sum)" "$tools/sha256sum"
mv "$tools/curl" "$scratch/curl.aside"
refused "no curl" 3 "needs curl"
mv "$scratch/curl.aside" "$tools/curl"
not_installed "a missing tool"

echo "install-binary-test: the download"
fresh
FAKE_FAULT=partial refused "a download cut off" 4 "it was cut off"
not_installed "a download cut off"
FAKE_FAULT=short refused "a short file that curl called whole" 5 "SHA-256 does not match"
not_installed "a short file"
never_ran "a short file"
refused "a release that is not published" 4 "is v9.9.9 published yet" --version 9.9.9

echo "install-binary-test: the checks"
fresh
make_release
sed -i 's/^[0-9a-f]\{8\}/00000000/' "$release/SHA256SUMS"
refused "a wrong hash" 5 "SHA-256 does not match"
not_installed "a wrong hash"
never_ran "a wrong hash"
echo "0000000000000000000000000000000000000000000000000000000000000000  other.tar.gz" >"$release/SHA256SUMS"
refused "SHA256SUMS without the archive" 5 "no single line for $name.tar.gz"
make_release
cat "$release/SHA256SUMS" "$release/SHA256SUMS" >"$scratch/dup"
mv "$scratch/dup" "$release/SHA256SUMS"
refused "SHA256SUMS with the archive twice" 5 "no single line"
not_installed "a bad SHA256SUMS"
never_ran "a bad SHA256SUMS"

rm -rf -- "$scratch/build"
mkdir -p "$scratch/build/$name"
ln -s /bin/sh "$scratch/build/$name/scarlett-tui"
tar -czf "$release/$name.tar.gz" -C "$scratch/build" "$name"
sums
refused "a link in the archive" 5 "is not a plain file"
rm -rf -- "$scratch/build"
mkdir -p "$scratch/build/$name"
echo licence >"$scratch/build/$name/LICENSE"
tar -czf "$release/$name.tar.gz" -C "$scratch/build" "$name"
sums
refused "an archive without the binary" 5 "has no $name/scarlett-tui"
not_installed "a bad archive"
make_release "scarlett-tui 0.0.1"
refused "a binary of another version" 5 "is not $v"
not_installed "a binary of another version"

echo "install-binary-test: what is there already"
make_release
fresh
printf '#!/bin/sh\necho "scarlett-tui 99.0.0"\n' >"$bin/scarlett-tui"
chmod 755 "$bin/scarlett-tui"
refused "a newer binary" 6 "newer than $v"
grep -q 99.0.0 "$bin/scarlett-tui" || { echo "install-binary-test: the newer binary was replaced"; exit 1; }
pass "a newer binary, with --force" --force
[ "$("$bin/scarlett-tui")" = "scarlett-tui $v" ] || { echo "install-binary-test: --force did not replace it"; exit 1; }
printf '#!/bin/sh\necho "something else"\n' >"$bin/scarlett-tui"
refused "a file that does not say its version" 6 "does not say its version"
rm "$bin/scarlett-tui"
ln -s /bin/sh "$bin/scarlett-tui"
refused "a link where the binary goes" 6 "is a link"
rm "$bin/scarlett-tui"
printf '#!/bin/sh\necho "scarlett-tui 0.0.1"\n' >"$bin/scarlett-tui"
chmod 755 "$bin/scarlett-tui"
pass "an older binary"
says "replacing 0.0.1"

if [ "$(id -u)" -ne 0 ]; then
  fresh
  chmod 555 "$bin"
  refused "an install folder it cannot write" 7 "cannot write to"
  chmod 755 "$bin"
  not_installed "a folder it cannot write"
fi

echo "install-binary-test: ok ($n checks)"
