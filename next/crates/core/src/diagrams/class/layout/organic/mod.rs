//! Organic layout: stress-based placement with crossing reduction.
//!
//! Meant for graphs without a natural top-down flow, such as ER diagrams: connected
//! boxes end up near each other, edges rarely cross or run through boxes, and leaf
//! nodes (attributes) fan out around the box they belong to. The result only depends
//! on the diagram, so the same input always gives the same layout.
//!
//! Each group is laid out on its own, children first. Inside a group, its child
//! groups are rigid boxes and edges to nodes nested deeper are attached to the child
//! group that contains them. Locked (`@pos`) boxes stay where they are and the rest
//! is arranged around them.
//!
//! A group is laid out before anyone knows where its outside connections lead, so
//! afterwards each group is mirrored horizontally and/or vertically when that makes
//! the edges leaving it shorter and less tangled.

mod engine;
mod geom;

use std::collections::HashMap;

use super::{
    Ctx, GAP, GROUP_PADDING, IPt, Item, Local, layout_nested_local, pre_order_groups, to_world,
};
use crate::diagrams::class::measure::edge_label_size;
use crate::diagrams::class::model::{Edge, GroupId, NodeId};
use crate::scene::Head;
use crate::syntax::markup::{parse_inline, plain_text};
use engine::{Input, Params};
use geom::V2;

pub(super) fn layout(ctx: &Ctx) -> Local {
    let mut local = layout_nested_local(ctx, |gid, local| place_children(ctx, gid, local));
    if ctx.diagram.groups.len() > 1 {
        mirror_groups(ctx, &mut local);
    }
    local
}

/// The visible line an edge needs between two boxes, besides its arrowheads and label.
const STEM: f64 = 24.0;

/// Extra length so that rounding positions to whole pixels, and the engine settling within
/// half a pixel of its target, never leave an edge below its clearance.
const ROUNDING: f64 = 1.5;

/// How much of an edge an arrowhead covers.
fn head_length(head: Head) -> f64 {
    match head {
        Head::None => 0.0,
        Head::Arrow | Head::RoundedArrow => 8.0,
        Head::Triangle => 12.0,
        Head::DiamondFilled | Head::DiamondEmpty => 13.0,
    }
}

/// The border to border length an edge needs: its heads, a stem to see, and its label.
fn clearance(edge: &Edge) -> f64 {
    let (start, end) = edge.arrow.heads();
    let label = edge.label.as_deref().map_or(0.0, |text| {
        edge_label_size(&plain_text(&parse_inline(text))).0
    });
    head_length(start) + head_length(end) + STEM + label + ROUNDING
}

/// One crossing is worth this much extra edge length.
const CROSSING_LENGTH: f64 = 300.0;

/// Mirror each group (top-down) in whichever of the four ways makes the diagram's
/// edges least tangled, and the edges leaving the group shortest.
fn mirror_groups(ctx: &Ctx, local: &mut Local) {
    let diagram = ctx.diagram;
    for gid in pre_order_groups(diagram) {
        let items = ctx.children(gid);
        let locked = items.iter().any(|&item| ctx.locked(item).is_some());
        if gid == diagram.root || locked || items.len() < 2 {
            continue;
        }
        let inside: Vec<bool> = diagram
            .nodes
            .iter()
            .map(|n| is_within(ctx, n.group, gid))
            .collect();

        let original = local.clone();
        let mut best = (edge_cost(ctx, local, &inside), (false, false));
        for flip in [(true, false), (false, true), (true, true)] {
            *local = original.clone();
            mirror_children(ctx, local, gid, flip);
            let cost = edge_cost(ctx, local, &inside);
            if cost < best.0 - 1e-6 {
                best = (cost, flip);
            }
        }
        *local = original;
        mirror_children(ctx, local, gid, best.1);
    }
}

fn is_within(ctx: &Ctx, mut g: GroupId, ancestor: GroupId) -> bool {
    loop {
        if g == ancestor {
            return true;
        }
        match ctx.diagram.groups[g.0].parent {
            Some(p) => g = p,
            None => return false,
        }
    }
}

/// Mirror the direct children of `gid` inside the group's box; the box itself stays put.
fn mirror_children(ctx: &Ctx, local: &mut Local, gid: GroupId, (flip_x, flip_y): (bool, bool)) {
    if !flip_x && !flip_y {
        return;
    }
    let b = local.group_bounds[gid.0];
    for item in ctx.children(gid) {
        let (p, f) = match item {
            Item::Node(n) => (local.node_pos[n.0], ctx.footprint(local, item)),
            Item::Group(g) => (local.group_pos[g.0], ctx.footprint(local, item)),
        };
        let mirrored = IPt {
            x: if flip_x {
                2 * b.x + b.w - (p.x + f.x) - f.w - f.x
            } else {
                p.x
            },
            y: if flip_y {
                2 * b.y + b.h - (p.y + f.y) - f.h - f.y
            } else {
                p.y
            },
        };
        local.set_pos(item, mirrored);
    }
}

