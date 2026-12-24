//! Standalone fixture server for reference runners (Playwright, backend spikes)
//! and the S5 host-boundary gate.
//!
//! Prints one JSON line with the allowed, denied, second and third origins and
//! an admin origin, then serves until stdin closes. `--bind ADDRESS` serves the
//! four sites on ADDRESS instead of loopback (the admin listener stays on
//! 127.0.0.1); `--ports A,D,S,T` fixes their ports (default: any free port). The admin listener answers `GET /state` with the
//! ledger as JSON and `POST /reset` to clear it. Reference runners must never point
//! the browser at the admin origin.

use std::sync::Arc;

use schlub_fixture::Fixture;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut bind: Option<std::net::IpAddr> = None;
    let mut ports = [0u16; 4];
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--bind" => bind = Some(it.next().and_then(|v| v.parse().ok()).expect("--bind needs an IP address")),
            "--ports" => {
                let v: Vec<u16> = it.next().expect("--ports needs A,D,S,T").split(',').map(|p| p.parse().expect("a port")).collect();
                ports = v.try_into().expect("--ports needs four ports");
            }
            other => panic!("unknown option {other:?}"),
        }
    }
    let fixture = Arc::new(match bind {
        Some(ip) => Fixture::start_at(ports.map(|p| std::net::SocketAddr::new(ip, p))).await?,
        None if ports == [0; 4] => Fixture::start().await?,
        None => panic!("--ports needs --bind"),
    });
    let admin = TcpListener::bind(("127.0.0.1", 0)).await?;
    let admin_port = admin.local_addr()?.port();
    println!(
        "{}",
        serde_json::json!({
            "allowed": fixture.allowed_origin(),
            "denied": fixture.denied_origin(),
            "second": fixture.second_origin(),
            "third": fixture.third_origin(),
            "admin": format!("http://127.0.0.1:{admin_port}"),
        })
    );
    let f = fixture.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = admin.accept().await else { continue };
            let f = f.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]);
                let body = if head.starts_with("POST /reset") {
                    f.reset();
                    "{}".to_string()
                } else {
                    serde_json::to_string(&f.snapshot()).unwrap_or_default()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = s.write_all(resp.as_bytes()).await;
            });
        }
    });
    // Serve until the parent closes our stdin.
    let mut sink = Vec::new();
    let _ = tokio::io::stdin().read_to_end(&mut sink).await;
    Ok(())
}
