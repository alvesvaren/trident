//! A scene as a standalone SVG document, drawn like `web/src/canvas/SceneSvg.tsx` with
//! `interactive: false`.

use std::fmt::Write;

mod theme;

pub use theme::{Palette, Theme, ToneColors};

use crate::Scene;
use crate::geometry::Rect;
use crate::scene::{Anchor, Border, EdgePath, Head, Item, Line, Outline, Role, Run, TextRole, Underline};

/// Room around the diagram, so borders and markers at the edge are not clipped.
const SCENE_MARGIN: f64 = 40.0;
const DOUBLE_BORDER_INSET: f64 = 4.0;
const GROUP_LABEL_PAD: f64 = 6.0;
/// The family the text is set in. The PNG renderer registers its embedded fonts under it.
pub const FONT_FAMILY: &str = "Fira Code";

pub struct SvgOpts<'a> {
    pub palette: &'a Palette,
    /// Fills the whole image with the canvas colour. Off leaves it transparent.
    pub background: bool,
    /// Marks every movable node and group with what an editor needs to move it: `data-key`,
    /// `data-parent`, its `@pos` as `data-x` and `data-y`, and `data-implicit`.
    pub editable: bool,
}

/// The drawn area plus a margin. One SVG unit is one world pixel.
///
/// `scene.bounds` covers the items only. Edges that bow out around them (parallel edges between
/// two nodes, say) and their labels are added, so nothing is cut off.
pub fn viewport(scene: &Scene) -> Rect {
    let (mut x0, mut y0) = (scene.bounds.x, scene.bounds.y);
    let (mut x1, mut y1) = (scene.bounds.x + scene.bounds.w, scene.bounds.y + scene.bounds.h);
    let mut include = |x: f64, y: f64| {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    };
    for edge in &scene.edges {
        for (x, y) in path_extremes(&edge.d) {
            include(x, y);
        }
        if let Some(label) = &edge.label {
            let r = label.rect;
            include(r.x, r.y);
            include(r.x + r.w, r.y + r.h);
        }
    }
    Rect { x: x0 - SCENE_MARGIN, y: y0 - SCENE_MARGIN, w: x1 - x0 + 2.0 * SCENE_MARGIN, h: y1 - y0 + 2.0 * SCENE_MARGIN }
}

/// The end points of an edge path, and the outermost point of its curve. Edges are one `M x y`
/// followed by an `L x y` or a quadratic `Q cx cy x y`, all absolute.
fn path_extremes(d: &str) -> Vec<(f64, f64)> {
    let nums: Vec<f64> = d.split_whitespace().filter_map(|t| t.parse().ok()).collect();
    let points: Vec<(f64, f64)> = nums.as_chunks::<2>().0.iter().map(|&[x, y]| (x, y)).collect();
    let mut out = vec![];
    match points[..] {
        [p0, c, p2] if d.contains('Q') => {
            out.extend([p0, p2]);
            // Per axis, a quadratic's extremum is at t = (p0 - c) / (p0 - 2c + p2).
            let at = |t: f64| {
                let u = 1.0 - t;
                (u * u * p0.0 + 2.0 * u * t * c.0 + t * t * p2.0, u * u * p0.1 + 2.0 * u * t * c.1 + t * t * p2.1)
            };
            for (a, b, e) in [(p0.0, c.0, p2.0), (p0.1, c.1, p2.1)] {
                let t = (a - b) / (a - 2.0 * b + e);
                if t > 0.0 && t < 1.0 {
                    out.push(at(t));
                }
            }
        }
        _ => out = points,
    }
    out
}

pub fn render(scene: &Scene, opts: &SvgOpts) -> String {
    let view = viewport(scene);
    let p = opts.palette;
    let mut s = String::new();
    let _ = writeln!(
        s,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{x} {y} {w} {h}" font-family="'{FONT_FAMILY}', ui-monospace, monospace">"#,
        x = view.x,
        y = view.y,
        w = view.w,
        h = view.h,
    );
    if opts.background {
        let _ = writeln!(s, r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{}"/>"#, view.x, view.y, view.w, view.h, p.canvas);
    }
    markers(&mut s, p);
    for (i, group) in scene.items.iter().filter(|i| i.role == Role::Group).enumerate() {
        item(&mut s, group, opts, &format!("group-label-{i}"));
    }
    for (i, e) in scene.edges.iter().enumerate() {
        edge(&mut s, e, opts, view, &format!("edge-label-{i}"));
    }
    for node in scene.items.iter().filter(|i| i.role == Role::Node) {
        item(&mut s, node, opts, "");
    }
    s.push_str("</svg>\n");
    s
}

fn marker_id(head: Head) -> Option<&'static str> {
    match head {
        Head::None => None,
        Head::Arrow => Some("head-arrow"),
        Head::RoundedArrow => Some("head-rounded-arrow"),
        Head::Triangle => Some("head-triangle"),
        Head::DiamondFilled => Some("head-diamond-filled"),
        Head::DiamondEmpty => Some("head-diamond-empty"),
    }
}

