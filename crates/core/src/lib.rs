//! The Trident language. Pure functions from source text to data: no protocol, no WASM.

pub mod api;
pub mod diagrams;
pub mod geometry;
mod math;
pub mod scene;
pub mod svg;
pub mod syntax;

pub use api::{Analysis, EditError, EditOp, Pin, SceneOpts};
pub use scene::Scene;
pub use syntax::text::{LineIndex, Position, Range, TextEdit};
use syntax::text::{Span, apply_edits, diff_edits, line_diff};

use diagrams::class;

/// What the editor shows about the source: its diagnostics.
pub fn analyze(src: &str) -> Analysis {
    let index = LineIndex::new(src);
    Analysis { diagnostics: class::diagnostics(src).iter().map(|d| d.located(&index)).collect() }
}

/// The drawing of the source. Lines that fail to parse are left out; the rest still draws.
pub fn scene(src: &str, opts: &SceneOpts) -> Scene {
    class::scene(src, &opts.pins)
}

/// Editor intelligence over class content: hover, completion, navigation, rename, outline,
/// semantic tokens and quick fixes.
pub use class::ide::{
    CodeAction, Completion, CompletionKind, Completions, DocumentSymbol, FoldKind, FoldingRange, Hover, RenameError, SymbolKind,
    code_actions, complete, definition, document_symbols, folding_ranges, hover, legend as semantic_token_legend, prepare_rename,
    references, rename, rename_symbol, semantic_tokens,
};

/// The text edits that perform a canvas action.
pub fn edit(src: &str, op: &EditOp) -> Result<Vec<TextEdit>, EditError> {
    let (file, _) = class::parse::parse(src);
    let index = LineIndex::new(src);
    let edits = match op {
        EditOp::SetRect { key, x, y, w, h } => {
            let natural = (w.is_some() || h.is_some())
                .then(|| class::build::build(src, &file).diagram.node(key).map(class::measure::natural_size))
                .flatten();
            let rect = class::edit::RectEdit { x: *x, y: *y, w: *w, h: *h, natural };
            class::edit::set_rect(src, &file, key, rect).ok_or_else(|| EditError::UnknownKey(key.clone()))?
        }
        EditOp::Unpin { key } => class::edit::unpin(src, &file, key).ok_or_else(|| EditError::UnknownKey(key.clone()))?,
        EditOp::UnpinAll => class::edit::unpin_all(src, &file),
        EditOp::Declare { id, x, y } => class::edit::declare(src, &file, id, *x, *y),
    };
    Ok(edits.into_iter().map(|(span, text)| index.edit(span, text)).collect())
}

/// The edits that put the whole source into canonical form. Only the lines that change are
/// touched, so cursors and undo stay where they are.
pub fn format(src: &str) -> Vec<TextEdit> {
    diff_edits(src, &class::format::format_text(src))
}

/// The edits that format what the user just finished typing. `ch` is `}` or a newline. The
/// edits stay on the lines before the cursor line, so typing is never fought.
pub fn format_on_type(src: &str, pos: Position, ch: &str) -> Vec<TextEdit> {
    let cursor = pos.line as usize;
    let last = match ch {
        "}" => cursor,
        "\n" if cursor > 0 => cursor - 1,
        _ => return Vec::new(),
    };
    let index = LineIndex::new(src);
    // Pressing Enter on an already blank line is intentional spacing, not a finished statement.
    if ch == "\n" && src[index.line_start(last)..index.line_start(cursor)].trim().is_empty() {
        return Vec::new();
    }
    let first = class::format::block_start_line(src, last).unwrap_or(last);
    line_diff(src, &class::format::format_text(src))
        .into_iter()
        .filter(|h| first <= h.lines.start && h.lines.end <= cursor)
        .map(|h| index.edit(Span::new(index.line_start(h.lines.start), index.line_start(h.lines.end)), h.text))
        .collect()
}

/// The edits for a canvas action, with the result formatted: one diff from `src` to the
/// formatted edited text.
pub fn edit_formatted(src: &str, op: &EditOp) -> Result<Vec<TextEdit>, EditError> {
    let edited = apply_edits(src, &edit(src, op)?);
    Ok(diff_edits(src, &class::format::format_text(&edited)))
}
