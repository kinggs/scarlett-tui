#!/usr/bin/env bash
# Start the person's default coding agent in a terminal, with one fixed prompt
# telling it to run `scarlett-tui --agent-brief`. Used only by the Omarchy bar
# panel's "Ask agent" button; it needs Omarchy.
#
# It starts the agent in an ask-first mode this project chooses (Kenny's
# ruling, 7 December 2026, after a marketplace review): a state-changing step
# needs the person's approval in the agent itself, not only in the brief.
# Only agents in the allow-list below are started, each with one fixed row
# whose flags were read from that agent's own --help (docs/AGENT-SANDBOXES.md,
# "Correction, 7 December 2026", has the table and how each was verified).
# For any other agent nothing is started: the prompt goes on the clipboard
# and a notification says to start the agent yourself and paste it.
#
# "Ask-first" is the agent's own mode, not a promise that it asks before
# everything: each agent runs the commands it classes as read-only without
# asking, and approvals the person saved earlier ("don't ask again") still
# apply. The brief (`scarlett-tui --agent-brief`, section 1) stays as the
# second safeguard.
#
# This script never calls Omarchy's agent launcher (omarchy-agent,
# omarchy-agent-prompt), whose rows are each agent's "do not stop to ask"
# mode. It keeps what that launcher did that still matters: the terminal
# window (omarchy-launch-tui, Omarchy's agent window class), the folder (from
# $HOME to ~/Work when that exists) and, for Codex and Claude Code, the
# account Omarchy has selected (omarchy-agent-account-home).
# scripts/check-plugin.sh fails on any other flag, on any bypass flag, and on
# a launch through Omarchy's agent launcher.
#
# History, kept: until 2 December 2026 this started the agent itself with no
# permission flag at all (Kenny's ruling, issue #40), so that it asked under
# the person's own settings. A real session that day showed the cost: Codex,
# started plain in ~/Work (a folder it did not trust), ran in a sandbox that
# hides /dev/snd and was not allowed to ask to leave it, so it could read
# nothing live. From 2 to 7 December 2026 it started the agent exactly as
# Omarchy does, through omarchy-agent-prompt (Kenny's ruling, 2 December
# 2026), so most agents ran in their "do not stop to ask" mode and the brief
# was the only brake. The 7 December ruling replaced that. The Codex row here
# is the launch seen on 2 December to ask the person before reading the
# device outside its sandbox (docs/AGENT-SANDBOXES.md).
#
# Usage:
#   ask-agent.sh                start the default agent, or copy the prompt
#   ask-agent.sh --agent        print "<agent> launch" or "<agent> clipboard"
#                               for the default agent; print nothing and exit 1
#                               when a press would do nothing (the panel hides
#                               the button)
#   ask-agent.sh --print [NAME] print what a press would do for every listed
#                               agent and for any other (or for NAME only);
#                               start nothing
set -euo pipefail

# Fixed text. Nothing read from the device goes in: a device name is
# user-settable. The backticks are literal Markdown, not a command.
# shellcheck disable=SC2016
readonly PROMPT='Run `scarlett-tui --agent-brief` and follow it. Start by asking me what I want to fix or set up on my Focusrite interface.'

# Omarchy's terminal launcher and the window class Omarchy gives agents.
readonly TERMINAL=omarchy-launch-tui
readonly APP_ID=org.omarchy.agent

# The allow-list: the agents started, in this order in --print.
readonly LISTED=(codex claude copilot)

# One fixed row per listed agent: its ask-first launch. Returns 1 for any
# other agent. Sets `row`.
#   codex:   --sandbox read-only keeps every write and every device read
#            outside the sandbox for the person to approve; --ask-for-approval
#            on-request lets Codex ask (in an untrusted folder it otherwise
#            could not, issue #56).
#   claude:  --permission-mode manual, the mode that prompts.
#   copilot: no allow flag (it asks before commands by default); --mode
#            interactive, not autopilot; and the two variables that would
#            approve for it are cleared inside the terminal.
ask_first_row() {
  case $1 in
  codex) row=(codex --sandbox read-only --ask-for-approval on-request -- "$PROMPT") ;;
  claude) row=(claude --permission-mode manual -- "$PROMPT") ;;
  copilot) row=(env -u COPILOT_ALLOW_ALL -u COPILOT_ASSISTED_APPROVAL copilot --mode interactive --interactive "$PROMPT") ;;
  *) return 1 ;;
  esac
}