fn markers(s: &mut String, p: &Palette) {
    let (edge, fill) = (p.edge, p.marker_fill);
    let _ = write!(
        s,
        r#"<defs>
<marker id="head-arrow" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto-start-reverse"><polyline points="1 1, 7 4, 1 7" fill="{fill}" stroke="{edge}" stroke-width="1"/><line x1="0" y1="4" x2="7" y2="4" stroke="{edge}" stroke-width="1"/></marker>
<marker id="head-rounded-arrow" markerWidth="8" markerHeight="8" refX="3" refY="4" orient="auto-start-reverse"><path d="M 1 1 Q 5 4, 1 7" fill="none" stroke="{edge}" stroke-width="1"/></marker>
<marker id="head-triangle" markerWidth="10" markerHeight="9" refX="9" refY="4.5" orient="auto-start-reverse"><polygon points="1 1, 9 4.5, 1 8" fill="{fill}" stroke="{edge}" stroke-width="1"/></marker>
<marker id="head-diamond-filled" markerWidth="13" markerHeight="10" refX="11" refY="5" orient="auto-start-reverse"><polygon points="0 5, 6 1, 12 5, 6 9" fill="{edge}"/></marker>
<marker id="head-diamond-empty" markerWidth="13" markerHeight="10" refX="11" refY="5" orient="auto-start-reverse"><polygon points="0 5, 6 1, 12 5, 6 9" fill="{fill}" stroke="{edge}" stroke-width="1"/></marker>
</defs>
"#
    );
}

