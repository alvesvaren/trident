//! Edge paths between placed items.

use std::collections::HashMap;

use crate::geometry::{Pt, Rect, outline_boundary};
use crate::scene::{EdgeLabel, EdgePath, Head, Outline};
use crate::syntax::markup::{parse_inline, plain_text, runs};

use super::model::{Diagram, Edge};

/// What routing needs to know about one node: where it is and what shape it has.
#[derive(Debug, Clone, Copy)]
pub struct Placement {
    pub rect: Rect,
    pub outline: Outline,
}

/// Distance between the apexes of neighbouring parallel edges.
const PARALLEL_EDGE_SPREAD: f64 = 28.0;
/// How far a line stops short of its end when that end carries a head.
const HEAD_OFFSET: f64 = 5.0;
/// Font size of edge labels.
const LABEL_FONT_SIZE: f64 = 11.0;
/// Fraction of a rectangle's long side along which an edge may slide its attachment point.
const SPINE_LEEWAY: f64 = 0.3;
/// Within this fraction of a rectangle's short side, a boundary point snaps to the corner.
const CORNER_SNAP: f64 = 0.15;
/// Diagonals flatter than this ratio of short to long extent never snap to a corner.
const CORNER_SNAP_MIN_ASPECT: f64 = 0.4;

/// One path per edge, in `diagram.edges` order. `nodes` is indexed by `NodeId.0`, and
/// `label_size` gives the width and height of an edge label's text.
pub fn route(
    diagram: &Diagram,
    nodes: &[Placement],
    label_size: &dyn Fn(&str) -> (f64, f64),
) -> Vec<EdgePath> {
    let bends = parallel_bends(diagram);
    diagram
        .edges
        .iter()
        .enumerate()
        .map(|(index, edge)| route_edge(diagram, nodes, label_size, index, edge, bends[index]))
        .collect()
}

fn route_edge(
    diagram: &Diagram,
    nodes: &[Placement],
    label_size: &dyn Fn(&str) -> (f64, f64),
    index: usize,
    edge: &Edge,
    bend: f64,
) -> EdgePath {
    let (start_head, end_head) = edge.arrow.heads();
    let from = &diagram.nodes[edge.from.0];
    let to = &diagram.nodes[edge.to.0];
    let (start, end) = connection_points(
        nodes[edge.from.0],
        nodes[edge.to.0],
        head_offset(start_head),
        head_offset(end_head),
    );

    // The normal follows node-id order, so A->B and B->A between the same nodes bend apart.
    let (a, b) = if from.id < to.id {
        (start, end)
    } else {
        (end, start)
    };
    let normal = unit_normal(a, b);
    let middle = Pt::new((start.x + end.x) / 2.0, (start.y + end.y) / 2.0);
    // A quadratic curve's apex lies halfway to its control point.
    let control = offset(middle, normal, bend * 2.0);
    let apex = offset(middle, normal, bend);

    let d = if bend == 0.0 {
        format!(
            "M {} {} L {} {}",
            num(start.x),
            num(start.y),
            num(end.x),
            num(end.y)
        )
    } else {
        format!(
            "M {} {} Q {} {} {} {}",
            num(start.x),
            num(start.y),
            num(control.x),
            num(control.y),
            num(end.x),
            num(end.y)
        )
    };

    EdgePath {
        key: format!("e{index}"),
        from: from.id.clone(),
        to: to.id.clone(),
        d,
        line: edge.arrow.line(),
        start: start_head,
        end: end_head,
        label: edge
            .label
            .as_deref()
            .map(|text| label_at(apex, text, label_size)),
    }
}

/// The label's background box centred on `at`, with the text split into styled runs.
fn label_at(at: Pt, markup: &str, label_size: &dyn Fn(&str) -> (f64, f64)) -> EdgeLabel {
    let spans = parse_inline(markup);
    let (w, h) = label_size(&plain_text(&spans));
    EdgeLabel {
        rect: Rect::new(at.x - w / 2.0, at.y - h / 2.0, w, h),
        size: LABEL_FONT_SIZE,
        runs: runs(spans),
    }
}


fn head_offset(head: Head) -> f64 {
    if head == Head::None { 0.0 } else { HEAD_OFFSET }
}