/// Crossings among all edges, plus the length of the edges that leave the `inside` set.
fn edge_cost(ctx: &Ctx, local: &Local, inside: &[bool]) -> f64 {
    let world = to_world(ctx, local);
    let center = |n: NodeId| {
        let c = world.node_world[n.0].center();
        V2::new(c.x, c.y)
    };
    let segments: Vec<(NodeId, NodeId, V2, V2)> = ctx
        .diagram
        .edges
        .iter()
        .map(|e| (e.from, e.to, center(e.from), center(e.to)))
        .collect();
    let mut cost = 0.0;
    for (i, &(a, b, pa, pb)) in segments.iter().enumerate() {
        if inside[a.0] != inside[b.0] {
            cost += (pb - pa).len();
        }
        for &(c, d, pc, pd) in &segments[i + 1..] {
            if a != c && a != d && b != c && b != d && geom::segments_cross(pa, pb, pc, pd) {
                cost += CROSSING_LENGTH;
            }
        }
    }
    cost
}

/// Inheritance reads best with the parent above: the `(parent, child)` pair for an edge between
/// items `a` (from) and `b` (to).
fn parent_child(parent_is_target: Option<bool>, a: usize, b: usize) -> Option<(usize, usize)> {
    parent_is_target.map(|to_is_parent| if to_is_parent { (b, a) } else { (a, b) })
}

/// Where an item's box sits relative to its position, and how big it is.
struct Footprint {
    offset: V2,
    size: V2,
}

