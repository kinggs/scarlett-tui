# scarlett-tui — build, test, lint, and install targets. `make help` lists them.
#
# Two speeds of gate (issue #63):
#   make verify-and-fix   after every edit: formats the Rust, then runs only
#                         the checks the change touches. Seconds; no device,
#                         no network.
#   make verify           once, before a pull request or saying "done":
#                         every check and the release build, side by side,
#                         nothing fixed. `make check` is the same gate.
# `make test`, `make lint` and `make build` still run their parts alone.

PREFIX      ?= $(HOME)/.local
BINDIR      := $(PREFIX)/bin
APPDIR      := $(PREFIX)/share/applications
PLUGIN_ID   := io.github.kinggs.scarlett-tui
PLUGIN_DIR  := $(or $(XDG_CONFIG_HOME),$(HOME)/.config)/omarchy/plugins/$(PLUGIN_ID)

.DEFAULT_GOAL := help

.PHONY: help all build test cargo-test lint check verify verify-and-fix fmt fmt-check clippy check-toolchain check-versions check-plugin check-release check-install screenshots install install-plugin reload watch uninstall clean

help: ## List the targets
	@echo "scarlett-tui: after every edit, make verify-and-fix; before a pull request, make verify."
	@echo
	@awk -F':.*## ' '/^[a-z][a-z-]*:.*## / { printf "  make %-16s %s\n", $$1, $$2 }' $(firstword $(MAKEFILE_LIST))

all: build

check-toolchain: ## Rust pins agree: rust-toolchain.toml, mise.toml, MSRV not newer
	@pin_rt=$$(awk -F'"' '/^channel[[:space:]]*=/{print $$2; exit}' rust-toolchain.toml); \
	pin_mise=$$(awk -F'"' '/^rust[[:space:]]*=/{print $$2; exit}' mise.toml); \
	pin_cargo=$$(awk -F'"' '/^rust-version[[:space:]]*=/{print $$2; exit}' Cargo.toml); \
	if ! printf '%s' "$$pin_rt" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$$'; then \
	  echo "Invalid rust-toolchain.toml pin (expected X.Y.Z): '$$pin_rt'" >&2; \
	  exit 1; \
	fi; \
	if [ "$$pin_rt" != "$$pin_mise" ]; then \
	  echo "Toolchain mismatch: rust-toolchain.toml ($$pin_rt), mise.toml ($$pin_mise)" >&2; \
	  exit 1; \
	fi; \
	if ! printf '%s' "$$pin_cargo" | grep -Eq '^[0-9]+\.[0-9]+(\.[0-9]+)?$$'; then \
	  echo "Invalid Cargo.toml rust-version (expected X.Y or X.Y.Z): '$$pin_cargo'" >&2; \
	  exit 1; \
	fi; \
	if [ "$$(printf '%s\n%s\n' "$$pin_cargo" "$$pin_rt" | sort -V | tail -n1)" != "$$pin_rt" ]; then \
	  echo "Cargo.toml rust-version ($$pin_cargo) is newer than the development pin ($$pin_rt)" >&2; \
	  exit 1; \
	fi; \
	echo "toolchain pin ok ($$pin_rt; MSRV $$pin_cargo)"

# Cargo.toml and manifest.json name the same version: the panel installs
# from this repository and the binary from a release, so they must agree.
check-versions: ## Cargo.toml and manifest.json name the same version
	@v_cargo=$$(awk -F'"' '/^version[[:space:]]*=/{print $$2; exit}' Cargo.toml); \
	v_manifest=$$(awk -F'"' '/^  "version"[[:space:]]*:/{print $$4; exit}' manifest.json); \
	if [ -z "$$v_cargo" ] || [ "$$v_cargo" != "$$v_manifest" ]; then \
	  echo "Version mismatch: Cargo.toml ($$v_cargo), manifest.json ($$v_manifest)" >&2; \
	  exit 1; \
	fi; \
	echo "versions ok ($$v_cargo)"

build: check-toolchain ## Release binary, target/release/scarlett-tui
	cargo build --release --locked

test: check-toolchain check-versions check-plugin check-install cargo-test check-release ## Pins, versions, plugin check, cargo test, installer and release refusals, one after another

cargo-test: ## cargo test --locked: every model from tests/fixtures/, the JSON, the screenshots
	cargo test --locked

# `fmt` rewrites and names each file it changed; `fmt-check` changes nothing.
fmt: ## Format the Rust (cargo fmt) and name each file it changed
	@out=$$(cargo fmt --all -- -l) || exit 1; \
	[ -z "$$out" ] || printf '%s\n' "$$out" | sed 's|^$(CURDIR)/||; s|^|fixed: formatted |; s|$$|: commit it|'

