use super::CheckTaskConfig;

#[test]
fn default_template_deserializes() {
    let cfg: CheckTaskConfig =
        serde_yaml::from_slice(super::DEFAULT_TASK_YAML).expect("default task yaml should parse");
    assert_eq!(cfg.version, 1);
    assert!(!cfg.targets.is_empty());
    assert!(!cfg.probes.is_empty());
}

#[test]
fn default_round_trip_to_domain() {
    let cfg = CheckTaskConfig::default();
    let domain: tunelo_checker::config::CheckTaskConfig = cfg.into();
    assert_eq!(domain.execution.max_concurrency, 64);
}
