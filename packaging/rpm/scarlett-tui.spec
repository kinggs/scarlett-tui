# Built from source on Fedora Copr (packaging/rpm/README.md). The words
# between @ signs are filled in by .copr/Makefile, from Cargo.toml and the
# tag, when it makes the source RPM: this file alone does not build.
#
# A Copr package, not a Fedora submission: the crates are vendored, not
# Fedora's own rust-* packages.
%global crate_version @CRATE_VERSION@
# There is no %%changelog to take a build date from (the end of this file).
%global source_date_epoch_from_changelog 0

Name:           scarlett-tui
Version:        @RPM_VERSION@
Release:        1%{?dist}
Summary:        Terminal UI mixer for Focusrite Scarlett USB audio interfaces

# The project is MIT. The crates linked into the binary add the rest: this is
# the set of expressions %%build prints from `cargo tree`, read on
# 30 December 2026. Nothing here fails when it drifts; a licence new to the
# project is stopped earlier, by deny.toml in its CI.
License:        MIT AND Zlib AND (MIT OR Apache-2.0) AND (Apache-2.0 OR BSL-1.0) AND (Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT) AND (Unlicense OR MIT)
URL:            https://github.com/kinggs/scarlett-tui
Source0:        %{name}-%{crate_version}.tar.gz
Source1:        %{name}-%{crate_version}-vendor.tar.xz

# The two architectures the project releases for.
ExclusiveArch:  x86_64 aarch64

BuildRequires:  cargo
BuildRequires:  rust >= @MSRV@
BuildRequires:  gcc
BuildRequires:  alsa-lib-devel
BuildRequires:  desktop-file-utils

# The programs scarlett-tui runs when they are there; it works without them.
# Suggested, not recommended, as in the release's .rpm (nfpm.yaml): dnf
# installs what a package recommends, and installing a mixer must not bring
# PipeWire to a machine that runs something else.
# pw-link, pw-dump: the PipeWire tab. pw-metadata, pw-top: --snapshot.
Suggests:       pipewire-utils
# alsactl: the state dump in --report.
Suggests:       alsa-utils

%description
A keyboard-first terminal UI for Focusrite Scarlett, Clarett and Vocaster USB
audio interfaces on Linux: routing, the mix matrix, live level meters, the
PipeWire links, and a JSON interface for scripts. It uses the kernel's ALSA
mixer controls and never opens an audio stream.

%prep
%autosetup -n %{name}-%{crate_version} -a 1
# rust-toolchain.toml stays: only rustup reads it, and the distribution's
# cargo in /usr/bin is not rustup.
mkdir -p .cargo
cat > .cargo/config.toml <<'CONFIG'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"

[net]
offline = true
CONFIG

%build
# The distribution's Rust flags, where it has them (Enterprise Linux 9 does
# not). Debug information and no stripping, against Cargo.toml's
# `strip = true`: RPM moves the symbols into the debuginfo package itself,
# and fails when there are none.
export RUSTFLAGS='%{?build_rustflags}'
export CARGO_PROFILE_RELEASE_DEBUG=2 CARGO_PROFILE_RELEASE_STRIP=none
cargo build --release --frozen

# What is linked into the binary: each crate's licence expression, and the
# licence files each crate ships.
cargo tree --frozen --edges no-build,no-dev,no-proc-macro --prefix none \
  --format '{l}: {p}' | sed -e 's/ (.*)$//' -e '/: %{name} v/d' | sort -u > LICENSE.dependencies
echo 'Licence expressions of the linked crates:'
sed 's/: .*//' LICENSE.dependencies | sort | uniq -c
mkdir crate-licences
{ set +x; } 2>/dev/null # one line a file is too much log
sed 's/.*: \(.*\) v\(.*\)/\1-\2/' LICENSE.dependencies | while read -r crate; do
  found=
  for f in vendor/"$crate"/{LICEN[CS]E,COPYING,NOTICE,COPYRIGHT,UNLICENSE}*; do
    [ -f "$f" ] || continue
    install -Dpm644 "$f" "crate-licences/$crate/${f##*/}"
    found=1
  done
  [ -n "$found" ] || echo "no licence file in the crate: $crate"
done

%install
install -Dpm755 target/release/%{name} %{buildroot}%{_bindir}/%{name}
# The name `make install` writes for one user, so that entry takes its place.
install -Dpm644 packaging/%{name}.desktop "%{buildroot}%{_datadir}/applications/Scarlett TUI.desktop"

%check
desktop-file-validate "%{buildroot}%{_datadir}/applications/Scarlett TUI.desktop"
# No device needed: the tests read the state files in tests/fixtures/.
export RUSTFLAGS='%{?build_rustflags}'
cargo test --frozen

%files
%license LICENSE LICENSE.dependencies crate-licences
%doc README.md CHANGELOG.md CREDITS.md
%{_bindir}/%{name}
"%{_datadir}/applications/Scarlett TUI.desktop"

# No %%changelog: CHANGELOG.md is installed, and %%autochangelog needs
# rpmautospec, which reads a dist-git history this repository does not have.
