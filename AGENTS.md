# AGENTS.md

Guidance for agentic coding assistants in this Tunelo repo.

## Read First

- **[conventions.md](conventions.md)** — Rust coding standards (source of truth for style/lints)
- **[CONTRIBUTING.md](CONTRIBUTING.md)** — workflow and commit conventions
- For codebase facts, prefer executable config over prose: `Cargo.toml`, `flake.nix`, `devshell/*.nix`, `.github/workflows/*.yaml`, `rust-toolchain.toml`.

## Environment (Nix-first)

- This repo uses a Nix flake; prefer Nix for building/testing to match CI/tooling.
- Recommended: `nix develop` (or `direnv allow` via `.envrc`) before running Rust commands.
- CI-style commands:
  - `nix develop --command cargo fmt --all -- --check`
  - `nix develop --command cargo clippy-all`
  - `nix develop --command cargo nextest-all --release`
- In the Nix devshell, prefer wrappers when available: `cargo-clippy-all`, `cargo-nextest-all`, `cargo-test-all` (they include the right workspace flags).
- The Nix devshell also provides integration-test tools used by `tests/` (`curl`, `ffmpeg`/`ffprobe`); do not add them to runtime package inputs.
- If Nix is unavailable, use the system toolchain: Rust `stable` (see `rust-toolchain.toml`; MSRV is `1.100` in `Cargo.toml`) + `cargo-nextest`.

## Build / Test / Lint Commands

```bash
# Build
cargo build
cargo build --release
cargo build -p tunelo-server-bin
cargo build -p tunelo-checker-bin

# Run
cargo run -p tunelo-server-bin -- --help
cargo run -p tunelo-checker-bin -- --help

# Test (nextest preferred; CI uses it)
cargo nextest run
cargo nextest run --release
cargo nextest run -p <package>            # focused package
cargo nextest run -p <package> <testname> # focused test (name filter)

# Quality (order matters)
cargo fmt
cargo clippy --fix
cargo clippy --all-targets --all-features # or cargo-clippy-all in nix devshell
cargo check
cargo nextest run
```

> Fix lints/format issues in the same commit as the change (no lint-only follow-up commits).

## Critical Conventions

- **Error handling**: Use SNAFU. No `unwrap()` in production.
- **Lint suppression**: Use `#[expect(...)]` with a reason, NOT `#[allow(...)]`
- **Import ordering**: std → third-party → self:: → crate:: (4-group)
- **Derive ordering**: std types → third-party, alphabetical within each group
- **No glob imports**: Never use `use foo::*`
- **unsafe**: Requires `#[expect(unsafe_code, reason = "...")]` (workspace denies `unsafe_code`)

## Project Structure

| Component            | Type | Description                                                       |
| -------------------- | ---- | ----------------------------------------------------------------- |
| `bins/tunelo-server`      | Bin  | Proxy server daemon                             |
| `bins/tunelo-checker`     | Bin  | Proxy checking CLI                                                |
| `crates/base`        | Lib  | Shared address/endpoint/route types                               |
| `crates/checker`     | Lib  | Probe execution and reporting                                     |
| `crates/cli-common`  | Lib  | Shared CLI/config/logging helpers                                 |
| `crates/client`      | Lib  | Client-side connection helpers                                    |
| `crates/filter`      | Lib  | Host filtering rules                                              |
| `crates/protocol`    | Lib  | SOCKS/HTTP protocol implementation                               |
| `crates/server`      | Lib  | Server engine, inbound wiring, auth/config domain types           |
| `crates/transport`   | Lib  | Transport connectors, resolver, relay                             |
| `tests`              | Test | Integration tests                                                 |

## Branch & Commit Convention

- **Base branch**: `develop` (not `main` for features)
- **Branch prefixes**: `feat/*`, `feature/*`, `fix/*`, `hotfix/*`, `release/*`, `ci/*`
- **Commits**: One scope per commit. Format: `<type>(<scope>): <description>`
- **Common scopes**: `tunelo-server`, `tunelo-checker`, `crates/base`, `crates/checker`, `crates/cli-common`, `crates/client`, `crates/filter`, `crates/protocol`, `crates/server`, `crates/transport`, `tests`, `actions`, `nix`, `devshell`

## Required Tools (Non-Nix)

If not using Nix, install manually:

- Rust stable toolchain (see `rust-toolchain.toml`; MSRV `1.100` in `Cargo.toml`)
- `cargo-nextest`
- `curl` and `ffmpeg`/`ffprobe` for integration tests (optional, but needed for full test coverage)
