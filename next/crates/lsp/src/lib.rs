//! Language server for Trident.

pub mod server;
#[cfg(target_arch = "wasm32")]
mod worker;

pub use server::Server;
