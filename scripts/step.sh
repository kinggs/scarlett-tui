#!/usr/bin/env bash
# Each step of `make verify` and `make verify-and-fix`, timed (issue #63), so
# a step that turns slow is seen the day it does. Quiet on success: a step's
# output goes to target/steps/<step>.log and is printed only when it fails.
#
#   step.sh reset                  a gate's first line: forget the last run
#   step.sh run <step> <cmd...>    run one step: "ok  <step>  1.2 s", or its
#                                  log and "FAILED <step>", exit 1
#   step.sh skip <step> <why>      a step that did not run; never a pass
#   step.sh table                  every step, slowest first, and the wall time
#   step.sh banner <words>         the closing line: what passed, the commit,
#                                  and anything skipped
#
# One line per step in target/steps/times, so steps run side by side
# (`make -j`) each add their own.
set -euo pipefail

dir=target/steps
# Milliseconds from a clock that never goes backwards: the kernel's uptime
# (hundredths of a second). The wall clock did: a CI runner set its time
# during a run and steps were reported as "0.-5 s". A machine without
# /proc/uptime falls back to the wall clock, and a negative time reads 0.
now() {
  local up
  if read -r up _ 2>/dev/null </proc/uptime && [[ $up =~ ^[0-9]+\.[0-9][0-9]$ ]]; then
    echo "$((10#${up/./} * 10))"
  else
    date +%s%3N
  fi
}
secs() {
  local ms=$(($1 < 0 ? 0 : $1))
  printf '%d.%d s' $((ms / 1000)) $((ms % 1000 / 100))
}

case ${1:-} in
reset)
  rm -rf -- "$dir"
  mkdir -p "$dir"
  now >"$dir/run.start"
  ;;
run)
  step=$2
  shift 2
  mkdir -p "$dir"
  start=$(now)
  if "$@" >"$dir/$step.log" 2>&1; then
    ms=$(($(now) - start))
    echo "$ms $step" >>"$dir/times"
    printf '  ok      %-16s %8s\n' "$step" "$(secs "$ms")"
    # A check a step could not run says "<check>: skipped, <why>": shown,
    # because a skip is not a pass.
    grep -h ': skipped, ' "$dir/$step.log" | sed 's/^/          /' || true
  else
    ms=$(($(now) - start))
    echo "$ms $step FAILED" >>"$dir/times"
    cat "$dir/$step.log"
    printf '  FAILED  %-16s %8s  (log: %s)\n' "$step" "$(secs "$ms")" "$dir/$step.log"
    exit 1
  fi
  ;;
skip)
  mkdir -p "$dir"
  echo "skip $2 $3" >>"$dir/times"
  ;;
table)
  [ -f "$dir/run.start" ] || {
    echo "step.sh table: no run started (step.sh reset)" >&2
    exit 2
  }
  wall=$(($(now) - $(cat "$dir/run.start")))
  sum=0
  echo "Steps, slowest first:"
  if [ -f "$dir/times" ]; then
    # grep finds nothing when every step ran, or none did: not an error.
    { grep -v '^skip ' "$dir/times" || true; } | sort -rn | while read -r ms step failed; do
      printf '  %-16s %8s%s\n' "$step" "$(secs "$ms")" "${failed:+  $failed}"
    done
    { grep '^skip ' "$dir/times" || true; } | while read -r _ step why; do
      printf '  %-16s %8s  (%s)\n' "$step" skipped "$why"
    done
    sum=$({ grep -v '^skip ' "$dir/times" || true; } | awk '{ s += $1 } END { print s + 0 }')
  fi
  echo "Wall time $(secs "$wall"); the steps add up to $(secs "$sum")."
  ;;
banner)
  wall=$(($(now) - $(cat "$dir/run.start")))
  at="commit $(git rev-parse --short HEAD 2>/dev/null || echo unknown)"
  git diff --quiet HEAD 2>/dev/null || at="$at, with changes not committed"
  skipped=$(grep '^skip ' "$dir/times" 2>/dev/null | cut -d' ' -f2 | paste -sd, - | sed 's/,/, /g' || true)
  if [ -n "$skipped" ]; then
    echo "$2 Skipped: $skipped. $(secs "$wall"), $at."
  else
    echo "$2 $(secs "$wall"), $at."
  fi
  ;;
*)
  echo "usage: step.sh reset | run <step> <cmd...> | skip <step> <why> | table | banner <words>" >&2
  exit 2
  ;;
esac
