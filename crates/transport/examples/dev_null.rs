//! Scenario: use `/dev/null` as a dummy upstream.
//!
//! Useful for smoke-testing connect/relay plumbing when you only care that the
//! pipeline is wired correctly and upstream reads return EOF immediately.

use std::sync::Arc;

use tokio::io::AsyncReadExt;
use tunelo_filter::SimpleFilter;
use tunelo_transport::Transport;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let transport = Transport::dev_null(Arc::new(SimpleFilter::deny_list()));

    let (mut stream, addr) = transport.connect_addr(&"127.0.0.1:9".parse()?).await?;
    let mut buf = [0_u8; 32];
    let n = stream.read(&mut buf).await?;

    println!("connected to {addr}");
    println!("read {n} bytes from /dev/null (EOF means upstream closed immediately)");
    Ok(())
}
