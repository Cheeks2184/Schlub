//! Send one request through the Rust client: request JSON on stdin, outcome
//! JSON (one line) on stdout. The S2 gate uses this to run the S1 task through
//! the client exactly as it runs it through the CLI, `stdio` and `mcp`.
//!
//! ```text
//! cargo build --release --example client_run
//! target/release/examples/client_run --schlub target/release/schlub \
//!     --allow-origin http://127.0.0.1:8400 < request.json
//! ```

use std::io::Read;

use schlub::client::{Call, Client};
use serde_json::Value;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let mut args = std::env::args().skip(1);
    let mut schlub = "schlub".to_string();
    let mut allow = Vec::new();
    let mut engine = None;
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| fail(&format!("{a} needs a value")));
        match a.as_str() {
            "--schlub" => schlub = value(),
            "--allow-origin" => allow.push(value()),
            "--engine" => engine = Some(value()),
            other => fail(&format!("unknown argument {other}")),
        }
    }
    let mut input = String::new();
    std::io::stdin().take(1 << 20).read_to_string(&mut input).unwrap_or_else(|e| fail(&e.to_string()));
    let req: Value = serde_json::from_str(&input).unwrap_or_else(|e| fail(&format!("request: {e}")));

    let mut builder = Client::builder(&schlub);
    for o in &allow {
        builder = builder.allow_origin(o);
    }
    if let Some(e) = &engine {
        builder = builder.engine(e);
    }
    let client = builder.spawn().await.unwrap_or_else(|e| fail(&e.to_string()));

    let mut call = Call::new(req["op"].as_str().unwrap_or_default(), req["args"].clone());
    call.id = req["id"].as_str().map(str::to_string);
    call.timeout_ms = req["timeoutMs"].as_u64();
    let outcome = client.call(call).await.unwrap_or_else(|e| fail(&e.to_string()));
    client.close().await.unwrap_or_else(|e| fail(&e.to_string()));
    println!("{}", serde_json::to_string(&outcome).expect("outcome serializes"));
    std::process::exit(outcome.exit_code());
}

fn fail(msg: &str) -> ! {
    eprintln!("client_run: {msg}");
    std::process::exit(2);
}
