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

    # No privilege escalation in plugin QML: not even a mention. (su is left
    # out: as a substring it is in ordinary words. The escalation check
    # further down covers src/ and scripts/.)
    for forbidden in ("sudo", "pkexec", "doas", "run0"):
        assert forbidden not in raw_qml, f"{name} must not reference {forbidden}"
    return text_blocks

counts = {name: check_qml(name) for name in qml_files}
assert counts["Panel.qml"] > 0, "expected Text elements in Panel.qml"

summary = ", ".join(f"{name} {n} Text" for name, n in counts.items())
print(f"plugin check ok ({summary} verified PlainText; motion, Color qualification & privilege checks clean)")
PY

# The panel's "Ask agent" launcher starts the agent in an ask-first mode this
# project chooses (Kenny's ruling, 7 December 2026): only the allow-listed
# agents, each with exactly its fixed row, in Omarchy's terminal; Copilot
# only when its settings ask first; any other agent gets the prompt on the
# clipboard and nothing is started. Fail on
# Omarchy's agent launcher (its rows are "do not stop to ask"), on any bypass
# flag or value, on any row but the listed ones, and on sudo.
# History: from 2 to 7 December 2026 this guard required omarchy-agent-prompt
# and no flag of its own (Kenny's ruling, 2 December 2026); before that it
# enforced "no permission flag, and never omarchy-agent or
# omarchy-agent-prompt" (issue #40).
python3 - <<'PY'
import os, re, shlex, shutil, subprocess, sys, tempfile
from pathlib import Path

path = "scripts/ask-agent.sh"
src = Path(path).read_text(encoding="utf-8")
code = "\n".join("" if l.lstrip().startswith("#") else l for l in src.splitlines())

m = re.search(r"^readonly PROMPT='([^']*)'$", src, re.M)
if not m or "scarlett-tui --agent-brief" not in m.group(1):
    sys.exit(f"{path}: the prompt must stay one fixed string that runs scarlett-tui --agent-brief")
PROMPT = m.group(1)

# The allow-list: each agent's ask-first row, read from its own --help
# (docs/AGENT-SANDBOXES.md, "Correction, 7 December 2026"). Changing a row
# is a ruling for the maintainer.
ROWS = {
    "codex": ["codex", "--sandbox", "read-only", "--ask-for-approval", "on-request", "--", PROMPT],
    "claude": ["claude", "--permission-mode", "manual", "--", PROMPT],
    "copilot": ["env", "-u", "COPILOT_ALLOW_ALL", "-u", "COPILOT_ASSISTED_APPROVAL",
                "copilot", "--mode", "interactive", "--interactive", PROMPT],
    "agy": ["agy", "--settings", '{"toolPermission":"strict"}', "--prompt-interactive", PROMPT],
}
# History: Copilot was first left off (its settings' defaultPermissionMode
# applies whatever flag is passed) and Antigravity too (no ask-first mode
# confirmed); Kenny's live tests on 7 December 2026 put both on, Copilot
# only when its settings leave that mode unset or manual.
# The account Omarchy selected may come first, for these two only.
ACCOUNT = {"codex": "CODEX_HOME", "claude": "CLAUDE_CONFIG_DIR"}
TERMINAL = ["omarchy-launch-tui", "--app-id=org.omarchy.agent"]

# Approval-bypass flags and values from the installed agents' --help (codex
# 0.174, claude 2.1.336, copilot 1.0.120, agy 1.5.24; read 7 December 2026)
# and from the rows in Omarchy's agent launcher. None may appear in the code.
BYPASS = ["--dangerously-skip-permissions", "--allow-dangerously-skip-permissions",
          "--dangerously-bypass-approvals-and-sandbox", "--dangerously-bypass-hook-trust",
          "--dangerously-allow-all", "--approve-for-me", "--yolo", "--allow-all",
          "--allow-all-tools", "--allow-all-paths", "--allow-all-urls", "--allow-tool",
          "--allow-url", "--allowedTools", "--allowed-tools", "--assisted-approval",
          "--autopilot", "--auto", "--auto-approve", "--trust", "--trust-all-tools",
          "--trust-folder", "--force", "--approval-mode", "--respect-workspace-trust",
          "--add-dir", "--config", "-c", "-a", "-s", "--enable",
          "--continue", "--conversation", "--resume", "proceed-in-sandbox", "always-proceed",
          "bypassPermissions", "dontAsk", "acceptEdits", "accept-edits", "auto",
          "danger-full-access", "workspace-write", "never", "dangerous", "assisted",
          "allow-all", "plan"]
