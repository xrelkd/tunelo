use http::StatusCode;

pub const CONNECT_ESTABLISHED: &[u8] = b"HTTP/1.1 200 Connection Established\r\n\r\n";

/// Builds a minimal HTTP/1.1 status line response with an empty body.
///
/// The returned string ends with `\r\n\r\n`.
#[must_use]
pub fn status_line(status: StatusCode) -> String {
    status.canonical_reason().map_or_else(
        || format!("HTTP/1.1 {}\r\n\r\n", status.as_u16()),
        |reason| format!("HTTP/1.1 {} {reason}\r\n\r\n", status.as_u16()),
    )
}

#[cfg(test)]
mod tests {
    use http::StatusCode;

    use super::{CONNECT_ESTABLISHED, status_line};

    #[test]
    fn status_line_uses_canonical_reason() {
        assert_eq!(status_line(StatusCode::BAD_REQUEST), "HTTP/1.1 400 Bad Request\r\n\r\n");
    }

    #[test]
    fn connect_established_has_expected_shape() {
        assert_eq!(CONNECT_ESTABLISHED, b"HTTP/1.1 200 Connection Established\r\n\r\n");
    }
}
