//! Library-level lifecycle checks against a real sandboxed browser: repeated close
//! is idempotent and leaves nothing behind, and a browser killed underneath the
//! controller fails pending work promptly instead of hanging.

use std::sync::Arc;
use std::time::Duration;

use schlub::compat::detect::Choice;
use schlub::engine::process::{become_subreaper, own_children};
use schlub::engine::{Engine, sandbox};
use schlub::policy::OriginPolicy;
use serde_json::json;
use tokio::time::Instant;

/// `SCHLUB_TEST_ENGINE` selects the browser (an installation ID or a path), as
/// `--engine` does; unset means the default search order.
fn engine() -> Choice {
    match std::env::var("SCHLUB_TEST_ENGINE") {
        Ok(v) if !v.is_empty() => Choice::parse(&v).expect("SCHLUB_TEST_ENGINE"),
        _ => Choice::Default,
    }
}

// Both tests share the process-wide subreaper state and count this process's
// children, so they run serially inside one test function.
#[tokio::test(flavor = "current_thread")]
async fn lifecycle() {
    become_subreaper().unwrap();
    repeated_close_is_idempotent().await;
    killed_browser_fails_calls_promptly().await;
}

async fn repeated_close_is_idempotent() {
    let policy = Arc::new(OriginPolicy::default());
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut eng = Engine::launch(&engine(), &policy, deadline).await.expect("launch");
    assert!(eng.sandbox.sandboxed > 0, "renderer sandbox must be observed");
    assert!(eng.product.starts_with("Chrome/") || eng.product.starts_with("HeadlessChrome/"), "{}", eng.product);
    let pid = eng.pid();
    assert!(!own_children().is_empty());
    let first = eng.close().await;
    assert_eq!(first.remaining, 0);
    assert!(first.data_removed);
    assert!(first.graceful, "a healthy browser should exit on Browser.close");
    let second = eng.close().await;
    assert_eq!((second.remaining, second.killed, second.data_removed), (first.remaining, first.killed, first.data_removed));
    assert!(own_children().is_empty(), "children left: {:?}", own_children());
    assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists() || std::fs::read_to_string(format!("/proc/{pid}/stat")).is_err());
}

async fn killed_browser_fails_calls_promptly() {
    let policy = Arc::new(OriginPolicy::default());
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut eng = Engine::launch(&engine(), &policy, deadline).await.expect("launch");
    let ev = sandbox::inspect(eng.pid());
    assert!(ev.sandboxed > 0);
    // SAFETY: killing our own child for the test.
    unsafe { libc::kill(eng.pid(), libc::SIGKILL) };
    let started = Instant::now();
    let r = eng.conn.call("Browser.getVersion", json!({}), None, Instant::now() + Duration::from_secs(10)).await;
    assert!(r.is_err());
    assert!(started.elapsed() < Duration::from_secs(2), "a dead browser must fail calls promptly");
    let c = eng.close().await;
    assert!(!c.graceful);
    assert_eq!(c.remaining, 0);
    assert!(c.data_removed);
    assert!(own_children().is_empty());
}
