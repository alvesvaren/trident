//! `trd lsp`: a whole session over stdio.

use serde_json::{Value, json};

use crate::trd_bytes;

fn frame(messages: &[Value]) -> Vec<u8> {
    let mut out = Vec::new();
    for message in messages {
        let body = serde_json::to_vec(message).unwrap();
        out.extend(format!("Content-Length: {}\r\n\r\n", body.len()).bytes());
        out.extend(body);
    }
    out
}

fn unframe(mut bytes: &[u8]) -> Vec<Value> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let end = bytes.windows(4).position(|w| w == b"\r\n\r\n").expect("header end");
        let header = std::str::from_utf8(&bytes[..end]).unwrap();
        let length: usize = header.strip_prefix("Content-Length: ").expect("Content-Length").parse().unwrap();
        let body = &bytes[end + 4..end + 4 + length];
        out.push(serde_json::from_slice(body).unwrap());
        bytes = &bytes[end + 4 + length..];
    }
    out
}

#[test]
fn a_session_initializes_publishes_diagnostics_and_exits() {
    let uri = "file:///tmp/diagram.trd";
    let input = frame(&[
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "capabilities": {} } }),
        json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
        json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
            "textDocument": { "uri": uri, "languageId": "trident", "version": 1, "text": "clas Foo\n" }
        } }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "textDocument/formatting", "params": {
            "textDocument": { "uri": uri }, "options": { "tabSize": 4, "insertSpaces": true }
        } }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "shutdown" }),
        json!({ "jsonrpc": "2.0", "method": "exit" }),
    ]);
    let result = trd_bytes(&["lsp", "--stdio"], &input);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));

    let replies = unframe(&result.stdout);
    assert_eq!(replies[0]["id"], 1);
    assert!(replies[0]["result"]["capabilities"]["documentFormattingProvider"].as_bool().unwrap());
    assert_eq!(replies[1]["method"], "textDocument/publishDiagnostics");
    assert_eq!(replies[1]["params"]["diagnostics"][0]["code"], "unknown-keyword");
    assert_eq!(replies[2]["id"], 2);
    assert!(replies[2]["result"].is_array());
    assert_eq!(replies[3], json!({ "jsonrpc": "2.0", "id": 3, "result": null }));
    assert_eq!(replies.len(), 4);
}

#[test]
fn exit_without_shutdown_fails() {
    let result = trd_bytes(&["lsp"], &frame(&[json!({ "jsonrpc": "2.0", "method": "exit" })]));
    assert_eq!(result.status.code(), Some(1));
}

#[test]
fn invalid_json_gets_a_parse_error() {
    let mut input = b"Content-Length: 5\r\n\r\n{nope".to_vec();
    input.extend(frame(&[json!({ "jsonrpc": "2.0", "id": 1, "method": "shutdown" }), json!({ "jsonrpc": "2.0", "method": "exit" })]));
    let result = trd_bytes(&["lsp"], &input);
    assert!(result.status.success());
    let replies = unframe(&result.stdout);
    assert_eq!(replies[0]["error"]["code"], -32700);
    assert_eq!(replies[1]["id"], 1);
}
