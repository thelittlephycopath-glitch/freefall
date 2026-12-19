//! Rust-native foundations for Freefall's brain migration.
//!
//! This crate is independent of the desktop UI. The existing Python brain and
//! Swift UI remain in place while backend capabilities migrate behind Rust APIs.

pub mod context;
pub mod output;
pub mod permissions;
pub mod provider;

pub mod android_sim;
