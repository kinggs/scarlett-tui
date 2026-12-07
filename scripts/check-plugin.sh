#!/usr/bin/env bash
# Validate the Omarchy bar plugin manifest and QML UI-safety rules.
set -euo pipefail

python3 - <<'PY'
import json, re, sys
from pathlib import Path

root = Path(".")
manifest = json.loads((root / "manifest.json").read_text(encoding="utf-8"))

assert manifest.get("schemaVersion") == 1, "schemaVersion must be 1"
pid = manifest.get("id", "")
assert pid and not pid.startswith("omarchy."), f"invalid plugin id: {pid!r}"
assert manifest.get("entryPoints", {}).get("barWidget") == "Panel.qml"
# One daemon for the whole shell (issue #51): the service owns it.
assert manifest.get("entryPoints", {}).get("service") == "Service.qml"
assert "service" in manifest.get("kinds", []), "kinds must include 'service'"
assert manifest.get("license") == "MIT"

# Every QML file in the plugin gets the same rules; a new one is covered
# without editing this list.
qml_files = sorted(p.name for p in root.glob("*.qml"))
assert "Panel.qml" in qml_files and "Service.qml" in qml_files, qml_files

def strip_comments_and_strings(src: str) -> str:
    """Replace comments and string literal interiors with spaces while keeping line numbers."""
    out = []
    i, n = 0, len(src)
    while i < n:
        c = src[i]
        nxt = src[i + 1] if i + 1 < n else ""
        if c == "/" and nxt == "/":
            while i < n and src[i] != "\n":
                out.append(" ")
                i += 1
        elif c == "/" and nxt == "*":
            out.extend([" ", " "])
            i += 2
            while i < n:
                if src[i] == "*" and i + 1 < n and src[i + 1] == "/":
                    out.extend([" ", " "])
                    i += 2
                    break
                out.append("\n" if src[i] == "\n" else " ")
                i += 1
        elif c in ('"', "'"):
            quote = c
            out.append(c)
            i += 1
            while i < n:
                if src[i] == "\\" and i + 1 < n:
                    out.extend([" ", " "])
                    i += 2
                elif src[i] == quote:
                    out.append(quote)
                    i += 1
                    break
                else:
                    out.append("\n" if src[i] == "\n" else " ")
                    i += 1
        else:
            out.append(c)
            i += 1
    return "".join(out)

def check_qml(name: str) -> int:
    """Apply the UI-safety rules to one QML file; return its Text element count."""
    raw_qml = (root / name).read_text(encoding="utf-8")
    qml = strip_comments_and_strings(raw_qml)

    # Every Text { ... } element must set textFormat: Text.PlainText as a direct property
    # (not inside a nested block or comment).
    pos = 0
    text_blocks = 0
    while True:
        m = re.search(r"\bText\s*\{", qml[pos:])
        if not m:
            break
        text_blocks += 1
        start = pos + m.end()
        depth = 1
        top_level_chars = []
        i = start
        while i < len(qml) and depth > 0:
            ch = qml[i]
            if ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
            elif depth == 1:
                top_level_chars.append(ch)
            i += 1
        top_body = "".join(top_level_chars)
        if not re.search(r"\btextFormat\s*:\s*Text\.PlainText\b", top_body):
            line_no = qml[:start].count("\n") + 1
            sys.exit(f"{name}:{line_no}: Text element missing direct 'textFormat: Text.PlainText'")
        pos = i

    # Motion rule: every `duration:` property assignment must wrap in Style.duration(...).
    for m in re.finditer(r"\bduration\s*:\s*([^\n;\}]+)", qml):
        expr = m.group(1).strip()
        if not expr.startswith("Style.duration("):
            line_no = qml[: m.start()].count("\n") + 1
            sys.exit(f"{name}:{line_no}: animation duration must use Style.duration(...), got: {expr!r}")

    # Avoid QtQuick QQuickColor shadowing: qualify Omarchy's Color singleton as Commons.Color.
    bare_color = re.findall(r"(?<!\.)\bColor\.(?:accent|urgent|foreground|background)\b", qml)
    assert not bare_color, f"{name} must qualify Omarchy Color singleton as Commons.Color: {bare_color}"

    # Theme-following: no hex colour literals ("#rgb", "#rrggbb", "#aarrggbb") in code.
    # Colours come from Commons.Color roles and blends of them (docs/DESIGN.md rule 6).
    # Comments are stripped first; string interiors are matched on the raw source.
    qml_no_comments = re.sub(r"/\*.*?\*/", lambda m: "\n" * m.group(0).count("\n"), raw_qml, flags=re.S)
    qml_no_comments = re.sub(r"//[^\n]*", "", qml_no_comments)
    for m in re.finditer(r"""["']#(?:[0-9A-Fa-f]{3}|[0-9A-Fa-f]{4}|[0-9A-Fa-f]{6}|[0-9A-Fa-f]{8})["']""", qml_no_comments):
        line_no = qml_no_comments[: m.start()].count("\n") + 1
        sys.exit(f"{name}:{line_no}: hex colour literal {m.group(0)} breaks theme-following; derive it from Commons.Color")

    # No privilege escalation in plugin QML.
    for forbidden in ("sudo", "pkexec"):
        assert forbidden not in raw_qml, f"{name} must not reference {forbidden}"
    return text_blocks

