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
