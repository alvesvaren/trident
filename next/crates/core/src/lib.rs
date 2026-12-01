//! The Trident language. Pure functions from source text to data: no protocol, no WASM.

pub mod api;
pub mod diagrams;
pub mod geometry;
pub mod scene;
pub mod syntax;

pub use api::{Analysis, EditError, EditOp, Pin, SceneOpts};
pub use scene::Scene;
pub use syntax::text::{LineIndex, Position, Range, TextEdit};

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

/// The text edits that perform a canvas action.
pub fn edit(src: &str, op: &EditOp) -> Result<Vec<TextEdit>, EditError> {
    let (file, _) = class::parse::parse(src);
    let index = LineIndex::new(src);
    let edits = match op {
        EditOp::SetRect { key, x, y, w, h } => {
            class::edit::set_rect(src, &file, key, *x, *y, *w, *h).ok_or_else(|| EditError::UnknownKey(key.clone()))?
        }
        EditOp::Unpin { key } => class::edit::unpin(src, &file, key).ok_or_else(|| EditError::UnknownKey(key.clone()))?,
        EditOp::UnpinAll => class::edit::unpin_all(src, &file),
        EditOp::Declare { id, x, y } => class::edit::declare(src, &file, id, *x, *y),
    };
    Ok(edits.into_iter().map(|(span, text)| index.edit(span, text)).collect())
}
