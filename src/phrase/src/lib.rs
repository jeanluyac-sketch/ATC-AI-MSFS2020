//! Phraseology, spoken numbers, understanding, readback check and validator. Pure: no clock, I/O or randomness.
//!
//! FAA-EN and DECEA-PT wording has not been checked against the editions in force (V05-04).

mod intercom;
mod numbers;
mod parse;
mod pilot;
mod readback;
mod render;
mod scan;
mod station;
mod tokens;
mod validate;
mod words;

pub use intercom::{PmOrder, hints, parse_intercom};
pub use parse::{CallsignMatch, Intent, ParseCtx, Parsed, parse};
pub use pilot::{PilotRequest, pilot_readback, pilot_request};
pub use readback::{Readback, check_readback};
pub use render::{Notice, RenderCtx, render, render_notice, render_with_altimeter};
pub use station::station_name;
pub use validate::{Reject, validate};

#[cfg(test)]
mod tests;