# Ways to start an agent or a terminal other than the rows above.
OTHER = ["omarchy-agent", "omarchy-agent-prompt", "omarchy-launch-terminal",
         "omarchy-launch-floating-terminal-with-presentation", "xdg-terminal-exec",
         "uwsm-app", "hyprctl", "eval", "sudo", "pkexec", "opencode", "grok",
         "cursor-agent", "qwen", "kimi", "amp", "devin", "kilo", "crush", "hermes"]
# A flag that takes a value may take only the row's value (as written in the
# script: the --settings value in its single quotes).
VALUES = {"--sandbox": "read-only", "--ask-for-approval": "on-request",
          "--permission-mode": "manual", "--mode": "interactive",
          "--settings": "'{\"toolPermission\":\"strict\"}'"}

def word(w):
    return r"(?<![\w-])" + re.escape(w) + r"(?![\w-])"

def bad(text):
    hits = [w for w in BYPASS + OTHER if re.search(word(w), text)]
    for flag, allowed in VALUES.items():
        for v in re.findall(word(flag) + r"(?:=|\s+)(\S+)", text):
            if v != allowed:
                hits.append(f"{flag} {v}")
    # Antigravity's toolPermission may only be strict, however it is written.
    hits += [f"toolPermission {v}" for v in re.findall(r'toolPermission\W+(\w[\w-]*)', text)
             if v != "strict"]
    return hits

if bad(code):
    sys.exit(f"{path}: must not use {sorted(set(bad(code)))}")
for agent, row in ROWS.items():
    line = " ".join('"$PROMPT"' if w == PROMPT else shlex.quote(w) for w in row)
    if not re.search(rf"^  {re.escape(agent)}\)[^\n]*(?:\n    [^\n]*)*?row=\({re.escape(line)}\)",
                     code, re.M):
        sys.exit(f"{path}: the {agent} row must be exactly: {agent}) row=({line})")
if len(re.findall(r"\brow=\(", code)) != len(ROWS):
    sys.exit(f"{path}: only the allow-listed rows may be defined ({', '.join(ROWS)})")

# What it would really run, for every listed agent and for any other.
# Copilot's settings are read from COPILOT_HOME: a scratch folder, one
# settings file per case (none by default).
copilot_home = tempfile.mkdtemp()
def check_print(args, expect, settings=None):
    settings_file = Path(copilot_home) / "settings.json"
    settings_file.unlink(missing_ok=True)
    if settings is not None:
        settings_file.write_text(settings, encoding="utf-8")
    out = subprocess.run(["bash", path, "--print", *args], capture_output=True, text=True,
                         check=True, env=dict(os.environ, COPILOT_HOME=copilot_home)).stdout
    seen = []
    for line in out.splitlines():
        if line.startswith("folder: "):
            # The agent's own folder, never $HOME or ~/Work itself.
            if line not in ("folder: ~/Work/scarlett-tui-agent", "folder: ~/scarlett-tui-agent"):
                sys.exit(f"{path} --print: unexpected folder:\n{line}")
            continue
        if line.startswith("why: "):
            seen.append(("why", line[len("why: "):]))
            continue
        head, _, rest = line.partition(": ")
        name, _, mode = head.rpartition(" ")
        words = shlex.split(rest)
        if mode == "launch":
            if name not in ROWS or words[:2] != TERMINAL:
                sys.exit(f"{path} --print: unexpected launch for {name!r}:\n{line}")
            words = words[2:]
            if (name in ACCOUNT and len(words) > 2 and words[0] == "env"
                    and re.fullmatch(ACCOUNT[name] + r"=/\S*", words[1])):
                words = words[2:]
            if words != ROWS[name]:
                sys.exit(f"{path} --print: {name} must start exactly as its row:\n{line}")
        elif mode == "clipboard":
            if (name in ROWS and name != "copilot") or words != ["printf", "%s", PROMPT, "|", "wl-copy"]:
                sys.exit(f"{path} --print: unexpected clipboard line:\n{line}")
        else:
            sys.exit(f"{path} --print: unexpected line:\n{line}")
        seen.append((name, mode))
    if seen != expect:
        sys.exit(f"{path} --print {' '.join(args)}: expected {expect}, got {seen}")