/// How far each edge bows sideways: zero for an edge with no parallel twin, otherwise spread
/// evenly around the straight line in declaration order.
fn parallel_bends(diagram: &Diagram) -> Vec<f64> {
    let mut groups: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (i, e) in diagram.edges.iter().enumerate() {
        groups.entry(pair_key(e)).or_default().push(i);
    }
    let mut bends = vec![0.0; diagram.edges.len()];
    for indices in groups.values() {
        let centre = (indices.len() - 1) as f64 / 2.0;
        for (k, &i) in indices.iter().enumerate() {
            bends[i] = (k as f64 - centre) * PARALLEL_EDGE_SPREAD;
        }
    }
    bends
}

/// The unordered pair of nodes an edge joins.
fn pair_key(edge: &Edge) -> (usize, usize) {
    (edge.from.0.min(edge.to.0), edge.from.0.max(edge.to.0))
}

fn unit_normal(a: Pt, b: Pt) -> Pt {
    let len = (b.x - a.x).hypot(b.y - a.y);
    let len = if len == 0.0 { 1.0 } else { len };
    Pt::new(-(b.y - a.y) / len, (b.x - a.x) / len)
}

fn offset(p: Pt, dir: Pt, by: f64) -> Pt {
    Pt::new(p.x + dir.x * by, p.y + dir.y * by)
}

/// Both ends of the straight line joining two nodes, shortened by the head offsets.
fn connection_points(
    from: Placement,
    to: Placement,
    start_offset: f64,
    end_offset: f64,
) -> (Pt, Pt) {
    let from_centre = from.rect.center();
    let to_centre = to.rect.center();
    let mut anchor_a = anchor(from, to_centre);
    let mut anchor_b = anchor(to, from_centre);
    align_parallel_spines(from, to, &mut anchor_a, &mut anchor_b);

    let mut start = outline_boundary(from.outline, from.rect, anchor_a, anchor_b);
    let mut end = outline_boundary(to.outline, to.rect, anchor_b, anchor_a);
    if is_rect(from.outline) {
        start = snap_to_corner(start, anchor_b, from.rect);
    }
    if is_rect(to.outline) {
        end = snap_to_corner(end, anchor_a, to.rect);
    }

    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let len = dx.hypot(dy);
    if len > 0.0 {
        let dir = Pt::new(dx / len, dy / len);
        start = offset(start, dir, start_offset);
        end = offset(end, dir, -end_offset);
    }
    (start, end)
}

fn is_rect(outline: Outline) -> bool {
    matches!(outline, Outline::Rect { .. })
}

/// Where inside a node its edges aim: the centre, or for rectangles the point of the central
/// spine along the long side that is closest to `other_centre`.
fn anchor(node: Placement, other_centre: Pt) -> Pt {
    let c = node.rect.center();
    if !is_rect(node.outline) {
        return c;
    }
    if node.rect.w > node.rect.h {
        let leeway = node.rect.w * SPINE_LEEWAY;
        Pt::new(other_centre.x.clamp(c.x - leeway, c.x + leeway), c.y)
    } else {
        let leeway = node.rect.h * SPINE_LEEWAY;
        Pt::new(c.x, other_centre.y.clamp(c.y - leeway, c.y + leeway))
    }
}

/// When two rectangles have spines in the same direction and the anchors passed or lined up
/// with each other, aim both anchors at a point shared by the overlap of their spines.
fn align_parallel_spines(from: Placement, to: Placement, a: &mut Pt, b: &mut Pt) {
    if !is_rect(from.outline) || !is_rect(to.outline) {
        return;
    }
    let (fc, tc) = (from.rect.center(), to.rect.center());
    let horizontal = |r: Rect| r.w > r.h;
    if horizontal(from.rect) && horizontal(to.rect) {
        if (tc.x - fc.x) * (b.x - a.x) <= 0.0 {
            let shared = spine_overlap_middle(fc.x, from.rect.w, tc.x, to.rect.w);
            a.x = shared * 0.8 + fc.x * 0.2;
            b.x = shared * 0.8 + tc.x * 0.2;
        }
    } else if !horizontal(from.rect) && !horizontal(to.rect) && (tc.y - fc.y) * (b.y - a.y) <= 0.0 {
        let shared = spine_overlap_middle(fc.y, from.rect.h, tc.y, to.rect.h);
        a.y = shared * 0.8 + fc.y * 0.2;
        b.y = shared * 0.8 + tc.y * 0.2;
    }
}

