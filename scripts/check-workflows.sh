#!/usr/bin/env bash
# Lints the GitHub Actions workflows (issue #90): `make check-workflows`,
# part of `make verify` and CI, and of `make verify-and-fix` when a file in
# .github/workflows/ changes.
#
#   check-workflows.sh
#
#   actionlint   the workflow syntax, expressions, runner labels, and every
#                `run:` script through ShellCheck when it is installed
#   zizmor       the security audits (template injection, credentials kept by
#                a checkout, permissions, unpinned actions, cache poisoning),
#                offline: the audits that ask GitHub's API (an action pin
#                that is not on its repository, a known-vulnerable action)
#                need a token and are left out; Dependabot keeps the pins
#
# Both versions are pinned in mise.toml (`mise install`, in this folder). A
# linter that is not installed is skipped, and said, as check-plugin.sh does
# with ShellCheck: a check that did not run is not a pass (issue #63). In CI
# (CI=true, which GitHub sets) a missing linter fails instead, so the check
# really runs there.
set -euo pipefail

cd "$(dirname "$0")/.."

missing() { # <tool>
  if [ "${CI:-}" = true ]; then
    echo "$1: not installed, and CI must run it (jdx/mise-action installs it from mise.toml)" >&2
    exit 1
  fi
  echo "$1: skipped, not installed (mise install, in this folder, installs it)" >&2
}

if command -v actionlint >/dev/null 2>&1; then
  # Reads every file in .github/workflows/ by itself.
  actionlint
  echo "actionlint ok ($(actionlint -version | sed -n 1p))"
else
  missing actionlint
fi

if command -v zizmor >/dev/null 2>&1; then
  zizmor --offline --no-progress --format plain .github/workflows/
  echo "zizmor ok ($(zizmor --version))"
else
  missing zizmor
fi
