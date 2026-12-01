import QtQuick
import Quickshell
import Quickshell.Io

// The panel's one shared backend (issue #51). Omarchy loads a plugin's
// `service` entry point once for the whole shell, so one
// `scarlett-tui --daemon` serves the bar widget and panel on every monitor.
// Panel.qml is a view: it reads this object through
// bar.shell.serviceFor("io.github.kinggs.scarlett-tui") and calls its
// functions. A plugin reload destroys this object and so the daemon (it also
// exits on stdin end-of-file), and the new object starts the binary on PATH.
Item {
  id: root

  // Set by the shell (shell.qml ensureService), declared so the shell's
  // "shell" in inst / "manifest" in inst checks find them. `manifest` is this
  // plugin's manifest.json as the shell read it; only its version is used.
  property var shell: null
  property var manifest: null

  // Version handshake (docs/JSON.md "Version and protocol"). The panel follows
  // this repository's main branch while the binary comes from a release, so
  // they can drift. Below requiredProtocol, or with no protocol at all, the
  // panel shows how to update instead of controls. A src/daemon.rs test fails
  // if this is above what the binary on the same branch speaks.
  // Protocol 2 added control_error (issue #56); the panel shows it when
  // present and does without it, so it needs no more than 1.
  readonly property int requiredProtocol: 1

  // Where the daemon is: "starting" (launched, no line yet), "running" (it
  // has written a line), "restarting" (stopped, next start scheduled),
  // "missing" (scarlett-tui is not on PATH), "failed" (stopped maxFailures
  // times in a row; waits for restart()).
  property string status: "starting"
  readonly property bool daemonOnline: status === "running"
  readonly property bool binaryMissing: status === "missing"

  // Restart with backoff: 1, 2, 4, 8, 16 s, then stop. A daemon that stays up
  // stableMs counts as healthy again. A missing binary is not a failure:
  // PATH is looked at again every missingRecheckMs (a `command -v`, not a
  // start), so installing the binary is enough.
  readonly property int maxFailures: 6
  readonly property int maxDelayMs: 30000
  readonly property int stableMs: 30000
  readonly property int missingRecheckMs: 3000
  property int failures: 0
  property int restartDelayMs: 0

  property bool daemonOutdated: false
  property string daemonVersion: ""

  // Update available (Kenny's ruling, 1 December 2026, docs/DESIGN.md
  // "Rulings"): the installed program is older than this panel. A local
  // check only: the program's `version` from its `state` against this
  // plugin's own manifest.json version. Nothing leaves the machine and no
  // timer asks GitHub. Everything keeps working; the panel only offers
  // Update TUI. The "too old" protocol state takes precedence. The version
  // strings are shown as plain text and never go into a command.
  readonly property string panelVersion: (manifest && manifest.version !== undefined)
    ? String(manifest.version) : ""
  readonly property bool updateAvailable: status === "running" && !daemonOutdated
    && versionNewer(panelVersion, daemonVersion)

  // Is version `a` newer than version `b`? Three numbers, compared part by
  // part as numbers. A pre-release or build suffix (-rc.1, +build) is
  // ignored: a release candidate's binary says its release's version
  // (docs/RELEASING.md). Anything else, an empty string included, is never
  // newer and never older, so nothing is offered. Pure: no state, no I/O.
  // Cases, one per line (scripts/check-plugin.sh runs them when Qt's `qml`
  // tool is installed, and checks they are here):
  //   case: versionNewer("0.1.1", "0.1.0") === true
  //   case: versionNewer("0.10.0", "0.9.0") === true
  //   case: versionNewer("1.0.0", "0.99.99") === true
  //   case: versionNewer("0.1.0", "0.1.0") === false
  //   case: versionNewer("0.1.0", "0.1.1") === false
  //   case: versionNewer("0.9.0", "0.10.0") === false
  //   case: versionNewer("0.1.1", "0.1.1-rc.1") === false
  //   case: versionNewer("0.1.1-rc.1", "0.1.0") === true
  //   case: versionNewer("0.1.1", "0.1.0+abc") === true
  //   case: versionNewer("0.1.1", "") === false
  //   case: versionNewer("", "0.1.0") === false
  //   case: versionNewer("0.1.1", "dev") === false
  //   case: versionNewer("0.1.1", "0.1") === false
  //   case: versionNewer(undefined, null) === false
  function versionNewer(a, b) {
    function parts(v) {
      var m = String(v === undefined || v === null ? "" : v).trim()
        .match(/^(\d+)\.(\d+)\.(\d+)(?:[-+][0-9A-Za-z.+-]*)?$/)
      return m ? [Number(m[1]), Number(m[2]), Number(m[3])] : null
    }
    var x = parts(a), y = parts(b)
    if (!x || !y) return false
    for (var i = 0; i < 3; i++)
      if (x[i] !== y[i]) return x[i] > y[i]
    return false
  }
  property int daemonProtocol: 0
  property bool connected: false
  property bool mixerAvailable: false
  // A card found whose control device cannot be opened (docs/JSON.md "Found
  // but cannot be opened"): the reason and the daemon's one-sentence message.
  property string controlError: ""
  property string controlErrorMessage: ""
  property int stateGeneration: 0
  property string lastError: ""
  property var card: ({})
  property var firmware: null
  property string syncStatus: "Disconnected"
  property bool locked: false
  property var activeRate: null
  property var inputs: []
  property var phantom: []
  property var outputs: []
  property bool hasMatrix: false
  property string matrixSize: ""
  property int pwScarlettLinks: 0
  property var meterLabels: []
  property var meterDbfs: []
  // Peak hold per channel: 1.5 s, then falls (docs/DESIGN.md "Meter zones").
  property var meterPeak: []
  property var meterPeakAt: []
  // Clip latch from the daemon (meters frames while open, "clip" messages while closed).
  property bool clipAny: false
  property var clipFlags: []

  // Meters stream only while at least one panel is open, on any monitor.
  property int openPanels: 0

  // One-click install (issue #52): scripts/install-binary.sh in this plugin's
  // folder downloads this repository's own release for this machine, checks
  // it and puts it in ~/.local/bin. It runs only when the panel's Install TUI
  // or Update TUI is clicked, never at load, and once at a time for every
  // monitor. Its lines are shown as plain text; nothing from them goes into
  // a command. installState: "" (not run), "running", "done", "failed".
  // Offered while the program is missing, too old, or older than the panel.
  readonly property string installScript: decodeURIComponent(
    String(Qt.resolvedUrl("scripts/install-binary.sh")).replace(/^file:\/\//, ""))
  readonly property bool installOffered: status === "missing"
    || (status === "running" && (daemonOutdated || updateAvailable))
  property string installState: ""
  property string installMessage: ""
  property string installError: ""
  property string installNote: ""
  property bool installLaunched: false
  // An update replaces the binary under a running daemon: start the new one.
  property bool restartAfterStop: false

  // One launch of the process is handled once, although a normal exit
  // reports both runningChanged and exited, and a start that fails (command
  // not on PATH) reports runningChanged with no exited (seen with
  // Quickshell 0.3, 1 December 2026).
  property bool launched: false
  property bool spoke: false

  function send(line) {
    if (daemon.running) daemon.write(line + "\n")
  }

  function setControl(numid, value) {
    if (daemonOutdated || status !== "running") return
    send("set " + numid + " " + Math.round(Number(value)) + " " + stateGeneration)
  }

  // `r` and the panel's button: re-read the device, or start again at once
  // when the daemon is stopped or the binary was missing.
  function refresh() {
    if (status === "running") send("refresh")
    else if (status === "missing") recheckNow()
    else if (status === "failed" || status === "restarting") restart()
  }

  function restart() {
    restartTimer.stop()
    recheckTimer.stop()
    failures = 0
    start()
  }

  function install() {
    if (installer.running || installLaunched || !installOffered) return
    installState = "running"
    installMessage = "Starting the install…"
    installError = ""
    installNote = ""
    installLaunched = true
    installer.running = true
  }

  // One line of the script's output, kept short; shown as plain text only.
  // stdout is progress ("Downloading…", "Checking…", "Installed…") and
  // notes; stderr is the one-sentence reason it stopped.
  function installLine(line, isError) {
    var s = String(line || "").replace(/^install-binary: /, "").trim()
    if (s === "") return
    if (s.length > 240) s = s.slice(0, 240) + "…"
    if (isError) installError = s
    else if (s.indexOf("Note: ") === 0) installNote = s.slice(6)
    else installMessage = s
  }

  // Called on exit and on a start that fails (no bash), possibly both.
  function installFinished(code) {
    if (!installLaunched) return
    installLaunched = false
    if (code === 0) {
      installState = "done"
      if (status === "missing") recheckNow()
      else if (daemon.running) {
        restartAfterStop = true
        daemon.running = false
      }
    } else {
      installState = "failed"
      if (installError === "") installError = "the install stopped (exit " + code + ")."
    }
  }

  function clearClips() {
    send("clip clear")
    clipAny = false
    clipFlags = []
  }

  function panelOpened() {
    openPanels++
    // Opening the panel looks for a newly installed binary at once. A daemon
    // stopped for good waits for the panel's "Start again" (or `r`).
    if (status === "missing") recheckNow()
    send("refresh")
    if (openPanels === 1) send("meters on")
  }

  function panelClosed() {
    openPanels = Math.max(0, openPanels - 1)
    if (openPanels === 0) {
      send("meters off")
      meterDbfs = []
    }
  }

  // Look on PATH now; probeFinished starts the daemon if it is there.
  function recheckNow() {
    recheckTimer.stop()
    if (!binaryProbe.running) binaryProbe.running = true
  }

  function start() {
    if (daemon.running || launched) return
    status = "starting"
    spoke = false
    launched = true
    daemon.running = true
  }

  function updatePeaks(dbfs) {
    var now = Date.now()
    var peaks = meterPeak.slice(0, dbfs.length)
    var at = meterPeakAt.slice(0, dbfs.length)
    for (var i = 0; i < dbfs.length; i++) {
      var db = Number(dbfs[i])
      if (peaks[i] === undefined || db >= peaks[i] || now - at[i] > 1500) {
        peaks[i] = db
        at[i] = now
      }
    }
    meterPeak = peaks
    meterPeakAt = at
  }

  function handleMessage(line) {
    var msg
    try { msg = JSON.parse(line) } catch (e) { return }
    spoke = true
    status = "running"
    if (msg.type === "error") {
      lastError = String(msg.message || "Control update failed")
      errorTimer.restart()
    } else if (msg.type === "meters" || msg.type === "clip") {
      if (msg.type === "meters") {
        meterDbfs = msg.dbfs || []
        updatePeaks(meterDbfs)
      }
      if (msg.clip !== undefined) {
        clipFlags = msg.clip || []
        clipAny = !!msg.clip_any
      }
    } else if (msg.type === "state") {
      var wasConnected = connected
      daemonProtocol = Number(msg.protocol || 0)
      daemonVersion = String(msg.version || "")
      daemonOutdated = daemonProtocol < requiredProtocol
      connected = !!msg.connected
      controlError = connected ? "" : String(msg.control_error || "")
      controlErrorMessage = controlError !== "" ? String(msg.control_error_message || "") : ""
      mixerAvailable = msg.mixer_available !== false && connected && !daemonOutdated
      stateGeneration = Number(msg.generation || 0)
      card = msg.card || {}
      firmware = msg.firmware !== undefined ? msg.firmware : null
      syncStatus = String(msg.sync_status || "Disconnected")
      locked = !!msg.locked
      activeRate = msg.active_rate !== undefined ? msg.active_rate : null
      // An outdated daemon's controls stay out of reach, keys included.
      inputs = daemonOutdated ? [] : (msg.inputs || [])
      phantom = daemonOutdated ? [] : (msg.phantom || [])
      outputs = daemonOutdated ? [] : (msg.outputs || [])
      hasMatrix = !!msg.has_matrix
      matrixSize = String(msg.matrix_size || "")
      pwScarlettLinks = Number(msg.pw_scarlett_links || 0)
      meterLabels = msg.meter_labels || []
      if (!connected || !mixerAvailable) {
        meterDbfs = []
        clipAny = false
        clipFlags = []
      }
      if (!wasConnected && connected && openPanels > 0) send("meters on")
    }
  }

  // A stopped daemon's version is not the next one's: the update state
  // clears with it, and comes back only if the new daemon is still older.
  function clearDeviceState() {
    daemonOutdated = false
    daemonVersion = ""
    daemonProtocol = 0
    connected = false
    controlError = ""
    controlErrorMessage = ""
    mixerAvailable = false
    stateGeneration = 0
    meterDbfs = []
    clipAny = false
    clipFlags = []
  }

  // Called on exit and on a failed start, possibly both; acts once per launch.
  function daemonStopped() {
    if (!launched) return
    launched = false
    stableTimer.stop()
    clearDeviceState()
    // After an update: start the new binary soon, outside this call (it can
    // come twice for one exit), and not as a failure.
    if (restartAfterStop) {
      restartAfterStop = false
      failures = 0
      status = "restarting"
      restartTimer.interval = 250
      restartTimer.restart()
      return
    }
    // A process that stops before its first line: is the binary on PATH?
    if (!spoke) {
      status = "restarting"
      if (!binaryProbe.running) binaryProbe.running = true
      return
    }
    scheduleRestart()
  }

  function scheduleRestart() {
    failures++
    if (failures >= maxFailures) {
      status = "failed"
      return
    }
    status = "restarting"
    restartDelayMs = Math.min(maxDelayMs, 1000 * Math.pow(2, failures - 1))
    restartTimer.interval = restartDelayMs
    restartTimer.restart()
  }

  function probeFinished(found) {
    if (!found) {
      status = "missing"
      recheckTimer.restart()
    } else if (status === "missing") {
      // Installed since the last look: start it now.
      failures = 0
      start()
    } else {
      scheduleRestart()
    }
  }

  Process {
    id: daemon
    command: ["scarlett-tui", "--daemon"]
    running: false
    stdinEnabled: true
    stdout: SplitParser {
      onRead: function(data) { root.handleMessage(data) }
    }
    onRunningChanged: {
      if (running) {
        stableTimer.restart()
        root.send("refresh")
        if (root.openPanels > 0) root.send("meters on")
      } else {
        root.daemonStopped()
      }
    }
    onExited: root.daemonStopped()
  }

  Process {
    id: binaryProbe
    command: ["sh", "-c", "command -v scarlett-tui"]
    stdout: StdioCollector {
      waitForEnd: true
      onStreamFinished: root.probeFinished(String(text || "").trim() !== "")
    }
  }

  // A fixed command: the script's own path and no arguments, so it installs
  // the release whose version is this plugin's manifest.json version.
  Process {
    id: installer
    command: ["bash", root.installScript]
    running: false
    stdout: SplitParser {
      onRead: function(data) { root.installLine(data, false) }
    }
    stderr: SplitParser {
      onRead: function(data) { root.installLine(data, true) }
    }
    onRunningChanged: if (!running) exitFallback.restart()
    onExited: function(exitCode) {
      exitFallback.stop()
      root.installFinished(exitCode)
    }
  }

  // A start that fails (no bash) reports runningChanged with no exited.
  Timer {
    id: exitFallback
    interval: 1000
    onTriggered: root.installFinished(127)
  }

  Timer {
    id: restartTimer
    onTriggered: root.start()
  }

  Timer {
    id: recheckTimer
    interval: root.missingRecheckMs
    onTriggered: if (!binaryProbe.running) binaryProbe.running = true
  }

  Timer {
    id: stableTimer
    interval: root.stableMs
    onTriggered: root.failures = 0
  }

  Timer {
    id: errorTimer
    interval: 4000
    onTriggered: root.lastError = ""
  }

  Component.onCompleted: start()
}