fn spine_overlap_middle(centre_a: f64, extent_a: f64, centre_b: f64, extent_b: f64) -> f64 {
    let low = (centre_a - extent_a * SPINE_LEEWAY).max(centre_b - extent_b * SPINE_LEEWAY);
    let high = (centre_a + extent_a * SPINE_LEEWAY).min(centre_b + extent_b * SPINE_LEEWAY);
    (low + high) / 2.0
}

/// Moves a diagonal edge's boundary point onto a nearby corner of `rect` when that brings it
/// closer to `target`.
fn snap_to_corner(point: Pt, target: Pt, rect: Rect) -> Pt {
    let (dx, dy) = ((target.x - point.x).abs(), (target.y - point.y).abs());
    let longest = dx.max(dy);
    let aspect = if longest > 0.0 {
        dx.min(dy) / longest
    } else {
        0.0
    };
    if aspect < CORNER_SNAP_MIN_ASPECT {
        return point;
    }

    let threshold = rect.w.min(rect.h) * CORNER_SNAP;
    let corners = [
        Pt::new(rect.x, rect.y),
        Pt::new(rect.right(), rect.y),
        Pt::new(rect.right(), rect.bottom()),
        Pt::new(rect.x, rect.bottom()),
    ];
    let mut best = point;
    let mut best_dist = dist_sq(target, point);
    for corner in corners {
        if dist_sq(point, corner) > threshold * threshold {
            continue;
        }
        let d = dist_sq(target, corner);
        if d < best_dist {
            best_dist = d;
            best = corner;
        }
    }
    best
}

fn dist_sq(a: Pt, b: Pt) -> f64 {
    (a.x - b.x).powi(2) + (a.y - b.y).powi(2)
}

