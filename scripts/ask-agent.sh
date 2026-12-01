#!/usr/bin/env bash
# Start the person's default coding agent in a terminal, with one fixed prompt
# telling it to run `scarlett-tui --agent-brief`. Used only by the Omarchy bar
# panel's "Ask agent" button; it needs Omarchy for the default agent, the
# terminal launcher and the notification.
#
# The agent starts with no permission flag of any kind, so it asks before it
# acts under the person's own settings (issue #40, Kenny's ruling). That is
# why this does not use Omarchy's own agent launchers: they always add an
# unattended "do not stop to ask" flag. scripts/check-plugin.sh fails if a
# permission flag or a call to those launchers appears here. Kenny refined
# the ruling on issue #56: a flag that only lets the agent ask is allowed;
# none is passed yet (docs/AGENT-SANDBOXES.md says why for Codex).
#
# Usage:
#   ask-agent.sh            start the default agent
#   ask-agent.sh --agent    print the default agent if it can be started; else
#                           print nothing and exit 1 (the panel hides the button)
#   ask-agent.sh --print [AGENT]
#                           print what would run, start nothing; AGENT
#                           overrides the default (for tests)
set -euo pipefail

# Fixed text. Nothing read from the device goes in: a device name is
# user-settable. The backticks are literal Markdown, not a command.
# shellcheck disable=SC2016
readonly PROMPT='Run `scarlett-tui --agent-brief` and follow it. Start by asking me what I want to fix or set up on my Focusrite interface.'

# Omarchy's agent windows share this app-id for window rules and themes.
readonly APP_ID=org.omarchy.agent

mode=launch
agent=
case ${1:-} in
"") ;;
--agent) mode=agent ;;
--print)
  mode=print
  agent=${2:-}
  ;;
*)
  echo "Usage: ask-agent.sh [--agent | --print [AGENT]]" >&2
  exit 2
  ;;
esac

if [[ -z $agent ]] && command -v omarchy-default-agent >/dev/null 2>&1; then
  agent=$(omarchy-default-agent 2>/dev/null || true)
fi

# The name becomes a command, so accept only a plain command name.
if [[ ! $agent =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]]; then
  [[ $mode == launch ]] && echo "No default agent. Choose one with: omarchy default agent <name>" >&2
  exit 1
fi

if [[ $mode == agent ]]; then
  command -v "$agent" >/dev/null 2>&1 || exit 1
  echo "$agent"
  exit 0
fi

# Prompt arguments, taken from Omarchy's own launcher and nothing else from
# it. Any other agent starts plain, with the prompt on the clipboard.
clipboard=false
case "$agent" in
claude | codex) command=("$agent" -- "$PROMPT") ;;
agy) command=(agy --prompt-interactive "$PROMPT") ;;
*)
  command=("$agent")
  clipboard=true
  ;;
esac

# The account Omarchy has selected for Claude or Codex, as its launcher does.
# This picks a config folder only; it changes no permission.
home_env=
case "$agent" in
claude) home_env=CLAUDE_CONFIG_DIR ;;
codex) home_env=CODEX_HOME ;;
esac
if [[ -n $home_env && -z ${!home_env:-} ]] && command -v omarchy-agent-account-home >/dev/null 2>&1; then
  home=$(omarchy-agent-account-home "$agent" 2>/dev/null || true)
  [[ -n $home ]] && command=(env "$home_env=$home" "${command[@]}")
fi

# Agents will not remember trust for $HOME, so start in ~/Work when it exists,
# as Omarchy's launcher does.
workdir=${PWD:-$HOME}
[[ $workdir == "$HOME" && -d $HOME/Work ]] && workdir=$HOME/Work

launch=(omarchy-launch-tui "--app-id=$APP_ID" "${command[@]}")

if [[ $mode == print ]]; then
  printf 'cwd: %s\n' "${workdir/#"$HOME"/\~}"
  printf 'run:'
  printf ' %q' "${launch[@]}"
  printf '\n'
  if [[ $clipboard == true ]]; then
    printf 'clipboard: %s\n' "$PROMPT"
    printf 'notify: Paste the prompt into %s\n' "$agent"
  fi
  exit 0
fi

if ! command -v "$agent" >/dev/null 2>&1; then
  omarchy-notification-send "$agent is not installed" "Choose an installed agent with: omarchy default agent <name>" || true
  exit 1
fi

if [[ $clipboard == true ]]; then
  printf '%s' "$PROMPT" | wl-copy
  omarchy-notification-send -g 󰅇 "Paste the prompt into $agent" \
    "scarlett-tui put it on the clipboard. Paste it as your first message." || true
fi

cd "$workdir"
exec "${launch[@]}"
