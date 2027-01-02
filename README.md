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
  - Mixed listener (`socks4a`/`socks5`/`http` on the same port)
  - Inbound proxy authentication (per-listener): SOCKS5 username/password and HTTP `Proxy-Authorization: Basic` (`407` on missing/invalid credentials)
  - Optional upstream proxy chain (e.g. `socks5://...`, `http://...`)
  - ACL: client access control (source IP/CIDR) and destination filtering (domain/IP/CIDR/port/socket rules)
  - Connection limiter: global / per-listener max connections, connect/idle timeouts
  - Graceful shutdown with configurable drain timeout
- [x] **`tunelo-checker`**: CLI for checking proxy targets
  - TCP connect probe (`--tcp-connect`)
  - TCP-through-proxy probe (`--tcp-dest <host:port>`)
  - HTTP-through-proxy probe (`--http-url <url>`, method/expected status configurable)
  - Supports authenticated proxy targets (`socks5://user:pass@host:port`, `http://user:pass@host:port`)
  - Job files
  - Output formats: `table`, `json`, `jsonl`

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

Default host: `127.0.0.1` (localhost only). Default ports: `1080` for SOCKS, `3128` for HTTP/HTTPS proxy.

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
  -c, --config <CONFIG>              [env: TUNELO_SERVER_CONFIG=]
      --log-level <LOG_LEVEL>        Override log level/filter (e.g. "info", "debug", "tunelo_server=debug") [env: TUNELO_SERVER_LOG_LEVEL=]
      --log-file <LOG_FILE>          Override log file path (append mode) [env: TUNELO_SERVER_LOG_FILE=]
      --log-journald <LOG_JOURNALD>  Override journald log output (true/false) [env: TUNELO_SERVER_LOG_JOURNALD=] [possible values: true, false]
      --log-stdout <LOG_STDOUT>      Override stdout log output (true/false) [env: TUNELO_SERVER_LOG_STDOUT=] [possible values: true, false]
      --log-stderr <LOG_STDERR>      Override stderr log output (true/false) [env: TUNELO_SERVER_LOG_STDERR=] [possible values: true, false]
  -h, --help                         Print help
  -V, --version                      Print version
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
  -c, --config <CONFIG>              [env: TUNELO_SERVER_CONFIG=]
      --log-level <LOG_LEVEL>        Override log level/filter (e.g. "info", "debug", "tunelo_server=debug") [env: TUNELO_SERVER_LOG_LEVEL=]
      --log-file <LOG_FILE>          Override log file path (append mode) [env: TUNELO_SERVER_LOG_FILE=]
      --log-journald <LOG_JOURNALD>  Override journald log output (true/false) [env: TUNELO_SERVER_LOG_JOURNALD=] [possible values: true, false]
      --log-stdout <LOG_STDOUT>      Override stdout log output (true/false) [env: TUNELO_SERVER_LOG_STDOUT=] [possible values: true, false]
      --log-stderr <LOG_STDERR>      Override stderr log output (true/false) [env: TUNELO_SERVER_LOG_STDERR=] [possible values: true, false]
  -h, --help                         Print help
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
#
# Log overrides (CLI/env): --log-level / TUNELO_SERVER_LOG_LEVEL,
#   --log-file / TUNELO_SERVER_LOG_FILE, --log-stdout / TUNELO_SERVER_LOG_STDOUT,
#   --log-stderr / TUNELO_SERVER_LOG_STDERR, --log-journald / TUNELO_SERVER_LOG_JOURNALD
#   (RUST_LOG still takes precedence over level)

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

  limits:
    # Maximum number of active proxied connections (global).
    max_connections: 1024
    # Optional per-listener active-connection cap. Omit for no per-listener cap.
    # max_connections_per_listener: 512

  timeouts:
    # Max time to establish an outbound (direct or upstream-proxy) connection.
    connect_timeout_ms: 10000
    # Close a relayed tunnel when no data flows in either direction for this long.
    idle_timeout_ms: 300000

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

    # Mixed listener example (same port supports SOCKS4a/SOCKS5/HTTP proxy):
    # - name: mixed-main
    #   kind: mixed
    #   listen: "127.0.0.1:7890"
    #   protocols: ["socks4a", "socks5", "http"]
    #
    # You can open multiple listeners on different ports:
    # - name: socks-alt
    #   kind: socks
    #   listen: "127.0.0.1:1081"
    #   protocols: ["socks5"]
    # - name: http-alt
    #   kind: http
    #   listen: "127.0.0.1:3129"
    # - name: mixed-alt
    #   kind: mixed
    #   listen: "127.0.0.1:7001"
    #   protocols: ["socks4a", "socks5", "http"]

