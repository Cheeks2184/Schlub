//! Test-only support for Schlub's S1 stage: a loopback fixture site with a
//! server-side ledger, an external grader, independent `/proc` observations and a
//! black-box runner for the `schlub` executable.
//!
//! Nothing in this crate is part of the shipped controller (`publish = false`, and
//! the product depends on it only as a dev-dependency).

pub mod grader;
pub mod procs;
pub mod runner;
pub mod server;

pub use server::{Fixture, FixtureState, Variant};
