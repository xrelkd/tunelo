use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tunelo_server::config as domain;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AuthConfig {
    #[serde(default)]
    pub users: Vec<UserConfig>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UserConfig {
    pub username: String,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub password_env: Option<String>,
}

impl std::fmt::Debug for UserConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UserConfig")
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("password_env", &self.password_env)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum AuthMode {
    #[default]
    None,
    Required,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ListenerAuthConfig {
    #[serde(default)]
    pub mode: AuthMode,
    /// Optional HTTP Basic auth realm. Defaults to "Tunelo".
    #[serde(default)]
    pub realm: Option<String>,
}

impl AuthConfig {
    /// Resolves configured users into a username/password map.
    ///
    /// # Errors
    ///
    /// Returns an error when a user entry is invalid, duplicate, or references
    /// a missing env var.
    pub fn resolve_users(&self) -> Result<BTreeMap<Vec<u8>, Vec<u8>>, String> {
        let mut users = BTreeMap::new();
        for user in &self.users {
            let username = user.username.trim();
            if username.is_empty() {
                return Err("auth.users: username must not be empty".to_owned());
            }
            let password = resolve_password(user, username)?;
            if users.insert(username.as_bytes().to_vec(), password).is_some() {
                return Err(format!("auth.users: duplicate username `{username}`"));
            }
        }
        Ok(users)
    }
}

fn resolve_password(user: &UserConfig, username: &str) -> Result<Vec<u8>, String> {
    match (&user.password, &user.password_env) {
        (Some(_), Some(_)) => Err(format!(
            "auth.users[{username}]: specify exactly one of `password` or `password_env`"
        )),
        (None, None) => {
            Err(format!("auth.users[{username}]: one of `password` or `password_env` is required"))
        }
        (Some(password), None) => {
            if password.is_empty() {
                return Err(format!("auth.users[{username}]: password must not be empty"));
            }
            Ok(password.as_bytes().to_vec())
        }
        (None, Some(env_name)) => {
            let env_name = env_name.trim();
            if env_name.is_empty() {
                return Err(format!("auth.users[{username}]: password_env must not be empty"));
            }
            let value = std::env::var(env_name).map_err(|_| {
                format!("auth.users[{username}]: environment variable `{env_name}` is not set")
            })?;
            if value.is_empty() {
                return Err(format!(
                    "auth.users[{username}]: environment variable `{env_name}` must not be empty"
                ));
            }
            Ok(value.into_bytes())
        }
    }
}

impl ListenerAuthConfig {
    /// Converts to domain auth config using resolved users.
    ///
    /// # Errors
    ///
    /// Returns an error when auth is required but no users are available or
    /// realm is invalid.
    pub fn try_into_domain(
        &self,
        users: &BTreeMap<Vec<u8>, Vec<u8>>,
        listener_name: &str,
    ) -> Result<domain::ListenerAuthConfig, String> {
        let mode = match self.mode {
            AuthMode::None => domain::AuthMode::None,
            AuthMode::Required => domain::AuthMode::Required,
        };

        if mode == domain::AuthMode::Required && users.is_empty() {
            return Err(format!(
                "listener `{listener_name}`: auth.mode=required but no auth.users are configured"
            ));
        }

        let realm = self.realm.clone().unwrap_or_else(|| "Tunelo".to_owned());
        if realm.trim().is_empty() {
            return Err(format!("listener `{listener_name}`: auth.realm must not be empty"));
        }
        if realm.chars().any(|c| c == '"' || c == '\\' || c.is_control()) {
            return Err(format!(
                "listener `{listener_name}`: auth.realm contains invalid characters"
            ));
        }

        Ok(domain::ListenerAuthConfig {
            mode,
            users: if mode == domain::AuthMode::Required { users.clone() } else { BTreeMap::new() },
            realm,
        })
    }
}
