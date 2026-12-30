# The Nix flake: `nix run github:kinggs/scarlett-tui`, `nix build`.
# How to use it and how to refresh flake.lock: packaging/nix/README.md.
# CI: .github/workflows/nix.yml.
#
# Nix does not use rustup, so rust-toolchain.toml and mise.toml do not apply:
# the compiler is the rustc of the nixpkgs revision in flake.lock. It must be
# at least Cargo.toml's rust-version; cargo refuses the build when it is not.
{
  description = "Terminal UI mixer for Focusrite Scarlett, Clarett and Vocaster USB audio interfaces";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";

  outputs =
    { self, nixpkgs }:
    let
      inherit (nixpkgs) lib;
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = f: lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});

      cargoToml = lib.importTOML ./Cargo.toml;

      # Every file the build and its tests read, and nothing else, so a
      # changed document or PNG does not rebuild the package. A listed file
      # that goes away stops the evaluation: update this list with it.
      src = lib.fileset.toSource {
        root = ./.;
        fileset = lib.fileset.unions [
          ./Cargo.toml
          ./Cargo.lock
          ./src
          # Embedded in the binary.
          ./docs/AGENT-BRIEF.md
          ./docs/JSON.md
          # Installed.
          ./LICENSE
          ./packaging/scarlett-tui.desktop
          # Read by the tests only.
          ./tests
          ./Makefile
          ./Service.qml
          ./scripts/ask-agent.sh
          (lib.fileset.fileFilter (f: f.hasExt "svg") ./design)
        ];
      };

      # One test checks that these files, which the brief names, exist; it
      # never reads them. Only their existence goes into the build (an empty
      # stand-in for each one in the repository), so editing one does not
      # rebuild, and removing one still fails the test.
      namedByBrief = lib.filter (f: builtins.pathExists (./. + "/${f}")) [
        ".github/ISSUE_TEMPLATE/bug.yml"
        "AGENTS.md"
        "CONTRIBUTING.md"
      ];

      package =
        pkgs:
        pkgs.rustPlatform.buildRustPackage {
          pname = cargoToml.package.name;
          inherit (cargoToml.package) version;
          inherit src;
          cargoLock.lockFile = ./Cargo.lock;

          # libasound, linked by `#[link(name = "asound")]`; no pkg-config.
          buildInputs = [ pkgs.alsa-lib ];

          # The crate's tests need no device.
          doCheck = true;
          preCheck = lib.concatMapStrings (f: ''
            install -Dm644 /dev/null ${lib.escapeShellArg f}
          '') namedByBrief;

          postInstall = ''
            install -Dm644 packaging/scarlett-tui.desktop "$out/share/applications/Scarlett TUI.desktop"
            install -Dm644 LICENSE "$out/share/licenses/scarlett-tui/LICENSE"
          '';

          meta = {
            inherit (cargoToml.package) description;
            homepage = cargoToml.package.repository;
            license = lib.licenses.mit;
            mainProgram = "scarlett-tui";
            platforms = lib.platforms.linux;
          };
        };
    in
    {
      packages = forAllSystems (pkgs: rec {
        scarlett-tui = package pkgs;
        default = scarlett-tui;
      });

      apps = forAllSystems (pkgs: {
        default = {
          type = "app";
          program = lib.getExe self.packages.${pkgs.stdenv.hostPlatform.system}.default;
          meta.description = "Start the Scarlett TUI";
        };
      });
    };
}
