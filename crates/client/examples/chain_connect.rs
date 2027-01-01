use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tunelo_base::common::{HostAddress, ProxyHost};
use tunelo_client::{ProxyClient, ProxyRoute};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Outbound upstream proxy chain (A): client -> proxy1 -> proxy2 -> target
    let chain: Vec<ProxyHost> =
        vec!["socks5://127.0.0.1:1080".parse()?, "http://127.0.0.1:8080".parse()?];
    let client = ProxyClient::builder().build(ProxyRoute::chain(chain));

    let target = HostAddress::new("ifconfig.me", 80);
    let mut stream = client.connect_tcp(target).await?;

    let req = b"GET /ip HTTP/1.0\r\nHost: ifconfig.me\r\n\r\n";
    stream.write_all(req).await?;

    let mut buf = String::new();
    let _n = stream.read_to_string(&mut buf).await?;
    println!("{buf}");
    Ok(())
}