counts = {name: check_qml(name) for name in qml_files}
assert counts["Panel.qml"] > 0, "expected Text elements in Panel.qml"

summary = ", ".join(f"{name} {n} Text" for name, n in counts.items())
print(f"plugin check ok ({summary} verified PlainText; motion, Color qualification & privilege checks clean)")
PY

# The panel's "Ask agent" launcher starts the agent exactly as Omarchy does
# (Kenny's ruling, 2 December 2026): through omarchy-agent-prompt, with the
# fixed prompt and nothing else. Omarchy chooses the agent's flags; this
# script adds none. Fail on any flag of its own, on starting an agent or a
# terminal any other way, and on sudo.
# History: until that ruling this guard enforced "no permission flag, and
# never omarchy-agent or omarchy-agent-prompt" (issue #40).
python3 - <<'PY'
import re, subprocess, sys
from pathlib import Path

path = "scripts/ask-agent.sh"
src = Path(path).read_text(encoding="utf-8")
code = "\n".join("" if l.lstrip().startswith("#") else l for l in src.splitlines())

# Approval and sandbox flags this script must never add itself: Omarchy's
# launcher's, plus the others in the installed agents' --help (codex 0.172,
# claude 2.1, agy 1.5, copilot 1.0; read 1 December 2026, issue #56).
FLAGS = ["--dangerously-skip-permissions", "--allow-all", "--yolo", "--permission-mode",
         "--approve-for-me", "--auto", "--auto-approve", "--trust-all-tools",
         "--dangerously-allow-all", "--approval-mode", "--trust",
         "--dangerously-bypass-approvals-and-sandbox", "--dangerously-bypass-hook-trust",
         "--allow-dangerously-skip-permissions", "--allow-all-tools", "--allow-all-paths",
         "--allow-all-urls", "--allow-tool", "--assisted-approval", "--trust-folder",
         "--force", "danger-full-access", "--ask-for-approval", "-a", "--sandbox", "-s",
         "--mode", "--settings", "-c", "--config", "--inline"]
# Other ways to start an agent or a terminal: only Omarchy's prompt launcher may.
OTHER = ["omarchy-agent", "omarchy-launch-tui", "xdg-terminal-exec", "uwsm-app",
         "claude", "codex", "agy", "copilot", "opencode", "eval"]
def bad(text):
    hits = [f for f in FLAGS if re.search(r"(?<![\w-])" + re.escape(f) + r"(?![\w-])", text)]
    hits += [w for w in OTHER if re.search(r"(?<![\w-])" + re.escape(w) + r"(?![\w-])", text)]
    hits += re.findall(r"(?<![\w-])(?:sudo|pkexec)(?![\w-])", text)
    return hits

if bad(code):
    sys.exit(f"{path}: must not use {sorted(set(bad(code)))}")
if "LAUNCHER=omarchy-agent-prompt" not in code:
    sys.exit(f"{path}: must start the agent through omarchy-agent-prompt")

# What it would really run: Omarchy's launcher and the fixed prompt, nothing else.
out = subprocess.run(["bash", path, "--print"], capture_output=True, text=True, check=True).stdout
import shlex
words = shlex.split(out)
if (len(words) != 3 or words[:2] != ["run:", "omarchy-agent-prompt"]
        or "scarlett-tui --agent-brief" not in words[2] or bad(words[2].replace("--agent-brief", ""))):
    sys.exit(f"{path} --print: unexpected command:\n{out}")
print("ask-agent check ok (Omarchy's launcher, the fixed prompt, no flag of its own, no sudo)")
PY

# The one-click installer (issue #52) downloads from one place only, over
# HTTPS, and never raises privileges. Its refusals are tested by
# scripts/install-binary-test.sh (`make check-install`).
python3 - <<'PY'
import re, subprocess, sys
from pathlib import Path

path = "scripts/install-binary.sh"
src = Path(path).read_text(encoding="utf-8")
code = "\n".join("" if l.lstrip().startswith("#") else l for l in src.splitlines())
RELEASES = "https://github.com/kinggs/scarlett-tui/releases/download"

def fail(msg):
    sys.exit(f"{path}: {msg}")

