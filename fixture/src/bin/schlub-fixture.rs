//! Standalone fixture server for reference runners (Playwright, backend spikes).
//!
//! Prints one JSON line with the allowed origin, denied origin and an admin origin,
//! then serves until stdin closes. The admin listener answers `GET /state` with the
//! ledger as JSON and `POST /reset` to clear it. Reference runners must never point
//! the browser at the admin origin.

use std::sync::Arc;

use schlub_fixture::Fixture;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> std::io::Result<()> {
    let fixture = Arc::new(Fixture::start().await?);
    let admin = TcpListener::bind(("127.0.0.1", 0)).await?;
    let admin_port = admin.local_addr()?.port();
    println!(
        "{}",
        serde_json::json!({
            "allowed": fixture.allowed_origin(),
            "denied": fixture.denied_origin(),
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