fn place_children(ctx: &Ctx, gid: GroupId, local: &mut Local) {
    let diagram = ctx.diagram;
    let mut items = ctx.children(gid);
    if items.is_empty() {
        return;
    }
    items.sort_by_key(|&item| ctx.order(item));

    let footprints: Vec<Footprint> = items
        .iter()
        .map(|&item| {
            let b = ctx.footprint(local, item);
            Footprint {
                offset: V2::new(b.x as f64, b.y as f64),
                size: V2::new(b.w as f64, b.h as f64),
            }
        })
        .collect();
    let locked: Vec<Option<IPt>> = items.iter().map(|&item| ctx.locked(item)).collect();
    let fixed: Vec<Option<V2>> = locked
        .iter()
        .zip(&footprints)
        .map(|(p, f)| p.map(|p| V2::new(p.x as f64, p.y as f64) + f.offset + f.size * 0.5))
        .collect();

    // Attach every edge endpoint to the item at this level that contains it.
    let mut item_of_node: HashMap<NodeId, usize> = HashMap::new();
    let mut item_of_group: HashMap<GroupId, usize> = HashMap::new();
    for (i, item) in items.iter().enumerate() {
        match *item {
            Item::Node(n) => item_of_node.insert(n, i),
            Item::Group(g) => item_of_group.insert(g, i),
        };
    }
    let lift = |n: NodeId| -> Option<usize> {
        if let Some(&i) = item_of_node.get(&n) {
            return Some(i);
        }
        let mut g = diagram.nodes[n.0].group;
        loop {
            if let Some(&i) = item_of_group.get(&g) {
                return Some(i);
            }
            g = diagram.groups[g.0].parent?;
        }
    };

    let mut edges = Vec::new();
    let mut clearances = Vec::new();
    let mut downward = Vec::new();
    for edge in &diagram.edges {
        let (Some(a), Some(b)) = (lift(edge.from), lift(edge.to)) else {
            continue;
        };
        if a == b {
            continue;
        }
        edges.push((a, b));
        clearances.push(clearance(edge));
        downward.extend(parent_child(edge.arrow.parent_is_target(), a, b));
    }

    let sizes: Vec<(f64, f64)> = footprints.iter().map(|f| (f.size.x, f.size.y)).collect();
    let params = Params {
        gap: GAP as f64 * 0.75,
        ..Params::default()
    };
    let input = Input {
        sizes: &sizes,
        fixed: &fixed,
        edges: &edges,
        clearance: &clearances,
        downward: &downward,
        initial: None,
    };

    if fixed.iter().all(Option::is_some) {
        for (&item, pos) in items.iter().zip(&locked) {
            local.set_pos(item, pos.unwrap());
        }
        return;
    }

    // The layout this group gets with nothing locked, starting at the group's padding
    // like the other layouts.
    let unlocked_fixed = vec![None; items.len()];
    let mut unlocked = engine::layout(
        &Input {
            fixed: &unlocked_fixed,
            ..input
        },
        &params,
    );
    let min = unlocked.iter().zip(&footprints).fold(
        V2::new(f64::INFINITY, f64::INFINITY),
        |m, (c, f)| {
            let top_left = *c - f.size * 0.5;
            V2::new(m.x.min(top_left.x), m.y.min(top_left.y))
        },
    );
    let shift = V2::new(GROUP_PADDING as f64, GROUP_PADDING as f64) - min;
    unlocked.iter_mut().for_each(|c| *c = *c + shift);

    // With locked boxes, the others start from where they'd be unlocked: dragging one
    // box (which locks it) then only nudges its surroundings instead of reshuffling.
    let centers = if fixed.iter().any(Option::is_some) {
        engine::layout(
            &Input {
                initial: Some(&unlocked),
                ..input
            },
            &params,
        )
    } else {
        unlocked
    };

    for (i, &item) in items.iter().enumerate() {
        let top_left = centers[i] - footprints[i].size * 0.5 - footprints[i].offset;
        let pos = locked[i].unwrap_or(IPt {
            x: top_left.x.round() as i32,
            y: top_left.y.round() as i32,
        });
        local.set_pos(item, pos);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagrams::class::layout::test_support::Builder;
    use crate::diagrams::class::layout::{Placed, layout as layout_diagram};
    use crate::diagrams::class::vocab::Algorithm;

    /// The ER example: rectangles, diamonds and circles. `teacher_at` locks the Teacher box.
    fn er(teacher_at: Option<(f64, f64)>) -> (Vec<String>, Placed) {
        let mut b = Builder::new(Algorithm::Organic);
        let root = b.root();
        let mut ids = Vec::new();
        let mut add = |b: &mut Builder, id: &str, w: f64, h: f64| {
            ids.push(id.to_string());
            b.node(root, id, w, h)
        };
        let student = add(&mut b, "Student", 120.0, 60.0);
        let course = add(&mut b, "Course", 120.0, 60.0);
        let program = add(&mut b, "Program", 120.0, 60.0);
        let takes = add(&mut b, "Takes", 80.0, 80.0);
        let teaches = add(&mut b, "Teaches", 80.0, 80.0);
        let in_ = add(&mut b, "In", 80.0, 80.0);
        let teacher = add(&mut b, "Teacher", 120.0, 60.0);
        let idnr = add(&mut b, "idnr", 60.0, 60.0);
        let name = add(&mut b, "name", 60.0, 60.0);
        let code = add(&mut b, "code", 60.0, 60.0);
        for (from, to) in [
            (student, takes),
            (takes, course),
            (teacher, teaches),
            (teaches, course),
            (student, in_),
            (in_, program),
            (program, course),
            (idnr, student),
            (name, student),
            (code, course),
        ] {
            b.edge(from, to, "---");
        }
        if let Some((x, y)) = teacher_at {
            b.lock_node(teacher, x, y);
        }
        let (diagram, sizes) = b.build();
        (ids, layout_diagram(&diagram, &sizes))
    }

    fn centers(teacher_at: Option<(f64, f64)>) -> HashMap<String, V2> {
        let (ids, placed) = er(teacher_at);
        ids.into_iter()
            .zip(&placed.node_world)
            .map(|(id, r)| {
                let c = r.center();
                (id, V2::new(c.x, c.y))
            })
            .collect()
    }

    #[test]
    fn same_input_same_layout() {
        assert_eq!(er(None).1, er(None).1);
    }

    #[test]
    fn dragging_one_box_leaves_the_rest_mostly_in_place() {
        let before = centers(None);
        let teacher = before["Teacher"];
        // What the editor does on drop: lock the dragged box at its new top-left corner.
        let (x, y) = (teacher.x - 60.0 + 60.0, teacher.y - 30.0 + 40.0);
        let after = centers(Some((x.round(), y.round())));

        // Teacher -- Teaches -- Course may adjust; everything else should barely move.
        for (id, p) in &before {
            if id == "Teacher" || id == "Teaches" {
                continue;
            }
            let moved = (after[id] - *p).len();
            assert!(moved < 25.0, "{id} moved {moved:.0}px");
        }
    }

    #[test]
    fn inheritance_edges_point_from_parent_to_child() {
        let arrow = |token| {
            crate::diagrams::class::vocab::arrow_from_token(token)
                .unwrap()
                .parent_is_target()
        };
        // `0 --|> 1` and `1 <|-- 0` both make item 1 the parent of item 0.
        assert_eq!(parent_child(arrow("--|>"), 0, 1), Some((1, 0)));
        assert_eq!(parent_child(arrow("<|--"), 1, 0), Some((1, 0)));
        assert_eq!(parent_child(arrow("-->"), 0, 1), None);
    }
}