check_print([], [(a, "launch") for a in ROWS] + [("<any other agent>", "clipboard")])
for a in ROWS:
    check_print([a], [(a, "launch")])
for other in ("opencode", "grok", "kimi"):
    check_print([other], [(other, "clipboard")])
# Copilot starts only when its settings leave the permission mode unset or
# manual; anything else, or settings that do not parse, get the clipboard.
for settings in ("{}", '{"defaultPermissionMode": "manual", "logLevel": "info"}'):
    check_print(["copilot"], [("copilot", "launch")], settings)
for mode in ("allow-all", "assisted"):
    check_print(["copilot"], [("copilot", "clipboard"), ("why", f"Copilot is set to {mode} in its "
                "settings, so Ask agent did not start it.")], f'{{"defaultPermissionMode": "{mode}"}}')
for settings in ("not json", "[]", '{"defaultPermissionMode": 1'):
    check_print(["copilot"], [("copilot", "clipboard"), ("why", "Copilot's settings could not be "
                "read, so Ask agent did not start it.")], settings)
shutil.rmtree(copilot_home)
print(f"ask-agent check ok (ask-first rows for {', '.join(ROWS)}, Copilot only when its settings "
      "ask first, the clipboard for any other; no Omarchy agent launcher, no bypass flag, no sudo)")
PY

# The panel downloads and installs nothing (Kenny's ruling, 7 December 2026,
# which replaced the one-click install of issue #52). It shows the install
# steps and copies them; it runs none of them. So: no installer script, no
# download tool or release address in the plugin's QML or scripts, and the
# copied steps are separate lines a person reads, never a pipe into a shell
# or tar, and never sudo.
python3 - <<'PY'
import re, sys
from pathlib import Path

for gone in ("scripts/install-binary.sh", "scripts/install-binary-test.sh"):
    if Path(gone).exists():
        sys.exit(f"{gone}: the panel installs nothing; this file must not come back")
files = sorted(Path(".").glob("*.qml")) + sorted(Path("scripts").glob("*.sh"))
for path in files:
    if path.name in ("check-plugin.sh", "release.sh", "release-test.sh"):
        continue  # this check's own words; the release builds, it does not install
    src = path.read_text(encoding="utf-8")
    for word in ("curl", "wget", "releases/download", "install-binary"):
        if re.search(rf"(?<![\w-]){re.escape(word)}(?![\w-])", src):
            sys.exit(f"{path}: names {word!r}; the panel downloads and installs nothing")

panel = Path("Panel.qml").read_text(encoding="utf-8")
LIT = r'"(?:[^"\\\n]|\\.)*"'
m = re.search(rf"readonly property string installSteps:\s*((?:{LIT}\s*\+?\s*)+)", panel)
if not m:
    sys.exit("Panel.qml: no installSteps, the steps the copy button puts on the clipboard")
steps = "".join(s[1:-1] for s in re.findall(LIT, m.group(1))).encode().decode("unicode_escape")
lines = [l for l in steps.split("\n") if l.strip()]
if len(lines) < 3:
    sys.exit(f"Panel.qml installSteps: expected separate steps, one a line, found {lines}")
for l in lines:
    if re.search(r"\|\s*(?:ba|z)?sh\b|\|\s*tar\b|\bsudo\b|\bpkexec\b|\beval\b", l):
        sys.exit(f"Panel.qml installSteps: {l!r} pipes into a shell or tar, or raises privileges")
if not any("gh attestation verify" in l for l in lines):
    sys.exit("Panel.qml installSteps: the steps must check the build's origin (gh attestation verify)")
print(f"no-download check ok (no installer, no download in the plugin; {len(lines)} copied lines, no pipe into a shell, no sudo)")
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

