//! Schlub: a Linux-native browser controller for software agents.
//!
//! Stage S1 provides one disposable job per process: `schlub run --json` reads a
//! bounded batch from stdin, launches a fresh sandboxed Chromium over a private
//! pipe, performs the steps with strict targeting and honest effect reporting,
//! tears everything down and writes one JSON outcome to stdout.
//!
//! Module map:
//! * [`protocol`] – request validation and result types (the wire contract);
//! * [`policy`]   – exact-origin grants and URL redaction;
//! * [`cdp`]      – bounded DevTools protocol transport over the pipe;
//! * [`engine`]   – engine discovery, launch, sandbox verification, teardown;
//! * [`browser`]  – page session, targeting, actions and observations;
//! * [`job`]      – the one-shot batch executor.
//!
//! The library exists so the CLI and future adapters share one implementation; its
//! API is not stable before S2.

pub mod browser;
pub mod cdp;
pub mod engine;
pub mod job;
pub mod limits;
pub mod policy;
pub mod protocol;
