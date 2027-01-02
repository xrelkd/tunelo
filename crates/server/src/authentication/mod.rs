#[cfg(test)]
mod tests;

use std::{collections::BTreeMap, net::SocketAddr};

use crate::config::{AuthMode, ListenerAuthConfig};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthenticationMethod {
    NoAuthentication,
    UsernamePassword,
}

pub enum Authentication {
    UsernamePassword { user_name: Vec<u8>, password: Vec<u8> },
    Token { token: Vec<u8> },
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AuthenticationManager {
    mode: AuthMode,
    user_list: BTreeMap<Vec<u8>, Vec<u8>>,
    realm: String,
}

impl AuthenticationManager {
    #[inline]
    #[must_use]
    pub fn new() -> Self { Self::default() }

    #[must_use]
    pub fn from_listener_auth(config: &ListenerAuthConfig) -> Self {
        Self {
            mode: config.mode,
            user_list: config.users.clone(),
            realm: if config.realm.is_empty() { "Tunelo".to_owned() } else { config.realm.clone() },
        }
    }

    #[inline]
    #[must_use]
    pub const fn is_required(&self) -> bool { matches!(self.mode, AuthMode::Required) }

    #[inline]
    #[must_use]
    pub fn realm(&self) -> &str { &self.realm }

    #[inline]
    #[must_use]
    pub const fn supported_method(&self, _addr: &SocketAddr) -> AuthenticationMethod {
        match self.mode {
            AuthMode::None => AuthenticationMethod::NoAuthentication,
            AuthMode::Required => AuthenticationMethod::UsernamePassword,
        }
    }

    #[must_use]
    pub fn authenticate(&self, auth: Authentication) -> bool {
        match auth {
            Authentication::UsernamePassword { user_name, password } => {
                self.user_list.get(&user_name).is_some_and(|expected| bytes_eq(expected, &password))
            }
            Authentication::Token { .. } => {
                // TODO: implement token-based authentication
                false
            }
        }
    }
}

fn bytes_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    // Best-effort constant-time comparison without extra dependencies.
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
