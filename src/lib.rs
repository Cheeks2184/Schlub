//! Schlub: a Linux-native browser controller for software agents.
//!
//! One typed request contract serves every interface: the one-shot CLI
//! (`schlub run --json`), the persistent subprocess (`schlub stdio`, JSON-RPC),
//! MCP (`schlub mcp`) and the async Rust [`client`]. Each request runs in a
//! fresh, sandboxed, disposable Chromium over a private pipe with strict targeting
//! and honest effect reporting.
//!
//! Module map:
//! * [`protocol`]   – request validation, result types and the operation registry;
//! * [`controller`] – one client lifetime: ledger, session slot, describe;
//! * [`runtime`]    – opening and closing one live browser session;
//! * [`exec`]       – step and batch execution with deadlines and cancellation;
//! * [`ledger`]     – per-lifetime request ledger (idempotent IDs, receipts);
//! * [`compat`]     – browser detection, compatibility manifest, capability checks;
//! * [`adapter`]    – CLI framing, JSON-RPC subprocess and MCP projections;
//! * [`client`]     – async Rust client over the subprocess protocol;
//! * [`doctor`]     – host and browser diagnostics;
//! * [`cleanup`]    – data-root owner records and `schlub cleanup` for proven leftovers;
//! * [`policy`]     – exact-origin grants and URL redaction;
//! * [`boundary`]   – the host boundary required for sites beyond loopback;
//! * [`cdp`]        – bounded DevTools protocol transport over the pipe;
//! * [`engine`]     – launch, sandbox verification, teardown;
//! * [`browser`]    – page session, targeting, actions and observations.
//!
//! Stability: the wire contract (`protocol`) is versioned (`v: 1`). The Rust API
//! of the other modules is unstable before 1.0.

pub mod adapter;
pub mod boundary;
pub mod browser;
pub mod cdp;
pub mod cleanup;
pub mod client;
pub mod compat;
pub mod controller;
pub mod doctor;
pub mod engine;
pub mod exec;
pub mod ledger;
pub mod limits;
pub mod policy;
pub mod protocol;
pub mod relay;
pub mod runtime;
pub mod transfer;
