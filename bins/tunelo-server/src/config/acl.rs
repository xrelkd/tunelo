use serde::{Deserialize, Serialize};
use tunelo_filter::{AclFilter, AclMatcher, AclRule, FilterAction};
use tunelo_server::config as domain;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AclConfig {
    #[serde(default)]
    pub clients: ClientAclConfig,
    #[serde(default)]
    pub destinations: DestinationAclConfig,
}

impl AclConfig {
    /// Converts this config into the runtime ACL config.
    ///
    /// # Errors
    ///
    /// Returns an error when any ACL rule is invalid.
    pub fn try_into_domain(self) -> Result<domain::AclConfig, String> {
        Ok(domain::AclConfig {
            client: self.clients.try_into_domain()?,
            destination: self.destinations.try_into_domain()?,
        })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClientAclConfig {
    #[serde(default = "default_client_default_action")]
    pub default: AclActionConfig,
    #[serde(default)]
    pub rules: Vec<AclRuleConfig>,
}

const fn default_client_default_action() -> AclActionConfig { AclActionConfig::Allow }

impl Default for ClientAclConfig {
    fn default() -> Self { Self { default: default_client_default_action(), rules: Vec::new() } }
}

impl ClientAclConfig {
    fn try_into_domain(self) -> Result<AclFilter, String> {
        let rules = self
            .rules
            .into_iter()
            .map(AclRuleConfig::try_into_domain_client)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(AclFilter::new(self.default.into(), rules))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DestinationAclConfig {
    #[serde(default = "default_destination_default_action")]
    pub default: AclActionConfig,
    #[serde(default)]
    pub rules: Vec<AclRuleConfig>,
}

const fn default_destination_default_action() -> AclActionConfig { AclActionConfig::Allow }

impl Default for DestinationAclConfig {
    fn default() -> Self {
        Self { default: default_destination_default_action(), rules: Vec::new() }
    }
}

impl DestinationAclConfig {
    fn try_into_domain(self) -> Result<AclFilter, String> {
        let rules = self
            .rules
            .into_iter()
            .map(AclRuleConfig::try_into_domain_destination)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(AclFilter::new(self.default.into(), rules))
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum AclActionConfig {
    Allow,
    Deny,
}

impl From<AclActionConfig> for FilterAction {
    fn from(value: AclActionConfig) -> Self {
        match value {
            AclActionConfig::Allow => Self::Allow,
            AclActionConfig::Deny => Self::Deny,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AclRuleConfig {
    pub action: AclActionConfig,
    #[serde(default)]
    pub ip: Option<String>,
    #[serde(default)]
    pub cidr: Option<String>,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub socket: Option<String>,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub domain_wildcard: Option<String>,
}

impl AclRuleConfig {
    fn try_into_domain_client(self) -> Result<AclRule, String> {
        let action = self.action.into();
        let matcher = self.into_matcher("acl.clients.rules")?;
        match &matcher {
            AclMatcher::Ip(_) | AclMatcher::Cidr(_) => Ok(AclRule::new(action, matcher)),
            _ => Err("acl.clients.rules: client ACL rules support only `ip` or `cidr` matchers"
                .to_owned()),
        }
    }

    fn try_into_domain_destination(self) -> Result<AclRule, String> {
        let action = self.action.into();
        let matcher = self.into_matcher("acl.destinations.rules")?;
        Ok(AclRule::new(action, matcher))
    }

    fn into_matcher(self, ctx: &str) -> Result<AclMatcher, String> {
        let mut count = 0usize;
        if self.ip.is_some() {
            count += 1;
        }
        if self.cidr.is_some() {
            count += 1;
        }
        if self.port.is_some() {
            count += 1;
        }
        if self.socket.is_some() {
            count += 1;
        }
        if self.domain.is_some() {
            count += 1;
        }
        if self.domain_wildcard.is_some() {
            count += 1;
        }
        if count != 1 {
            return Err(format!(
                "{ctx}: rule must set exactly one matcher field (`ip`, `cidr`, `port`, `socket`, \
                 `domain`, `domain_wildcard`)"
            ));
        }

        if let Some(ip) = self.ip {
            let ip = ip.parse().map_err(|_| format!("{ctx}: invalid ip `{ip}`"))?;
            return Ok(AclMatcher::Ip(ip));
        }
        if let Some(cidr) = self.cidr {
            let cidr = cidr.parse().map_err(|e: String| format!("{ctx}: {e}"))?;
            return Ok(AclMatcher::Cidr(cidr));
        }
        if let Some(port) = self.port {
            if port == 0 {
                return Err(format!("{ctx}: port must be > 0"));
            }
            return Ok(AclMatcher::Port(port));
        }
        if let Some(socket) = self.socket {
            let socket = socket.parse().map_err(|_| format!("{ctx}: invalid socket `{socket}`"))?;
            return Ok(AclMatcher::Socket(socket));
        }
        if let Some(domain) = self.domain {
            let domain = normalize_domain(&domain);
            validate_domain_like(&domain, &domain, ctx)?;
            return Ok(AclMatcher::Domain(domain));
        }
        if let Some(domain_wildcard) = self.domain_wildcard {
            let raw = domain_wildcard;
            let suffix = raw.strip_prefix("*.").unwrap_or(&raw);
            let suffix = normalize_domain(suffix);
            if suffix.is_empty() {
                return Err(format!("{ctx}: invalid domain_wildcard `{raw}`"));
            }
            validate_domain_like(&suffix, &raw, ctx)?;
            return Ok(AclMatcher::DomainWildcard(suffix));
        }

        Err(format!("{ctx}: rule must set exactly one matcher field"))
    }
}

fn normalize_domain(value: &str) -> String {
    value.trim().trim_end_matches('.').to_ascii_lowercase()
}

fn validate_domain_like(domain: &str, original: &str, ctx: &str) -> Result<(), String> {
    if domain.is_empty()
        || domain.contains('/')
        || domain.contains(':')
        || domain.chars().any(char::is_whitespace)
    {
        return Err(format!("{ctx}: invalid domain `{original}`"));
    }
    Ok(())
}
