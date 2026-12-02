//! Static offline lexicons.
//!
//! Coarse terms mirror the Python fallback rules; detailed terms power the
//! deterministic v2 understanding layer. Keeping them as data makes the
//! matchers easy to test and change independently.

mod coarse;
mod detailed;

pub(super) use coarse::*;
pub(super) use detailed::*;