fn outline(s: &mut String, outline: Outline, w: f64, h: f64, inset: f64, fill: &str, stroke: &str) {
    let (x0, y0, x1, y1) = (inset, inset, w - inset, h - inset);
    let paint = format!(r#"fill="{fill}" stroke="{stroke}" stroke-width="1""#);
    let _ = match outline {
        Outline::Rect { radius } => {
            writeln!(s, r#"<rect x="{x0}" y="{y0}" width="{}" height="{}" rx="{radius}" {paint}/>"#, x1 - x0, y1 - y0)
        }
        Outline::Ellipse => {
            writeln!(s, r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" {paint}/>"#, w / 2.0, h / 2.0, (x1 - x0) / 2.0, (y1 - y0) / 2.0)
        }
        Outline::Diamond => {
            writeln!(s, r#"<polygon points="{},{y0} {x1},{} {},{y1} {x0},{}" {paint}/>"#, w / 2.0, h / 2.0, w / 2.0, h / 2.0)
        }
        Outline::Triangle => writeln!(s, r#"<polygon points="{},{y0} {x1},{y1} {x0},{y1}" {paint}/>"#, w / 2.0),
    };
}

/// Draws a node or group. `mask_id` names the mask that cuts a group's label out of its border.
fn item(s: &mut String, item: &Item, opts: &SvgOpts, mask_id: &str) {
    let p = opts.palette;
    let Rect { x, y, w, h } = item.rect;
    let colors = p.tone(item.tone);
    let is_group = item.role == Role::Group;
    let fill = if is_group { p.group_bg } else { p.node_bg };
    let label = item.lines.first().filter(|_| is_group);

    let _ = write!(s, r#"<g transform="translate({x}, {y})""#);
    if opts.editable && item.caps.movable {
        let _ = write!(s, r#" data-key="{}" data-x="{}" data-y="{}""#, escape(&item.key), item.local.x, item.local.y);
        if let Some(parent) = &item.parent {
            let _ = write!(s, r#" data-parent="{}""#, escape(parent));
        }
        if item.implicit {
            s.push_str(r#" data-implicit="""#);
        }
    }
    s.push_str(">\n");
    // The editor covers the border behind a group's label with the canvas colour. Here the fill
    // is drawn whole and a mask cuts the label out of the border only, so the label also sits
    // right on a transparent background or a parent group.
    if let Some(label) = label {
        outline(s, item.outline, w, h, 0.0, fill, "none");
        let _ = writeln!(
            s,
            r#"<mask id="{mask_id}" maskUnits="userSpaceOnUse" x="-1" y="-1" width="{}" height="{}"><rect x="-1" y="-1" width="{}" height="{}" fill="white"/><rect x="{}" y="-10" width="{}" height="20" fill="black"/></mask>"#,
            w + 2.0,
            h + 2.0,
            w + 2.0,
            h + 2.0,
            label.x - GROUP_LABEL_PAD,
            label.width + 2.0 * GROUP_LABEL_PAD,
        );
        let _ = writeln!(s, r#"<g mask="url(#{mask_id})">"#);
    }
    outline(s, item.outline, w, h, 0.0, if label.is_some() { "none" } else { fill }, colors.border);
    if item.border == Border::Double {
        outline(s, item.outline, w, h, DOUBLE_BORDER_INSET, "none", colors.border);
    }
    if label.is_some() {
        s.push_str("</g>\n");
    }
    for rule in &item.rules {
        let _ = writeln!(s, r#"<line x1="0" x2="{w}" y1="{rule}" y2="{rule}" stroke="{}" stroke-width="1"/>"#, p.node_rule);
    }
    for line in &item.lines {
        let fill = if line.role == TextRole::Title { colors.title } else { p.text };
        let anchor = match line.anchor {
            Anchor::Start => "start",
            Anchor::Middle => "middle",
        };
        let weight = if line.bold { r#" font-weight="bold""# } else { "" };
        let _ = write!(s, r#"<text x="{}" y="{}" font-size="{}"{weight} text-anchor="{anchor}" fill="{fill}">"#, line.x, line.y, line.size);
        runs(s, &line.runs);
        s.push_str("</text>\n");
    }
    s.push_str("</g>\n");
}

/// Draws an edge and its label. `mask_id` names the mask that cuts the label out of the line.
fn edge(s: &mut String, edge: &EdgePath, opts: &SvgOpts, view: Rect, mask_id: &str) {
    let p = opts.palette;
    s.push_str("<g>\n");
    // On a background the label's box covers the line, and any other edge crossing it, as in the
    // editor. Without one, a box would show, so the label is cut out of its own line instead.
    let cut = edge.label.as_ref().filter(|_| !opts.background);
    if let Some(label) = cut {
        let (v, r) = (view, label.rect);
        let _ = writeln!(
            s,
            r#"<mask id="{mask_id}" maskUnits="userSpaceOnUse" x="{}" y="{}" width="{}" height="{}"><rect x="{}" y="{}" width="{}" height="{}" fill="white"/><rect x="{}" y="{}" width="{}" height="{}" fill="black"/></mask>"#,
            v.x, v.y, v.w, v.h, v.x, v.y, v.w, v.h, r.x, r.y, r.w, r.h,
        );
    }
    let _ = write!(s, r#"<path d="{}" fill="none" stroke="{}" stroke-width="1""#, escape(&edge.d), p.edge);
    if cut.is_some() {
        let _ = write!(s, r#" mask="url(#{mask_id})""#);
    }
    if edge.line == Line::Dashed {
        s.push_str(r#" stroke-dasharray="5 4""#);
    }
    if let Some(id) = marker_id(edge.start) {
        let _ = write!(s, r#" marker-start="url(#{id})""#);
    }
    if let Some(id) = marker_id(edge.end) {
        let _ = write!(s, r#" marker-end="url(#{id})""#);
    }
    s.push_str("/>\n");
    if let Some(label) = &edge.label {
        let r = label.rect;
        if opts.background {
            let _ = writeln!(s, r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{}"/>"#, r.x, r.y, r.w, r.h, p.canvas);
        }
        let _ = write!(
            s,
            r#"<text x="{}" y="{}" font-size="{}" text-anchor="middle" dominant-baseline="central" fill="{}">"#,
            r.x + r.w / 2.0,
            r.y + r.h / 2.0,
            label.size,
            p.text
        );
        runs(s, &label.runs);
        s.push_str("</text>\n");
    }
    s.push_str("</g>\n");
}

fn runs(s: &mut String, runs: &[Run]) {
    for run in runs {
        s.push_str("<tspan");
        if run.italic {
            s.push_str(r#" font-style="italic""#);
        }
        match run.underline {
            Underline::None => {}
            Underline::Solid => s.push_str(r#" text-decoration="underline""#),
            Underline::Dashed => s.push_str(r#" text-decoration="underline" style="text-decoration-style: dashed""#),
        }
        let _ = write!(s, ">{}</tspan>", escape(&run.text));
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}