fmt-check: ## Fail on any Rust that rustfmt would change
	@cargo fmt --all -- --check || { \
	  echo "fmt-check: the Rust above is not as rustfmt lays it out: run make verify-and-fix, which formats it, then commit" >&2; \
	  exit 1; }

# Clippy has its own target folder, so it never waits on the lock of the test
# and release builds and runs beside them in `make verify`.
clippy: ## cargo clippy --all-targets -D warnings
	CARGO_TARGET_DIR=$(CURDIR)/target/clippy cargo clippy --all-targets --locked -- -D warnings

lint: check-toolchain check-versions fmt-check clippy check-plugin ## Pins, versions, fmt-check, Clippy, plugin check, one after another

check-plugin: ## Panel and manifest safety, ask-agent.sh, shellcheck, omarchy plugin validate
	@bash scripts/check-plugin.sh

# Every refusal of the release workflow, planted one at a time in a scratch
# copy and shown to be refused (scripts/release-test.sh, docs/RELEASING.md).
# After cargo-test: its glibc check reads target/debug/scarlett-tui.
check-release: ## Every refusal of the release workflow, planted and refused; no network
	@bash scripts/release-test.sh

# The panel's one-click installer: every refusal (bad hash, unknown machine,
# cut-off download, missing tools, a newer binary in the way), planted one at
# a time with stand-in curl and uname. No network (scripts/install-binary-test.sh).
check-install: ## Every refusal of the panel's installer, planted and refused; no network
	@bash scripts/install-binary-test.sh

# ---------------------------------------------------------------------------
# The two gates (issue #63). Each step runs through scripts/step.sh: timed,
# quiet on success, its output in target/steps/<step>.log and printed only
# when it fails. Steps run side by side (-j, one core each), each step's
# output kept whole (--output-sync). Wait for either gate to finish.
JOBS ?= $(shell nproc 2>/dev/null || echo 4)
BASE ?= origin/main
STEP := bash scripts/step.sh
PAR  := --no-print-directory -j$(JOBS) --output-sync=target

# The full gate: every step of `make test` and `make lint`, and the release
# build. CI runs this same target.
FULL_STEPS := fmt-check clippy check-plugin check-install cargo-test check-release build

# The fast path: what each area of scripts/changed.sh runs. "all" is a change
# to the Makefile, Cargo's files, the pins, CI, these scripts, a deleted file
# or a path changed.sh does not name. A Rust change also runs check-release:
# it reads the debug binary's glibc floor.
FAST_rust    := clippy cargo-test check-release
FAST_plugin  := check-plugin
FAST_install := check-install
FAST_release := check-release
FAST_all     := clippy cargo-test check-plugin check-install check-release

GATE_STEPS := check-toolchain check-versions fmt $(FULL_STEPS)
.PHONY: $(addprefix step-,$(GATE_STEPS))
$(addprefix step-,$(GATE_STEPS)): step-%:
	@$(STEP) run $* $(MAKE) --no-print-directory $*

# check-release reads target/debug/scarlett-tui, which cargo-test builds: when
# both run in one gate, wait for it.
step-check-release: | $(filter step-cargo-test,$(MAKECMDGOALS))

verify: ## The full gate, once before a pull request: every check and the release build, nothing fixed
	@$(STEP) reset
	@echo "make verify: $(words $(FULL_STEPS)) steps side by side after the pins; wait for the banner."
	@$(MAKE) --no-print-directory step-check-toolchain step-check-versions
	@$(MAKE) $(PAR) $(addprefix step-,$(FULL_STEPS)) || { \
	  $(STEP) table; echo "make verify: FAILED: the step above. Its log is in target/steps/." >&2; exit 1; }
	@$(STEP) table
	@$(STEP) banner "make verify: all $(words $(FULL_STEPS)) checks and the pins passed ($(FULL_STEPS))."
	@echo "  Not run by any gate: the live panel (make reload), the hardware capture on a device (AGENTS.md), cargo deny and the MSRV build (CI only)."

# The same gate under its old name, so habits, documents and the agent brief
# that say `make check` keep working.
check: verify ## The same as make verify

