//! Drives the server with the messages an editor sends, and checks what comes back.

use serde_json::{Value, json};
use trident_lsp::Server;

const URI: &str = "trident:///doc-1.trd";

fn open(server: &mut Server, text: &str) -> Vec<Value> {
    server.handle(json!({
        "jsonrpc": "2.0", "method": "textDocument/didOpen",
        "params": { "textDocument": { "uri": URI, "languageId": "trident", "version": 1, "text": text } }
    }))
}

fn request(server: &mut Server, method: &str, params: Value) -> Value {
    let replies = server.handle(json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params }));
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0]["id"], 7);
    replies[0].clone()
}

#[test]
fn initialize_advertises_full_sync_in_utf16() {
    let mut s = Server::new();
    let reply = request(&mut s, "initialize", json!({ "capabilities": {} }));
    assert_eq!(reply["result"]["capabilities"]["textDocumentSync"], 1);
    assert_eq!(reply["result"]["capabilities"]["positionEncoding"], "utf-16");
}

#[test]
fn opening_and_changing_publish_diagnostics() {
    let mut s = Server::new();
    let published = open(&mut s, "class A\nclas B\n");
    assert_eq!(published[0]["method"], "textDocument/publishDiagnostics");
    let diags = &published[0]["params"]["diagnostics"];
    assert_eq!(diags[0]["code"], "unknown-keyword");
    assert_eq!(diags[0]["severity"], 1);
    assert_eq!(diags[0]["range"]["start"], json!({ "line": 1, "character": 0 }));

    let changed = s.handle(json!({
        "jsonrpc": "2.0", "method": "textDocument/didChange",
        "params": { "textDocument": { "uri": URI, "version": 2 }, "contentChanges": [{ "text": "class A\nclass B\n" }] }
    }));
    assert_eq!(changed[0]["params"]["diagnostics"], json!([]));
    assert_eq!(changed[0]["params"]["version"], 2);
}

#[test]
fn scene_draws_the_open_document_with_pins() {
    let mut s = Server::new();
    open(&mut s, "class A\nclass B\nA --> B\n");
    let reply = request(
        &mut s,
        "trident/scene",
        json!({ "textDocument": { "uri": URI }, "pins": [{ "key": "A", "x": 500, "y": 70 }] }),
    );
    let result = &reply["result"];
    assert_eq!(result["version"], 1);
    let a = result["scene"]["items"].as_array().unwrap().iter().find(|i| i["key"] == "A").unwrap();
    assert_eq!(a["rect"]["x"], 500.0);
    assert_eq!(a["locked"], true);
    assert_eq!(result["scene"]["edges"][0]["end"], "arrow");
}

#[test]
fn canvas_edits_come_back_as_workspace_edits() {
    let mut s = Server::new();
    open(&mut s, "class A   %% note\n");
    let reply = request(
        &mut s,
        "trident/canvasEdit",
        json!({ "textDocument": { "uri": URI }, "op": { "type": "SetRect", "key": "A", "x": 10, "y": 20 } }),
    );
    let edits = &reply["result"]["changes"][URI];
    assert_eq!(edits.as_array().unwrap().len(), 2);
    assert_eq!(edits[0]["newText"], " {");

    let missing = request(
        &mut s,
        "trident/canvasEdit",
        json!({ "textDocument": { "uri": URI }, "op": { "type": "SetRect", "key": "Nope", "x": 0, "y": 0 } }),
    );
    assert!(missing["error"]["message"].as_str().unwrap().contains("Nope"));
}

#[test]
fn unknown_requests_get_method_not_found() {
    let mut s = Server::new();
    assert_eq!(request(&mut s, "textDocument/frobnicate", json!({}))["error"]["code"], -32601);
}
