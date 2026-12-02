#!/usr/bin/env bash
# Start the person's default coding agent in a terminal, with one fixed prompt
# telling it to run `scarlett-tui --agent-brief`. Used only by the Omarchy bar
# panel's "Ask agent" button; it needs Omarchy.
#
# It starts the agent exactly as Omarchy does (Kenny's ruling, 2 December
# 2026): through Omarchy's own launcher, `omarchy-agent-prompt`, the one
# behind the agent key and menu. So the agent runs with the flags Omarchy
# gives it, in the folder Omarchy starts it in, with the account Omarchy has
# selected. For most agents that flag is the agent's "do not stop to ask"
# mode (`codex --approve-for-me`, `claude --permission-mode auto`, ...): THE
# AGENT MAY ACT WITHOUT A PERMISSION PROMPT. What keeps a change the
# person's to approve is the brief (`scarlett-tui --agent-brief`, section 1),
# which the agent is told to follow whatever it is set to approve.
#
# This script adds no flag of its own, and scripts/check-plugin.sh fails if
# one appears here, or if an agent is started any other way.
#
# Omarchy therefore decides the flags, and an Omarchy update can change
# them with no release of this project. They live in
# /usr/share/omarchy/bin/omarchy-agent (upstream: bin/omarchy-agent in
# omacom/omarchy). docs/AGENT-SANDBOXES.md, "Omarchy decides the flags",
# records what they were and how to take the choice back.
#
# History: until 2 December 2026 this started the agent itself, with no
# permission flag at all (Kenny's ruling, issue #40), so that it asked before
# it acted under the person's own settings. A real session that day showed
# the cost: Codex, started plain in ~/Work (a folder it did not trust), ran
# in a sandbox that hides /dev/snd and was not allowed to ask to leave it, so
# it could read nothing live. Started the way Omarchy starts it, from the
# same folder, it read the interface (docs/AGENT-SANDBOXES.md).
#
# Usage:
#   ask-agent.sh            start the default agent
#   ask-agent.sh --agent    print the default agent if it can be started; else
#                           print nothing and exit 1 (the panel hides the button)
#   ask-agent.sh --print    print what would run, start nothing
set -euo pipefail

# Fixed text. Nothing read from the device goes in: a device name is
# user-settable. The backticks are literal Markdown, not a command.
# shellcheck disable=SC2016
readonly PROMPT='Run `scarlett-tui --agent-brief` and follow it. Start by asking me what I want to fix or set up on my Focusrite interface.'

# Omarchy's launcher for "the default agent, with this prompt".
readonly LAUNCHER=omarchy-agent-prompt

mode=launch
case ${1:-} in
"") ;;
--agent) mode=agent ;;
--print) mode=print ;;
*)
  echo "Usage: ask-agent.sh [--agent | --print]" >&2
  exit 2
  ;;
esac

launch=("$LAUNCHER" "$PROMPT")

if [[ $mode == print ]]; then
  printf 'run:'
  printf ' %q' "${launch[@]}"
  printf '\n'
  exit 0
fi

agent=
if command -v omarchy-default-agent >/dev/null 2>&1; then
  agent=$(omarchy-default-agent 2>/dev/null || true)
fi

if [[ $mode == agent ]]; then
  # The button is offered only when a press would start something.
  [[ $agent =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]] || exit 1
  command -v "$agent" >/dev/null 2>&1 || exit 1
  command -v "$LAUNCHER" >/dev/null 2>&1 || exit 1
  echo "$agent"
  exit 0
fi

if ! command -v "$LAUNCHER" >/dev/null 2>&1; then
  echo "$LAUNCHER not found: Ask agent needs Omarchy's agent launcher." >&2
  exit 1
fi

# Omarchy's launcher says so itself when no agent is chosen or installed,
# puts the prompt on the clipboard for an agent that takes none, and moves
# from $HOME to ~/Work.
exec "${launch[@]}"
