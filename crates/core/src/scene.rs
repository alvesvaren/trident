//! What the canvas draws. Every block kind builds the same primitives, so the browser never
//! needs to know which kind of diagram an item came from.

use serde::Serialize;

use crate::geometry::{Pt, Rect};

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Scene {
    /// Union of every item, in world coordinates.
    pub bounds: Rect,
    /// Drawn in order: containers before their contents.
    pub items: Vec<Item>,
    pub edges: Vec<EdgePath>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Stable across edits that do not rename the item. Pins and edits address items by it.
    pub key: String,
    pub role: Role,
    /// World coordinates.
    pub rect: Rect,
    /// Position relative to the parent container, the coordinates `@pos` uses.
    pub local: Pt,
    pub parent: Option<String>,
    pub outline: Outline,
    pub border: Border,
    pub tone: Tone,
    /// Text positioned relative to `rect`'s origin.
    pub lines: Vec<TextLine>,
    /// Horizontal separator lines, as y offsets from `rect`'s origin.
    pub rules: Vec<f64>,
    pub caps: Caps,
    /// Has an explicit position (`@pos`).
    pub locked: bool,
    /// Created by a reference, never declared.
    pub implicit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Node,
    Group,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Outline {
    Rect { radius: f64 },
    Ellipse,
    Diamond,
    Triangle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum Border {
    Single,
    Double,
}

/// Colour family of an item. The browser maps each tone to theme tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    Class,
    Interface,
    Enum,
    Struct,
    Record,
    Trait,
    Object,
    Shape,
    Group,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct Caps {
    pub movable: bool,
    pub resizable: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct TextLine {
    pub role: TextRole,
    /// Baseline position, relative to the item's origin.
    pub x: f64,
    pub y: f64,
    pub size: f64,
    /// The rendered width, so the canvas never measures text itself.
    pub width: f64,
    pub bold: bool,
    pub anchor: Anchor,
    pub runs: Vec<Run>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum TextRole {
    Stereotype,
    Title,
    Body,
    Label,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum Anchor {
    Start,
    Middle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub text: String,
    pub italic: bool,
    pub underline: Underline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum Underline {
    None,
    Solid,
    Dashed,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct EdgePath {
    pub key: String,
    pub from: String,
    pub to: String,
    /// SVG path data in world coordinates, from the `from` end to the `to` end.
    pub d: String,
    pub line: Line,
    pub start: Head,
    pub end: Head,
    pub label: Option<EdgeLabel>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum Line {
    Solid,
    Dashed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum Head {
    None,
    Arrow,
    RoundedArrow,
    Triangle,
    DiamondFilled,
    DiamondEmpty,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct EdgeLabel {
    /// The label's background box in world coordinates. Text is centred in it.
    pub rect: Rect,
    pub size: f64,
    pub runs: Vec<Run>,
}