verify-and-fix: ## After every edit: format the Rust, then only the checks the change touches (BASE=origin/main)
	@$(STEP) reset
	@$(MAKE) --no-print-directory step-check-toolchain step-check-versions step-fmt
	@cat target/steps/fmt.log
	@areas=$$(bash scripts/changed.sh $(BASE)); \
	echo "make verify-and-fix: the change against $(BASE) touches: $$areas"; \
	steps=""; for a in $$areas; do case $$a in \
	  rust) steps="$$steps $(FAST_rust)";; plugin) steps="$$steps $(FAST_plugin)";; \
	  install) steps="$$steps $(FAST_install)";; release) steps="$$steps $(FAST_release)";; \
	  all) steps="$(FAST_all)";; none) ;; \
	  *) echo "make verify-and-fix: changed.sh named an unknown area '$$a'" >&2; exit 1;; esac; done; \
	run=""; for s in $(FAST_all); do case " $$steps " in \
	  *" $$s "*) run="$$run step-$$s";; *) $(STEP) skip $$s "not touched";; esac; done; \
	if [ -n "$$run" ]; then \
	  $(MAKE) $(PAR) $$run || { $(STEP) table; \
	    echo "make verify-and-fix: FAILED: the step above. Fix it, then run make verify-and-fix again." >&2; exit 1; }; \
	fi; \
	$(STEP) table; \
	$(STEP) banner "make verify-and-fix: the fast path passed ($$areas)."; \
	echo "  Not run here: fmt-check (fmt has just made it pass), the release build, the live panel (make reload), the hardware capture and whatever the change does not touch. Before a pull request: make verify."

# Regenerate the README screenshots from the demo fixture (no hardware, no
# device writes). `make test` fails when design/tui-*.svg are out of date.
# The PNGs need rsvg-convert and the JetBrainsMono Nerd Font.
screenshots: check-toolchain ## Re-render design/tui-*.svg and the PNGs from the demo fixture
	UPDATE_SCREENSHOTS=1 cargo test --locked demo_screenshots_are_current
	@bash scripts/render-screenshots.sh

# The desktop entry is written here and nowhere else. Two targets used to
# write it with different contents (`install`: a plain terminal;
# `install-plugin`: the Omarchy floating launcher), so running `install`
# after `install-plugin` silently replaced the Omarchy entry. Now one recipe
# picks the line from what the machine has, and both targets agree.
#
# On Omarchy the window keeps the app id TUI.float, because that is what
# floats it at 875x600: Omarchy's float rule (default/hypr/apps/system.lua)
# matches the whole class against a fixed list, so no id of our own is on it.
# What let other programs take this launcher was the focus half:
# `omarchy-launch-or-focus-tui --app-id=TUI.float` focuses any window whose
# class is TUI.float. So the window gets a title of its own (LAUNCH_ID), and
# the launcher focuses by that title. The launch command is what
# omarchy-launch-tui runs, plus --title (issue #60).
#
# The TUI also sets that title itself when it starts (WINDOW_TITLE in
# src/ui/mod.rs), so a TUI opened another way, such as Omarchy's
# `omarchy-tui-install` entry, is focused too rather than opened twice.
# omarchy-launch-or-focus matches its pattern as a case-insensitive regex
# anywhere in a class or title; the leading ^ (LAUNCH_PATTERN) keeps a shell
# whose title shows the plugin's folder from matching.
LAUNCH_ID := $(PLUGIN_ID)
LAUNCH_PATTERN := ^$(LAUNCH_ID)
install: build ## Binary to ~/.local/bin and the desktop entry (PREFIX=~/.local)
	install -Dm755 target/release/scarlett-tui "$(BINDIR)/scarlett-tui"
	@mkdir -p "$(APPDIR)"
	@if command -v omarchy-launch-or-focus >/dev/null 2>&1 && command -v xdg-terminal-exec >/dev/null 2>&1 && command -v uwsm-app >/dev/null 2>&1; then \
	  exec_line='Exec=omarchy-launch-or-focus $(LAUNCH_PATTERN) "uwsm-app -- xdg-terminal-exec --app-id=TUI.float --title=$(LAUNCH_ID) -e $(BINDIR)/scarlett-tui"'; \
	  term_line='Terminal=false'; \
	else \
	  exec_line='Exec=$(BINDIR)/scarlett-tui'; \
	  term_line='Terminal=true'; \
	fi; \
	printf '%s\n' \
	  '[Desktop Entry]' \
	  'Version=1.0' \
	  'Name=Scarlett TUI' \
	  'Comment=Focusrite Scarlett mixer, routing matrix, live meters, and PipeWire links' \
	  "$$exec_line" \
	  "$$term_line" \
	  'Type=Application' \
	  'Icon=audio-card' \
	  'Categories=AudioVideo;Audio;Mixer;' \
	  'StartupNotify=true' > "$(APPDIR)/Scarlett TUI.desktop"
	@chmod +x "$(APPDIR)/Scarlett TUI.desktop"
	@echo "Installed $(BINDIR)/scarlett-tui and $(APPDIR)/Scarlett TUI.desktop"

