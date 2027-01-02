use super::Config;

#[test]
fn default_template_deserializes() {
    let cfg: Config = serde_yaml::from_slice(super::DEFAULT_SERVER_YAML)
        .expect("embedded server yaml should parse");
    assert_eq!(cfg.log.level, "info");
    assert!(cfg.log.emit_journald);
    assert!(!cfg.log.emit_stdout);
    assert!(!cfg.log.emit_stderr);
    assert!(cfg.log.file_path.is_none());
    assert!(!cfg.server.listeners.is_empty());
}

#[test]
fn default_to_domain_works() {
    let cfg = Config::default();
    let domain = cfg.try_into_domain().expect("default config should be valid");
    assert_eq!(domain.listeners.len(), 2);
}

#[test]
fn omitted_upstream_means_direct() {
    let yaml = r#"
server:
  listeners:
    - name: s
      kind: socks
      listen: "127.0.0.1:1080"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let domain = cfg.try_into_domain().unwrap();
    assert!(domain.upstream.is_none());
}

#[test]
fn rejects_empty_upstream_chain_when_configured() {
    let yaml = r#"
server:
  listeners:
    - name: s
      kind: socks
      listen: "127.0.0.1:1080"
upstream:
  chain: []
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("upstream.chain is empty"));
}

#[test]
fn rejects_invalid_upstream_proxy_uri() {
    let yaml = r#"
server:
  listeners:
    - name: s
      kind: socks
      listen: "127.0.0.1:1080"
upstream:
  chain:
    - "not-a-proxy-uri"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("invalid upstream proxy URI"));
}

#[test]
fn rejects_duplicate_upstream_proxy_endpoint() {
    let yaml = r#"
server:
  listeners:
    - name: s
      kind: socks
      listen: "127.0.0.1:1080"
upstream:
  chain:
    - "socks5://127.0.0.1:9001"
    - "socks5://127.0.0.1:9002"
    - "socks5://127.0.0.1:9001"
    - "socks5://127.0.0.1:9003"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("duplicate upstream proxy endpoint"));
    assert!(err.contains("please remove the duplicate and reconfigure upstream.chain"));
}

#[test]
fn rejects_duplicate_listen() {
    let yaml = r#"
server:
  listeners:
    - name: a
      kind: socks
      listen: "127.0.0.1:1080"
    - name: b
      kind: http
      listen: "127.0.0.1:1080"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("duplicate listen address"));
}

#[test]
fn mixed_listener_deserializes_and_maps_to_domain() {
    let yaml = r#"
server:
  listeners:
    - name: mixed-main
      kind: mixed
      listen: "127.0.0.1:7890"
      protocols: ["socks4a", "socks5", "http"]
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let domain = cfg.try_into_domain().unwrap();
    assert_eq!(domain.listeners.len(), 1);
    let l = &domain.listeners[0];
    assert_eq!(l.name, "mixed-main");
    assert_eq!(l.listen, "127.0.0.1:7890".parse().unwrap());
    assert!(l.supports_socks4a());
    assert!(l.supports_socks5());
    assert!(l.supports_http());
}

#[test]
fn allows_multiple_listeners_with_different_protocol_sets() {
    let yaml = r#"
server:
  listeners:
    - name: socks-a
      kind: socks
      listen: "127.0.0.1:1080"
      protocols: ["socks4a", "socks5"]
    - name: socks-b
      kind: socks
      listen: "127.0.0.1:1081"
      protocols: ["socks5"]
    - name: socks-c
      kind: socks
      listen: "127.0.0.1:1082"
      protocols: ["socks4a", "socks5"]
    - name: http-a
      kind: http
      listen: "127.0.0.1:3128"
    - name: http-b
      kind: http
      listen: "127.0.0.1:3129"
    - name: mixed-a
      kind: mixed
      listen: "127.0.0.1:7000"
      protocols: ["socks4a", "socks5", "http"]
    - name: mixed-b
      kind: mixed
      listen: "127.0.0.1:7001"
      protocols: ["socks4a", "socks5", "http"]
    - name: mixed-c
      kind: mixed
      listen: "127.0.0.1:7003"
      protocols: ["socks4a", "socks5", "http"]
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let domain = cfg.try_into_domain().unwrap();
    assert_eq!(domain.listeners.len(), 8);
}

#[test]
fn rejects_duplicate_listen_across_mixed_and_other_kinds() {
    let yaml = r#"
server:
  listeners:
    - name: mixed-main
      kind: mixed
      listen: "127.0.0.1:7890"
      protocols: ["socks4a", "socks5", "http"]
    - name: http-main
      kind: http
      listen: "127.0.0.1:7890"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("duplicate listen address"));
}

#[test]
fn rejects_empty_mixed_protocols() {
    let yaml = r#"
server:
  listeners:
    - name: mixed-main
      kind: mixed
      listen: "127.0.0.1:7890"
      protocols: []
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("protocols must not be empty"));
}

#[test]
fn rejects_http_protocol_in_socks_kind() {
    let yaml = r#"
server:
  listeners:
    - name: socks-main
      kind: socks
      listen: "127.0.0.1:1080"
      protocols: ["socks5", "http"]
"#;
    let err = serde_yaml::from_str::<Config>(yaml).unwrap_err().to_string();
    assert!(err.contains("unknown variant") || err.contains("http"));
}

