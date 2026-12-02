//! Sizes nodes to fit their text and positions that text. The canvas renders in Fira Code, a
//! monospace font, so a line's width is its character count times one advance.

use crate::geometry::Size;
use crate::scene::{Anchor, Run, TextLine, TextRole, Underline};
use crate::syntax::markup::{StyledSpan, TextStyle, parse_inline, plain_text, runs};

use super::model::Node;
use super::vocab::NodeKind;

/// Fira Code's advance width, as a fraction of the font size: 1200 units on a 1950-unit em, at every weight.
const ADVANCE: f64 = 1200.0 / 1950.0;
const PADDING: f64 = 8.0;
const LINE_HEIGHT: f64 = 14.0;
const STEREOTYPE_SIZE: f64 = 10.0;
const TITLE_SIZE: f64 = 12.0;
const BODY_SIZE: f64 = 11.0;
const SHAPE_LABEL_SIZE: f64 = 12.0;
const MIN_CLASS_WIDTH: f64 = 120.0;
pub const EDGE_LABEL_SIZE: f64 = 11.0;
const EDGE_LABEL_PAD_X: f64 = 4.0;
const EDGE_LABEL_PAD_Y: f64 = 2.0;
const GROUP_LABEL_SIZE: f64 = 11.0;

pub struct Measured {
    pub size: Size,
    pub lines: Vec<TextLine>,
    /// Separator lines, as y offsets from the top.
    pub rules: Vec<f64>,
}

pub fn text_width(text: &str, size: f64) -> f64 {
    text.chars().count() as f64 * size * ADVANCE
}

/// The background box of an edge label.
pub fn edge_label_size(text: &str) -> (f64, f64) {
    (text_width(text, EDGE_LABEL_SIZE) + 2.0 * EDGE_LABEL_PAD_X, EDGE_LABEL_SIZE + 2.0 * EDGE_LABEL_PAD_Y)
}

/// A group's name, drawn over its top border.
pub fn group_label(name: &str) -> TextLine {
    TextLine {
        role: TextRole::Label,
        x: 14.0,
        y: 4.0,
        size: GROUP_LABEL_SIZE,
        width: text_width(name, GROUP_LABEL_SIZE),
        bold: false,
        anchor: Anchor::Start,
        runs: vec![Run { text: name.to_string(), italic: false, underline: Underline::None }],
    }
}

/// The auto-generated size of `node` from its text alone, ignoring any `@width`/`@height`.
pub fn natural_size(node: &Node) -> Size {
    if node.kind.is_shape() { shape(node).size } else { class(node).size }
}

pub fn measure(node: &Node) -> Measured {
    let mut m = if node.kind.is_shape() { shape(node) } else { class(node) };
    m.size = Size::new(node.width.unwrap_or(m.size.w), node.height.unwrap_or(m.size.h));
    if node.kind.is_shape() {
        center_label(&mut m, node.kind);
    }
    m
}

/// The title as styled runs: the label if there is one, else the id, styled by the markup
/// around the name. `abstract` italicises the whole title.
fn title_runs(node: &Node) -> Vec<Run> {
    let base = node.name_style.union(TextStyle { italic: node.modifiers.iter().any(|m| m == "abstract"), ..Default::default() });
    let mut spans = match &node.label {
        Some(label) => parse_inline(label),
        None => vec![StyledSpan { text: node.id.clone(), style: TextStyle::default() }],
    };
    spans.iter_mut().for_each(|s| s.style = s.style.union(base));
    runs(spans)
}

fn runs_width(runs: &[Run], size: f64) -> f64 {
    text_width(&runs.iter().map(|r| r.text.as_str()).collect::<String>(), size)
}

fn class(node: &Node) -> Measured {
    let mut lines = Vec::new();
    let mut rules = Vec::new();
    let mut top = PADDING;
    let mut widest: f64 = 0.0;

    let stereotypes: Vec<String> =
        node.modifiers.iter().map(String::as_str).chain(node.kind.stereotype()).map(|s| format!("«{s}»")).collect();
    if !stereotypes.is_empty() {
        let text = stereotypes.join(" ");
        let width = text_width(&text, STEREOTYPE_SIZE);
        widest = widest.max(width);
        lines.push(TextLine {
            role: TextRole::Stereotype,
            x: 0.0,
            y: top + 10.0,
            size: STEREOTYPE_SIZE,
            width,
            bold: false,
            anchor: Anchor::Middle,
            runs: vec![Run { text, italic: true, underline: Underline::None }],
        });
        top += LINE_HEIGHT;
    }

    let title = title_runs(node);
    let width = runs_width(&title, TITLE_SIZE);
    widest = widest.max(width);
    lines.push(TextLine {
        role: TextRole::Title,
        x: PADDING,
        y: top + 12.0,
        size: TITLE_SIZE,
        width,
        bold: true,
        anchor: Anchor::Start,
        runs: title,
    });
    top += LINE_HEIGHT;
    rules.push(top + LINE_HEIGHT / 2.0);
    top += LINE_HEIGHT;

    for member in &node.body {
        if !member.is_empty() && member.chars().all(|c| c == '-') {
            rules.push(top + LINE_HEIGHT / 2.0);
        } else {
            let spans = parse_inline(member);
            let width = text_width(&plain_text(&spans), BODY_SIZE);
            widest = widest.max(width);
            lines.push(TextLine {
                role: TextRole::Body,
                x: PADDING,
                y: top + 11.0,
                size: BODY_SIZE,
                width,
                bold: false,
                anchor: Anchor::Start,
                runs: runs(spans),
            });
        }
        top += LINE_HEIGHT;
    }

    let size = Size::new((widest + 2.0 * PADDING).max(MIN_CLASS_WIDTH).ceil(), top + PADDING);
    // The stereotype is centred, which needs the final width.
    for line in lines.iter_mut().filter(|l| l.anchor == Anchor::Middle) {
        line.x = size.w / 2.0;
    }
    Measured { size, lines, rules }
}

/// A shape is sized so its label fits inside the drawn outline, not just its bounding box.
fn shape(node: &Node) -> Measured {
    let runs = title_runs(node);
    let text = runs_width(&runs, SHAPE_LABEL_SIZE);
    let size = match node.kind {
        NodeKind::Circle => Size::new((text * 1.3 + 24.0).max(64.0), 44.0),
        NodeKind::Diamond => {
            let w = (text * 1.7 + 24.0).max(72.0);
            Size::new(w, (w * 0.55).max(48.0))
        }
        NodeKind::Triangle => {
            let w = (text * 2.0 + 24.0).max(72.0);
            Size::new(w, (w * 0.7).max(56.0))
        }
        _ => Size::new((text + 32.0).max(64.0), 40.0),
    };
    let line =
        TextLine { role: TextRole::Title, x: 0.0, y: 0.0, size: SHAPE_LABEL_SIZE, width: text, bold: false, anchor: Anchor::Middle, runs };
    Measured { size: Size::new(size.w.ceil(), size.h.ceil()), lines: vec![line], rules: Vec::new() }
}

/// Centres a shape's label in its final size. Triangles put it low, where there is room.
fn center_label(m: &mut Measured, kind: NodeKind) {
    let middle = if kind == NodeKind::Triangle { m.size.h * 0.68 } else { m.size.h / 2.0 };
    for line in &mut m.lines {
        line.x = m.size.w / 2.0;
        line.y = middle + line.size * 0.35;
    }
}
