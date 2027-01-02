<h1 align="center">Tunelo</h1>

<p align="center">
  A proxy server and checker toolkit written in
  <a href="https://www.rust-lang.org/" target="_blank">Rust</a>.
</p>

<p align="center">
  <a href="https://github.com/xrelkd/tunelo/actions/workflows/rust.yaml"><img src="https://github.com/xrelkd/tunelo/actions/workflows/rust.yaml/badge.svg" alt="Rust"></a>
  <a href="https://github.com/xrelkd/tunelo/actions/workflows/nix.yaml"><img src="https://github.com/xrelkd/tunelo/actions/workflows/nix.yaml/badge.svg" alt="Nix Flakes"></a>
  <a href="https://github.com/xrelkd/tunelo/actions/workflows/lints.yaml"><img src="https://github.com/xrelkd/tunelo/actions/workflows/lints.yaml/badge.svg" alt="Lint"></a>
  <a href="https://github.com/xrelkd/tunelo/actions/workflows/release.yaml"><img src="https://github.com/xrelkd/tunelo/actions/workflows/release.yaml/badge.svg" alt="Release"></a>
  <a href="https://github.com/xrelkd/tunelo/blob/main/LICENSE"><img alt="GitHub License" src="https://img.shields.io/github/license/xrelkd/tunelo"></a>
</p>

