//! The language server, independent of transport: JSON-RPC messages in, messages out. The
//! Web Worker binding and a future stdio binary only move messages to and from [`Server::handle`].

use std::collections::HashMap;

use lsp_types::{
    CodeActionKind, CodeActionOptions, CodeActionProviderCapability, CompletionOptions, Diagnostic, DiagnosticSeverity,
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams, DocumentFormattingParams,
    DocumentOnTypeFormattingOptions, DocumentOnTypeFormattingParams, FoldingRangeProviderCapability, HoverProviderCapability,
    InitializeResult, NumberOrString, OneOf, Position, PositionEncodingKind, PublishDiagnosticsParams, Range, RenameOptions,
    SemanticTokensFullOptions, SemanticTokensOptions, SemanticTokensServerCapabilities, ServerCapabilities,
    ServerInfo, TextDocumentIdentifier, TextDocumentSyncCapability, TextDocumentSyncKind, TextEdit, Uri, WorkspaceEdit,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use trident_core::syntax::diagnostic::Severity;
use trident_core::{EditOp, Pin, Scene, SceneOpts};

use crate::language;

/// Trident's own requests, for the canvas.
pub mod methods {
    /// Params [`super::SceneParams`], result [`super::SceneResult`].
    pub const SCENE: &str = "trident/scene";
    /// Params [`super::CanvasEditParams`], result a `WorkspaceEdit`.
    pub const CANVAS_EDIT: &str = "trident/canvasEdit";
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneParams {
    pub text_document: TextDocumentIdentifier,
    #[serde(default)]
    pub pins: Vec<Pin>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneResult {
    /// The document version the scene was drawn from, so the client can drop stale answers.
    pub version: i32,
    pub scene: Scene,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasEditParams {
    pub text_document: TextDocumentIdentifier,
    pub op: EditOp,
    /// Format the result too, so the reply is one diff from the text to the formatted edit.
    #[serde(default)]
    pub format: bool,
}

const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
pub(crate) const REQUEST_FAILED: i64 = -32803;

struct Document {
    text: String,
    version: i32,
}

#[derive(Default)]
pub struct Server {
    documents: HashMap<Uri, Document>,
}

pub(crate) type Reply = Result<Value, (i64, String)>;

impl Server {
    pub fn new() -> Self {
        Self::default()
    }

    /// Handles one incoming message and returns every message to send back.
    pub fn handle(&mut self, message: Value) -> Vec<Value> {
        let method = message["method"].as_str().unwrap_or_default().to_string();
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        match message.get("id").cloned() {
            Some(id) if !method.is_empty() => {
                let reply = match self.request(&method, params) {
                    Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
                    Err((code, text)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": text } }),
                };
                vec![reply]
            }
            Some(_) => Vec::new(),
            None => self.notification(&method, params),
        }
    }

    fn request(&mut self, method: &str, params: Value) -> Reply {
        match method {
            "initialize" => to_value(initialize_result()),
            "shutdown" => Ok(Value::Null),
            methods::SCENE => {
                let p: SceneParams = parse(params)?;
                let doc = self.document(&p.text_document.uri)?;
                to_value(SceneResult { version: doc.version, scene: trident_core::scene(&doc.text, &SceneOpts { pins: p.pins }) })
            }
            methods::CANVAS_EDIT => {
                let p: CanvasEditParams = parse(params)?;
                let doc = self.document(&p.text_document.uri)?;
                let edits = if p.format {
                    trident_core::edit_formatted(&doc.text, &p.op)
                } else {
                    trident_core::edit(&doc.text, &p.op)
                }
                .map_err(|e| (REQUEST_FAILED, e.to_string()))?;
                // `WorkspaceEdit` keys changes by `Uri`, which clippy flags because it caches internally.
                #[allow(clippy::mutable_key_type)]
                let changes = HashMap::from([(p.text_document.uri, edits.into_iter().map(text_edit).collect())]);
                to_value(WorkspaceEdit { changes: Some(changes), ..Default::default() })
            }
            "textDocument/formatting" => {
                let p: DocumentFormattingParams = parse(params)?;
                let doc = self.document(&p.text_document.uri)?;
                to_value(trident_core::format(&doc.text).into_iter().map(text_edit).collect::<Vec<_>>())
            }
            "textDocument/onTypeFormatting" => {
                let p: DocumentOnTypeFormattingParams = parse(params)?;
                let at = p.text_document_position;
                let doc = self.document(&at.text_document.uri)?;
                let pos = trident_core::Position { line: at.position.line, character: at.position.character };
                to_value(trident_core::format_on_type(&doc.text, pos, &p.ch).into_iter().map(text_edit).collect::<Vec<_>>())
            }
            _ => language::request(method, params, &|uri| self.document(uri).map(|d| d.text.as_str()))
                .unwrap_or_else(|| Err((METHOD_NOT_FOUND, format!("unknown method {method}")))),
        }
    }

    fn notification(&mut self, method: &str, params: Value) -> Vec<Value> {
        let uri = match method {
            "textDocument/didOpen" => {
                let Ok(p) = parse::<DidOpenTextDocumentParams>(params) else { return Vec::new() };
                let doc = p.text_document;
                self.documents.insert(doc.uri.clone(), Document { text: doc.text, version: doc.version });
                doc.uri
            }
            "textDocument/didChange" => {
                let Ok(p) = parse::<DidChangeTextDocumentParams>(params) else { return Vec::new() };
                // Full sync: the last change holds the whole text.
                let Some(change) = p.content_changes.into_iter().last() else { return Vec::new() };
                let uri = p.text_document.uri;
                self.documents.insert(uri.clone(), Document { text: change.text, version: p.text_document.version });
                uri
            }
            "textDocument/didClose" => {
                let Ok(p) = parse::<DidCloseTextDocumentParams>(params) else { return Vec::new() };
                self.documents.remove(&p.text_document.uri);
                return vec![publish(p.text_document.uri, Vec::new(), None)];
            }
            _ => return Vec::new(),
        };
        let doc = &self.documents[&uri];
        let diagnostics = trident_core::analyze(&doc.text).diagnostics.into_iter().map(diagnostic).collect();
        vec![publish(uri.clone(), diagnostics, Some(doc.version))]
    }

    fn document(&self, uri: &Uri) -> Result<&Document, (i64, String)> {
        self.documents.get(uri).ok_or_else(|| (INVALID_PARAMS, format!("{} is not open", uri.as_str())))
    }
}

fn initialize_result() -> InitializeResult {
    InitializeResult {
        capabilities: ServerCapabilities {
            position_encoding: Some(PositionEncodingKind::UTF16),
            text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
            document_formatting_provider: Some(OneOf::Left(true)),
            document_on_type_formatting_provider: Some(DocumentOnTypeFormattingOptions {
                first_trigger_character: "}".into(),
                more_trigger_character: Some(vec!["\n".into()]),
            }),
            hover_provider: Some(HoverProviderCapability::Simple(true)),
            completion_provider: Some(CompletionOptions {
                trigger_characters: Some(language::TRIGGER_CHARACTERS.map(String::from).to_vec()),
                ..Default::default()
            }),
            definition_provider: Some(OneOf::Left(true)),
            references_provider: Some(OneOf::Left(true)),
            rename_provider: Some(OneOf::Right(RenameOptions {
                prepare_provider: Some(true),
                work_done_progress_options: Default::default(),
            })),
            document_symbol_provider: Some(OneOf::Left(true)),
            folding_range_provider: Some(FoldingRangeProviderCapability::Simple(true)),
            semantic_tokens_provider: Some(SemanticTokensServerCapabilities::SemanticTokensOptions(SemanticTokensOptions {
                legend: language::semantic_legend(),
                full: Some(SemanticTokensFullOptions::Bool(true)),
                range: None,
                work_done_progress_options: Default::default(),
            })),
            code_action_provider: Some(CodeActionProviderCapability::Options(CodeActionOptions {
                code_action_kinds: Some(vec![CodeActionKind::QUICKFIX]),
                ..Default::default()
            })),
            ..Default::default()
        },
        server_info: Some(ServerInfo { name: "trident".into(), version: Some(env!("CARGO_PKG_VERSION").into()) }),
    }
}

pub(crate) fn parse<T: for<'de> Deserialize<'de>>(params: Value) -> Result<T, (i64, String)> {
    serde_json::from_value(params).map_err(|e| (INVALID_PARAMS, e.to_string()))
}

pub(crate) fn to_value(v: impl Serialize) -> Reply {
    Ok(serde_json::to_value(v).expect("protocol types serialize"))
}

fn publish(uri: Uri, diagnostics: Vec<Diagnostic>, version: Option<i32>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "textDocument/publishDiagnostics",
        "params": PublishDiagnosticsParams { uri, diagnostics, version },
    })
}

pub(crate) fn range(r: trident_core::Range) -> Range {
    let pos = |p: trident_core::Position| Position { line: p.line, character: p.character };
    Range { start: pos(r.start), end: pos(r.end) }
}

pub(crate) fn text_edit(e: trident_core::TextEdit) -> TextEdit {
    TextEdit { range: range(e.range), new_text: e.new_text }
}

pub(crate) fn diagnostic(d: trident_core::syntax::diagnostic::LocatedDiagnostic) -> Diagnostic {
    let severity = match d.severity {
        Severity::Error => DiagnosticSeverity::ERROR,
        Severity::Warning => DiagnosticSeverity::WARNING,
        Severity::Info => DiagnosticSeverity::INFORMATION,
    };
    Diagnostic {
        range: range(d.range),
        severity: Some(severity),
        code: Some(NumberOrString::String(d.code.into())),
        source: Some("trident".into()),
        message: d.message,
        ..Default::default()
    }
}