install-plugin: install check-plugin ## make install, then link this checkout in as the Omarchy panel and enable it
	@if [ -e "$(PLUGIN_DIR)" ] && [ ! -L "$(PLUGIN_DIR)" ]; then \
	  echo "Refusing to overwrite non-symlink plugin checkout at $(PLUGIN_DIR)." >&2; \
	  echo "If installed via 'omarchy plugin add', remove it first with: omarchy plugin remove $(PLUGIN_ID)" >&2; \
	  exit 1; \
	fi
	@mkdir -p "$$(dirname "$(PLUGIN_DIR)")"
	ln -sfn "$(CURDIR)" "$(PLUGIN_DIR)"
	@bash scripts/reload-panel.sh "$(PLUGIN_DIR)"
	@if command -v omarchy-shell >/dev/null 2>&1; then \
	  if omarchy plugin list --json 2>/dev/null | tr -d ' \n' | grep -o '"id":"$(PLUGIN_ID)"[^}]*' | grep -q '"enabled":true'; then \
	    echo "$(PLUGIN_ID) is already enabled; its place on the bar is unchanged"; \
	  else \
	    omarchy plugin enable "$(PLUGIN_ID)" --section right; \
	  fi; \
	fi
	@echo "Installed Omarchy plugin $(PLUGIN_ID) -> $(PLUGIN_DIR)"

# Development loop for the Omarchy panel. The shell watches
# ~/.config/omarchy/plugins with `inotifywait -r`, which does not traverse
# symbolic links, so a plugin linked in by `make install-plugin` never reloads
# by itself when its files change. `reload` installs the binary, then
# rescans the plugins (restarting the daemon) or, when the QML changed,
# restarts the shell: scripts/reload-panel.sh says why.
reload: install ## make install, then reload the live panel; after every pull, merge or edit
	@if [ -L "$(PLUGIN_DIR)" ] && [ "$$(readlink -f "$(PLUGIN_DIR)")" != "$(CURDIR)" ]; then \
	  echo "note: the panel is loaded from $$(readlink -f "$(PLUGIN_DIR)" | sed "s|^$$HOME|~|"), not this checkout."; \
	  echo "      run 'make install-plugin' here to try this checkout's panel."; \
	fi
	@printf 'make reload: '; bash scripts/reload-panel.sh "$(PLUGIN_DIR)"

# Reload on every save. Needs inotifywait (inotify-tools), which the Omarchy
# shell already depends on. Stop with Ctrl-C.
watch: ## make reload on every save (needs inotifywait)
	@command -v inotifywait >/dev/null 2>&1 || { echo "make watch needs inotifywait (inotify-tools)" >&2; exit 1; }
	@$(MAKE) --no-print-directory reload || true
	@echo "make watch: waiting for changes to Panel.qml, Service.qml, manifest.json, scripts/, src/ (Ctrl-C to stop)"
	@while inotifywait -q -r -e close_write,create,delete,move \
	    Panel.qml Service.qml manifest.json scripts src Cargo.toml Cargo.lock >/dev/null 2>&1; do \
	  sleep 0.3; \
	  $(MAKE) --no-print-directory reload || true; \
	done

uninstall: ## Disable the panel; remove its link, the binary and the desktop entry
	@if [ -L "$(PLUGIN_DIR)" ]; then \
	  if command -v omarchy >/dev/null 2>&1; then \
	    omarchy plugin disable "$(PLUGIN_ID)" 2>/dev/null || true; \
	  fi; \
	  rm -f "$(PLUGIN_DIR)"; \
	  if command -v omarchy-shell >/dev/null 2>&1; then \
	    omarchy-shell shell rescanPlugins 2>/dev/null || true; \
	  fi; \
	elif [ -e "$(PLUGIN_DIR)" ]; then \
	  echo "Note: $(PLUGIN_DIR) is a directory (not a symlink). Remove it with: omarchy plugin remove $(PLUGIN_ID)" >&2; \
	fi
	rm -f "$(BINDIR)/scarlett-tui" "$(APPDIR)/Scarlett TUI.desktop"
	@echo "Uninstalled scarlett-tui binary and desktop launcher."

clean: ## cargo clean
	cargo clean
