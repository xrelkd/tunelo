# Contributing to Tunelo

> **Note**: For detailed coding conventions, see [conventions.md](conventions.md).

## Nix Flake (Recommended)

This project uses [Nix Flakes](https://nixos.wiki/wiki/Flakes) for the development environment. We **strongly recommend** using Nix to ensure consistent tooling across all contributors.

### Quick Start

```bash
# Enter the development environment
nix develop

# Build the project
cargo build

# Run tests
cargo nextest run
```

### Using direnv (Recommended for Faster Development)

[direnv](https://direnv.net/) automatically loads the Nix environment when you enter the project directory.

1. Install direnv: `nix profile install nixpkgs#direnv`
2. Add it to your shell (bash/zsh/fish)
3. Allow direnv in the project directory: `direnv allow`

Then the development environment will load automatically every time you enter the project.

### Alternative: Without Nix

If you do not use Nix, install the following tools manually:

**Required:**

- Rust (see `rust-toolchain.toml` for the toolchain channel; MSRV is defined in `Cargo.toml`)
- Cargo
- `cargo-nextest`

**Optional (for formatting/linting):**

- `rustfmt`
- `treefmt`
- `nixfmt`
- `shfmt`
- `taplo`
- `prettier`
- `shellcheck`

**Optional (for integration tests):**

- `curl`
- `ffmpeg` / `ffprobe`

```bash
# Clone the project
git clone https://github.com/xrelkd/tunelo.git
cd tunelo

# Build
cargo build
cargo build --release

# Run
cargo run -p tunelo-server-bin -- --help
cargo run -p tunelo-checker-bin -- --help
```

## Development Workflow

### Building

```bash
# Debug build
cargo build

# Release build
cargo build --release

# Run a specific binary
cargo run -p tunelo-server-bin -- serve
cargo run -p tunelo-checker-bin -- socks5://127.0.0.1:1080
```

### Testing

```bash
# Run tests
cargo nextest run

# Release mode (used in CI)
cargo nextest run --release

# In Nix devshell (preferred; includes workspace flags)
cargo-nextest-all
cargo-nextest-all --release
```

### Code Quality

**Always run these before creating a commit:**

```bash
# Format code
cargo fmt

# Or use treefmt / nix fmt
treefmt
nix fmt

# Run lints (fix all warnings/errors)
cargo clippy --all-targets --all-features

# In Nix devshell (preferred)
cargo-clippy-all
```

**Keep commits clean:**

- Fix all lints and compilation errors in the same commit as your feature/fix
- Do NOT create separate commits for lint fixes
- Keep commit messages concise and meaningful

### Branch Naming

Create feature/fix branches from `develop`:

```bash
# Feature branch
git checkout -b feat/my-new-feature develop

# Fix branch
git checkout -b fix/bug-description develop
```

Supported prefixes: `feat/*`, `feature/*`, `fix/*`, `hotfix/*`, `release/*`, `ci/*`

### Creating a Pull Request

1. Run formatters (`cargo fmt`, `treefmt`, or `nix fmt`)
2. Run lints and fix all warnings/errors (`cargo-clippy-all` in Nix devshell, or `cargo clippy --all-targets --all-features`)
3. Ensure tests pass (`cargo-nextest-all` in Nix devshell, or `cargo nextest run`)
4. Push your branch to your fork
5. Create a PR targeting the `develop` branch
6. Ensure all CI checks pass
7. Keep commits clean, concise, and follow the commit message convention

---

## Commit Message Convention

This project follows the [Conventional Commits](https://www.conventionalcommits.org/) specification.

### Format

```text
<type>(<scope>): <description> (#PR)
```

### Types

| Type       | Description                        |
| ---------- | ---------------------------------- |
| `feat`     | New feature                        |
| `fix`      | Bug fix                            |
| `refactor` | Code refactoring                   |
| `docs`     | Documentation updates              |
| `style`    | Code formatting (no logic changes) |
| `ci`       | CI/CD modifications                |
| `chore`    | Maintenance tasks                  |
| `build`    | Dependency updates                 |
| `test`     | Test additions/updates             |

### Scopes

The scope is optional but recommended when the change affects a specific component.

#### One Scope Per Commit

**Each commit should only affect one scope.** If your change modifies multiple components, create separate commits for each one.

Good:

```bash
# Commit 1
fix(crates/base): handle invalid proxy endpoint

# Commit 2
fix(bins/tunelo-server): propagate endpoint parse error
```

Bad:

```bash
# Don't do this
fix: fix endpoint parsing in crates/base and tunelo-server
```

**Lint fixes should be part of the feature commit.** Do not create separate commits for fixing lints or compilation errors.

#### Common Scopes

| Scope                | Description                         |
| -------------------- | ----------------------------------- |
| `bins/tunelo-server`      | Server binary                        |
| `bins/tunelo-checker`     | Checker binary                         |
| `crates/base`        | Shared base types                   |
| `crates/checker`     | Checker library                     |
| `crates/cli-common`  | Shared CLI/config/logging helpers   |
| `crates/client`      | Client library                      |
| `crates/filter`      | Host filtering                      |
| `crates/protocol`    | SOCKS/HTTP protocol implementation  |
| `crates/server`      | Server engine/library               |
| `crates/transport`   | Transport/connector/resolver/relay  |
| `tests`              | Integration tests                   |
| `actions`            | GitHub Actions workflows            |
| `nix`                | Nix flake / Nix packaging           |
| `devshell`           | Nix dev shell                       |

#### Scope-less Commits

Some commits do not require a scope:

- `style: apply formatter`
- `chore: update Rust formatter`
- `build(deps): update Cargo.lock`

### Examples

```bash
# Feature
feat(bins/tunelo-server): add HTTP listener config validation

# Bug fix
fix(crates/transport): retry DNS resolution on transient failure

# Refactor
refactor(crates/protocol): simplify SOCKS5 handshake parsing

# Documentation
docs(readme): update CLI usage examples

# CI/CD
ci(actions): run cargo nextest in release mode

# Dependency update
build(deps): bump tokio from 1.x to 1.y (#123)
```

### PR References

When submitting a PR that touches multiple scopes, use multiple commits and reference the PR in commit messages when appropriate:

```bash
git commit -m "fix(crates/protocol): fix SOCKS5 auth parsing (#123)"
git commit -m "fix(bins/tunelo-server): report auth errors clearly (#123)"
```
