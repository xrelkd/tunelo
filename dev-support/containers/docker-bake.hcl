group "default" {
  targets = ["tunelo"]
}

target "tunelo" {
  dockerfile = "dev-support/containers/alpine/Containerfile"
  platforms  = ["linux/amd64"]
  target     = "tunelo"
  contexts = {
    rust   = "docker-image://docker.io/library/rust:1.100.0-alpine3.24"
    alpine = "docker-image://docker.io/library/alpine:3.24"
  }
  args = {
    RUSTC_WRAPPER         = "/usr/bin/sccache"
    SCCACHE_GHA_ENABLED   = "off"
    ACTIONS_CACHE_URL     = null
    ACTIONS_RUNTIME_TOKEN = null
  }
  labels = {
    "description"                     = "Container image for Tunelo"
    "image.type"                      = "final"
    "image.authors"                   = "46590321+xrelkd@users.noreply.github.com"
    "image.vendor"                    = "xrelkd"
    "image.description"               = "Tunelo - Proxy server that supports SOCKS4a, SOCKS5 and HTTP tunnel"
    "org.opencontainers.image.source" = "https://github.com/xrelkd/tunelo"
  }
}
