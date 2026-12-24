//! Dedicated server for protocol 14.
//!
//! The Beta 1.7.3 client jar holds no server classes. The rules in this crate come from knowledge of the original
//! server and are not checked against it. What the client sees of them is checked in tools/test_server_session_parity.py.

mod commands;
pub mod lists;
mod player;
pub mod properties;
mod server;
mod session;
mod tracker;
mod worlds;

pub use server::Server;
