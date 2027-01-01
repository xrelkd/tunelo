use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tunelo_base::common::{HostAddress, ProxyHost};
use tunelo_client::{ProxyClient, ProxyRoute};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let proxy: ProxyHost = "http://127.0.0.1:8080".parse()?;
    let client = ProxyClient::builder().build(ProxyRoute::single(proxy));

    let target = HostAddress::new("example.com", 80);
    let mut stream = client.connect_tcp(target).await?;

    let req = b"GET / HTTP/1.0\r\nHost: example.com\r\n\r\n";
    stream.write_all(req).await?;

    let mut buf = Vec::new();
    let _n = stream.read_to_end(&mut buf).await?;
    println!("{}", String::from_utf8_lossy(&buf));
    Ok(())
}
