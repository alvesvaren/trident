//! Drives the language features the way an editor does.

use serde_json::{Value, json};
use trident_lsp::Server;

const URI: &str = "trident:///doc-1.trd";

const PROGRAM: &str = "abstract class *Shape* {\n    + area(): number\n}\nclass Circle\nCircle --|> Shape\nCircle --> Ghost\n";

fn open(server: &mut Server, text: &str) {
    server.handle(json!({
        "jsonrpc": "2.0", "method": "textDocument/didOpen",
        "params": { "textDocument": { "uri": URI, "languageId": "trident", "version": 1, "text": text } }
    }));
}

fn request(server: &mut Server, method: &str, params: Value) -> Value {
    let replies = server.handle(json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params }));
    assert_eq!(replies.len(), 1);
    replies[0].clone()
}

fn at(line: u32, character: u32) -> Value {
    json!({ "textDocument": { "uri": URI }, "position": { "line": line, "character": character } })
}

#[test]
fn initialize_advertises_the_language_features() {
    let mut s = Server::new();
    let caps = &request(&mut s, "initialize", json!({ "capabilities": {} }))["result"]["capabilities"];
    for feature in [
        "hoverProvider",
        "definitionProvider",
        "referencesProvider",
        "documentSymbolProvider",
        "foldingRangeProvider",
        "codeActionProvider",
    ] {
        assert!(!caps[feature].is_null(), "{feature}");
    }
    assert_eq!(caps["completionProvider"]["triggerCharacters"], json!(["@", ":"]));
    assert_eq!(caps["renameProvider"]["prepareProvider"], true);
    let legend = &caps["semanticTokensProvider"]["legend"]["tokenTypes"];
    assert_eq!(legend[0], "keyword");
    assert!(legend.as_array().unwrap().contains(&json!("macro")));
    assert_eq!(caps["semanticTokensProvider"]["full"], true);
}

#[test]
fn hover_explains_arrows_and_names() {
    let mut s = Server::new();
    open(&mut s, PROGRAM);
    let arrow = request(&mut s, "textDocument/hover", at(4, 8))["result"].clone();
    assert_eq!(arrow["contents"]["kind"], "markdown");
    assert!(arrow["contents"]["value"].as_str().unwrap().contains("**inheritance**"));
    assert_eq!(arrow["range"]["start"], json!({ "line": 4, "character": 7 }));
    let ghost = request(&mut s, "textDocument/hover", at(5, 14))["result"].clone();
    assert!(ghost["contents"]["value"].as_str().unwrap().contains("Declare it to choose its kind"));
    assert!(request(&mut s, "textDocument/hover", at(1, 6))["result"].is_null());
}

#[test]
fn completion_returns_items_with_docs_and_a_replace_range() {
    let mut s = Server::new();
    open(&mut s, "class A {\n    @\n}\n");
    let items = request(&mut s, "textDocument/completion", at(1, 5))["result"].clone();
    let labels: Vec<&str> = items.as_array().unwrap().iter().map(|i| i["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["@pos", "@width", "@height"]);
    assert_eq!(items[0]["insertTextFormat"], 2);
    assert_eq!(items[0]["textEdit"]["range"]["start"], json!({ "line": 1, "character": 4 }));
    assert!(items[0]["documentation"]["value"].as_str().unwrap().contains("Pins the item"));
}

#[test]
fn definition_and_references_follow_names() {
    let mut s = Server::new();
    open(&mut s, PROGRAM);
    let def = request(&mut s, "textDocument/definition", at(4, 14))["result"].clone();
    assert_eq!(def["uri"], URI);
    assert_eq!(def["range"]["start"], json!({ "line": 0, "character": 16 }));
    let refs = request(
        &mut s,
        "textDocument/references",
        json!({ "textDocument": { "uri": URI }, "position": { "line": 3, "character": 7 }, "context": { "includeDeclaration": true } }),
    )["result"]
        .clone();
    assert_eq!(refs.as_array().unwrap().len(), 3);
}

#[test]
fn rename_returns_edits_or_a_reason() {
    let mut s = Server::new();
    open(&mut s, PROGRAM);
    let prepared = request(&mut s, "textDocument/prepareRename", at(4, 14))["result"].clone();
    assert_eq!(prepared["placeholder"], "Shape");
    let renamed = request(
        &mut s,
        "textDocument/rename",
        json!({ "textDocument": { "uri": URI }, "position": { "line": 4, "character": 14 }, "newName": "Figure" }),
    );
    let edits = renamed["result"]["changes"][URI].as_array().unwrap().clone();
    assert_eq!(edits.len(), 2);
    assert!(edits.iter().all(|e| e["newText"] == "Figure"));
    let refused = request(
        &mut s,
        "textDocument/rename",
        json!({ "textDocument": { "uri": URI }, "position": { "line": 4, "character": 14 }, "newName": "Circle" }),
    );
    assert!(refused["error"]["message"].as_str().unwrap().contains("already declared"));
}

#[test]
fn outline_requests_return_symbols_and_folds() {
    let mut s = Server::new();
    open(&mut s, "%% a\n%% b\ngroup G {\n    class A\n}\n");
    let params = json!({ "textDocument": { "uri": URI } });
    let symbols = request(&mut s, "textDocument/documentSymbol", params.clone())["result"].clone();
    assert_eq!(symbols[0]["name"], "G");
    assert_eq!(symbols[0]["children"][0]["name"], "A");
    let folds = request(&mut s, "textDocument/foldingRange", params)["result"].clone();
    assert_eq!(folds, json!([{ "startLine": 0, "endLine": 1, "kind": "comment" }, { "startLine": 2, "endLine": 4 }]));
}

#[test]
fn semantic_tokens_index_the_advertised_legend() {
    let mut s = Server::new();
    let caps = request(&mut s, "initialize", json!({ "capabilities": {} }))["result"]["capabilities"].clone();
    let legend = caps["semanticTokensProvider"]["legend"]["tokenTypes"].as_array().unwrap().clone();
    let index = |name: &str| legend.iter().position(|t| t == name).unwrap();
    open(&mut s, "class A\n");
    let data = request(&mut s, "textDocument/semanticTokens/full", json!({ "textDocument": { "uri": URI } }))["result"]["data"].clone();
    assert_eq!(data, json!([0, 0, 5, index("type"), 0, 0, 6, 1, index("variable"), 0]));
}

#[test]
fn code_actions_fix_the_diagnostics_at_the_range() {
    let mut s = Server::new();
    open(&mut s, "clas A\n");
    let reply = request(
        &mut s,
        "textDocument/codeAction",
        json!({
            "textDocument": { "uri": URI },
            "range": { "start": { "line": 0, "character": 1 }, "end": { "line": 0, "character": 1 } },
            "context": { "diagnostics": [] }
        }),
    );
    let action = &reply["result"][0];
    assert_eq!(action["kind"], "quickfix");
    assert_eq!(action["diagnostics"][0]["code"], "unknown-keyword");
    assert_eq!(action["edit"]["changes"][URI][0]["newText"], "class");
}

#[test]
fn language_requests_for_unopened_documents_fail_cleanly() {
    let mut s = Server::new();
    assert_eq!(request(&mut s, "textDocument/hover", at(0, 0))["error"]["code"], -32602);
}
