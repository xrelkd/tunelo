use std::fmt;

use serde::{Deserialize, Serialize, de};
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
    pub fn try_into_domain(self) -> Result<AclFilter, String> {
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
    pub fn try_into_domain(self) -> Result<AclFilter, String> {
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AclRuleConfig {
    Allow(String),
    Deny(String),
}

impl AclRuleConfig {
    fn try_into_domain_client(self) -> Result<AclRule, String> {
        let (action, value) = match self {
            Self::Allow(value) => (FilterAction::Allow, value),
            Self::Deny(value) => (FilterAction::Deny, value),
        };
        let matcher =
            AclMatcher::parse_client(&value).map_err(|e| format!("acl.clients.rules: {e}"))?;
        Ok(AclRule::new(action, matcher))
    }

    fn try_into_domain_destination(self) -> Result<AclRule, String> {
        let (action, value) = match self {
            Self::Allow(value) => (FilterAction::Allow, value),
            Self::Deny(value) => (FilterAction::Deny, value),
        };
        let matcher = AclMatcher::parse_destination(&value)
            .map_err(|e| format!("acl.destinations.rules: {e}"))?;
        Ok(AclRule::new(action, matcher))
    }
}

impl<'de> Deserialize<'de> for AclRuleConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        struct RuleVisitor;

        impl<'de> de::Visitor<'de> for RuleVisitor {
            type Value = AclRuleConfig;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a map with a single key `allow` or `deny`")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: de::MapAccess<'de>,
            {
                let key: String = map
                    .next_key()?
                    .ok_or_else(|| de::Error::custom("expected `allow` or `deny`"))?;
                let value: String = map.next_value()?;
                if map.next_key::<String>()?.is_some() {
                    return Err(de::Error::custom("ACL rule must contain exactly one key"));
                }
                match key.as_str() {
                    "allow" => Ok(AclRuleConfig::Allow(value)),
                    "deny" => Ok(AclRuleConfig::Deny(value)),
                    _ => Err(de::Error::custom(format!(
                        "unknown ACL rule action `{key}`, expected `allow` or `deny`"
                    ))),
                }
            }
        }

        deserializer.deserialize_map(RuleVisitor)
    }
}

impl Serialize for AclRuleConfig {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(1))?;
        match self {
            Self::Allow(value) => map.serialize_entry("allow", value)?,
            Self::Deny(value) => map.serialize_entry("deny", value)?,
        }
        map.end()
    }
}
