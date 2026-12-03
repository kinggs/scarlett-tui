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
| Antigravity `agy` 1.5 | In its default `auto` mode, yes (namespaces) | Yes in the session of issue #56 ⚠ mode unknown | ⚠ Unknown | Yes: auto mode pauses on risky commands outside the sandbox | `toolPermission: "proceed-in-sandbox"` asks before any command outside it | Antigravity's docs; the earlier session's observation |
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
