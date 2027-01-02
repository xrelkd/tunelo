use std::{
    collections::BTreeMap,
    net::{IpAddr, Ipv4Addr, SocketAddr},
};

use super::{Authentication, AuthenticationManager, AuthenticationMethod};
use crate::config::{AuthMode, ListenerAuthConfig};

#[test]
fn default_manager_supports_no_authentication() {
    let manager = AuthenticationManager::new();
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1234);
    assert_eq!(manager.supported_method(&addr), AuthenticationMethod::NoAuthentication);
    assert!(!manager.is_required());
}

#[test]
fn username_password_auth_fails_when_no_users_configured() {
    let manager = AuthenticationManager::default();
    let ok = manager.authenticate(Authentication::UsernamePassword {
        user_name: b"user".to_vec(),
        password: b"pass".to_vec(),
    });
    assert!(!ok);
}

#[test]
fn token_auth_returns_false() {
    let manager = AuthenticationManager::new();
    let ok = manager.authenticate(Authentication::Token { token: b"token".to_vec() });
    assert!(!ok);
}

#[test]
fn required_mode_selects_username_password() {
    let manager = AuthenticationManager::from_listener_auth(&ListenerAuthConfig {
        mode: AuthMode::Required,
        users: BTreeMap::from([(b"alice".to_vec(), b"secret".to_vec())]),
        realm: "Tunelo".to_owned(),
    });
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1234);
    assert_eq!(manager.supported_method(&addr), AuthenticationMethod::UsernamePassword);
    assert!(manager.is_required());
}

#[test]
fn username_password_auth_succeeds_for_valid_credentials() {
    let manager = AuthenticationManager::from_listener_auth(&ListenerAuthConfig {
        mode: AuthMode::Required,
        users: BTreeMap::from([(b"alice".to_vec(), b"secret".to_vec())]),
        realm: "Tunelo".to_owned(),
    });
    assert!(manager.authenticate(Authentication::UsernamePassword {
        user_name: b"alice".to_vec(),
        password: b"secret".to_vec(),
    }));
}

#[test]
fn username_password_auth_fails_for_wrong_password() {
    let manager = AuthenticationManager::from_listener_auth(&ListenerAuthConfig {
        mode: AuthMode::Required,
        users: BTreeMap::from([(b"alice".to_vec(), b"secret".to_vec())]),
        realm: "Tunelo".to_owned(),
    });
    assert!(!manager.authenticate(Authentication::UsernamePassword {
        user_name: b"alice".to_vec(),
        password: b"wrong".to_vec(),
    }));
}

#[test]
fn username_password_auth_fails_for_unknown_user() {
    let manager = AuthenticationManager::from_listener_auth(&ListenerAuthConfig {
        mode: AuthMode::Required,
        users: BTreeMap::from([(b"alice".to_vec(), b"secret".to_vec())]),
        realm: "Tunelo".to_owned(),
    });
    assert!(!manager.authenticate(Authentication::UsernamePassword {
        user_name: b"bob".to_vec(),
        password: b"secret".to_vec(),
    }));
}

#[test]
fn default_realm_is_tunelo() {
    let manager = AuthenticationManager::from_listener_auth(&ListenerAuthConfig {
        mode: AuthMode::Required,
        users: BTreeMap::from([(b"alice".to_vec(), b"secret".to_vec())]),
        realm: String::new(),
    });
    assert_eq!(manager.realm(), "Tunelo");
}
