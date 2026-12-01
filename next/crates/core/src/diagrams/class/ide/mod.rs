//! What an editor asks of a language server, answered from the same parse that draws the
//! diagram. Every function takes the source text and LSP positions, and returns plain data.

mod actions;
mod complete;
mod hover;
mod outline;
mod rename;
mod tokens;

use crate::syntax::text::{LineIndex, Position, Range, Span};

use super::build::{self, Built};
use super::cst::File;
use super::parse;

pub use actions::{CodeAction, code_actions};
pub use complete::{Completion, CompletionKind, Completions, complete};
pub use hover::{Hover, hover};
pub use outline::{DocumentSymbol, FoldKind, FoldingRange, SymbolKind, document_symbols, folding_ranges};
pub use rename::{RenameError, definition, prepare_rename, references, rename, rename_symbol};
pub use tokens::legend;

/// A source file parsed and resolved once, with the conversions every feature needs.
struct Source<'a> {
    src: &'a str,
    index: LineIndex<'a>,
    file: File,
    built: Built,
}

impl<'a> Source<'a> {
    fn new(src: &'a str) -> Self {
        let (file, _) = parse::parse(src);
        let built = build::build(src, &file);
        Self { src, index: LineIndex::new(src), file, built }
    }

    fn offset(&self, pos: Position) -> usize {
        self.index.offset(pos)
    }

    fn range(&self, span: Span) -> Range {
        self.index.range(span)
    }
}

/// Semantic tokens in the LSP delta encoding: five numbers per token, in order of position.
/// The type numbers index [`legend`].
pub fn semantic_tokens(src: &str) -> Vec<u32> {
    let s = Source::new(src);
    let mut data = Vec::new();
    let mut prev = Position { line: 0, character: 0 };
    let mut prev_end = 0;
    for tok in tokens::tokens(src, &s.file) {
        let Some(kind) = tok.what.token_type() else { continue };
        if tok.span.start < prev_end || tok.span.start == tok.span.end {
            continue;
        }
        let pos = s.index.position(tok.span.start);
        let length = tok.span.text(src).encode_utf16().count() as u32;
        let delta_start = if pos.line == prev.line { pos.character - prev.character } else { pos.character };
        let type_index = tokens::TokenType::ALL.iter().position(|t| *t == kind).expect("every type is in the legend");
        data.extend([pos.line - prev.line, delta_start, length, type_index as u32, 0]);
        prev = pos;
        prev_end = tok.span.end;
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decodes semantic tokens into `(line, column, length, type name)`.
    fn decode(src: &str) -> Vec<(u32, u32, u32, &'static str)> {
        let names = legend();
        let (mut line, mut col) = (0, 0);
        semantic_tokens(src)
            .chunks(5)
            .map(|t| {
                line += t[0];
                col = if t[0] == 0 { col + t[1] } else { t[1] };
                (line, col, t[2], names[t[3] as usize])
            })
            .collect()
    }

    #[test]
    fn semantic_tokens_classify_every_part_of_a_declaration_and_relation() {
        let src = "abstract class A \"Lbl\" {\n    @pos: (1, 2)\n}\nA --> B %% hi\n";
        assert_eq!(
            decode(src),
            [
                (0, 0, 8, "modifier"),
                (0, 9, 5, "type"),
                (0, 15, 1, "variable"),
                (0, 17, 5, "string"),
                (1, 4, 4, "macro"),
                (3, 0, 1, "variable"),
                (3, 2, 3, "operator"),
                (3, 6, 1, "variable"),
                (3, 8, 5, "comment"),
            ]
        );
    }

    #[test]
    fn semantic_tokens_cover_groups_headers_and_layout_comments() {
        let src = "classDiagram\n%% note\n@layout: grid\ngroup G {\n}\n";
        assert_eq!(
            decode(src),
            [(0, 0, 12, "keyword"), (1, 0, 7, "comment"), (2, 0, 7, "macro"), (3, 0, 5, "keyword"), (3, 6, 1, "variable")]
        );
    }

    #[test]
    fn semantic_token_columns_count_utf16_units() {
        let src = "class Å \"𝄞\"\n";
        assert_eq!(decode(src)[2], (0, 8, 4, "string"));
    }
}