# The account Omarchy has selected, for the agents it keeps accounts for.
# Carried in the command, as Omarchy's launcher does, because a terminal
# started through uwsm does not inherit this script's environment.
# Sets `account` (empty for the primary account or when unknown).
account_for() {
  local var=
  account=()
  case $1 in
  codex) var=CODEX_HOME ;;
  claude) var=CLAUDE_CONFIG_DIR ;;
  *) return 0 ;;
  esac
  command -v omarchy-agent-account-home >/dev/null 2>&1 || return 0
  local home
  home=$(omarchy-agent-account-home "$1" 2>/dev/null || true)
  [[ $home == /* ]] && account=(env "$var=$home")
  return 0
}

# What a press does for one agent. Sets `launch` (empty for the clipboard).
plan_for() {
  launch=()
  ask_first_row "$1" || return 0
  account_for "$1"
  launch=("$TERMINAL" "--app-id=$APP_ID" "${account[@]}" "${row[@]}")
}

print_for() {
  plan_for "$1"
  if ((${#launch[@]})); then
    printf '%s launch:' "$1"
    printf ' %q' "${launch[@]}"
  else
    printf '%s clipboard:' "$1"
    printf ' %q' printf %s "$PROMPT"
    printf ' | wl-copy'
  fi
  printf '\n'
}

valid_name() {
  [[ $1 =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]]
}

# Agents refuse to remember trust for $HOME, so Omarchy starts them in
# ~/Work when launched from $HOME; the panel starts this script there.
[[ $PWD == "$HOME" && -d $HOME/Work ]] && cd "$HOME/Work"

mode=launch
name=
case ${1:-} in
"") ;;
--agent) mode=agent ;;
--print)
  mode=print
  name=${2:-}
  ;;
*)
  echo "Usage: ask-agent.sh [--agent | --print [NAME]]" >&2
  exit 2
  ;;
esac

if [[ $mode == print ]]; then
  if [[ -n $name ]]; then
    valid_name "$name" || {
      echo "Not an agent name: $name" >&2
      exit 2
    }
    print_for "$name"
  else
    for listed in "${LISTED[@]}"; do print_for "$listed"; done
    print_for "<any other agent>"
  fi
  printf 'folder: %s\n' "$PWD"
  exit 0
fi

agent=
if command -v omarchy-default-agent >/dev/null 2>&1; then
  agent=$(omarchy-default-agent 2>/dev/null || true)
fi

if [[ $mode == agent ]]; then
  # The button is offered only when a press would do something.
  valid_name "$agent" || exit 1
  if ask_first_row "$agent"; then
    command -v "$agent" >/dev/null 2>&1 || exit 1
    command -v "$TERMINAL" >/dev/null 2>&1 || exit 1
    echo "$agent launch"
  else
    command -v wl-copy >/dev/null 2>&1 || exit 1
    echo "$agent clipboard"
  fi
  exit 0
fi

if ! valid_name "$agent"; then
  echo "No default agent. Choose one with: omarchy default agent <name>" >&2
  exit 1
fi

plan_for "$agent"
if ((${#launch[@]})); then
  if ! command -v "$TERMINAL" >/dev/null 2>&1; then
    echo "$TERMINAL not found: Ask agent needs Omarchy's terminal launcher." >&2
    exit 1
  fi
  exec "${launch[@]}"
fi

# Not in the allow-list: start nothing, hand the person the prompt.
printf '%s' "$PROMPT" | wl-copy
headline="Prompt copied for $agent"
body="Ask agent starts only agents with a known ask-first mode. Start $agent yourself, as you normally do, and paste the prompt."
if command -v omarchy-notification-send >/dev/null 2>&1; then
  omarchy-notification-send "$headline" "$body"
elif command -v notify-send >/dev/null 2>&1; then
  notify-send "$headline" "$body"
else
  echo "$headline. $body" >&2
fi
