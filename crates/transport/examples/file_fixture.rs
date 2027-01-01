//! Scenario: use a regular file as a deterministic upstream source.
//!
//! Useful for replaying fixed payloads, local debugging, or integration tests
//! without standing up a real TCP service.

use std::sync::Arc;

use tokio::io::AsyncReadExt;
use tunelo_base::common::HostAddress;
use tunelo_filter::SimpleFilter;
use tunelo_transport::Transport;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let fixture_path = std::env::temp_dir().join("tunelo-transport-fixture.txt");
    std::fs::write(&fixture_path, b"hello from fixture\n")?;

    let transport = Transport::open_device(&fixture_path, Arc::new(SimpleFilter::deny_list()));
    let (mut stream, _addr) = transport.connect(&HostAddress::new("example.com", 80)).await?;

    let mut body = String::new();
    let _n = stream.read_to_string(&mut body).await?;
    print!("{body}");

    drop(std::fs::remove_file(fixture_path));
    Ok(())
}
