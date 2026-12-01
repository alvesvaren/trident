//! The language features: hover, completion, navigation, rename, outline, semantic tokens and
//! quick fixes. Each one hands the document text to `trident-core` and converts the answer.

use std::collections::HashMap;

use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams, CompletionItem, CompletionItemKind, CompletionParams,
    CompletionResponse, CompletionTextEdit, Documentation, DocumentSymbolParams, DocumentSymbolResponse, FoldingRangeKind,
    FoldingRangeParams, GotoDefinitionParams, GotoDefinitionResponse, HoverContents, HoverParams, InsertTextFormat, Location,
    MarkupContent, MarkupKind, PrepareRenameResponse, ReferenceParams, RenameParams, SemanticTokensParams, SemanticTokensLegend,
    SemanticTokenType, TextDocumentPositionParams, TextEdit, Uri, WorkspaceEdit,
};
use serde_json::{Value, json};
use trident_core::{CompletionKind, FoldKind, SymbolKind};

use crate::server::{REQUEST_FAILED, Reply, diagnostic as lsp_diagnostic, parse, range as lsp_range, text_edit as lsp_text_edit, to_value};

pub const HOVER: &str = "textDocument/hover";
pub const COMPLETION: &str = "textDocument/completion";
pub const DEFINITION: &str = "textDocument/definition";
pub const REFERENCES: &str = "textDocument/references";
pub const PREPARE_RENAME: &str = "textDocument/prepareRename";
pub const RENAME: &str = "textDocument/rename";
pub const DOCUMENT_SYMBOL: &str = "textDocument/documentSymbol";
pub const FOLDING_RANGE: &str = "textDocument/foldingRange";
pub const SEMANTIC_TOKENS: &str = "textDocument/semanticTokens/full";
pub const CODE_ACTION: &str = "textDocument/codeAction";

/// The characters that open a completion list on their own.
pub const TRIGGER_CHARACTERS: [&str; 2] = ["@", ":"];

pub fn semantic_legend() -> SemanticTokensLegend {
    SemanticTokensLegend {
        token_types: trident_core::semantic_token_legend().into_iter().map(SemanticTokenType::new).collect(),
        token_modifiers: Vec::new(),
    }
}

/// Answers a language request about an open document, or `None` when `method` is not one.
/// `text_of` finds the text of a document by URI.
pub fn request(method: &str, params: Value, text_of: TextOf) -> Option<Reply> {
    let reply = match method {
        HOVER => hover(params, text_of),
        COMPLETION => completion(params, text_of),
        DEFINITION => definition(params, text_of),
        REFERENCES => references(params, text_of),
        PREPARE_RENAME => prepare_rename(params, text_of),
        RENAME => rename(params, text_of),
        DOCUMENT_SYMBOL => document_symbols(params, text_of),
        FOLDING_RANGE => folding_ranges(params, text_of),
        SEMANTIC_TOKENS => semantic_tokens(params, text_of),
        CODE_ACTION => code_actions(params, text_of),
        _ => return None,
    };
    Some(reply)
}

/// Finds the text of an open document by URI.
type TextOf<'a> = &'a dyn Fn(&Uri) -> Result<&'a str, (i64, String)>;

fn core_position(p: lsp_types::Position) -> trident_core::Position {
    trident_core::Position { line: p.line, character: p.character }
}

fn markdown(value: String) -> MarkupContent {
    MarkupContent { kind: MarkupKind::Markdown, value }
}

fn hover(params: Value, text_of: TextOf) -> Reply {
    let p: HoverParams = parse(params)?;
    let at = p.text_document_position_params;
    let text = text_of(&at.text_document.uri)?;
    to_value(trident_core::hover(text, core_position(at.position)).map(|h| lsp_types::Hover {
        contents: HoverContents::Markup(markdown(h.contents)),
        range: Some(lsp_range(h.range)),
    }))
}

fn completion_kind(kind: CompletionKind) -> CompletionItemKind {
    match kind {
        CompletionKind::Keyword | CompletionKind::Modifier => CompletionItemKind::KEYWORD,
        CompletionKind::Directive => CompletionItemKind::PROPERTY,
        CompletionKind::Snippet => CompletionItemKind::SNIPPET,
        CompletionKind::Operator => CompletionItemKind::OPERATOR,
        CompletionKind::Symbol => CompletionItemKind::CLASS,
        CompletionKind::Value => CompletionItemKind::ENUM_MEMBER,
    }
}

fn completion(params: Value, text_of: TextOf) -> Reply {
    let p: CompletionParams = parse(params)?;
    let at = p.text_document_position;
    let text = text_of(&at.text_document.uri)?;
    let completions = trident_core::complete(text, core_position(at.position));
    let replace = lsp_range(completions.replace);
    let items = completions.items.into_iter().enumerate().map(|(i, item)| CompletionItem {
        label: item.label,
        kind: Some(completion_kind(item.kind)),
        detail: item.detail,
        documentation: Some(Documentation::MarkupContent(markdown(item.documentation))),
        insert_text_format: Some(if item.snippet { InsertTextFormat::SNIPPET } else { InsertTextFormat::PLAIN_TEXT }),
        text_edit: Some(CompletionTextEdit::Edit(TextEdit { range: replace, new_text: item.insert_text })),
        // The order the core listed them in, which puts the likeliest first.
        sort_text: Some(format!("{i:04}")),
        ..Default::default()
    });
    to_value(CompletionResponse::Array(items.collect()))
}