# auth (optional, proxy authentication)
#
# Configure shared credentials here and enable auth per listener.
# When auth is omitted, no authentication is required (default).
#
# auth:
#   users:
#     - username: alice
#       password_env: TUNELO_AUTH_ALICE_PASSWORD
#     # - username: bob
#     #   password: "plain-text-password"   # supported, but prefer password_env
#
# To require auth on a listener:
#   server:
#     listeners:
#       - name: mixed-main
#         kind: mixed
#         listen: "127.0.0.1:7890"
#         protocols: ["socks4a", "socks5", "http"]
#         auth:
#           mode: required
#           realm: Tunelo
#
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
#   - When upstream is set, chain must contain at least 1 proxy endpoint and must not contain duplicate endpoints (otherwise config validation fails).
#   - chain lists proxy hops in order and supports ProxyEndpoint URIs (e.g., socks5://host:port, http://host:port).
#
# Example (enabling the upstream proxy chain):
# upstream:
#   chain:
#     - "socks5://127.0.0.1:9001"
#     - "http://127.0.0.1:9002"

# acl (access control / destination filtering)
#
# Tunelo always denies connections to its own listener addresses (self-connect guard).
#
# Rule evaluation: rules are checked in order; the first matching rule wins.
# If no rule matches, `default` is used.
#
# clients:
#   Controls which incoming proxy clients (source peer IP addresses) are allowed
#   to connect to this tunelo-server listener.
#   Allowed matcher fields: ip, cidr
#
# destinations:
#   Controls which target destinations (the host requested by the client) tunelo
#   is allowed to connect/forward to.
#   Allowed matcher fields: ip, cidr, port, socket, domain, domain_wildcard
#   Destination filtering is applied to the requested destination before connect/resolve.
#
# Rule fields (set exactly one matcher field per rule):
#   action: allow | deny          # required
#   ip: "127.0.0.1"               # optional matcher (client/destination)
#   cidr: "192.168.1.0/24"        # optional matcher (client/destination)
#   port: 443                     # optional matcher (destination)
#   socket: "127.0.0.1:8080"      # optional matcher (destination)
#   domain: "localhost"           # optional matcher (destination, exact)
#   domain_wildcard: "*.example.com" # optional matcher (destination, wildcard)
#
# Examples:
# - action: allow
#   ip: "127.0.0.1"
# - action: allow
#   cidr: "192.168.1.0/24"
# - action: allow
#   port: 443
# - action: allow
#   socket: "127.0.0.1:8080"
# - action: deny
#   domain: "localhost"
# - action: deny
#   domain_wildcard: "*.internal.example"
#
# Example (default deny; only allow ports 80/443, and still deny loopback targets):
# acl:
#   destinations:
#     default: deny
#     rules:
#       - action: deny
#         ip: 127.0.0.1
#       - action: deny
#         ip: "::1"
#       - action: deny
#         domain: localhost
#       - action: allow
#         port: 80
#       - action: allow
#         port: 443
acl:
  clients:
    default: allow
    rules: []
    # - action: allow
    #   ip: 127.0.0.1
    # - action: allow
    #   cidr: 192.168.1.0/24

  destinations:
    default: allow
    rules:
      - action: deny
        ip: 127.0.0.1
      - action: deny
        ip: "::1"
      - action: deny
        domain: localhost
      # - action: deny
      #   cidr: "127.0.0.0/8"
      # - action: allow
      #   port: 80
      # - action: allow
      #   port: 443
      # - action: deny
      #   socket: "10.0.0.1:8080"
      # - action: deny
      #   domain_wildcard: "*.internal.example"
```

> [!NOTE]
> The built-in template is the source of truth. Use `tunelo-server config default` to print the template shipped with your binary.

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

Licensed under either of:

- [Apache License, Version 2.0](LICENSE-APACHE)
- [MIT License](LICENSE-MIT)

at your option.
