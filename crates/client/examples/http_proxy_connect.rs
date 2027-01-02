use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tunelo_base::{HostAddress, ProxyEndpoint};
use tunelo_client::{ProxyClient, Route};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let proxy: ProxyEndpoint = "http://127.0.0.1:3128".parse()?;
    let client = ProxyClient::builder().build(Route::single(proxy));

    let target = HostAddress::new("example.com", 80);
    let mut stream = client.connect_tcp(target).await?;

    let req = b"GET / HTTP/1.0\r\nHost: example.com\r\n\r\n";
    stream.write_all(req).await?;

    let mut buf = Vec::new();
    let _n = stream.read_to_end(&mut buf).await?;
    println!("{}", String::from_utf8_lossy(&buf));
    Ok(())
}
