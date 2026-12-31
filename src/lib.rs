//! The same lightweight router used in the CLI, proxy and Consilium.
//!
//! An app embeds the question engine alone with `default-features = false`.
#[cfg(feature = "app")]
pub mod agent;
pub mod harness;
#[cfg(feature = "app")]
pub mod mcp;
#[cfg(feature = "app")]
pub mod retrieval;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
