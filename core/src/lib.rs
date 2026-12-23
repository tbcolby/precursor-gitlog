//! Git Log Viewer core: a `git log` parser, the LAN-import handshake and the
//! screen state machine. No Xous dependencies; the app crate draws, stores
//! and runs the network worker.
//!
//! The device has no git. A log gets here by being sent over the local
//! network (see [`xfer`]) and is then kept in the PDDB as text.

pub mod activity;
pub mod app;
pub mod parse;
pub mod sample;
pub mod xfer;

pub use app::{Action, GitApp, Saved, Screen, Source};
pub use parse::{parse_git_log, Commit};

#[cfg(test)]
mod tests;
