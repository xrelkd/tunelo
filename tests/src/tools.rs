use std::{
    net::SocketAddr,
    process::{Command, Output},
};

#[must_use]
pub fn command_available(program: &str) -> bool {
    Command::new(program).arg("--version").output().is_ok_and(|o| o.status.success())
}

#[must_use]
pub fn curl_available() -> bool { command_available("curl") }

/// Runs `curl` with the given arguments and returns the output.
///
/// # Panics
///
/// Panics if `curl` cannot be executed.
#[must_use]
pub fn run_curl(args: &[&str]) -> Output {
    Command::new("curl").args(args).output().expect("run curl")
}

/// Runs curl and asserts success, returning stdout as UTF-8 string.
///
/// # Panics
///
/// Panics if curl fails or stdout is not UTF-8.
#[must_use]
pub fn curl_stdout(args: &[&str]) -> String {
    let out = run_curl(args);
    assert!(
        out.status.success(),
        "curl failed\nargs: {args:?}\nstatus: {}\nstdout: {}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("curl stdout utf8")
}

/// Runs curl and asserts success, returning raw stdout bytes.
///
/// # Panics
///
/// Panics if curl fails.
#[must_use]
pub fn curl_stdout_bytes(args: &[&str]) -> Vec<u8> {
    let out = run_curl(args);
    assert!(
        out.status.success(),
        "curl failed\nargs: {args:?}\nstatus: {}\nstdout: {}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

#[must_use]
pub fn http_proxy_url(addr: SocketAddr) -> String { format!("http://{addr}") }

#[must_use]
pub fn socks5_proxy_url(addr: SocketAddr) -> String { format!("socks5h://{addr}") }