**[Features](#features) | [Quick Start](#quick-start) | [Installation](#installation) | [Usage](#usage) | [Command Line Interface](#command-line-interface) | [Configuration](#configuration) | [Development](#development) | [Contributing](#contributing)**

<details>
<summary>Table of contents</summary>

- [Features](#features)
- [Quick Start](#quick-start)
- [Installation](#installation)
- [Usage](#usage)
  - [Run a proxy server](#run-a-proxy-server)
  - [Check proxy targets](#check-proxy-targets)
- [Command Line Interface](#command-line-interface)
- [Configuration](#configuration)
- [Architecture](#architecture)
- [Development](#development)
- [Contributing](#contributing)
- [License](#license)

</details>

## Features

- [x] **`tunelo-server`**: proxy server daemon with multiple inbound listeners
  - SOCKS listener (`socks4a`, `socks5`; CONNECT command)
  - HTTP proxy listener
  - Optional upstream proxy chain (e.g. `socks5://...`, `http://...`)
  - Graceful shutdown with configurable drain timeout
- [x] **`tunelo-checker`**: CLI for checking proxy targets
  - TCP connect probe (`--tcp-connect`)
  - TCP-through-proxy probe (`--tcp-dest <host:port>`)
  - HTTP-through-proxy probe (`--http-url <url>`, method/expected status configurable)
  - Job files (`job init` / `job validate` / `job show` / `job template`)
  - Output formats: `table`, `json`, `jsonl`
- [x] **Configuration management** for `tunelo-server` (`config show|cat|default|path|check|init`)
- [x] **Logging controls**: tracing filter, journald/stdout/stderr/file outputs
- [x] Rust workspace with reusable crates (`base`, `protocol`, `transport`, `filter`, `server`, `checker`, `client`, ...)

## Quick Start

### 1. Run the proxy server

```bash
# Write a default config file (user-compat path by default)
tunelo-server config init

# Validate config
tunelo-server config check

# Start server (foreground)
tunelo-server serve
```

The built-in default config listens on:

- `127.0.0.1:1080` (SOCKS, `socks4a`/`socks5`)
- `127.0.0.1:3128` (HTTP proxy)

### 2. Check a proxy

```bash
# TCP connect probe (default when no probe flags are provided)
tunelo-checker socks5://127.0.0.1:1080

# HTTP-through-proxy probe
tunelo-checker --http-url https://example.com socks5://127.0.0.1:1080

# Load targets from a file and emit JSON
tunelo-checker --targets-file ./targets.txt --format json
```

## Installation

### From source

```bash
git clone https://github.com/xrelkd/tunelo.git
cd tunelo

# Build
cargo build --release

# Binaries
./target/release/tunelo-server --help
./target/release/tunelo-checker --help
```

### With Nix (recommended for development)

```bash
nix develop
cargo build
```

You can also build the flake package:

```bash
nix build
```

## Usage

### Run a proxy server

```bash
# Print effective config (merged defaults + file)
tunelo-server config show

# Print raw config file
tunelo-server config cat

# Print resolved config path
tunelo-server config path

# Run with an explicit config
tunelo-server --config ./server.yaml serve
```

Config resolution precedence:

1. `--config <PATH>`
2. `$TUNELO_SERVER_CONFIG`
3. `/etc/tunelo/server.yaml`
4. `~/.config/tunelo/tunelo-server.yaml`

If no explicit config is provided and no config file is found, `tunelo-server` falls back to built-in defaults and prints a warning.

### Check proxy targets

```bash
# Multiple probe types
tunelo-checker \
  --tcp-connect \
  --tcp-dest example.com:443 \
  --http-url https://example.com \
  --expect-status 200 \
  socks5://127.0.0.1:1080

# Use a job file (CLI flags override job options/output)
tunelo-checker --job ./job.yaml

# Manage job files
tunelo-checker job template
tunelo-checker job init --job ./job.yaml
tunelo-checker job validate --job ./job.yaml
tunelo-checker job show --job ./job.yaml
```

`--fail-on-error` defaults to `true` (exit with status `1` when any target fails).

## Command Line Interface

Top-level `--help` output captured from the built binaries in this repository. Use `<program> <subcommand> --help` for subcommand details.

<details>
<summary><code>tunelo-server --help</code></summary>

```text
$ tunelo-server --help
Tunelo proxy server

Usage: tunelo-server [OPTIONS] [COMMAND]

Commands:
  serve        Run server
  config       Manage server config
  version      Print version
  completions  Generate shell completions
  help         Print this message or the help of the given subcommand(s)

Options:
  -c, --config <CONFIG>  [env: TUNELO_SERVER_CONFIG=]
  -h, --help             Print help
  -V, --version          Print version
```

</details>

<details>
<summary><code>tunelo-server config --help</code></summary>

```text
$ tunelo-server config --help
Manage server config

Usage: tunelo-server config [OPTIONS] <COMMAND>

Commands:
  show     Print effective config (merged defaults + file)
  cat      Print raw config file contents
  default  Print built-in default config template
  path     Print resolved config path
  check    Validate config file
  init     Write default config file
  help     Print this message or the help of the given subcommand(s)

Options:
  -c, --config <CONFIG>  [env: TUNELO_SERVER_CONFIG=]
  -h, --help             Print help
```

</details>

<details>
<summary><code>tunelo-checker --help</code></summary>

```text
$ tunelo-checker --help
Proxy checking tool

Usage: tunelo-checker [OPTIONS] [TARGETS]... [COMMAND]

Commands:
  job          Manage job files
  version      Print version
  completions  Generate shell completions
  help         Print this message or the help of the given subcommand(s)

Arguments:
  [TARGETS]...  Proxy targets (e.g. `socks5://127.0.0.1:1080`)

Options:
      --targets-file <TARGETS_FILES>   Load targets from file (one URI per line; # comments allowed). Repeatable
  -j, --job <JOB>                      Optional job YAML file. CLI flags override job options/output
      --tcp-connect                    Add TCP connect probe (default when no probe flags are provided)
      --tcp-dest <TCP_DESTS>           Add TCP-through-proxy probe to destination (host:port)
      --http-url <HTTP_URLS>           Add HTTP-through-proxy probe URL
      --http-method <HTTP_METHOD>      HTTP method for --http-url probes [default: GET]
      --expect-status <EXPECT_STATUS>  Expected HTTP status for --http-url probes [default: 200]
      --concurrency <CONCURRENCY>      Max concurrent target checks
      --timeout-ms <TIMEOUT_MS>        Per-probe timeout in milliseconds
      --retries <RETRIES>              Retry count per probe (0 = no retry)
      --backoff-ms <BACKOFF_MS>        Backoff between retries in milliseconds
      --format <FORMAT>                Output format [possible values: table, json, jsonl]
  -o, --output <OUTPUT>                Write output to file instead of stdout
      --fail-on-error <FAIL_ON_ERROR>  Exit with status 1 when any target fails (default: true) [default: true] [possible values: true, false]
  -h, --help                           Print help
  -V, --version                        Print version
```

</details>

<details>
<summary><code>tunelo-checker job --help</code></summary>

```text
$ tunelo-checker job --help
Manage job files

Usage: tunelo-checker job <COMMAND>

Commands:
  template  Print built-in job template
  init      Write default job file
  validate  Validate a job file
  show      Print a job file (normalized YAML)
  help      Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

</details>

## Configuration

`tunelo-server` reads YAML configuration. Start from the built-in template:

```bash
tunelo-server config default
# or write it to the resolved path
tunelo-server config init
```

Default template (from `bins/tunelo-server/src/config/template/server.yaml`):

```yaml
# tunelo-server configuration
#
# System service default path: /etc/tunelo/server.yaml
# User-compat path:            ~/.config/tunelo/tunelo-server.yaml
#
# Precedence: --config > $TUNELO_SERVER_CONFIG > /etc/tunelo/server.yaml > ~/.config/tunelo/tunelo-server.yaml

log:
  # tracing filter, e.g. "info", "debug", "tunelo_server=debug"
  level: info
  # emit logs to systemd-journald
  emit_journald: true
  # emit logs to stdout
  emit_stdout: false
  # emit logs to stderr
  emit_stderr: false
  # optional log file path (append mode)
  # file_path: /var/log/tunelo/server.log

server:
  shutdown:
    # Graceful drain timeout for in-flight connections.
    drain_timeout_ms: 30000

  listeners:
    - name: socks-main
      kind: socks
      listen: "127.0.0.1:1080"
      protocols: ["socks4a", "socks5"]
      # SOCKS inbound currently supports CONNECT only.
      # UDP ASSOCIATE / TCP BIND are not supported.

    - name: http-main
      kind: http
      listen: "127.0.0.1:3128"

# upstream (optional, upstream proxy chain)
#
# Default (when upstream is not set):
#   - tunelo-server connects directly to the target requested by the inbound client (direct).
#
# Behavior when upstream is configured:
#   - tunelo-server no longer connects directly to the target; instead, traffic is forwarded sequentially through the proxies specified in upstream.chain.
#   - Connection flow: tunelo-server -> chain[0] -> chain[1] -> ... -> chain[n-1] -> target.
#   - The inbound client still connects only to tunelo-server; the source address seen by the target will be the last upstream proxy.
#   - This can be used to route local SOCKS/HTTP entry points into existing proxies (such as a SOCKS5/HTTP tunnel) or multi-hop proxy chains.
#
# Configuration rules:
#   - Omitting / not setting upstream = direct.
#   - When upstream is set, chain must contain at least 1 proxy endpoint (otherwise config validation fails).
#   - chain lists proxy hops in order and supports ProxyEndpoint URIs (e.g., socks5://host:port, http://host:port).
#
# Example (enabling the upstream proxy chain):
# upstream:
#   chain:
#     - "socks5://127.0.0.1:9001"
#     - "http://127.0.0.1:9002"
```

> [!NOTE]
> The built-in template is the source of truth. Use `tunelo-server config default` to print the template shipped with your binary.

## Architecture

| Component             | Type | Description                                                          |
| --------------------- | ---- | -------------------------------------------------------------------- |
| `tunelo-server`       | Bin  | Proxy server daemon (config, listeners, graceful shutdown)           |
| `tunelo-checker`      | Bin  | Proxy checking CLI (probes, job files, JSON/table output)            |
| `crates/server`       | Lib  | Server engine, inbound wiring, authentication/config domain types     |
| `crates/checker`      | Lib  | Probe execution and reporting                                        |
| `crates/transport`    | Lib  | Transport connectors/resolver/relay (direct, file-backed, proxy)     |
| `crates/protocol`     | Lib  | SOCKS/HTTP protocol handling                                         |
| `crates/filter`       | Lib  | Host filtering rules                                                 |
| `crates/client`       | Lib  | Client-side connection helpers                                       |
| `crates/base`         | Lib  | Shared address/endpoint/route types                                  |
| `crates/cli-common`   | Lib  | Shared CLI/config/logging helpers                                    |

## Development

This project uses [Nix flakes](https://nixos.wiki/wiki/Flakes) for a consistent development environment.

```bash
# Enter dev shell
nix develop

# Or use direnv
direnv allow

# Format / lint / test
cargo fmt
cargo clippy-all
cargo nextest-all
```

Without Nix, install Rust (see `rust-toolchain.toml`), `cargo-nextest`, and common build tools. The Nix dev shell also provides `curl` and `ffmpeg` used by integration tests.

See [CONTRIBUTING.md](CONTRIBUTING.md) for the full workflow and commit conventions.

## Contributing

Contributions are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) and follow [conventions.md](conventions.md) before opening a PR.

## License

Licensed under [MIT](LICENSE).
