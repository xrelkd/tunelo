{
  description = "Tunelo - Proxy server and client toolkit";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-parts.url = "github:hercules-ci/flake-parts";
    fenix = {
      url = "github:nix-community/fenix";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    crane.url = "github:ipetkov/crane";
  };

  outputs =
    inputs@{
      self,
      nixpkgs,
      flake-parts,
      fenix,
      crane,
      ...
    }:
    flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];

      flake = {
        overlays.default = final: prev: {
          tunelo = final.callPackage ./devshell/package.nix {
            name = "tunelo";
            version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.package.version;
          };
        };
      };

      perSystem =
        {
          self',
          system,
          lib,
          ...
        }:
        let
          pkgs = import nixpkgs {
            inherit system;
            overlays = [
              self.overlays.default
              fenix.overlays.default
            ];
          };

          cargoToml = builtins.fromTOML (builtins.readFile ./Cargo.toml);
          name = "tunelo";
          version = cargoToml.workspace.package.version;

          rustToolchain =
            with fenix.packages.${system};
            combine [
              stable.rustc
              stable.cargo
              stable.clippy
              stable.rust-src
              stable.rust-std
              targets.x86_64-unknown-linux-musl.stable.rust-std
              targets.aarch64-unknown-linux-musl.stable.rust-std
              default.rustfmt
            ];

          rustPlatform = pkgs.makeRustPlatform {
            cargo = rustToolchain;
            rustc = rustToolchain;
          };

          rustPlatformMusl = pkgs.pkgsStatic.makeRustPlatform {
            cargo = rustToolchain;
            rustc = rustToolchain;
          };

          isLinux = pkgs.stdenv.hostPlatform.isLinux;
          isCrossFromX86_64 = system == "x86_64-linux";
          isCrossFromAarch64 = system == "aarch64-linux";

          crossPkgs =
            if isCrossFromX86_64 then
              import nixpkgs {
                inherit system;
                crossSystem = {
                  config = "aarch64-unknown-linux-musl";
                };
                overlays = [
                  self.overlays.default
                  fenix.overlays.default
                ];
              }
            else if isCrossFromAarch64 then
              import nixpkgs {
                inherit system;
                crossSystem = {
                  config = "x86_64-unknown-linux-musl";
                };
                overlays = [
                  self.overlays.default
                  fenix.overlays.default
                ];
              }
            else
              null;

          rustPlatformCrossMusl =
            if crossPkgs != null then
              crossPkgs.pkgsStatic.makeRustPlatform {
                cargo = rustToolchain;
                rustc = rustToolchain;
              }
            else
              null;

          craneLib = (crane.mkLib pkgs).overrideToolchain rustToolchain;

          cargoArgs = [
            "--workspace"
            "--bins"
            "--examples"
            "--tests"
            "--benches"
            "--all-targets"
          ];

          unitTestArgs = [ "--workspace" ];

          src = craneLib.cleanCargoSource (craneLib.path ./.);
          commonArgs = {
            inherit src;
          };
          cargoArtifacts = craneLib.buildDepsOnly commonArgs;

          completions = pkgs.callPackage ./devshell/package-completions.nix {
            tunelo = self'.packages.tunelo;
          };

          static-x86_64 =
            if isCrossFromAarch64 then
              crossPkgs.pkgsStatic.callPackage ./devshell/package-static.nix {
                inherit name version completions;
                rustPlatform = rustPlatformCrossMusl;
              }
            else
              self'.packages.tunelo-static;

          static-aarch64 =
            if isCrossFromX86_64 then
              crossPkgs.pkgsStatic.callPackage ./devshell/package-static.nix {
                inherit name version completions;
                rustPlatform = rustPlatformCrossMusl;
              }
            else
              self'.packages.tunelo-static;
        in
        {
          formatter = pkgs.treefmt;

          devShells.default = pkgs.callPackage ./devshell {
            inherit
              rustToolchain
              cargoArgs
              unitTestArgs
              ;
          };

          packages = lib.filterAttrs (_: v: v != null) rec {
            default = tunelo;
            tunelo = pkgs.callPackage ./devshell/package.nix {
              inherit
                name
                version
                rustPlatform
                ;
            };
            inherit completions;
            tunelo-static =
              if isLinux then
                pkgs.pkgsStatic.callPackage ./devshell/package-static.nix {
                  inherit name version;
                  rustPlatform = rustPlatformMusl;
                }
              else
                null;
            container = pkgs.callPackage ./devshell/container.nix {
              inherit name version;
              tunelo = self'.packages.tunelo;
            };
            check-format = pkgs.callPackage ./devshell/format.nix { };

            tarball-x86_64 =
              if isLinux then
                pkgs.callPackage ./devshell/package-tarball.nix {
                  inherit name version;
                  tunelo-static = static-x86_64;
                  target = "x86_64-unknown-linux-musl";
                }
              else
                null;
            tarball-aarch64 =
              if isLinux then
                pkgs.callPackage ./devshell/package-tarball.nix {
                  inherit name version;
                  tunelo-static = static-aarch64;
                  target = "aarch64-unknown-linux-musl";
                }
              else
                null;

            deb-x86_64 =
              if isLinux then
                pkgs.callPackage ./devshell/package-nfpm.nix {
                  inherit name version;
                  tunelo-static = static-x86_64;
                  packager = "deb";
                  arch = "amd64";
                }
              else
                null;
            rpm-x86_64 =
              if isLinux then
                pkgs.callPackage ./devshell/package-nfpm.nix {
                  inherit name version;
                  tunelo-static = static-x86_64;
                  packager = "rpm";
                  arch = "x86_64";
                }
              else
                null;
            archlinux-x86_64 =
              if isLinux then
                pkgs.callPackage ./devshell/package-nfpm.nix {
                  inherit name version;
                  tunelo-static = static-x86_64;
                  packager = "archlinux";
                  arch = "x86_64";
                }
              else
                null;
            apk-x86_64 =
              if isLinux then
                pkgs.callPackage ./devshell/package-nfpm.nix {
                  inherit name version;
                  tunelo-static = static-x86_64;
                  packager = "apk";
                  arch = "x86_64";
                }
              else
                null;

            deb-aarch64 =
              if isLinux then
                pkgs.callPackage ./devshell/package-nfpm.nix {
                  inherit name version;
                  tunelo-static = static-aarch64;
                  packager = "deb";
                  arch = "arm64";
                }
              else
                null;
            rpm-aarch64 =
              if isLinux then
                pkgs.callPackage ./devshell/package-nfpm.nix {
                  inherit name version;
                  tunelo-static = static-aarch64;
                  packager = "rpm";
                  arch = "aarch64";
                }
              else
                null;
            archlinux-aarch64 =
              if isLinux then
                pkgs.callPackage ./devshell/package-nfpm.nix {
                  inherit name version;
                  tunelo-static = static-aarch64;
                  packager = "archlinux";
                  arch = "arm64";
                }
              else
                null;
            apk-aarch64 =
              if isLinux then
                pkgs.callPackage ./devshell/package-nfpm.nix {
                  inherit name version;
                  tunelo-static = static-aarch64;
                  packager = "apk";
                  arch = "aarch64";
                }
              else
                null;
          };

          checks = {
            format = pkgs.callPackage ./devshell/format.nix { };

            rust-build = craneLib.cargoBuild (
              commonArgs
              // {
                inherit cargoArtifacts;
              }
            );
            rust-format = craneLib.cargoFmt { inherit src; };
            rust-clippy = craneLib.cargoClippy (
              commonArgs
              // {
                inherit cargoArtifacts;
                cargoClippyExtraArgs = lib.strings.concatMapStrings (x: x + " ") cargoArgs;
              }
            );
            rust-nextest = craneLib.cargoNextest (
              commonArgs
              // {
                inherit cargoArtifacts;
                partitions = 1;
                partitionType = "count";
              }
            );
          };
        };
    };
}
