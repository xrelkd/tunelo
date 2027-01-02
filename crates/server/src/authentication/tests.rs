use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use super::{Authentication, AuthenticationManager, AuthenticationMethod};

#[test]
fn default_manager_supports_no_authentication() {
    let manager = AuthenticationManager::new();
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1234);
    assert_eq!(manager.supported_method(&addr), AuthenticationMethod::NoAuthentication);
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