if re.search(r"(?<![\w-])(?:sudo|pkexec|doas|su)(?![\w-])", code):
    fail("must not raise privileges (sudo, pkexec, doas, su)")
if "http://" in src:
    fail("must use HTTPS only")
for needle in ("readonly REPO=kinggs/scarlett-tui\n", f"readonly RELEASES={RELEASES}\n",
               "readonly WORKFLOW=kinggs/scarlett-tui/.github/workflows/release.yml\n"):
    if needle not in src:
        fail(f"must keep the fixed line {needle.strip()!r}")
urls = re.findall(r"https://[^\s\"')]+", code)
if any(not u.startswith(RELEASES) for u in urls):
    fail(f"downloads only from {RELEASES}/, found {sorted(set(urls))}")
curls = [l.strip() for l in code.splitlines() if re.match(r"\s*curl\s", l)]
if len(curls) != 1 or "--proto =https" not in curls[0] or "--proto-redir =https" not in curls[0]:
    fail(f"one curl call, with --proto =https --proto-redir =https; found {curls}")
if re.search(r"(?m)(?:^|[;&|({]\s*)(?:eval|source|\.)\s", code):
    fail("must not use eval, source or .")
if re.search(r"\|\s*(?:ba)?sh\b", code):
    fail("must not pipe into a shell")
# What it would really fetch, from this plugin's own version.
version = re.search(r'^  "version"\s*:\s*"([^"]+)"', Path("manifest.json").read_text(), re.M).group(1)
out = subprocess.run(["bash", path, "--print", "--bin-dir", "/nonexistent/bin"],
                     capture_output=True, text=True, check=True).stdout
fetched = re.findall(r"https://\S+?(?=,?\s)", out + " ")
if not fetched or any(not u.startswith(f"{RELEASES}/v{version}/") for u in fetched):
    sys.exit(f"{path} --print: unexpected addresses:\n{out}")

# The panel runs it with a fixed command: its own path, no arguments.
service = Path("Service.qml").read_text(encoding="utf-8")
if 'command: ["bash", root.installScript]' not in service:
    sys.exit("Service.qml: the installer's command must be exactly [\"bash\", root.installScript]")
print(f"install-binary check ok (HTTPS from {RELEASES}/v{version} only, no sudo)")
PY

# "Update available" (Kenny's ruling, 1 December 2026): Service.qml compares
# the program's version with manifest.json's in one pure function. The
# repository has no QML test runner and adds none; this checks what it can.
# Always: the manifest version is three numbers, the function and its
# documented cases are there, and the service reads the manifest's version.
# When Qt's `qml` tool is installed: the real function, copied out of
# Service.qml, run on every documented case and on the manifest's version.
python3 - <<'PY'
import json, os, re, shutil, subprocess, sys, tempfile
from pathlib import Path

service = Path("Service.qml").read_text(encoding="utf-8")
version = json.loads(Path("manifest.json").read_text(encoding="utf-8"))["version"]
if not re.fullmatch(r"\d+\.\d+\.\d+", version):
    sys.exit(f"manifest.json: version {version!r} is not three numbers such as 0.1.0")
if "manifest.version" not in service:
    sys.exit("Service.qml: panelVersion must come from the shell's manifest (manifest.version)")

start = service.find("  function versionNewer(a, b) {")
if start < 0:
    sys.exit("Service.qml: function versionNewer(a, b) is missing")
depth, i = 0, service.index("{", start)
while True:
    depth += {"{": 1, "}": -1}.get(service[i], 0)
    i += 1
    if depth == 0:
        break
func = service[start:i]

cases = re.findall(r"^\s*//\s*case: (versionNewer\(.*\)) === (true|false)\s*$", service, re.M)
# The cases the comment must keep: numeric parts, a suffix, empty, garbage.
for needed in ('versionNewer("0.10.0", "0.9.0")', 'versionNewer("0.9.0", "0.10.0")',
               'versionNewer("0.1.1", "0.1.1-rc.1")', 'versionNewer("0.1.1", "")',
               'versionNewer("0.1.1", "dev")', 'versionNewer("0.1.0", "0.1.0")'):
    if needed not in [c for c, _ in cases]:
        sys.exit(f"Service.qml: the versionNewer comment must list the case {needed}")
# The panel's own version must parse (newer than 0.0.0 unless it is 0.0.0).
cases.append((f'versionNewer("{version}", "0.0.0")', "true" if version != "0.0.0" else "false"))

qml_tool = shutil.which("qml6") or shutil.which("qml") or (
    "/usr/lib/qt6/bin/qml" if os.access("/usr/lib/qt6/bin/qml", os.X_OK) else None)
if not qml_tool:
    print(f"version check ok ({len(cases) - 1} documented cases; Qt's qml tool not installed, so not run)")
    sys.exit(0)

