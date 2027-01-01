//! The parts of the benchmark that a board can share with Linux.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub mod coap;
pub mod oscore;
pub mod resend;
pub mod timing;
