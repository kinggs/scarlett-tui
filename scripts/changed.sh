#!/usr/bin/env bash
# What `make verify-and-fix` runs (issue #63): the areas a change touches,
# asked of git.
#
#   changed.sh [BASE]    prints the areas on one line (rust plugin release
#                        workflows),
#                        "all" or "none"; BASE is origin/main
#
# The change is every tracked file that differs from where this branch left
# BASE (committed, staged or not) and every file not yet added that git does
# not ignore. A path no rule below names, and any deleted or renamed file,
# runs everything, so a new folder or a missing file is never skipped.
#
# Which files each check reads, so the rules stay honest:
#   - cargo test embeds docs/AGENT-BRIEF.md, docs/JSON.md, the Makefile and
#     Service.qml, compares design/tui-*.svg, reads tests/fixtures/ and
#     scripts/ask-agent.sh (its PROMPT is the TUI's agent prompt), and
#     scans every file in src/ui/ for hex colours;
#   - check-plugin reads the QML, manifest.json, every file in scripts/,
#     README.md's headings and every src/**/*.rs (the escalation check),
#     and lints every scripts/*.sh with ShellCheck;
#   - check-release copies Cargo.*, manifest.json, LICENSE, README.md,
#     CREDITS.md, nfpm.yaml, mise.toml, the release workflow and
#     packaging/scarlett-tui.desktop, and reads the debug binary cargo test
#     builds; scripts/package-test.sh is the workflow's own, linted here and
#     run only in containers (docs/RELEASING.md);
#   - check-workflows reads .github/workflows/ (actionlint, zizmor); a
#     change there is CI's, so it runs everything, this check included;
#   - none reads the rest of packaging/ (the AUR PKGBUILDs, the Copr spec)
#     or .copr/ (its source RPM): .github/workflows/packaging.yml builds
#     them, in CI only;
#   - none reads flake.nix or flake.lock: .github/workflows/nix.yml builds the
#     flake, in CI only. flake.nix lists the files the tests read, so a test
#     that starts reading a new one needs it added there too.
set -euo pipefail

base=${1:-origin/main}
if ! from=$(git merge-base "$base" HEAD 2>/dev/null); then
  echo all
  exit 0
fi

# Deleted or renamed paths: a test may read the file that went (the brief's
# own test checks AGENTS.md and CONTRIBUTING.md exist).
if [ -n "$(git diff --name-only --diff-filter=DR "$from")" ]; then
  echo all
  exit 0
fi

areas=""
while IFS= read -r f; do
  [ -n "$f" ] || continue
  case $f in
  src/*) a="rust plugin" ;; # check-plugin's escalation check reads src/**/*.rs
  tests/* | docs/AGENT-BRIEF.md | docs/JSON.md | design/tui-*) a="rust" ;;
  Service.qml) a="plugin rust" ;; # src/daemon.rs reads it
  Panel.qml) a="plugin" ;;
  manifest.json) a="plugin release" ;;
  scripts/release.sh | scripts/release-test.sh | scripts/package-test.sh) a="release plugin" ;;
  nfpm.yaml | packaging/scarlett-tui.desktop) a="release" ;;
  scripts/about.toml | scripts/about.hbs) a="release plugin" ;; # the escalation check reads scripts/
  scripts/ask-agent.sh) a="plugin rust" ;; # src/brief.rs reads its PROMPT
  scripts/check-workflows.sh) a="workflows plugin" ;; # the escalation check reads scripts/
  scripts/check-plugin.sh | scripts/reload-panel.sh | scripts/render-screenshots.sh) a="plugin" ;;
  README.md) a="release plugin" ;; # check-plugin reads its headings
  CREDITS.md | LICENSE) a="release" ;;
  docs/* | design/* | packaging/* | .copr/* | flake.nix | flake.lock | preview.png | CHANGELOG.md | AGENTS.md | CONTRIBUTING.md | CLAUDE.md | \
    CODE_OF_CONDUCT.md | SECURITY.md | deny.toml | .github/ISSUE_TEMPLATE/* | \
    .github/PULL_REQUEST_TEMPLATE.md | .github/dependabot.yml) a="" ;;
  *) a="all" ;; # the Makefile, Cargo's files, the pins, CI, these scripts, anything new
  esac
  areas="$areas $a"
done < <({
  git diff --name-only "$from"
  git ls-files --others --exclude-standard
} | sort -u)

# shellcheck disable=SC2086 # split on purpose: one area a word
out=$(printf '%s\n' $areas | sort -u | paste -sd' ' -)
case " $out " in
*" all "*) echo all ;;
"  ") echo none ;;
*) echo "$out" ;;
esac
