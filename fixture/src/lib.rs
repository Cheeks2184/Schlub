//! Test-only support for Schlub's S1 stage: a loopback fixture site with a
//! server-side ledger, an external grader, independent `/proc` observations and a
//! black-box runner for the `schlub` executable.
//!
//! The S3 dynamic page pack (`s3`) lives in the same fixture and records its effects in
//! the same server-side ledger. See `docs/fixtures-s3.md`. The S4b pages (`s4`:
//! tabs, popups, dialogs, history, frames) use the same ledger. The S4c pages
//! (`s4c`: uploads, downloads, printing) record uploads the server itself hashed.
//! The S5 pages (`s5`) use three sites, and every request is logged per site.
//!
//! Nothing in this crate is part of the shipped controller (`publish = false`, and
//! the product depends on it only as a dev-dependency).

pub mod grader;
pub mod procs;
pub mod runner;
pub mod s13b;
pub mod s3;
pub mod s4;
pub mod s4c;
pub mod s5;
pub mod server;

pub use s3::S3Entry;
pub use server::{Fixture, FixtureState, Variant};
