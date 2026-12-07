#!/usr/bin/env bash
# Start the person's default coding agent in a terminal, with one fixed prompt
# telling it to run `scarlett-tui --agent-brief`. Used only by the Omarchy bar
# panel's "Ask agent" button; it needs Omarchy.
#
# It starts the agent in an ask-first mode this project chooses (Kenny's
# ruling, 7 December 2026, after a marketplace review): a state-changing step
# needs the person's approval in the agent itself, not only in the brief.
# Only agents in the allow-list below are started (Codex, Claude Code,
# Copilot when its settings ask first, Antigravity), each with one fixed row
# whose flags were read from that agent's own --help and seen asking in
# Kenny's live tests (docs/AGENT-SANDBOXES.md, "Correction, 7 December
# 2026", has the table and how each was verified). For any other agent
# nothing is started: the prompt goes on the clipboard and a notification
# says to start the agent and paste it; the panel's button then reads
# "Copy prompt for <Agent>".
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
# window (omarchy-launch-tui, Omarchy's agent window class), a folder under
# ~/Work when that exists (since 7 December 2026 a folder of its own there,
# AGENT_DIR below; before that, ~/Work itself, as Omarchy does) and, for
# Codex and Claude Code, the account Omarchy has selected
# (omarchy-agent-account-home).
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
#   ask-agent.sh --agent        print "<agent> launch <Name> <folder>" or
#                               "<agent> clipboard <Name> <folder>", separated
#                               by tabs, for the default agent; print nothing
#                               and exit 1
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
readonly LISTED=(codex claude copilot agy)

# One fixed row per listed agent: its ask-first launch. Returns 1 for any
# other agent, and for Copilot when its settings would not ask. Sets `row`,
# and `why` when it returns 1 for a listed agent.
#   codex:   --sandbox read-only keeps every write and every device read
#            outside the sandbox for the person to approve; --ask-for-approval
#            on-request lets Codex ask (in an untrusted folder it otherwise
#            could not, issue #56).
#   claude:  --permission-mode manual, the mode that prompts.
#   copilot: no allow flag (it asks before commands and writes in its
#            default `manual` permission mode); --mode interactive, not
#            autopilot; the two variables that would approve for it are
#            cleared inside the terminal. Only when its settings leave
#            `defaultPermissionMode` unset or `manual` (copilot_asks_first):
#            no flag overrides that setting.
#   agy:     --settings sets `toolPermission` to `strict` for this session
#            only ("never saved", agy --help), which "prompts before every
#            tool action" and "overrides auto mode", Antigravity's default.
# History: on 7 December 2026 Copilot was first left off for the settings
# reason above, and Antigravity for want of a confirmed ask-first mode;
# Kenny's live tests that day put both on (docs/AGENT-SANDBOXES.md).
ask_first_row() {
  why=
  case $1 in
  codex) row=(codex --sandbox read-only --ask-for-approval on-request -- "$PROMPT") ;;
  claude) row=(claude --permission-mode manual -- "$PROMPT") ;;
  copilot)
    copilot_asks_first || return 1
    row=(env -u COPILOT_ALLOW_ALL -u COPILOT_ASSISTED_APPROVAL copilot --mode interactive --interactive "$PROMPT")
    ;;
  agy) row=(agy --settings '{"toolPermission":"strict"}' --prompt-interactive "$PROMPT") ;;
  *) return 1 ;;
  esac
}

# Copilot asks first only in its `manual` permission mode, which a
# `defaultPermissionMode` in its user settings can change and no flag can
# change back. Safe when the file is missing, or parses and leaves the
# setting unset or `manual`; anything else, an unreadable file included, is
# not. Sets `why` when not. An organisation policy that targets Assisted is
# not visible here (docs/AGENT-SANDBOXES.md).
copilot_asks_first() {
  local file=${COPILOT_HOME:-$HOME/.copilot}/settings.json mode
  [[ -e $file ]] || return 0
  if ! mode=$(jq -r 'if type == "object" then (.defaultPermissionMode // "") else error("not an object") end' "$file" 2>/dev/null); then
    why="Copilot's settings could not be read, so Ask agent did not start it."
    return 1
  fi
  [[ -z $mode || $mode == manual ]] && return 0
  [[ $mode =~ ^[A-Za-z-]{1,20}$ ]] || mode="a mode that does not ask first"
  why="Copilot is set to $mode in its settings, so Ask agent did not start it."
  return 1
}

# The name a person knows the agent by; otherwise its command.
display_name() {
  case $1 in
  codex) echo Codex ;;
  claude) echo "Claude Code" ;;
  copilot) echo Copilot ;;
  agy) echo Antigravity ;;
  *) echo "$1" ;;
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

# What a press does for one agent. Sets `launch` (empty for the clipboard)
# and `why`.
plan_for() {
  launch=()
  why=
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
  [[ -z $why ]] || printf 'why: %s\n' "$why"
}

valid_name() {
  [[ $1 =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]]
}

# The agent's own folder (Kenny's ruling, 7 December 2026): every agent Ask
# agent starts opens in it, and the clipboard notification names it. Its own
# so that the trust an agent remembers for it (Codex, Claude Code,
# Antigravity) covers nothing else in ~/Work, and the files and session logs
# of these sessions stay in one place. Not $HOME, whose trust agents will not
# remember. Under ~/Work, Omarchy's folder for agent work, when that exists.
# Named "-agent" so it is never a clone of this repository (which a
# build-from-source in ~/Work would make ~/Work/scarlett-tui). Created at a
# press with mkdir -p, mode 0700; nothing else is ever written in it.
if [[ -d $HOME/Work ]]; then
  readonly AGENT_DIR=$HOME/Work/scarlett-tui-agent
else
  readonly AGENT_DIR=$HOME/scarlett-tui-agent
fi
# The same path as a person reads it.
readonly AGENT_DIR_SHOWN="~${AGENT_DIR#"$HOME"}"

# Its parent ($HOME or ~/Work) always exists, so one mkdir makes it.
enter_agent_dir() {
  [[ -d $AGENT_DIR ]] || mkdir -m 0700 "$AGENT_DIR"
  cd "$AGENT_DIR"
}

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
  printf 'folder: %s\n' "$AGENT_DIR_SHOWN"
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
    printf '%s\tlaunch\t%s\t%s\n' "$agent" "$(display_name "$agent")" "$AGENT_DIR_SHOWN"
  else
    command -v wl-copy >/dev/null 2>&1 || exit 1
    printf '%s\tclipboard\t%s\t%s\n' "$agent" "$(display_name "$agent")" "$AGENT_DIR_SHOWN"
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
  enter_agent_dir
  exec "${launch[@]}"
fi

# Not started (not in the allow-list, or Copilot set not to ask): start
# nothing, hand the person the prompt.
enter_agent_dir
printf '%s' "$PROMPT" | wl-copy
headline="Prompt copied to the clipboard"
body="Start $(display_name "$agent") in $AGENT_DIR_SHOWN and paste it (Ctrl+Shift+V)."
[[ -z $why ]] || body="$why $body"
if command -v omarchy-notification-send >/dev/null 2>&1; then
  omarchy-notification-send "$headline" "$body"
elif command -v notify-send >/dev/null 2>&1; then
  notify-send "$headline" "$body"
else
  echo "$headline. $body" >&2
fi
