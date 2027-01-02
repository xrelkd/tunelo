//! Scenario: use `/dev/random` as an infinite upstream byte source.
//!
//! Useful for soak tests or throughput experiments where you need incoming
//! bytes without depending on an external network service.

use std::sync::Arc;

use tokio::io::AsyncReadExt;
use tunelo_filter::SimpleFilter;
use tunelo_transport::Transport;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let transport = Transport::dev_random(Arc::new(SimpleFilter::deny_list()));
    let (mut stream, addr) = transport.connect_addr(&"127.0.0.1:8080".parse()?).await?;

    let mut buf = [0_u8; 32];
    let _n = stream.read_exact(&mut buf).await?;
    println!("connected to {addr}");
    println!("read 32 random bytes: {:02x?}", &buf[..8]);
    Ok(())
}
