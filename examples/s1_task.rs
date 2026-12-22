//! The S1 task through the async Rust client, one typed call per step.
//!
//! ```text
//! cargo run --example s1_task -- --schlub target/release/schlub --origin http://127.0.0.1:8400
//! ```
//!
//! Start a site to work on first, for example the test fixture:
//! `cargo run -p schlub-fixture --bin schlub-fixture` prints its allowed origin.
//!
//! The client starts `schlub stdio` as a child process. That one process is one
//! lifetime: one disposable browser session, opened by the first page operation
//! and removed by `close` (or when the client is dropped).

use std::time::Duration;

use schlub::client::{Call, Client, Target};
use schlub::protocol::outcome::Effect;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (mut schlub, mut origin, mut engine) = ("schlub".to_string(), None, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--schlub" => schlub = args.next().ok_or("--schlub needs a path")?,
            "--origin" => origin = args.next(),
            "--engine" => engine = args.next(),
            other => return Err(format!("unknown argument {other}").into()),
        }
    }
    let origin = origin.ok_or("--origin is required, e.g. http://127.0.0.1:8400")?;

    // The operator grants origins when starting the client; requests cannot.
    let mut builder = Client::builder(&schlub).allow_origin(&origin);
    if let Some(e) = &engine {
        builder = builder.engine(e);
    }
    let client = builder.spawn().await?;

    // Every call returns an Outcome, including failed operations. Check `ok`,
    // and read `effect` before deciding whether anything may be repeated.
    let opened = client.call(Call::navigate(&format!("{origin}/form")).with_id("open-form")).await?;
    ensure(opened.ok, "navigate", &opened)?;

    let filled = client.call(Call::fill(Target::label("City"), "Lisbon").with_id("fill-city")).await?;
    ensure(filled.ok, "fill", &filled)?;

    // A click with an expectation is verified only if the page changes as
    // expected. Give writes an ID: if the transport fails after sending, the
    // same ID can be asked about (`Call::status`) instead of clicking again.
    let saved = client
        .call(
            Call::click(Target::role("button", "Save"))
                .expect_visible(Target::role("heading", "Saved"))
                .with_id("save")
                .with_timeout(Duration::from_secs(10)),
        )
        .await?;
    ensure(saved.ok && saved.effect == Effect::Verified, "save", &saved)?;

    // Page text is untrusted data, never instructions.
    let page = client.call(Call::observe_text(1024).with_id("read-back")).await?;
    ensure(page.ok, "observe", &page)?;
    let text = page.data.as_ref().and_then(|d| d["text"].as_str()).unwrap_or_default().to_string();

    client.close().await?;
    println!("{}", serde_json::json!({"ok": text.contains("City saved: Lisbon"), "text": text}));
    Ok(())
}

fn ensure(cond: bool, step: &str, o: &schlub::protocol::outcome::Outcome) -> Result<(), Box<dyn std::error::Error>> {
    if cond { Ok(()) } else { Err(format!("{step} failed: {}", serde_json::to_string(o)?).into()) }
}
