# scarlett-tui — build, test, lint, and install targets.

PREFIX      ?= $(HOME)/.local
BINDIR      := $(PREFIX)/bin
APPDIR      := $(PREFIX)/share/applications
PLUGIN_ID   := io.github.kinggs.scarlett-tui
PLUGIN_DIR  := $(or $(XDG_CONFIG_HOME),$(HOME)/.config)/omarchy/plugins/$(PLUGIN_ID)

.PHONY: all build test cargo-test lint check fmt-check clippy check-toolchain check-versions check-plugin check-release check-install screenshots install install-plugin reload watch uninstall clean

all: build

check-toolchain:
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
check-versions:
	@v_cargo=$$(awk -F'"' '/^version[[:space:]]*=/{print $$2; exit}' Cargo.toml); \
	v_manifest=$$(awk -F'"' '/^  "version"[[:space:]]*:/{print $$4; exit}' manifest.json); \
	if [ -z "$$v_cargo" ] || [ "$$v_cargo" != "$$v_manifest" ]; then \
	  echo "Version mismatch: Cargo.toml ($$v_cargo), manifest.json ($$v_manifest)" >&2; \
	  exit 1; \
	fi; \
	echo "versions ok ($$v_cargo)"

build: check-toolchain
	cargo build --release --locked

test: check-toolchain check-versions check-plugin check-install cargo-test check-release

cargo-test:
	cargo test --locked

fmt-check:
	cargo fmt --all -- --check

clippy:
	cargo clippy --all-targets --locked -- -D warnings

lint: check-toolchain check-versions fmt-check clippy check-plugin

check-plugin:
	@bash scripts/check-plugin.sh

# Every refusal of the release workflow, planted one at a time in a scratch
# copy and shown to be refused (scripts/release-test.sh, docs/RELEASING.md).
# After cargo-test: its glibc check reads target/debug/scarlett-tui.
check-release:
	@bash scripts/release-test.sh

# The panel's one-click installer: every refusal (bad hash, unknown machine,
# cut-off download, missing tools, a newer binary in the way), planted one at
# a time with stand-in curl and uname. No network (scripts/install-binary-test.sh).
check-install:
	@bash scripts/install-binary-test.sh

# The one command to run before pushing: every step of `make test` and
# `make lint`, each shared step once. Quiet on success; on failure it prints
# the failing step's output (kept in target/make-check.log) and exits 1.
CHECK_STEPS := check-toolchain check-versions fmt-check clippy check-plugin check-install cargo-test check-release
CHECK_LOG   := target/make-check.log

check:
	@mkdir -p target; \
	for step in $(CHECK_STEPS); do \
	  if ! $(MAKE) --no-print-directory $$step >"$(CHECK_LOG)" 2>&1; then \
	    cat "$(CHECK_LOG)" >&2; \
	    echo "make check: FAILED at $$step (log: $(CHECK_LOG))" >&2; \
	    exit 1; \
	  fi; \
	done; \
	echo "make check: ok ($(CHECK_STEPS))"

# Regenerate the README screenshots from the demo fixture (no hardware, no
# device writes). `make test` fails when design/tui-*.svg are out of date.
# The PNGs need rsvg-convert and the JetBrainsMono Nerd Font.
screenshots: check-toolchain
	UPDATE_SCREENSHOTS=1 cargo test --locked demo_screenshots_are_current
	@bash scripts/render-screenshots.sh

# The desktop entry is written here and nowhere else. Two targets used to
# write it with different contents (`install`: a plain terminal;
# `install-plugin`: the Omarchy floating launcher), so running `install`
# after `install-plugin` silently replaced the Omarchy entry. Now one recipe
# picks the line from what the machine has, and both targets agree.
install: build
	install -Dm755 target/release/scarlett-tui "$(BINDIR)/scarlett-tui"
	@mkdir -p "$(APPDIR)"
	@if command -v omarchy-launch-or-focus-tui >/dev/null 2>&1; then \
	  exec_line='Exec=omarchy-launch-or-focus-tui --app-id=TUI.float $(BINDIR)/scarlett-tui'; \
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

install-plugin: install check-plugin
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
reload: install
	@if [ -L "$(PLUGIN_DIR)" ] && [ "$$(readlink -f "$(PLUGIN_DIR)")" != "$(CURDIR)" ]; then \
	  echo "note: the panel is loaded from $$(readlink -f "$(PLUGIN_DIR)" | sed "s|^$$HOME|~|"), not this checkout."; \
	  echo "      run 'make install-plugin' here to try this checkout's panel."; \
	fi
	@printf 'make reload: '; bash scripts/reload-panel.sh "$(PLUGIN_DIR)"

# Reload on every save. Needs inotifywait (inotify-tools), which the Omarchy
# shell already depends on. Stop with Ctrl-C.
watch:
	@command -v inotifywait >/dev/null 2>&1 || { echo "make watch needs inotifywait (inotify-tools)" >&2; exit 1; }
	@$(MAKE) --no-print-directory reload || true
	@echo "make watch: waiting for changes to Panel.qml, Service.qml, manifest.json, scripts/, src/ (Ctrl-C to stop)"
	@while inotifywait -q -r -e close_write,create,delete,move \
	    Panel.qml Service.qml manifest.json scripts src Cargo.toml Cargo.lock >/dev/null 2>&1; do \
	  sleep 0.3; \
	  $(MAKE) --no-print-directory reload || true; \
	done

uninstall:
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

clean:
	cargo clean