# The qml tool prints nothing from console.* here, so the result is the exit
# code: 42 when every case holds, otherwise the first failing case's number.
# Qt.exit does not stop the script, so it is called once, at the end.
checks = "\n".join(f"    if (fail === 42 && ({c}) !== {e}) fail = {n + 1}" for n, (c, e) in enumerate(cases))
src = (f"import QtQml\nQtObject {{\n{func}\n  Component.onCompleted: {{\n    var fail = 42\n"
       f"{checks}\n    Qt.exit(fail)\n  }}\n}}\n")
with tempfile.TemporaryDirectory() as d:
    path = Path(d) / "VersionCheck.qml"
    path.write_text(src, encoding="utf-8")
    code = subprocess.run([qml_tool, "-platform", "offscreen", str(path)],
                          capture_output=True, timeout=60).returncode
if code != 42:
    if 1 <= code <= len(cases):
        c, e = cases[code - 1]
        sys.exit(f"Service.qml: {c} is not {e}")
    sys.exit(f"Service.qml: versionNewer did not run in {qml_tool} (exit {code})")
print(f"version check ok ({len(cases)} cases run in {os.path.basename(qml_tool)}, manifest {version} parses)")
PY

# README headings that live code links to (Kenny's ruling, 3 December
# 2026). Panels already installed open the repository URL + "#install"
# (Panel.qml's Open install page, `O`), and cannot be changed after a
# release; docs/JSON.md links README.md#event-log-and-bug-reports. GitHub
# makes each anchor from the heading's words, so these headings keep their
# words and level. Headings inside fenced code blocks do not count.
python3 - <<'PY'
import sys
from pathlib import Path

REQUIRED = {
    "## Install": "Panel.qml opens <repository URL>#install",
    "### Event log and bug reports": "docs/JSON.md links README.md#event-log-and-bug-reports",
}
headings, fenced = set(), False
for line in Path("README.md").read_text(encoding="utf-8").splitlines():
    if line.lstrip().startswith("```"):
        fenced = not fenced
    elif not fenced and line.startswith("#"):
        headings.add(line.rstrip())
missing = [f"{h!r} ({why})" for h, why in REQUIRED.items() if h not in headings]
if missing:
    sys.exit("README.md: missing heading " + "; ".join(missing))
print(f"readme check ok ({len(REQUIRED)} headings that live links depend on)")
PY

if command -v shellcheck >/dev/null 2>&1 && shellcheck --version >/dev/null 2>&1; then
  shellcheck scripts/*.sh
  echo "shellcheck ok"
else
  # Said, not silent: a check that did not run is not a pass (issue #63).
  echo "shellcheck: skipped, not installed (mise install, in this folder, installs it)" >&2
fi

QMLLINT=""
if command -v qmllint >/dev/null 2>&1; then
  QMLLINT="$(command -v qmllint)"
elif [ -x /usr/lib/qt6/bin/qmllint ]; then
  QMLLINT="/usr/lib/qt6/bin/qmllint"
fi

if [ -n "$QMLLINT" ]; then
  # Fails on syntax errors and missing-property warnings (a misspelt
  # property or colour name).
  #
  # Omarchy's own modules go on the import path when they are installed:
  # the shell loads `qs.Ui` and `qs.Commons` from /usr/share/omarchy/shell,
  # so a temporary folder with a `qs` link to it lets qmllint resolve them.
  # What is left are members of Omarchy's style objects, which it declares
  # as plain QObject properties (`Style.font.caption`); qmllint cannot see
  # into those, so warnings "not found on type "QObject"" are not counted.
  #
  # Correction, 7 December 2026: this ran qmllint without Omarchy's modules
  # and relied on it staying quiet about types it could not resolve. Qt
  # 6.12.1 (qt6-declarative, installed here that day) began reporting them:
  # 81 missing-property warnings on an unchanged main, all on `qs.*` types.
  lint_args=()
  if [ -d /usr/share/omarchy/shell/Ui ]; then
    qml_path="$(mktemp -d)"
    ln -s /usr/share/omarchy/shell "$qml_path/qs"
    lint_args=(-I "$qml_path")
  fi
  lint_out="$("$QMLLINT" "${lint_args[@]}" ./*.qml 2>&1 || true)"
  [ -n "${qml_path:-}" ] && rm -rf "$qml_path"
  lint_bad="$(echo "$lint_out" | grep -E "missing-property|syntax|Error:" | grep -v 'not found on type "QObject"' || true)"
  if [ -n "$lint_bad" ]; then
    echo "$lint_bad" >&2
    exit 1
  fi
  echo "qmllint check ok"
fi

if command -v omarchy >/dev/null 2>&1; then
  omarchy plugin validate .
  echo "omarchy plugin validate ok"
fi
