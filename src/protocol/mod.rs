//! The wire contract: validated requests in, one typed outcome out, and the
//! registry that describes both for discovery, schemas and MCP tools.
//! docs/interface.md is the design reference; operations not implemented yet are
//! recognized and refused as `unsupported`.

pub mod outcome;
pub mod registry;
pub mod request;
