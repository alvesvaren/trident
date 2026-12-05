//! Language server for Trident.

mod language;
pub mod server;
#[cfg(target_arch = "wasm32")]
mod svg;
#[cfg(target_arch = "wasm32")]
mod worker;

pub use server::Server;
