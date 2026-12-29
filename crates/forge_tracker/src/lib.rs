//! Local logging.
//!
//! This crate only writes to log files on the local machine. It must not gain
//! any dependency capable of sending data over the network.

mod log;

pub use log::{Guard, init_tracing};
