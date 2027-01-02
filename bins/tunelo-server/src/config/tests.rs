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

#[test]
fn auth_defaults_to_none() {
    let cfg = Config::default();
    let domain = cfg.try_into_domain().expect("default config should be valid");
    assert!(domain.listeners.iter().all(|l| !l.auth.is_required()));
}

#[test]
fn listener_auth_required_with_password_maps_to_domain() {
    let yaml = r#"
auth:
  users:
    - username: alice
      password: secret
server:
  listeners:
    - name: http-main
      kind: http
      listen: "127.0.0.1:3128"
      auth:
        mode: required
        realm: MyRealm
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let domain = cfg.try_into_domain().unwrap();
    let auth = &domain.listeners[0].auth;
    assert!(auth.is_required());
    assert_eq!(auth.realm, "MyRealm");
    assert_eq!(auth.users.get(b"alice".as_slice()), Some(&b"secret".to_vec()));
}

#[test]
#[expect(unsafe_code, reason = "test mutates process env in isolated nextest process")]
fn listener_auth_required_with_password_env_maps_to_domain() {
    // SAFETY: nextest runs each test in its own process.
    unsafe { std::env::set_var("TUNELO_TEST_AUTH_PASSWORD", "env-secret") };
    let yaml = r#"
auth:
  users:
    - username: alice
      password_env: TUNELO_TEST_AUTH_PASSWORD
server:
  listeners:
    - name: s
      kind: socks
      listen: "127.0.0.1:1080"
      auth:
        mode: required
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let domain = cfg.try_into_domain().unwrap();
    let auth = &domain.listeners[0].auth;
    assert!(auth.is_required());
    assert_eq!(auth.users.get(b"alice".as_slice()), Some(&b"env-secret".to_vec()));
    unsafe { std::env::remove_var("TUNELO_TEST_AUTH_PASSWORD") };
}

#[test]
fn rejects_required_auth_without_users() {
    let yaml = r#"
server:
  listeners:
    - name: http-main
      kind: http
      listen: "127.0.0.1:3128"
      auth:
        mode: required
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("no auth.users are configured"));
}

#[test]
fn rejects_duplicate_auth_usernames() {
    let yaml = r#"
auth:
  users:
    - username: alice
      password: one
    - username: alice
      password: two
server:
  listeners:
    - name: http-main
      kind: http
      listen: "127.0.0.1:3128"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("duplicate username"));
}

#[test]
fn rejects_auth_user_without_password_source() {
    let yaml = r#"
auth:
  users:
    - username: alice
server:
  listeners:
    - name: http-main
      kind: http
      listen: "127.0.0.1:3128"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("password"));
}

#[test]
fn rejects_auth_user_with_both_password_sources() {
    let yaml = r#"
auth:
  users:
    - username: alice
      password: one
      password_env: SOME_ENV
server:
  listeners:
    - name: http-main
      kind: http
      listen: "127.0.0.1:3128"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("exactly one"));
}

#[test]
fn rejects_empty_auth_username() {
    let yaml = r#"
auth:
  users:
    - username: "   "
      password: secret
server:
  listeners:
    - name: http-main
      kind: http
      listen: "127.0.0.1:3128"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("username must not be empty"));
}

#[test]
fn rejects_invalid_auth_realm() {
    let yaml = r#"
auth:
  users:
    - username: alice
      password: secret
server:
  listeners:
    - name: http-main
      kind: http
      listen: "127.0.0.1:3128"
      auth:
        mode: required
        realm: "bad\"realm"
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("realm"));
}
