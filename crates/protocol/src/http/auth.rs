use base64::Engine as _;
use http::header::PROXY_AUTHORIZATION;

/// Parses a `Proxy-Authorization: Basic ...` header value.
///
/// Returns `(username, password)` bytes when the header is present and valid.
#[must_use]
pub fn parse_basic_proxy_authorization(headers: &http::HeaderMap) -> Option<(Vec<u8>, Vec<u8>)> {
    let value = headers.get(PROXY_AUTHORIZATION)?;
    let value = value.to_str().ok()?.trim();

    let (scheme, credentials) = value.split_once(char::is_whitespace)?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    let credentials = credentials.trim();
    if credentials.is_empty() {
        return None;
    }

    let decoded = base64::engine::general_purpose::STANDARD.decode(credentials).ok()?;
    let split_at = decoded.iter().position(|b| *b == b':')?;
    let (user, password_with_colon) = decoded.split_at(split_at);
    let password = password_with_colon.get(1..)?;
    Some((user.to_vec(), password.to_vec()))
}

#[cfg(test)]
mod tests {
    use http::{HeaderMap, HeaderValue, header::PROXY_AUTHORIZATION};

    use super::parse_basic_proxy_authorization;

    #[test]
    fn parses_valid_basic_auth() {
        let mut headers = HeaderMap::new();
        drop(
            headers.insert(PROXY_AUTHORIZATION, HeaderValue::from_static("Basic YWxpY2U6c2VjcmV0")),
        );
        let (user, pass) = parse_basic_proxy_authorization(&headers).unwrap();
        assert_eq!(user, b"alice");
        assert_eq!(pass, b"secret");
    }

    #[test]
    fn parses_basic_auth_case_insensitively() {
        let mut headers = HeaderMap::new();
        drop(
            headers.insert(PROXY_AUTHORIZATION, HeaderValue::from_static("basic YWxpY2U6c2VjcmV0")),
        );
        let (user, pass) = parse_basic_proxy_authorization(&headers).unwrap();
        assert_eq!(user, b"alice");
        assert_eq!(pass, b"secret");
    }

    #[test]
    fn rejects_missing_header() {
        let headers = HeaderMap::new();
        assert!(parse_basic_proxy_authorization(&headers).is_none());
    }

    #[test]
    fn rejects_non_basic_scheme() {
        let mut headers = HeaderMap::new();
        drop(headers.insert(PROXY_AUTHORIZATION, HeaderValue::from_static("Bearer token")));
        assert!(parse_basic_proxy_authorization(&headers).is_none());
    }

    #[test]
    fn rejects_invalid_base64() {
        let mut headers = HeaderMap::new();
        drop(headers.insert(PROXY_AUTHORIZATION, HeaderValue::from_static("Basic not-base64!!!")));
        assert!(parse_basic_proxy_authorization(&headers).is_none());
    }

    #[test]
    fn rejects_missing_colon() {
        let mut headers = HeaderMap::new();
        // "alice" base64
        drop(headers.insert(PROXY_AUTHORIZATION, HeaderValue::from_static("Basic YWxpY2U=")));
        assert!(parse_basic_proxy_authorization(&headers).is_none());
    }

    #[test]
    fn allows_empty_password() {
        let mut headers = HeaderMap::new();
        // "alice:" base64
        drop(headers.insert(PROXY_AUTHORIZATION, HeaderValue::from_static("Basic YWxpY2U6")));
        let (user, pass) = parse_basic_proxy_authorization(&headers).unwrap();
        assert_eq!(user, b"alice");
        assert_eq!(pass, b"");
    }
}
