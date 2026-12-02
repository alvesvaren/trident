//! The server inside a browser Web Worker, or the Node process the VS Code extension starts.
//! Messages cross as JSON text, which is what the protocol is anyway.

use wasm_bindgen::prelude::*;

use crate::Server;

#[wasm_bindgen]
pub struct WorkerServer {
    server: Server,
}

#[wasm_bindgen]
impl WorkerServer {
    #[wasm_bindgen(constructor)]
    pub fn new() -> WorkerServer {
        console_error_panic_hook::set_once();
        WorkerServer { server: Server::new() }
    }

    /// Takes one JSON-RPC message and returns a JSON array of the messages to send back.
    pub fn handle(&mut self, message: &str) -> String {
        let outgoing = match serde_json::from_str(message) {
            Ok(value) => self.server.handle(value),
            Err(_) => Vec::new(),
        };
        serde_json::to_string(&outgoing).expect("JSON values serialize")
    }
}

impl Default for WorkerServer {
    fn default() -> Self {
        Self::new()
    }
}
