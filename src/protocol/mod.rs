//! Wire contract for S1: one validated batch job in, one typed outcome out.
//! See docs/interface.md for the full planned contract; S1 implements a subset and
//! reports the rest as `unsupported`.

pub mod outcome;
pub mod request;
