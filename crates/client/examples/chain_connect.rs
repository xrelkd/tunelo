use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tunelo_base::{HostAddress, ProxyEndpoint};
use tunelo_client::{ProxyClient, Route};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Outbound upstream proxy chain: client -> proxy1 -> proxy2 -> target
    let hops: Vec<ProxyEndpoint> =
        vec!["socks5://127.0.0.1:1080".parse()?, "http://127.0.0.1:8080".parse()?];
    let route = Route::try_new(hops)?;
    let client = ProxyClient::builder().build(route);

    let target = HostAddress::new("ifconfig.me", 80);
    let mut stream = client.connect_tcp(target).await?;

    let req = b"GET /ip HTTP/1.0\r\nHost: ifconfig.me\r\n\r\n";
    stream.write_all(req).await?;

    let mut buf = String::new();
    let _n = stream.read_to_string(&mut buf).await?;
    println!("{buf}");
    Ok(())
}