# Never sudo, pkexec, doas, run0 or su from the binary or the plugin's
# scripts (AGENTS.md, "Omarchy plugin UI safety"; issue #90). What fails is
# an invocation, looked for after comments are stripped, so a comment can
# neither trip it nor satisfy it:
#   - in src/**/*.rs, a string literal given to Command::new, .arg or
#     .args([...]) that is one of the words (or a path ending in one), or
#     holds one at a shell command's position (text for "sh -c");
#   - in every file in scripts/, one of the words at a command's position:
#     the start of a line or after | ; & ( { $( or a backquote, with any
#     of if, elif, while, until, then, do, else, !, exec, command, env,
#     xargs, nohup or time in between ("if ! sudo", "| xargs sudo"). The
#     keywords count only there, so "if sudo is needed" in a message does
#     not fail.
# Prose, test names, the word lists in this file and text that tells a
# person about sudo stay allowed: none of them sits where a command starts,
# so no allow-list is needed. ⚠ Not seen: a word kept in a const or a
# variable and passed by name, and a shell line built at run time.
python3 - <<'PY'
import re, sys
from pathlib import Path

WORDS = ("sudo", "pkexec", "doas", "run0", "su")
CMD = r"(?:/[\w./-]*/)?(?:" + "|".join(WORDS) + r")(?![\w.-])"
# One of the words where a shell command starts, on one line.
SHELL = re.compile(r"(?:^|[|;&({`]|\$\()\s*"
                   r"(?:(?:if|elif|while|until|then|do|else|exec|command|env|xargs|nohup|time|!)\s+)*"
                   r"(" + CMD + ")", re.M)
EXACT = re.compile(r"\A\s*" + CMD + r"\s*\Z")

# Rust: comments become spaces, newlines kept for the line numbers. Strings
# and chars are matched first, so a "//" inside a string is not a comment.
RUST = re.compile(r'(?P<raw>b?r(?P<h>#*)".*?"(?P=h))|(?P<str>b?"(?:\\.|[^"\\])*")'
                  r"|(?P<chr>'(?:\\.|[^'\\\n])')|(?P<com>//[^\n]*|/\*.*?\*/)", re.S)
def rust_code(src):
    return RUST.sub(lambda m: re.sub(r"[^\n]", " ", m.group(0)) if m.group("com") else m.group(0), src)

LIT = r'(?:b?r#*".*?"#*|b?"(?:\\.|[^"\\])*")'
CALL = re.compile(r"(?:Command::new|\.arg)\s*\(\s*(" + LIT + r")|\.args\s*\(\s*&?\[([^\]]*)\]", re.S)
def values(text):
    for m in re.finditer(LIT, text, re.S):
        s = m.group(0)
        yield s[s.index('"') + 1 : s.rindex('"')]

hits = []
rust_files = sorted(Path("src").rglob("*.rs"))
for path in rust_files:
    code = rust_code(path.read_text(encoding="utf-8"))
    for m in CALL.finditer(code):
        for v in values(m.group(1) or m.group(2)):
            if EXACT.search(v) or SHELL.search(v):
                hits.append(f"{path}:{code[: m.start()].count(chr(10)) + 1}: runs {v.strip()!r}")

# scripts/: a "#" that starts a word outside quotes starts a comment.
def strip_comment(line):
    quote, i = None, 0
    while i < len(line):
        ch = line[i]
        if quote == "'":
            quote = None if ch == "'" else quote
        elif ch == "\\":
            i += 1
        elif quote == '"':
            quote = None if ch == '"' else quote
        elif ch in "'\"":
            quote = ch
        elif ch == "#" and (i == 0 or line[i - 1].isspace()):
            return line[:i]
        i += 1
    return line

script_files = sorted(p for p in Path("scripts").iterdir() if p.is_file())
for path in script_files:
    for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        m = SHELL.search(strip_comment(line))
        if m:
            hits.append(f"{path}:{n}: runs {m.group(1)!r}")

if hits:
    sys.exit("privilege escalation (never sudo, pkexec, doas, run0 or su):\n  " + "\n  ".join(hits))
print(f"escalation check ok ({len(rust_files)} Rust files in src/, {len(script_files)} files in scripts/; "
      f"none runs {', '.join(WORDS)})")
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
