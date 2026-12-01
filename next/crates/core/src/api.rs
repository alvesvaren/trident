//! The inputs and outputs of the public functions in `lib.rs`.

use serde::{Deserialize, Serialize};

use crate::syntax::diagnostic::LocatedDiagnostic;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SceneOpts {
    /// Positions that override the source while the user drags, without editing it.
    #[serde(default)]
    pub pins: Vec<Pin>,
}

/// Holds an item at a position relative to its parent, like `@pos`. A size overrides
/// `@width`/`@height` too.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Pin {
    pub key: String,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", tsify(optional))]
    pub w: Option<f64>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", tsify(optional))]
    pub h: Option<f64>,
}

/// A change made on the canvas, turned into source edits by [`crate::edit`].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(tag = "type")]
pub enum EditOp {
    /// Moves an item, and for nodes optionally resizes it, by writing `@pos` (and `@width`/`@height`).
    SetRect {
        key: String,
        x: f64,
        y: f64,
        #[serde(default)]
        #[cfg_attr(feature = "ts", tsify(optional))]
        w: Option<f64>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", tsify(optional))]
        h: Option<f64>,
    },
    /// Removes the `@pos` of one node or group, so layout places it again.
    Unpin { key: String },
    /// Removes every `@pos` in the file.
    UnpinAll,
    /// Turns an implicit node into a declaration pinned at a position.
    Declare { id: String, x: f64, y: f64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Analysis {
    pub diagnostics: Vec<LocatedDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    UnknownKey(String),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::UnknownKey(key) => write!(f, "nothing is declared with the key `{key}`"),
        }
    }
}

impl std::error::Error for EditError {}
