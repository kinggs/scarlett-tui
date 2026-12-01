#!/usr/bin/env bash
# Load this checkout's panel and binary into the running Omarchy shell.
# Used by `make reload` and `make install-plugin`; run from the repository root.
#
# Two ways to reload, chosen by what changed (issue #51):
# - Only the binary: `omarchy-shell shell rescanPlugins`. It destroys and
#   recreates the plugin's service, so the daemon restarts on the newly
#   installed binary.
# - The QML, the manifest, or where the plugin link points: restart the shell.
#   The shell's reload calls Qt.clearComponentCache only when it exists, and
#   in the Quickshell seen (0.3.2, distributed by Omarchy) it does not, so a
#   rescan recreates the plugin from the components already compiled: an
#   edited Panel.qml or Service.qml, or a link repointed at another checkout,
#   is not seen until the shell restarts. ⚠ Observed on one machine,
#   1 December 2026.
#
# The stamp records what the running shell last loaded from here: the link
# target and a hash of the plugin's QML and manifest.
set -euo pipefail

plugin_dir="$1"
stamp="${XDG_RUNTIME_DIR:-/tmp}/scarlett-tui-panel.stamp"

if ! command -v omarchy-shell >/dev/null 2>&1 || ! omarchy-shell shell ping >/dev/null 2>&1; then
  echo "binary installed (no running Omarchy shell to reload)"
  exit 0
fi

target="$(readlink -f "$plugin_dir" 2>/dev/null || true)"
if [ -z "$target" ] || [ ! -f "$target/manifest.json" ]; then
  omarchy-shell shell rescanPlugins
  echo "binary installed, shell plugins reloaded (no linked plugin)"
  exit 0
fi

now="$target $(cd "$target" && cat ./*.qml manifest.json | sha256sum | cut -d' ' -f1)"
if [ -f "$stamp" ] && [ "$(cat "$stamp")" = "$now" ]; then
  omarchy-shell shell rescanPlugins
  echo "binary installed, shell plugins reloaded (daemon restarted; panel QML unchanged)"
else
  omarchy-restart-shell
  echo "binary installed, shell restarted (the panel's QML or plugin link changed)"
fi
printf '%s\n' "$now" > "$stamp"