fn definition(params: Value, text_of: TextOf) -> Reply {
    let p: GotoDefinitionParams = parse(params)?;
    let at = p.text_document_position_params;
    let text = text_of(&at.text_document.uri)?;
    let found = trident_core::definition(text, core_position(at.position));
    to_value(found.map(|range| GotoDefinitionResponse::Scalar(Location { uri: at.text_document.uri, range: lsp_range(range) })))
}

fn references(params: Value, text_of: TextOf) -> Reply {
    let p: ReferenceParams = parse(params)?;
    let at = p.text_document_position;
    let text = text_of(&at.text_document.uri)?;
    let ranges = trident_core::references(text, core_position(at.position), p.context.include_declaration);
    let locations: Vec<Location> =
        ranges.into_iter().map(|r| Location { uri: at.text_document.uri.clone(), range: lsp_range(r) }).collect();
    to_value(locations)
}

fn prepare_rename(params: Value, text_of: TextOf) -> Reply {
    let p: TextDocumentPositionParams = parse(params)?;
    let text = text_of(&p.text_document.uri)?;
    to_value(trident_core::prepare_rename(text, core_position(p.position)).map(|(range, placeholder)| {
        PrepareRenameResponse::RangeWithPlaceholder { range: lsp_range(range), placeholder }
    }))
}

fn rename(params: Value, text_of: TextOf) -> Reply {
    let p: RenameParams = parse(params)?;
    let at = p.text_document_position;
    let text = text_of(&at.text_document.uri)?;
    let edits = trident_core::rename(text, core_position(at.position), &p.new_name).map_err(|e| (REQUEST_FAILED, e.to_string()))?;
    to_value(workspace_edit(at.text_document.uri, edits))
}

fn workspace_edit(uri: Uri, edits: Vec<trident_core::TextEdit>) -> WorkspaceEdit {
    // `WorkspaceEdit` keys changes by `Uri`, which clippy flags because it caches internally.
    #[allow(clippy::mutable_key_type)]
    let changes = HashMap::from([(uri, edits.into_iter().map(lsp_text_edit).collect())]);
    WorkspaceEdit { changes: Some(changes), ..Default::default() }
}

fn symbol_kind(kind: SymbolKind) -> lsp_types::SymbolKind {
    use trident_core::diagrams::class::vocab::NodeKind;
    match kind {
        SymbolKind::Group => lsp_types::SymbolKind::NAMESPACE,
        SymbolKind::Node(NodeKind::Class) => lsp_types::SymbolKind::CLASS,
        SymbolKind::Node(NodeKind::Interface | NodeKind::Trait) => lsp_types::SymbolKind::INTERFACE,
        SymbolKind::Node(NodeKind::Enum) => lsp_types::SymbolKind::ENUM,
        SymbolKind::Node(NodeKind::Struct | NodeKind::Record) => lsp_types::SymbolKind::STRUCT,
        SymbolKind::Node(NodeKind::Object) => lsp_types::SymbolKind::OBJECT,
        SymbolKind::Node(
            NodeKind::Node | NodeKind::Rectangle | NodeKind::Circle | NodeKind::Diamond | NodeKind::Triangle,
        ) => lsp_types::SymbolKind::VARIABLE,
    }
}

#[allow(deprecated)] // `DocumentSymbol` still has the deprecated field, and it must be set.
fn document_symbol(s: trident_core::DocumentSymbol) -> lsp_types::DocumentSymbol {
    lsp_types::DocumentSymbol {
        name: s.name,
        detail: Some(s.detail),
        kind: symbol_kind(s.kind),
        tags: None,
        deprecated: None,
        range: lsp_range(s.range),
        selection_range: lsp_range(s.selection_range),
        children: Some(s.children.into_iter().map(document_symbol).collect()),
    }
}

fn document_symbols(params: Value, text_of: TextOf) -> Reply {
    let p: DocumentSymbolParams = parse(params)?;
    let text = text_of(&p.text_document.uri)?;
    to_value(DocumentSymbolResponse::Nested(trident_core::document_symbols(text).into_iter().map(document_symbol).collect()))
}

fn folding_ranges(params: Value, text_of: TextOf) -> Reply {
    let p: FoldingRangeParams = parse(params)?;
    let text = text_of(&p.text_document.uri)?;
    let ranges: Vec<lsp_types::FoldingRange> = trident_core::folding_ranges(text)
        .into_iter()
        .map(|r| lsp_types::FoldingRange {
            start_line: r.start_line,
            start_character: None,
            end_line: r.end_line,
            end_character: None,
            kind: match r.kind {
                FoldKind::Block => None,
                FoldKind::Comment => Some(FoldingRangeKind::Comment),
            },
            collapsed_text: None,
        })
        .collect();
    to_value(ranges)
}

fn semantic_tokens(params: Value, text_of: TextOf) -> Reply {
    let p: SemanticTokensParams = parse(params)?;
    let text = text_of(&p.text_document.uri)?;
    Ok(json!({ "data": trident_core::semantic_tokens(text) }))
}

fn code_actions(params: Value, text_of: TextOf) -> Reply {
    let p: CodeActionParams = parse(params)?;
    let text = text_of(&p.text_document.uri)?;
    let range = trident_core::Range {
        start: core_position(p.range.start),
        end: core_position(p.range.end),
    };
    let actions: Vec<CodeActionOrCommand> = trident_core::code_actions(text, range)
        .into_iter()
        .map(|a| {
            CodeActionOrCommand::CodeAction(CodeAction {
                title: a.title,
                kind: Some(CodeActionKind::QUICKFIX),
                diagnostics: Some(vec![lsp_diagnostic(a.diagnostic)]),
                edit: Some(workspace_edit(p.text_document.uri.clone(), a.edits)),
                is_preferred: Some(true),
                ..Default::default()
            })
        })
        .collect();
    to_value(actions)
}