#[test]
fn default_limits_and_timeouts_are_applied() {
    let cfg = Config::default();
    let domain = cfg.try_into_domain().expect("default config should be valid");
    assert_eq!(domain.limits.max_connections, 1024);
    assert_eq!(domain.limits.max_connections_per_listener, None);
    assert_eq!(domain.timeouts.connect, std::time::Duration::from_secs(10));
    assert_eq!(domain.timeouts.idle, std::time::Duration::from_secs(300));
}

#[test]
fn rejects_zero_max_connections() {
    let yaml = r#"
server:
  limits:
    max_connections: 0
  listeners:
    - name: s
      kind: socks
      listen: "127.0.0.1:1080"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("max_connections"));
}

#[test]
fn rejects_zero_connect_timeout() {
    let yaml = r#"
server:
  timeouts:
    connect_timeout_ms: 0
  listeners:
    - name: s
      kind: socks
      listen: "127.0.0.1:1080"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("connect_timeout_ms"));
}

#[test]
fn rejects_zero_idle_timeout() {
    let yaml = r#"
server:
  timeouts:
    idle_timeout_ms: 0
  listeners:
    - name: s
      kind: socks
      listen: "127.0.0.1:1080"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("idle_timeout_ms"));
}

#[test]
fn acl_config_deserializes_and_maps_to_domain() {
    let yaml = r#"
server:
  listeners:
    - name: s
      kind: socks
      listen: "127.0.0.1:1080"
acl:
  clients:
    default: deny
    rules:
      - action: allow
        cidr: 127.0.0.1/32
      - action: allow
        cidr: 192.168.1.0/24
  destinations:
    default: allow
    rules:
      - action: deny
        cidr: 127.0.0.0/8
      - action: deny
        domain: localhost
      - action: deny
        domain_wildcard: "*.internal.example"
      - action: deny
        port: 25
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let domain = cfg.try_into_domain().unwrap();

    assert_eq!(
        domain.acl.client.check_client_ip("127.0.0.1".parse().unwrap()),
        tunelo_filter::FilterAction::Allow
    );
    assert_eq!(
        domain.acl.client.check_client_ip("10.0.0.1".parse().unwrap()),
        tunelo_filter::FilterAction::Deny
    );
    assert_eq!(
        domain.acl.destination.check_host_address(&tunelo_base::HostAddress::DomainName {
            host: "localhost".to_owned(),
            port: 80,
        }),
        tunelo_filter::FilterAction::Deny
    );
    assert_eq!(
        domain.acl.destination.check_host_address(&tunelo_base::HostAddress::DomainName {
            host: "api.internal.example".to_owned(),
            port: 443,
        }),
        tunelo_filter::FilterAction::Deny
    );
    assert_eq!(
        domain.acl.destination.check_host_address(&tunelo_base::HostAddress::DomainName {
            host: "example.com".to_owned(),
            port: 443,
        }),
        tunelo_filter::FilterAction::Allow
    );
}

#[test]
fn acl_client_default_deny_with_empty_rules_denies_all() {
    let yaml = r#"
server:
  listeners:
    - name: s
      kind: socks
      listen: "127.0.0.1:1080"
acl:
  clients:
    default: deny
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let domain = cfg.try_into_domain().unwrap();
    assert_eq!(
        domain.acl.client.check_client_ip("127.0.0.1".parse().unwrap()),
        tunelo_filter::FilterAction::Deny
    );
}

#[test]
fn acl_rejects_invalid_client_matcher() {
    let yaml = r#"
server:
  listeners:
    - name: s
      kind: socks
      listen: "127.0.0.1:1080"
acl:
  clients:
    default: deny
    rules:
      - action: allow
        cidr: "not-an-ip"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("acl.clients.rules"));
}

#[test]
fn acl_rejects_invalid_destination_matcher() {
    let yaml = r#"
server:
  listeners:
    - name: s
      kind: socks
      listen: "127.0.0.1:1080"
acl:
  destinations:
    rules:
      - action: deny
        socket: "not-a-socket"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("acl.destinations.rules"));
}

#[test]
fn acl_rejects_rule_with_multiple_matchers() {
    let yaml = r#"
server:
  listeners:
    - name: s
      kind: socks
      listen: "127.0.0.1:1080"
acl:
  destinations:
    rules:
      - action: allow
        port: 80
        domain: example.com
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("exactly one matcher field"));
}

#[test]
fn omitted_acl_defaults_to_allow_all() {
    let cfg = Config::default();
    let domain = cfg.try_into_domain().unwrap();
    assert_eq!(
        domain.acl.client.check_client_ip("203.0.113.1".parse().unwrap()),
        tunelo_filter::FilterAction::Allow
    );
    assert_eq!(
        domain.acl.destination.check_host_address(&tunelo_base::HostAddress::DomainName {
            host: "example.com".to_owned(),
            port: 443,
        }),
        tunelo_filter::FilterAction::Allow
    );
}
