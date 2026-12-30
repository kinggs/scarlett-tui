# The source RPM for Fedora Copr (packaging/rpm/README.md). Copr's
# "make srpm" method runs, as root in a mock chroot with the network on:
#
#   make -f <clone>/.copr/Makefile srpm outdir=<dir> spec=<spec path>
#
# By hand it is the same command, as root in a throwaway Fedora container,
# from a clean checkout. It changes nothing in the checkout, and leaves its
# temporary folder behind for the container to take with it.
#
# It writes two source tarballs, because the RPM build itself has no network:
#   scarlett-tui-<version>.tar.gz         the whole tree at HEAD (git archive;
#                                         uncommitted changes are not in it)
#   scarlett-tui-<version>-vendor.tar.xz  every crate in Cargo.lock
#
# The version is Cargo.toml's. A release candidate's suffix is on its tag
# only (scripts/release.sh "tag"), so a commit tagged v0.1.2-rc.1 and not
# v0.1.2 becomes 0.1.2~rc.1, which RPM sorts before 0.1.2. Without that, the
# candidate would be called 0.1.2 and the release would never replace it.

SHELL := /bin/bash
.SHELLFLAGS := -euo pipefail -c
.ONESHELL:
.PHONY: srpm

root := $(abspath $(dir $(abspath $(lastword $(MAKEFILE_LIST))))..)
outdir ?= $(CURDIR)
spec ?= $(root)/packaging/rpm/scarlett-tui.spec

srpm:
	@need=()
	for p in git:git cargo:cargo rpmbuild:rpm-build tar:tar xz:xz; do
	  command -v "$${p%%:*}" >/dev/null || need+=("$${p#*:}")
	done
	[ $${#need[@]} -eq 0 ] || dnf install -y "$${need[@]}"

	# The checkout may belong to another user than root (Copr, CI).
	git() { command git -c safe.directory='$(root)' -C '$(root)' "$$@"; }
	manifest=$$(git show HEAD:Cargo.toml)
	version=$$(sed -n 's/^version = "\(.*\)"$$/\1/p' <<<"$$manifest")
	msrv=$$(sed -n 's/^rust-version = "\(.*\)"$$/\1/p' <<<"$$manifest")
	[ -n "$$version" ] && [ -n "$$msrv" ] || { echo "no version or rust-version in Cargo.toml" >&2; exit 1; }
	if [ -z "$$(git tag --points-at HEAD --list "v$$version")" ]; then
	  # The highest candidate, when one commit carries several.
	  rc=$$(git tag --points-at HEAD --sort=version:refname --list "v$$version-*" | tail -n 1)
	  [ -z "$$rc" ] || version=$${rc#v}
	fi
	# RPM: a tilde sorts before the release; a hyphen is not allowed.
	rpmversion=$$(sed 's/-/~/; s/-/./g' <<<"$$version")
	echo "scarlett-tui $$version: RPM version $$rpmversion, from $$(git rev-parse --short HEAD)"

	work=$$(mktemp -d)
	name=scarlett-tui-$$version
	git archive --format=tar.gz --prefix="$$name/" -o "$$work/$$name.tar.gz" HEAD
	tar -C "$$work" -xzf "$$work/$$name.tar.gz"
	# One folder a crate, always name-version: the spec finds licences by it.
	(cd "$$work/$$name" && cargo vendor --locked --versioned-dirs vendor >/dev/null)
	tar -C "$$work/$$name" --sort=name --owner=0 --group=0 --numeric-owner \
	  --mtime="@$$(git log -1 --format=%ct)" -cJf "$$work/$$name-vendor.tar.xz" vendor

	sed -e "s/@CRATE_VERSION@/$$version/" -e "s/@RPM_VERSION@/$$rpmversion/" \
	  -e "s/@MSRV@/$$msrv/" '$(spec)' > "$$work/scarlett-tui.spec"
	mkdir -p '$(outdir)'
	rpmbuild -bs --define "_sourcedir $$work" --define "_srcrpmdir $$(realpath '$(outdir)')" \
	  "$$work/scarlett-tui.spec"
