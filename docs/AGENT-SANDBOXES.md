# Agent sandboxes and the sound devices

`scarlett-tui` reads `/proc/asound` and opens `/dev/snd/controlCN`; the
PipeWire commands need the session's socket. A coding agent's sandbox can
hide either. When it hides `/dev/snd`, `scarlett-tui --list --json` still
lists the card with `control_open: false`, and `--json` exits 3 with
`control_error: "device_missing"` ([JSON.md](JSON.md)). The agent then
needs to run the read outside its sandbox, which only works if its
settings let it ask the person first.

What is known per agent, 1 December 2026, one machine (Omarchy, Linux
7.2). Nothing here was tested by starting an agent session. ⚠ marks a
best guess.

| Agent | Sandbox by default | Sees `/dev/snd`? | Sees PipeWire? | Can ask to leave the sandbox by default? | Setting that lets it ask | How known |
|---|---|---|---|---|---|---|
| Codex CLI 0.172 | Yes (bubblewrap + seccomp) | **No** | **No** (socket visible, connect fails) | Depends on folder trust: yes in a trusted folder (`on-request`); **no** in an untrusted one (granular, `sandbox_approval: false`) | Trust the folder, or `approval_policy = "on-request"` in `config.toml` ⚠ | `/dev/snd` and PipeWire: `codex sandbox ls /dev/snd` and `codex sandbox pw-link -l` on this machine. Policy: this machine's session logs and Codex's docs |
| Claude Code 2.1 | No (`/sandbox` is opt-in) | Yes | Yes | Yes: each command asks under the default permission modes; a sandboxed command may be retried unsandboxed after a prompt | On by default (`sandbox.allowUnsandboxedCommands`) | Unsandboxed: this session's shell (no bwrap, both visible). With `/sandbox` on: ⚠ not documented, not tested |
| Antigravity `agy` 1.5 | In its default `auto` mode, yes (namespaces) | Yes in the session of issue #56 ⚠ mode unknown | ⚠ Unknown | Yes: auto mode pauses on risky commands outside the sandbox | `toolPermission: "proceed-in-sandbox"` asks before any command outside it. Correction, 7 December 2026: passed with `--settings`, it read the device and wrote a file without asking in Kenny's test; `strict` asked ([below](#the-allow-list)) | Antigravity's docs; the earlier session's observation |
| GitHub Copilot CLI 1.0 | No (`/sandbox enable` is opt-in) | Yes ⚠ | Yes ⚠ | Yes: it asks before every shell command; a sandboxed command that asks to leave always prompts | Default | `copilot help sandbox`, `copilot help permissions` on this machine; inferred from no sandbox |
| opencode, Qwen Code, Kiro CLI, Cursor CLI | ⚠ No, per their docs | ⚠ Yes | ⚠ Yes | ⚠ Yes for opencode only with bash set to `ask`; Qwen and Kiro ask by default | — | Their docs only; not installed here |
| Others Omarchy's launcher knows (Crush, Grok, Amp, Kimi, Devin, Pi, Ori, Muse, OMP, Hermes, Kilo, mcode, dsh, Freebuff, Command Code, OpenClaw) | ⚠ Unknown | ⚠ Unknown | ⚠ Unknown | ⚠ Unknown | — | No official docs found; not installed here |

Sources: Codex, developers' "Agent approvals and security" and config
reference pages (learn.chatgpt.com/docs/agent-approvals-security,
learn.chatgpt.com/docs/config-file/config-reference); Claude Code,
code.claude.com/docs/en/sandboxing and /permissions; Antigravity,
antigravity.google/docs/sandbox and its permissions page; Copilot CLI,
its built-in help and docs.github.com.

## Why Ask agent starts agents as Omarchy does

