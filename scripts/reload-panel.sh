#!/usr/bin/env bash
# Load this checkout's panel and binary into the running Omarchy shell.
# Used by `make reload` and `make install-plugin`; run from the repository root.
#
# Two ways to reload, chosen by what changed (issue #51):
# - Only the binary: `omarchy-shell shell reloadPlugins`. It unloads the
#   panels, the plugin services and the widgets, then rescans, so the
#   service is created again and the daemon restarts on the newly installed
#   binary. A shell without `reloadPlugins` answers "Function not found.";
#   the script then falls back to `rescanPlugins` and says so.
# - The QML, the manifest, or where the plugin link points: restart the shell.
#   The shell's reload calls Qt.clearComponentCache only when it exists, and
#   in the Quickshell seen (0.3.2, distributed by Omarchy) it does not, so a
#   rescan recreates the plugin from the components already compiled: an
#   edited Panel.qml or Service.qml, or a link repointed at another checkout,
#   is not seen until the shell restarts. ⚠ Observed on one machine,
#   1 December 2026.
#
# Correction (7 December 2026, issue #86): the first bullet said
# `omarchy-shell shell rescanPlugins` "destroys and recreates the plugin's
# service, so the daemon restarts on the newly installed binary". That was
# seen on 1 December. On Omarchy 4.6.0 `rescanPlugins` only re-reads the
# plugin list and leaves running plugins alone: the daemon kept its pid.
# `reloadPlugins` restarted it. ⚠ Seen on one machine; whether Omarchy
# before 4.6 has `reloadPlugins` is not known, hence the fallback.
#
# The stamp records what the running shell last loaded from here: the link
# target and a hash of the plugin's QML and manifest.
set -euo pipefail

plugin_dir="$1"
stamp="${XDG_RUNTIME_DIR:-/tmp}/scarlett-tui-panel.stamp"

# Restart the plugins' services; sets $reloaded to what was done.
# `omarchy-shell` exits 1 with "Function not found." on stderr for a
# function the shell lacks (seen on Omarchy 4.6.0 with a made-up name); the
# `qs ipc` underneath prints it on stdout with exit 0, so both streams and
# both outcomes are read. Any other failure stops the script.
reloaded=""
reload_plugins() {
  local out status=0
  out="$(omarchy-shell shell reloadPlugins 2>&1)" || status=$?
  if [[ $out == *"Function not found."* ]]; then
    omarchy-shell shell rescanPlugins
    reloaded="shell plugins rescanned (this shell has no reloadPlugins, so the daemon may still run the old binary: press r in the panel)"
  elif [ "$status" -ne 0 ]; then
    echo "omarchy-shell shell reloadPlugins failed: $out" >&2
    exit 1
  else
    reloaded="shell plugins reloaded (daemon restarted)"
  fi
}

if ! command -v omarchy-shell >/dev/null 2>&1 || ! omarchy-shell shell ping >/dev/null 2>&1; then
  echo "binary installed (no running Omarchy shell to reload)"
  exit 0
fi

target="$(readlink -f "$plugin_dir" 2>/dev/null || true)"
if [ -z "$target" ] || [ ! -f "$target/manifest.json" ]; then
  reload_plugins
  echo "binary installed, $reloaded (no linked plugin)"
  exit 0
fi

now="$target $(cd "$target" && cat ./*.qml manifest.json | sha256sum | cut -d' ' -f1)"
if [ -f "$stamp" ] && [ "$(cat "$stamp")" = "$now" ]; then
  reload_plugins
  echo "binary installed, $reloaded; panel QML unchanged"
else
  omarchy-restart-shell
  echo "binary installed, shell restarted (the panel's QML or plugin link changed)"
fi
printf '%s\n' "$now" > "$stamp"
