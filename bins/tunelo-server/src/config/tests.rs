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
fn rejects_empty_chain() {
    let yaml = r#"
server:
  listeners:
    - name: s
      kind: socks
      listen: "127.0.0.1:1080"
upstream:
  mode: chain
  chain: []
"#;
    let cfg: Config = serde_yaml::from_str(yaml).unwrap();
    let err = cfg.try_into_domain().unwrap_err();
    assert!(err.contains("chain is empty"));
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