Superseded on 7 December 2026: Ask agent now starts the agents it lists in
an ask-first mode this project chooses, and no longer through Omarchy's
launcher. What follows is kept as the record of 2 December; the current
rule is
[Correction, 7 December 2026](#correction-7-december-2026-ask-agent-starts-agents-in-an-ask-first-mode).

The README's [Ask an agent](../README.md#ask-an-agent) says how the
panel's button starts the agent. In short, for the person reading it:

Why it is so: started plain, Codex's sandbox hid the sound devices and the
session could not ask to leave it, so the agent could read nothing live
([below](#correction-2-december-2026-the-launcher-now-starts-agents-as-omarchy-does)).
Until 2 December 2026 the button started the agent with no permission flag
at all.

Some agents' sandboxes hide the sound devices. Codex's does: there the
agent must ask you to run its reads outside the sandbox, and it can ask
only when Codex trusts the folder it started in (or `approval_policy =
"on-request"` is set in `~/.codex/config.toml`). Without that it can only
tell you which keys to press. What is known for each agent is in the
table above.

## Codex in an untrusted folder

The second `Ask agent` session (issue #56) started Codex in `~/Work`, a
folder its config did not mark trusted. Its approval policy was
`granular` with `sandbox_approval: false`, so a request to run a command
outside the sandbox was rejected before the person saw it. Sessions on the
same machine in trusted folders recorded `on-request`, where the agent
asks. The folder's trust decided it, not a flag.

To let Codex ask, the person does one of these:

- Trust the folder it starts in: answer the startup prompt with trust, or
  use `/permissions` in the session. ⚠ Where the prompt stores its answer
  is not documented; `[projects."<path>"] trust_level` in
  `~/.codex/config.toml` is where trusted folders appear.
- Set `approval_policy = "on-request"` in `~/.codex/config.toml`. Codex's
  docs say an explicit `on-request` overrides the policy derived from the
  folder. ⚠ Not tested here.

The launcher passes no flag for this: Kenny's ruling on issue #40 is no
permission flag, and adding one would need a new ruling. The flag
considered, `--ask-for-approval on-request`, was not shown to help: it is
not verified to override the untrusted-folder policy, and `on-request` also lets the person's saved execution-policy
rules run matching commands outside the sandbox without a prompt, which
the observed policy rejected. So it could widen what runs unasked.

### Correction, 2 December 2026: the launcher now starts agents as Omarchy does

The text above records what was believed on 1 December. A third real
session (Codex 0.173, `Ask agent`, untrusted `~/Work`) failed the same way
while a person needed it: every live read refused, and no way to ask.
Three launches from that same untrusted folder then showed that a flag
decides the policy, not only the folder's trust:

| How Codex was started | Policy recorded | `scarlett-tui --json` |
|---|---|---|
| `codex` (the launcher, until now) | `granular`, `sandbox_approval: false` | Exit 3; could not ask |
| `codex --approve-for-me` (Omarchy's own launcher) | `on-request` | Failed inside, retried outside, approved by Codex's automatic reviewer; the person was not asked |
| `codex --ask-for-approval on-request` (by hand) | not read ⚠ | Failed inside; Codex asked the person "May I run scarlett-tui --json on the host so it can read the Scarlett controls that the sandbox hides?"; after a yes, `connected: true` |

In the second and third, Codex quoted the sentence `--json` prints when
`/dev/snd` is hidden: the issue #56 work is what told it what to ask for.

Kenny's ruling (2 December 2026): match Omarchy. `scripts/ask-agent.sh`
starts the agent through `omarchy-agent-prompt`, so every agent gets the
flags Omarchy gives it and the launcher adds none. This replaces the issue
#40 ruling.

- **What it costs, said plainly:** most of those flags are the agent's "do
  not stop to ask" mode, so the agent may act without a permission prompt.
  The brief's section 1 (ask before each change; never 48V or a raised
  level) is then the only brake, and it is instructions, not enforcement.
- The ask-first flag in the third row was also considered: it keeps every
  step outside the sandbox the person's to allow, for Codex only. Kenny
  chose to match Omarchy instead.
- Omarchy's launcher was also seen to open Codex in `~/Work` without any
  question about trusting the folder, and the folder stayed untrusted.
- ⚠ Seen on one machine, Codex 0.173. The other agents' flags are read
  from `/usr/share/omarchy/bin/omarchy-agent`, not run.

## Omarchy decides the flags: where to look, and how to change course

From 7 December 2026 Omarchy no longer decides the flags Ask agent uses:
this project does
([below](#correction-7-december-2026-ask-agent-starts-agents-in-an-ask-first-mode)).
This section is kept as the record of 2 to 7 December, and because its
tables still say where Omarchy keeps the launcher's rows and what they
were. Ask agent still uses three of Omarchy's pieces: the terminal
(`omarchy-launch-tui`), the default agent (`omarchy-default-agent`) and
the selected account (`omarchy-agent-account-home`).

There were two ways to match Omarchy: copy its flags into
`scripts/ask-agent.sh`, or call its launcher. The launcher calls Omarchy's
(`omarchy-agent-prompt`), so it always matches and holds no list of its
own. What follows from that choice:

- **An Omarchy update can change how Ask agent starts an agent, with no
  release of this project.** If Omarchy loosens or tightens a flag, the
  button follows.
- **`scripts/check-plugin.sh` cannot see the flags that run.** It checks
  only that this project's script adds none and starts the agent no other
  way.
- **The brief's section 1 is the one safeguard this project owns.**

### Where Omarchy keeps it

| What | Where |
|---|---|
| The flags, one `case` row per agent | `/usr/share/omarchy/bin/omarchy-agent` on an installed machine (package `omarchy`) |
| The same file upstream | [bin/omarchy-agent](https://github.com/omacom/omarchy/blob/quattro/bin/omarchy-agent) in `omacom/omarchy`, branch `quattro` |
| Its history, to see what changed and why | [commits to bin/omarchy-agent](https://github.com/omacom/omarchy/commits/quattro/bin/omarchy-agent) |
| The wrapper the button calls | `/usr/share/omarchy/bin/omarchy-agent-prompt` (it runs `omarchy-agent --prompt`) |
| Which agent is the default | `omarchy-default-agent` |
| The folder | `omarchy-agent` moves from `$HOME` to `~/Work` when that folder exists |

To read the current flags on a machine:

```
grep -n 'command=(' /usr/share/omarchy/bin/omarchy-agent
```

### What it said on 2 December 2026 (package `omarchy` 4.5.0)

A record to compare against, not a list this project keeps in step.

| Agent | Started as | In plain words |
|---|---|---|
| Codex | `codex --approve-for-me` | Codex's automatic reviewer approves; the person is asked only for what it judges unsafe |
| Claude Code | `claude --permission-mode auto` | A classifier decides what needs asking |
| Antigravity | `agy --dangerously-skip-permissions` | Nothing is asked |
| GitHub Copilot | `copilot --allow-all` | Nothing is asked |
| opencode, Kilo | `--auto` | Nothing is asked |
| Qwen, Crush, Hermes, Command Code, Cursor, Kimi | `--yolo` (Cursor also `--trust`) | Nothing is asked |
| Grok, Devin, Amp, Kiro, OMP, Muse | each its own "approve everything" flag | Nothing is asked |
| Pi, Ori, mcode, Freebuff | no flag | They have no prompts to skip |

### Upstream work that would change it, seen 2 December 2026

Open pull requests in `omacom/omarchy` that touch `bin/omarchy-agent`.
None is merged; ⚠ whether any will be is not known.

| Pull request | What it would change for Ask agent |
|---|---|
| [#20275](https://github.com/omacom/omarchy/pull/20275) "Require approval for crash diagnosis agents" | **The one to watch.** Adds an opt-in `--ask-for-approval` to `omarchy-agent` that leaves out each agent's approval-bypass flag; other launches keep the unattended mode, so the button would not change by itself. It would give this project an ask-first launch to choose (a new ruling). But its Codex row is a plain `codex`, which is the launch seen above to fail in an untrusted `~/Work`: the session cannot read the interface and cannot ask |
| [#10171](https://github.com/omacom/omarchy/pull/10171) "Add extensible agent harnesses" | Plugins could declare agents; Omarchy's own flags stay in `omarchy-agent`. Adds files beside it (`omarchy-agent-launcher`, `default/agents/harnesses.json`) where flags for added agents may live |
| [#21054](https://github.com/omacom/omarchy/pull/21054) "Open projects in a chosen agentic work surface" | Where a session opens could become the person's choice (Herdr, T3 Code, a terminal) instead of always a terminal in `~/Work` |
| [#13837](https://github.com/omacom/omarchy/pull/13837) "Export OMARCHY_AGENT and OMARCHY_AGENT_CWD" | Adds two environment variables to a launched agent; no flag changes |
| [#20970](https://github.com/omacom/omarchy/pull/20970) "Rename the Cursor coding agent to Grok Build" | Names only |

No open issue asks to change the default unattended flags. Recent merged
commits to the file (to 29 November 2026) changed window titles, session
resume and how agents are installed, not the flags.

### When Omarchy changes it

From 7 December 2026 an Omarchy update cannot change the flags Ask agent
passes: they are this project's rows in `scripts/ask-agent.sh`. What an
Omarchy change can still touch, and what to do:

1. **`omarchy-launch-tui`, `omarchy-default-agent` or
   `omarchy-agent-account-home` changes or goes.** The probe hides the
   button when the terminal launcher or the default agent is missing; an
   account that is not found falls back to the agent's own default
   account. Read the commit and adjust `scripts/ask-agent.sh`.
2. **Omarchy adds an ask-first launch of its own** (pull request #20275,
   [below](#correction-7-december-2026-ask-agent-starts-agents-in-an-ask-first-mode)).
   Calling it would replace this project's allow-list; that is a new
   ruling for the maintainer, and its rows must be checked against the
   table below first.
3. **An agent update changes what a flag means** (the risk this project
   now owns). Read the agent's `--help` again for each row, and update
   the table below and its date.

Until 7 December 2026 this section read:

1. Read the commit upstream (the history link above) and the row for the
   agent on an updated machine.
2. If the new behaviour is acceptable, update the table above and its
   date. Nothing else changes.
3. If it is not, take the choice back: in `scripts/ask-agent.sh` replace
   the call to `omarchy-agent-prompt` with this project's own rows (the
   version before 2 December 2026 is in git history: it started each agent
   itself and knew the prompt argument, the account folder and the
   clipboard fallback), with the flags wanted; and change the guard in
   `scripts/check-plugin.sh` to allow exactly those flags. That is a new
   ruling for the maintainer, not a fix an agent makes alone.
4. A sign it has changed without anyone reading the commit: an `Ask agent`
   session that suddenly asks about every command, or one that can no
   longer read the interface (`scarlett-tui --json` exits 3, above).

## Correction, 7 December 2026: Ask agent starts agents in an ask-first mode

The 2 December ruling left one brake on an agent started by the button:
the brief's instruction to ask, which nothing enforces. A marketplace
review on 7 December 2026 raised it.

Kenny's ruling (7 December 2026): **Ask agent starts the agent in an
ask-first mode chosen by this project, so a state-changing step needs the
person's approval in the agent itself; it no longer launches through
Omarchy's launcher.** This replaces the 2 December ruling, as that one
replaced the issue #40 ruling; both are kept above.

The strategy behind this ruling and the record of the live tests, kept up
to date as agents are added, are in [ASK-AGENT.md](ASK-AGENT.md).

### The allow-list

`scripts/ask-agent.sh` starts only these agents, each with exactly this
row and the fixed prompt; `scripts/check-plugin.sh` fails on any other row
and on any approval-bypass flag or value. Each flag was read from the
agent's own `--help` on one machine on 7 December 2026, and Kenny then
tested each agent live the same day (results in the table; Copilot's
condition and the agent's folder came after those tests).

| Agent | Row | What the flag does | How verified |
|---|---|---|---|
| Codex CLI 0.174 | `codex --sandbox read-only --ask-for-approval on-request -- <prompt>` | `--sandbox read-only`: commands run in a read-only sandbox, so every write, and every device read (the sandbox hides `/dev/snd`), needs a step outside it. `--ask-for-approval on-request`: "The model decides when to ask the user for approval"; the only other value is `never` | `codex --help`. Live, 7 December: Codex asked before the command and before the file write |
| Claude Code 2.1.336 | `claude --permission-mode manual -- <prompt>` | `--permission-mode` lists `acceptEdits`, `auto`, `bypassPermissions`, `manual`, `dontAsk`, `plan`; `manual` is the one that neither approves by itself nor only plans. A flag wins over a `defaultMode` in the person's settings | `claude --help` (run as `mise x claude@2.1.336 -- claude --help`; the `claude` shim had no version set on this machine). Live, 7 December: it asked three times; one read-only command ran without asking |
| GitHub Copilot CLI 1.0.120, **only when its settings ask first** | `env -u COPILOT_ALLOW_ALL -u COPILOT_ASSISTED_APPROVAL copilot --mode interactive --interactive <prompt>` | No allow flag: `copilot help permissions` says it "asks before it runs shell commands, edits files, … unless a rule or mode already allows the request. Commands it recognizes as read-only run without asking." `--mode interactive`, not `autopilot`. The two variables would approve requests for it (`copilot help environment`), so they are cleared. `copilot help config`: `defaultPermissionMode` "defaults to manual unless an eligible organization targets Assisted"; `manual` prompts for write and command requests | `copilot --help`, `copilot help permissions`, `copilot help config`, `copilot help environment`. The condition: see below |
| Antigravity `agy` 1.5.25 | `agy --settings '{"toolPermission":"strict"}' --prompt-interactive <prompt>` | `--settings`: "Settings for this session only, never saved" (`agy --help`). Antigravity's docs (antigravity.google/docs/cli/reference and /agent-settings): `strict` "prompts before every tool action, including file reads, even if an allow rule matches", and "overrides auto mode", the default since 1.5.7. `--prompt-interactive` is how Omarchy's launcher passes a prompt to `agy` | `agy --help`, the docs, and Kenny's live test (below). `--settings` is absent from the web docs, so that it applies is verified only by that test |

**Copilot's condition.** No flag sets Copilot's permission mode back to
`manual`, so a `defaultPermissionMode` of `assisted` or `allow-all` in its
settings would still apply. `scripts/ask-agent.sh` reads
`${COPILOT_HOME:-~/.copilot}/settings.json` with `jq` and starts Copilot
only when the file is missing, or parses and leaves
`defaultPermissionMode` unset or `manual`. Anything else, a file that does
not parse or a missing `jq` included, gets the clipboard, with a
notification saying why ("Copilot is set to allow-all in its settings").
Kenny's `settings.json` leaves the setting unset.

- ⚠ An organisation policy that targets Assisted cannot be seen locally:
  `copilot help config` says the default is `manual` "unless an eligible
  organization targets Assisted", and nothing on the machine says whether
  one does.
- ⚠ A repository's `.github/copilot/settings.json` is not read; the agent
  starts in its own folder, which holds none.
- ⚠ Copilot was not started by a press of the button with the condition
  in place.

**Antigravity, live, 7 December 2026 (Kenny), one machine:**

| How `agy` 1.5.25 was started | What it did |
|---|---|
| Plainly (`agy <prompt>`), in its default auto mode | Read the device and wrote a file without asking |
| `agy --settings '{"toolPermission":"proceed-in-sandbox"}'` | The same: read and wrote without asking. (The table at the top took this setting from Antigravity's docs as "asks before any command outside the sandbox"; it did not here) |
| `agy --settings '{"toolPermission":"strict"}'` | Asked correctly |

`scripts/check-plugin.sh` therefore refuses `proceed-in-sandbox`,
`always-proceed`, `--mode auto`, `--dangerously-skip-permissions` and any
`toolPermission` but `strict`.

History of this list, the same day:

- **Copilot was first left off** (Kenny's decision): the settings could
  switch its asking off and no flag overrides them. It came back on with
  the condition above, which reads those settings instead.
- **Antigravity was first left off:** `--mode` takes `accept-edits`,
  `auto` and `plan`, none documented in `--help` as asking before each
  command, and the `toolPermission` setting was not confirmed from the
  installed program. Kenny's live test confirmed `strict`.

Not listed, so the prompt goes on the clipboard and the panel's button
reads `Copy prompt for <Agent>`: every other agent Omarchy knows. None is
installed here, so no ask-first launch could be read from its own help.

### What the rows keep from Omarchy's launcher, and the agent's own folder

- The terminal: `omarchy-launch-tui --app-id=org.omarchy.agent`, the
  window class Omarchy gives agent windows.
- The folder: a folder of its own, `~/Work/scarlett-tui-agent` when
  `~/Work` exists, else `~/scarlett-tui-agent` (Kenny's ruling,
  7 December 2026). Every agent the button starts opens there, and the
  clipboard notification names it.
  - Why: the trust an agent remembers for its folder (Codex, Claude Code,
    Antigravity) then covers nothing else in `~/Work`, and these sessions'
    files and logs stay in one place. Not `$HOME`, whose trust agents will
    not remember.
  - Why `-agent`: a build from source in `~/Work` would clone this
    repository into `~/Work/scarlett-tui`, which Kenny first proposed; the
    agent's folder must hold nothing else.
  - Created at a press with `mkdir`, mode 0700; the script writes nothing
    else in it.
  - History: until then the button started agents in `~/Work` itself when
    started from `$HOME`, as Omarchy does.
- The account: for Codex and Claude Code, `CODEX_HOME` or
  `CLAUDE_CONFIG_DIR` from `omarchy-agent-account-home <agent>` when it
  prints a path (it prints nothing for the primary account). Carried in
  the command, as Omarchy does, because a terminal started through uwsm
  does not inherit the script's environment. ⚠ Not tested with a second
  account selected.

### What "ask-first" does not promise

Say `starts <agent> in its ask-first mode`, never "it will ask before
every change":

- Each agent runs what it classes as read-only without asking (Codex
  decides when to ask; Claude Code ran one read-only command unasked in
  Kenny's test; Copilot's help says so). Antigravity's `strict` is
  documented to ask before reads too.
- Approvals the person saved earlier still apply: Claude Code's
  `permissions.allow` rules, Copilot's "don't ask again" answers in
  `~/.copilot/permissions-config.json`, Codex's saved execution-policy
  rules (which the 1 December section above found can let a matching
  command run outside the sandbox without a prompt).
- The brief's section 1 (ask before each change; never 48V or a raised
  level) stays as the second safeguard.

### Upstream, seen 7 December 2026

Omarchy pull request
[#20275](https://github.com/omacom/omarchy/pull/20275), still open, adds
an opt-in `--ask-for-approval` to `omarchy-agent` that leaves out each
agent's bypass flag. If merged it could replace this allow-list. Its Codex
row is a plain `codex`, though, which is the launch that failed here in an
untrusted `~/Work` (the session could neither read the interface nor ask);
the row above adds `--ask-for-approval on-request` for that reason.
⚠ Whether it will be merged is not known.