/// A number with at most two decimals and no trailing zeros.
fn num(v: f64) -> String {
    // Adding zero turns a rounded -0.0 into 0.0.
    format!("{}", (v * 100.0).round() / 100.0 + 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagrams::class::model::{Group, GroupId, Node, NodeId};
    use crate::diagrams::class::vocab::{Algorithm, NodeKind, arrow_from_token};
    use crate::geometry::{diamond_corners, triangle_corners};
    use crate::scene::Line;
    use crate::syntax::markup::TextStyle;

    fn diagram(ids: &[&str], edges: &[(usize, usize, &str, Option<&str>)]) -> Diagram {
        let nodes = ids
            .iter()
            .enumerate()
            .map(|(i, id)| Node {
                nid: NodeId(i),
                id: id.to_string(),
                kind: NodeKind::Class,
                modifiers: vec![],
                name_style: TextStyle::default(),
                label: None,
                body: vec![],
                group: GroupId(0),
                pos: None,
                width: None,
                height: None,
                implicit: false,
                order: i,
            })
            .collect();
        let root = Group {
            gid: GroupId(0),
            name: None,
            key: String::new(),
            parent: None,
            pos: None,
            children_groups: vec![],
            children_nodes: (0..ids.len()).map(NodeId).collect(),
            order: 0,
        };
        let edges = edges
            .iter()
            .enumerate()
            .map(|(order, &(from, to, token, label))| Edge {
                from: NodeId(from),
                to: NodeId(to),
                arrow: arrow_from_token(token).unwrap(),
                label: label.map(String::from),
                order,
            })
            .collect();
        Diagram {
            root: GroupId(0),
            groups: vec![root],
            nodes,
            edges,
            algorithm: Algorithm::Organic,
        }
    }

    fn place(x: f64, y: f64, w: f64, h: f64, outline: Outline) -> Placement {
        Placement {
            rect: Rect::new(x, y, w, h),
            outline,
        }
    }

    fn rect_at(x: f64, y: f64) -> Placement {
        place(x, y, 100.0, 60.0, Outline::Rect { radius: 4.0 })
    }

    fn label_size(text: &str) -> (f64, f64) {
        (text.chars().count() as f64 * 7.0, 14.0)
    }

    /// Parses `M x y L x y` or `M x y Q cx cy x y` into its first and last points.
    fn ends(d: &str) -> (Pt, Pt) {
        let n: Vec<f64> = d
            .split_whitespace()
            .filter_map(|t| t.parse().ok())
            .collect();
        (Pt::new(n[0], n[1]), Pt::new(n[n.len() - 2], n[n.len() - 1]))
    }

    fn distance_to_segment(p: Pt, a: Pt, b: Pt) -> f64 {
        let (abx, aby) = (b.x - a.x, b.y - a.y);
        let t = (((p.x - a.x) * abx + (p.y - a.y) * aby) / (abx * abx + aby * aby)).clamp(0.0, 1.0);
        (p.x - (a.x + t * abx)).hypot(p.y - (a.y + t * aby))
    }

    fn distance_to_polygon(p: Pt, poly: &[Pt]) -> f64 {
        (0..poly.len())
            .map(|i| distance_to_segment(p, poly[i], poly[(i + 1) % poly.len()]))
            .fold(f64::INFINITY, f64::min)
    }

    fn distance_to_outline(p: Pt, placement: Placement) -> f64 {
        let r = placement.rect;
        match placement.outline {
            Outline::Rect { .. } => {
                let corners = [
                    Pt::new(r.x, r.y),
                    Pt::new(r.right(), r.y),
                    Pt::new(r.right(), r.bottom()),
                    Pt::new(r.x, r.bottom()),
                ];
                distance_to_polygon(p, &corners)
            }
            Outline::Ellipse => {
                let c = r.center();
                let k = ((p.x - c.x) / (r.w / 2.0)).hypot((p.y - c.y) / (r.h / 2.0));
                (k - 1.0).abs() * r.w.min(r.h) / 2.0
            }
            Outline::Diamond => distance_to_polygon(p, &diamond_corners(r)),
            Outline::Triangle => distance_to_polygon(p, &triangle_corners(r)),
        }
    }

    #[test]
    fn endpoints_lie_on_every_outline() {
        let outlines = [
            Outline::Rect { radius: 4.0 },
            Outline::Ellipse,
            Outline::Diamond,
            Outline::Triangle,
        ];
        for outline in outlines {
            let a = place(0.0, 0.0, 120.0, 80.0, outline);
            let b = place(300.0, 150.0, 90.0, 70.0, outline);
            let d = diagram(&["A", "B"], &[(0, 1, "---", None)]);
            let paths = route(&d, &[a, b], &label_size);
            let (start, end) = ends(&paths[0].d);
            assert!(
                distance_to_outline(start, a) < 0.5,
                "{outline:?} start {start:?}"
            );
            assert!(distance_to_outline(end, b) < 0.5, "{outline:?} end {end:?}");
        }
    }

    #[test]
    fn heads_and_line_come_from_the_arrow() {
        let d = diagram(
            &["A", "B"],
            &[
                (0, 1, "*--", None),
                (0, 1, "<--", None),
                (0, 1, "..>", None),
            ],
        );
        let paths = route(&d, &[rect_at(0.0, 0.0), rect_at(300.0, 0.0)], &label_size);
        assert_eq!(
            (paths[0].start, paths[0].end),
            (Head::DiamondFilled, Head::None)
        );
        assert_eq!((paths[1].start, paths[1].end), (Head::Arrow, Head::None));
        assert_eq!(paths[0].line, Line::Solid);
        assert_eq!(paths[2].line, Line::Dashed);
        assert_eq!((paths[2].start, paths[2].end), (Head::None, Head::Arrow));
    }

    #[test]
    fn heads_shorten_the_line() {
        let nodes = [rect_at(0.0, 0.0), rect_at(300.0, 0.0)];
        let single = route(
            &diagram(&["A", "B"], &[(0, 1, "---", None)]),
            &nodes,
            &label_size,
        );
        let headed = route(
            &diagram(&["A", "B"], &[(0, 1, "-->", None)]),
            &nodes,
            &label_size,
        );
        assert_eq!(ends(&single[0].d).1.x - ends(&headed[0].d).1.x, 5.0);
    }

    #[test]
    fn keys_and_ids_follow_the_diagram() {
        let d = diagram(&["A", "B"], &[(0, 1, "-->", None), (1, 0, "-->", None)]);
        let paths = route(&d, &[rect_at(0.0, 0.0), rect_at(300.0, 0.0)], &label_size);
        assert_eq!(
            (
                paths[0].key.as_str(),
                paths[0].from.as_str(),
                paths[0].to.as_str()
            ),
            ("e0", "A", "B")
        );
        assert_eq!(
            (
                paths[1].key.as_str(),
                paths[1].from.as_str(),
                paths[1].to.as_str()
            ),
            ("e1", "B", "A")
        );
    }

    #[test]
    fn parallel_edges_take_different_paths() {
        let d = diagram(
            &["A", "B"],
            &[
                (0, 1, "-->", None),
                (0, 1, "-->", None),
                (1, 0, "-->", None),
            ],
        );
        let paths = route(&d, &[rect_at(0.0, 0.0), rect_at(300.0, 0.0)], &label_size);
        assert!(
            paths[0].d.contains(" Q ") && paths[2].d.contains(" Q ") && paths[1].d.contains(" L ")
        );
        assert_ne!(paths[0].d, paths[1].d);
        assert_ne!(paths[0].d, paths[2].d);
        assert_ne!(paths[1].d, paths[2].d);
    }

    #[test]
    fn a_lone_edge_is_straight() {
        let d = diagram(&["A", "B"], &[(0, 1, "-->", None)]);
        let paths = route(&d, &[rect_at(0.0, 0.0), rect_at(300.0, 0.0)], &label_size);
        assert!(paths[0].d.starts_with("M ") && paths[0].d.contains(" L "));
    }

    #[test]
    fn label_box_is_centred_on_the_path() {
        let d = diagram(&["A", "B"], &[(0, 1, "---", Some("*owns*"))]);
        let paths = route(&d, &[rect_at(0.0, 0.0), rect_at(300.0, 0.0)], &label_size);
        let label = paths[0].label.as_ref().unwrap();
        let (start, end) = ends(&paths[0].d);
        let centre = label.rect.center();
        assert!((centre.x - (start.x + end.x) / 2.0).abs() < 1e-9);
        assert!((centre.y - (start.y + end.y) / 2.0).abs() < 1e-9);
        assert_eq!((label.rect.w, label.rect.h), label_size("owns"));
        assert_eq!(label.runs.len(), 1);
        assert!(label.runs[0].italic);
        assert_eq!(label.runs[0].text, "owns");
    }

    #[test]
    fn bent_label_sits_on_the_curve_apex() {
        let d = diagram(
            &["A", "B"],
            &[(0, 1, "---", Some("x")), (0, 1, "---", None)],
        );
        let paths = route(&d, &[rect_at(0.0, 0.0), rect_at(300.0, 0.0)], &label_size);
        let n: Vec<f64> = paths[0]
            .d
            .split_whitespace()
            .filter_map(|t| t.parse().ok())
            .collect();
        let (p0, c, p1) = (
            Pt::new(n[0], n[1]),
            Pt::new(n[2], n[3]),
            Pt::new(n[4], n[5]),
        );
        let on_curve = Pt::new(
            0.25 * p0.x + 0.5 * c.x + 0.25 * p1.x,
            0.25 * p0.y + 0.5 * c.y + 0.25 * p1.y,
        );
        let centre = paths[0].label.as_ref().unwrap().rect.center();
        assert!((centre.x - on_curve.x).abs() < 0.01 && (centre.y - on_curve.y).abs() < 0.01);
    }

    #[test]
    fn routing_is_deterministic() {
        let d = diagram(
            &["A", "B", "C"],
            &[
                (0, 1, "-->", Some("a")),
                (0, 1, "--|>", None),
                (1, 2, "o--", None),
                (2, 0, "..>", None),
            ],
        );
        let nodes = [
            rect_at(0.0, 0.0),
            rect_at(300.0, 40.0),
            rect_at(120.0, 260.0),
        ];
        assert_eq!(
            route(&d, &nodes, &label_size),
            route(&d, &nodes, &label_size)
        );
    }

    #[test]
    fn numbers_drop_trailing_zeros() {
        assert_eq!(num(3.0), "3");
        assert_eq!(num(3.456), "3.46");
        assert_eq!(num(-0.001), "0");
        assert_eq!(num(2.5), "2.5");
    }
}
