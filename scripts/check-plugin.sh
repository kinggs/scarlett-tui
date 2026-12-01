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
assert manifest.get("license") == "MIT"

raw_qml = (root / "Panel.qml").read_text(encoding="utf-8")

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
        sys.exit(f"Panel.qml:{line_no}: Text element missing direct 'textFormat: Text.PlainText'")
    pos = i

assert text_blocks > 0, "expected Text elements in Panel.qml"

# Motion rule: every `duration:` property assignment must wrap in Style.duration(...).
for m in re.finditer(r"\bduration\s*:\s*([^\n;\}]+)", qml):
    expr = m.group(1).strip()
    if not expr.startswith("Style.duration("):
        line_no = qml[: m.start()].count("\n") + 1
        sys.exit(f"Panel.qml:{line_no}: animation duration must use Style.duration(...), got: {expr!r}")

# Avoid QtQuick QQuickColor shadowing: qualify Omarchy's Color singleton as Commons.Color.
bare_color = re.findall(r"(?<!\.)\bColor\.(?:accent|urgent|foreground|background)\b", qml)
assert not bare_color, f"Panel.qml must qualify Omarchy Color singleton as Commons.Color: {bare_color}"

# Theme-following: no hex colour literals ("#rgb", "#rrggbb", "#aarrggbb") in code.
# Colours come from Commons.Color roles and blends of them (docs/DESIGN.md rule 6).
# Comments are stripped first; string interiors are matched on the raw source.
qml_no_comments = re.sub(r"/\*.*?\*/", lambda m: "\n" * m.group(0).count("\n"), raw_qml, flags=re.S)
qml_no_comments = re.sub(r"//[^\n]*", "", qml_no_comments)
for m in re.finditer(r"""["']#(?:[0-9A-Fa-f]{3}|[0-9A-Fa-f]{4}|[0-9A-Fa-f]{6}|[0-9A-Fa-f]{8})["']""", qml_no_comments):
    line_no = qml_no_comments[: m.start()].count("\n") + 1
    sys.exit(f"Panel.qml:{line_no}: hex colour literal {m.group(0)} breaks theme-following; derive it from Commons.Color")

# No privilege escalation in plugin QML.
for forbidden in ("sudo", "pkexec"):
    assert forbidden not in raw_qml, f"Panel.qml must not reference {forbidden}"

print(f"plugin check ok ({text_blocks} Text elements verified PlainText, motion, Color qualification & privilege checks clean)")
PY

# The panel's "Ask agent" launcher starts the agent with the person's own
# permission settings (issue #40). Fail on any permission-bypass flag, on a
# call to Omarchy's own agent launchers (they always add one), and on sudo.
python3 - <<'PY'
import re, subprocess, sys
from pathlib import Path

path = "scripts/ask-agent.sh"
src = Path(path).read_text(encoding="utf-8")
code = "\n".join("" if l.lstrip().startswith("#") else l for l in src.splitlines())

# Flags that let an agent act without asking (issue #56: "no flag that lets
# the agent act without asking"). Omarchy's launcher's, plus the other
# spellings in the installed agents' --help (codex 0.172, claude 2.1,
# agy 1.5, copilot 1.0; read 1 December 2026).
FLAGS = ["--dangerously-skip-permissions", "--allow-all", "--yolo", "--permission-mode",
         "--approve-for-me", "--auto", "--auto-approve", "--trust-all-tools",
         "--dangerously-allow-all", "--approval-mode", "--trust",
         "--dangerously-bypass-approvals-and-sandbox", "--dangerously-bypass-hook-trust",
         "--allow-dangerously-skip-permissions", "--allow-all-tools", "--allow-all-paths",
         "--allow-all-urls", "--allow-tool", "--assisted-approval", "--trust-folder",
         "--force", "danger-full-access", "--ask-for-approval", "-a", "--sandbox", "-s",
         "--mode", "--settings", "-c", "--config"]
# Ask-first flags that are allowed, each with where its meaning was
# verified. Empty: none has yet been shown to only let the agent ask
# (docs/AGENT-SANDBOXES.md). An entry here is removed from FLAGS above.
ALLOWED = []
FLAGS = [f for f in FLAGS if f not in ALLOWED]
def bad(text):
    hits = [f for f in FLAGS if re.search(r"(?<![\w-])" + re.escape(f) + r"(?![\w-])", text)]
    hits += re.findall(r"(?<![\w-])omarchy-agent(?:-prompt)?(?![\w-])", text)
    hits += re.findall(r"(?<![\w-])(?:sudo|pkexec)(?![\w-])", text)
    return hits

if bad(code):
    sys.exit(f"{path}: must not use {sorted(set(bad(code)))}")

# What it would really run, for each prompt row and the clipboard fallback.
for agent in ("claude", "codex", "agy", "opencode", "copilot"):
    out = subprocess.run(["bash", path, "--print", agent], capture_output=True, text=True, check=True).stdout
    if bad(out) or "--agent-brief" not in out:
        sys.exit(f"{path} --print {agent}: unexpected command:\n{out}")
print("ask-agent check ok (no permission flag, no omarchy-agent, no sudo)")
PY

if command -v shellcheck >/dev/null 2>&1 && shellcheck --version >/dev/null 2>&1; then
  shellcheck scripts/*.sh
  echo "shellcheck ok"
fi

QMLLINT=""
if command -v qmllint >/dev/null 2>&1; then
  QMLLINT="$(command -v qmllint)"
elif [ -x /usr/lib/qt6/bin/qmllint ]; then
  QMLLINT="/usr/lib/qt6/bin/qmllint"
fi

if [ -n "$QMLLINT" ]; then
  # Check for syntax errors and QQuickColor/missing-property errors (external qs.* imports are not on standalone qmllint path).
  lint_out="$("$QMLLINT" Panel.qml 2>&1 || true)"
  if echo "$lint_out" | grep -E "missing-property|syntax|Error:" >/dev/null 2>&1; then
    echo "$lint_out" | grep -E "missing-property|syntax|Error:" >&2
    exit 1
  fi
  echo "qmllint check ok"
fi

if command -v omarchy >/dev/null 2>&1; then
  omarchy plugin validate .
  echo "omarchy plugin validate ok"
fi
