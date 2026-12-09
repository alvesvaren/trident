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
//! the edges leaving it shorter and less tangled. Last, with every edge in view, the
//! groups are drawn together and edges are threaded out of boxes they run through
//! (see [`polish`]).

mod engine;
mod geom;
mod polish;

use std::collections::{BTreeMap, HashMap};
use std::f64::consts::{PI, TAU};

use super::{
    Ctx, GAP, GROUP_PADDING, IPt, IRect, Item, Local, MIN_GROUP_SIZE, group_local_bounds, layout_nested_local, post_order_groups,
    pre_order_groups, to_world,
};
use crate::diagrams::class::measure::edge_label_size;
use crate::diagrams::class::model::{Edge, GroupId, NodeId};
use crate::scene::Head;
use crate::syntax::markup::{parse_inline, plain_text};
use engine::{Input, Params};
use geom::V2;

pub(super) fn layout(ctx: &Ctx) -> Local {
    let unlocked = layout_unlocked(ctx);
    if !any_locked(ctx) {
        return unlocked;
    }
    let mut local = layout_nested_local(ctx, |gid, local| place_children_locked(ctx, gid, local, &unlocked));
    if ctx.diagram.groups.len() > 1 {
        mirror_groups(ctx, &mut local, false, true);
    }
    local
}

fn any_locked(ctx: &Ctx) -> bool {
    ctx.diagram.nodes.iter().any(|n| n.pos.is_some()) || ctx.diagram.groups.iter().any(|g| g.gid != ctx.diagram.root && g.pos.is_some())
}

fn has_locked_inside(ctx: &Ctx, gid: GroupId) -> bool {
    let g = &ctx.diagram.groups[gid.0];
    g.children_nodes.iter().any(|&n| ctx.diagram.nodes[n.0].pos.is_some())
        || g.children_groups.iter().any(|&c| ctx.diagram.groups[c.0].pos.is_some() || has_locked_inside(ctx, c))
}

/// Complete unlocked layout (bottom-up placement, top-down port refinement, and mirroring).
/// Used directly when nothing is locked, and as the reference frame for tethered placement when
/// items are locked so groups don't flip or rotate the moment a child is moved.
fn layout_unlocked(ctx: &Ctx) -> Local {
    let diagram = ctx.diagram;
    let empty_box = IRect::at(IPt::default(), MIN_GROUP_SIZE);
    let mut local = Local {
        node_pos: vec![IPt::default(); diagram.nodes.len()],
        group_pos: vec![IPt::default(); diagram.groups.len()],
        group_bounds: vec![empty_box; diagram.groups.len()],
    };
    for gid in post_order_groups(diagram) {
        place_children_unlocked(ctx, gid, &mut local);
        local.group_bounds[gid.0] = group_local_bounds(ctx, &local, gid);
    }
    if diagram.groups.len() > 1 {
        refine_groups_top_down(ctx, &mut local);
        mirror_groups(ctx, &mut local, true, false);
        polish::compact(ctx, &mut local);
        polish::unthread(ctx, &mut local);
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
    let label = edge.label.as_deref().map_or(0.0, |text| edge_label_size(&plain_text(&parse_inline(text))).0);
    head_length(start) + head_length(end) + STEM + label + ROUNDING
}

/// One crossing is worth this much extra edge length.
const CROSSING_LENGTH: f64 = 300.0;
/// An edge running through an unrelated box is worth this much extra edge length.
const THROUGH_LENGTH: f64 = 350.0;

/// Mirror each group (top-down) in whichever of the four ways makes the diagram's
/// edges least tangled, and the edges leaving the group shortest. When `hysteresis` is set
/// (something in the diagram is locked), require a substantial win before flipping a group.
fn mirror_groups(ctx: &Ctx, local: &mut Local, ignore_locks: bool, hysteresis: bool) {
    let diagram = ctx.diagram;
    for gid in pre_order_groups(diagram) {
        let items = ctx.children(gid);
        let locked = !ignore_locks && has_locked_inside(ctx, gid);
        if gid == diagram.root || locked || items.len() < 2 {
            continue;
        }
        let inside: Vec<bool> = diagram.nodes.iter().map(|n| is_within(ctx, n.group, gid)).collect();

        let original = local.clone();
        let original_cost = edge_cost(ctx, local, &inside);
        let min_gain = if hysteresis { (original_cost * 0.15).max(CROSSING_LENGTH * 0.5) } else { 1e-6 };
        let mut best = (original_cost, (false, false));
        for flip in [(true, false), (false, true), (true, true)] {
            *local = original.clone();
            mirror_children(ctx, local, gid, flip);
            let cost = edge_cost(ctx, local, &inside);
            if cost < best.0 - 1e-6 {
                best = (cost, flip);
            }
        }
        *local = original;
        if best.0 < original_cost - min_gain {
            mirror_children(ctx, local, gid, best.1);
        }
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
            x: if flip_x { 2 * b.x + b.w - (p.x + f.x) - f.w - f.x } else { p.x },
            y: if flip_y { 2 * b.y + b.h - (p.y + f.y) - f.h - f.y } else { p.y },
        };
        local.set_pos(item, mirrored);
    }
}

/// Crossings and edges running through boxes, plus the length of the edges that leave `inside`.
fn edge_cost(ctx: &Ctx, local: &Local, inside: &[bool]) -> f64 {
    let world = to_world(ctx, local);
    let center = |n: NodeId| {
        let c = world.node_world[n.0].center();
        V2::new(c.x, c.y)
    };
    let boxes: Vec<(V2, V2)> = world
        .node_world
        .iter()
        .map(|r| {
            let c = r.center();
            (V2::new(c.x, c.y), V2::new(r.w * 0.4, r.h * 0.4))
        })
        .collect();
    let segments: Vec<(NodeId, NodeId, V2, V2)> = ctx.diagram.edges.iter().map(|e| (e.from, e.to, center(e.from), center(e.to))).collect();
    let mut cost = 0.0;
    for (i, &(a, b, pa, pb)) in segments.iter().enumerate() {
        if inside[a.0] != inside[b.0] {
            cost += (pb - pa).len();
        }
        for (k, &(ck, hk)) in boxes.iter().enumerate() {
            if k != a.0 && k != b.0 && geom::segment_hits_box(pa, pb, ck, hk) {
                cost += THROUGH_LENGTH;
            }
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

/// Maximum distinct virtual ports added around a group during top-down refinement.
const MAX_VIRTUAL_PORTS: usize = 12;
/// Minimum angular separation (radians) between distinct virtual ports (~10°).
const MIN_PORT_ANGLE: f64 = PI / 18.0;
/// Number of top-down port-refinement sweeps (with bottom-up settling after each).
const REFINE_SWEEPS: usize = 2;

/// Where an item's box sits relative to its position, and how big it is.
struct Footprint {
    offset: V2,
    size: V2,
}

fn params_for(ctx: &Ctx, gid: GroupId) -> Params {
    Params { gap: GAP as f64 * 0.75, component_gap: if gid == ctx.diagram.root { 32.0 } else { 24.0 } }
}

/// Lifts a node to the direct child item of `gid` that contains it, plus how many child-group
/// borders lie between the node and `gid`.
fn build_lifter<'a>(ctx: &Ctx<'a>, items: &[Item]) -> impl Fn(NodeId) -> Option<(usize, usize)> + 'a {
    let diagram = ctx.diagram;
    let mut item_of_node: HashMap<NodeId, usize> = HashMap::new();
    let mut item_of_group: HashMap<GroupId, usize> = HashMap::new();
    for (i, item) in items.iter().enumerate() {
        match *item {
            Item::Node(n) => item_of_node.insert(n, i),
            Item::Group(g) => item_of_group.insert(g, i),
        };
    }
    move |n: NodeId| -> Option<(usize, usize)> {
        if let Some(&i) = item_of_node.get(&n) {
            return Some((i, 0));
        }
        let mut g = diagram.nodes[n.0].group;
        let mut depth = 1;
        loop {
            if let Some(&i) = item_of_group.get(&g) {
                return Some((i, depth));
            }
            g = diagram.groups[g.0].parent?;
            depth += 1;
        }
    }
}

/// Effective border-to-border clearance between two items at a parent level. Every child-group
/// border an edge crosses already contributes `GROUP_PADDING` of visible node-to-node length.
fn lifted_clearance(edge: &Edge, depth_a: usize, depth_b: usize) -> f64 {
    let raw = clearance(edge);
    if depth_a + depth_b == 0 { raw } else { (raw - (depth_a + depth_b) as f64 * GROUP_PADDING as f64).max(GAP as f64) }
}

struct LiftedEdges {
    edges: Vec<(usize, usize)>,
    clearances: Vec<f64>,
    downward: Vec<(usize, usize)>,
}

fn lift_edges(ctx: &Ctx, items: &[Item]) -> LiftedEdges {
    let lift = build_lifter(ctx, items);
    let mut edges = Vec::new();
    let mut clearances = Vec::new();
    let mut downward = Vec::new();
    for edge in &ctx.diagram.edges {
        let (Some((a, da)), Some((b, db))) = (lift(edge.from), lift(edge.to)) else {
            continue;
        };
        if a == b {
            continue;
        }
        edges.push((a, b));
        clearances.push(lifted_clearance(edge, da, db));
        downward.extend(parent_child(edge.arrow.parent_is_target(), a, b));
    }
    LiftedEdges { edges, clearances, downward }
}

fn place_children_unlocked(ctx: &Ctx, gid: GroupId, local: &mut Local) {
    let mut items = ctx.children(gid);
    if items.is_empty() {
        return;
    }
    items.sort_by_key(|&item| ctx.order(item));

    let footprints: Vec<Footprint> = items
        .iter()
        .map(|&item| {
            let b = ctx.footprint(local, item);
            Footprint { offset: V2::new(b.x as f64, b.y as f64), size: V2::new(b.w as f64, b.h as f64) }
        })
        .collect();
    let is_group: Vec<bool> = items.iter().map(|item| matches!(item, Item::Group(_))).collect();
    let LiftedEdges { edges, clearances, downward } = lift_edges(ctx, &items);
    let sizes: Vec<(f64, f64)> = footprints.iter().map(|f| (f.size.x, f.size.y)).collect();
    let fixed = vec![None; items.len()];
    let params = params_for(ctx, gid);

    let mut centers = engine::layout(
        &Input {
            sizes: &sizes,
            fixed: &fixed,
            edges: &edges,
            clearance: &clearances,
            downward: &downward,
            initial: None,
            is_group: &is_group,
            is_virtual: &[],
            tether_to_initial: false,
        },
        &params,
    );
    let min = centers.iter().zip(&footprints).fold(V2::new(f64::INFINITY, f64::INFINITY), |m, (c, f)| {
        let top_left = *c - f.size * 0.5;
        V2::new(m.x.min(top_left.x), m.y.min(top_left.y))
    });
    let shift = V2::new(GROUP_PADDING as f64, GROUP_PADDING as f64) - min;
    centers.iter_mut().for_each(|c| *c = *c + shift);

    for (i, &item) in items.iter().enumerate() {
        let top_left = centers[i] - footprints[i].size * 0.5 - footprints[i].offset;
        local.set_pos(item, IPt { x: top_left.x.round() as i32, y: top_left.y.round() as i32 });
    }
}

fn place_children_locked(ctx: &Ctx, gid: GroupId, local: &mut Local, unlocked: &Local) {
    let mut items = ctx.children(gid);
    if items.is_empty() {
        return;
    }
    items.sort_by_key(|&item| ctx.order(item));

    let locked: Vec<Option<IPt>> = items.iter().map(|&item| ctx.locked(item)).collect();
    let any_item_locked = locked.iter().any(Option::is_some);
    let any_child_resized =
        items.iter().any(|&item| matches!(item, Item::Group(g) if local.group_bounds[g.0] != unlocked.group_bounds[g.0]));

    // Unaffected groups keep their exact refined and mirrored positions from the unlocked pass.
    if !any_item_locked && !any_child_resized {
        for &item in &items {
            let pos = match item {
                Item::Node(n) => unlocked.node_pos[n.0],
                Item::Group(g) => unlocked.group_pos[g.0],
            };
            local.set_pos(item, pos);
        }
        return;
    }
    if locked.iter().all(Option::is_some) {
        for (&item, pos) in items.iter().zip(&locked) {
            local.set_pos(item, pos.unwrap());
        }
        return;
    }

    let footprints: Vec<Footprint> = items
        .iter()
        .map(|&item| {
            let b = ctx.footprint(local, item);
            Footprint { offset: V2::new(b.x as f64, b.y as f64), size: V2::new(b.w as f64, b.h as f64) }
        })
        .collect();
    let fixed: Vec<Option<V2>> =
        locked.iter().zip(&footprints).map(|(p, f)| p.map(|p| V2::new(p.x as f64, p.y as f64) + f.offset + f.size * 0.5)).collect();
    // Preserve each item's origin from the refined/mirrored unlocked reference layout.
    let initial: Vec<V2> = items
        .iter()
        .zip(&footprints)
        .map(|(&item, f)| {
            let p = match item {
                Item::Node(n) => unlocked.node_pos[n.0],
                Item::Group(g) => unlocked.group_pos[g.0],
            };
            V2::new(p.x as f64, p.y as f64) + f.offset + f.size * 0.5
        })
        .collect();
    let is_group: Vec<bool> = items.iter().map(|item| matches!(item, Item::Group(_))).collect();
    let LiftedEdges { edges, clearances, downward } = lift_edges(ctx, &items);
    let sizes: Vec<(f64, f64)> = footprints.iter().map(|f| (f.size.x, f.size.y)).collect();
    let params = params_for(ctx, gid);
    let input = Input {
        sizes: &sizes,
        fixed: &fixed,
        edges: &edges,
        clearance: &clearances,
        downward: &downward,
        initial: Some(&initial),
        is_group: &is_group,
        is_virtual: &[],
        tether_to_initial: true,
    };

    // With nothing locked at this level, only a child group changed size: make room for it
    // and leave the rest as it was, rather than settling everything again.
    let centers = if any_item_locked { engine::layout(&input, &params) } else { engine::separate(&input, &params) };

    for (i, &item) in items.iter().enumerate() {
        let top_left = centers[i] - footprints[i].size * 0.5 - footprints[i].offset;
        let pos = locked[i].unwrap_or(IPt { x: top_left.x.round() as i32, y: top_left.y.round() as i32 });
        local.set_pos(item, pos);
    }
}

/// Refine each non-root group top-down using fixed virtual perimeter ports pointing toward
/// its external connections, then relax parent levels bottom-up so resized groups stay clear.
fn refine_groups_top_down(ctx: &Ctx, local: &mut Local) {
    let diagram = ctx.diagram;
    for _ in 0..REFINE_SWEEPS {
        let mut any_refined = false;
        for gid in pre_order_groups(diagram) {
            if gid == diagram.root {
                continue;
            }
            if refine_one_group(ctx, gid, local) {
                any_refined = true;
            }
        }
        if !any_refined {
            break;
        }
        // Refinement pulls the boxes with outside edges to the rim of their group, which can
        // leave it hollow. Close it up before the parents settle around the new sizes.
        polish::compact(ctx, local);
        relax_groups_bottom_up(ctx, local);
    }
}

fn refine_one_group(ctx: &Ctx, gid: GroupId, local: &mut Local) -> bool {
    let diagram = ctx.diagram;
    let mut items = ctx.children(gid);
    if items.len() < 2 {
        return false;
    }
    items.sort_by_key(|&item| ctx.order(item));

    let world = to_world(ctx, local);
    let gc = world.group_world[gid.0].center();
    let gc = V2::new(gc.x, gc.y);

    let lift = build_lifter(ctx, &items);
    let mut internal_edges = Vec::new();
    let mut internal_clearances = Vec::new();
    let mut downward = Vec::new();
    let mut external_links: Vec<(usize, NodeId, V2)> = Vec::new();

    for edge in &diagram.edges {
        match (lift(edge.from), lift(edge.to)) {
            (Some((a, da)), Some((b, db))) if a != b => {
                internal_edges.push((a, b));
                internal_clearances.push(lifted_clearance(edge, da, db));
                downward.extend(parent_child(edge.arrow.parent_is_target(), a, b));
            }
            (Some((a, _)), None) => {
                let p = world.node_world[edge.to.0].center();
                let delta = V2::new(p.x, p.y) - gc;
                if delta.len() > 1e-6 {
                    external_links.push((a, edge.to, delta));
                }
            }
            (None, Some((b, _))) => {
                let p = world.node_world[edge.from.0].center();
                let delta = V2::new(p.x, p.y) - gc;
                if delta.len() > 1e-6 {
                    external_links.push((b, edge.from, delta));
                }
            }
            _ => {}
        }
    }
    if external_links.is_empty() {
        return false;
    }

    let footprints: Vec<Footprint> = items
        .iter()
        .map(|&item| {
            let b = ctx.footprint(local, item);
            Footprint { offset: V2::new(b.x as f64, b.y as f64), size: V2::new(b.w as f64, b.h as f64) }
        })
        .collect();
    let content_area: f64 = footprints.iter().map(|f| (f.size.x + GAP as f64) * (f.size.y + GAP as f64)).sum();
    let max_half = footprints.iter().map(|f| f.size.x.max(f.size.y) * 0.5).fold(0.0, f64::max);
    // Place virtual ports strictly outside the group's natural radius while setting their ideal
    // distance to `r_outer - r_inner` so connected boxes pull to the perimeter without stretching.
    // Groups without internal edges use a tighter inner radius so disconnected siblings don't
    // leave a hollow ring in the middle.
    let r_inner = if internal_edges.is_empty() {
        (content_area.sqrt() * 0.25).max(max_half * 0.6)
    } else {
        (content_area.sqrt() * 0.5).max(max_half)
    };
    let r_outer = r_inner.max(content_area.sqrt() * 0.5).max(max_half) * 1.8 + 80.0;
    let port_dist = r_outer - r_inner;

    // Group external links by target node, then greedily merge the closest angular pairs until
    // ports are well-separated and within `MAX_VIRTUAL_PORTS`.
    let mut by_ext: BTreeMap<usize, (V2, Vec<usize>)> = BTreeMap::new();
    for &(item_idx, ext, delta) in &external_links {
        let u = delta * (1.0 / delta.len());
        let entry = by_ext.entry(ext.0).or_insert((u, Vec::new()));
        entry.1.push(item_idx);
    }
    struct PortCluster {
        sum_dir: V2,
        angle: f64,
        targets: Vec<usize>,
    }
    let mut clusters: Vec<PortCluster> =
        by_ext.into_values().map(|(u, targets)| PortCluster { sum_dir: u, angle: u.angle(), targets }).collect();
    clusters.sort_by(|a, b| a.angle.total_cmp(&b.angle));

    while clusters.len() > 1 {
        let mut best_gap = f64::INFINITY;
        let mut best_idx = 0;
        for i in 0..clusters.len() {
            let j = (i + 1) % clusters.len();
            let mut gap = clusters[j].angle - clusters[i].angle;
            if gap < 0.0 {
                gap += TAU;
            }
            if gap < best_gap {
                best_gap = gap;
                best_idx = i;
            }
        }
        if clusters.len() <= MAX_VIRTUAL_PORTS && best_gap >= MIN_PORT_ANGLE {
            break;
        }
        let next = (best_idx + 1) % clusters.len();
        let removed = clusters.remove(next);
        let keep = if next < best_idx { best_idx - 1 } else { best_idx };
        clusters[keep].sum_dir = clusters[keep].sum_dir + removed.sum_dir;
        clusters[keep].angle = clusters[keep].sum_dir.angle();
        clusters[keep].targets.extend(removed.targets);
        clusters.sort_by(|a, b| a.angle.total_cmp(&b.angle));
    }

    let mut sizes: Vec<(f64, f64)> = footprints.iter().map(|f| (f.size.x, f.size.y)).collect();
    let mut fixed: Vec<Option<V2>> = vec![None; items.len()];
    let mut is_group: Vec<bool> = items.iter().map(|item| matches!(item, Item::Group(_))).collect();
    let mut is_virtual: Vec<bool> = vec![false; items.len()];
    let mut initial: Vec<V2> = items
        .iter()
        .zip(&footprints)
        .map(|(&item, f)| {
            let p = match item {
                Item::Node(n) => local.node_pos[n.0],
                Item::Group(g) => local.group_pos[g.0],
            };
            V2::new(p.x as f64, p.y as f64) + f.offset + f.size * 0.5
        })
        .collect();

    for cluster in clusters {
        let len = cluster.sum_dir.len();
        if len <= 1e-6 {
            continue;
        }
        let pos = cluster.sum_dir * (r_outer / len);
        let idx = sizes.len();
        sizes.push((0.0, 0.0));
        fixed.push(Some(pos));
        is_group.push(false);
        is_virtual.push(true);
        initial.push(pos);
        for item_idx in cluster.targets {
            internal_edges.push((item_idx, idx));
            internal_clearances.push(port_dist);
        }
    }

    let params = params_for(ctx, gid);
    let input = Input {
        sizes: &sizes,
        fixed: &fixed,
        edges: &internal_edges,
        clearance: &internal_clearances,
        downward: &downward,
        initial: Some(&initial),
        is_group: &is_group,
        is_virtual: &is_virtual,
        tether_to_initial: false,
    };

    let centers = engine::layout(&input, &params);
    let min = centers[..items.len()].iter().zip(&footprints).fold(V2::new(f64::INFINITY, f64::INFINITY), |m, (c, f)| {
        let top_left = *c - f.size * 0.5;
        V2::new(m.x.min(top_left.x), m.y.min(top_left.y))
    });
    let shift = V2::new(GROUP_PADDING as f64, GROUP_PADDING as f64) - min;

    for (i, &item) in items.iter().enumerate() {
        let top_left = centers[i] + shift - footprints[i].size * 0.5 - footprints[i].offset;
        local.set_pos(item, IPt { x: top_left.x.round() as i32, y: top_left.y.round() as i32 });
    }

    let old_b = local.group_bounds[gid.0];
    let new_b = group_local_bounds(ctx, local, gid);
    local.group_bounds[gid.0] = new_b;
    let old_pos = local.group_pos[gid.0];
    let old_cx2 = old_pos.x * 2 + old_b.x * 2 + old_b.w;
    let old_cy2 = old_pos.y * 2 + old_b.y * 2 + old_b.h;
    local.group_pos[gid.0] = IPt { x: (old_cx2 - new_b.x * 2 - new_b.w) / 2, y: (old_cy2 - new_b.y * 2 - new_b.h) / 2 };
    true
}

/// After child groups resize during unlocked top-down refinement, recompute bounds bottom-up
/// and gently relax any parent whose child groups now overlap or crowd an edge.
fn relax_groups_bottom_up(ctx: &Ctx, local: &mut Local) {
    let diagram = ctx.diagram;
    for gid in post_order_groups(diagram) {
        let old_b = local.group_bounds[gid.0];
        let new_b = group_local_bounds(ctx, local, gid);
        local.group_bounds[gid.0] = new_b;

        let mut items = ctx.children(gid);
        if items.len() < 2 || !items.iter().any(|item| matches!(item, Item::Group(_))) {
            continue;
        }
        items.sort_by_key(|&item| ctx.order(item));

        let footprints: Vec<Footprint> = items
            .iter()
            .map(|&item| {
                let b = ctx.footprint(local, item);
                Footprint { offset: V2::new(b.x as f64, b.y as f64), size: V2::new(b.w as f64, b.h as f64) }
            })
            .collect();
        let fixed: Vec<Option<V2>> = vec![None; items.len()];
        let current: Vec<V2> = items
            .iter()
            .zip(&footprints)
            .map(|(&item, f)| {
                let p = match item {
                    Item::Node(n) => local.node_pos[n.0],
                    Item::Group(g) => local.group_pos[g.0],
                };
                V2::new(p.x as f64, p.y as f64) + f.offset + f.size * 0.5
            })
            .collect();
        let is_group: Vec<bool> = items.iter().map(|item| matches!(item, Item::Group(_))).collect();
        let LiftedEdges { edges, clearances, downward } = lift_edges(ctx, &items);

        let sizes: Vec<(f64, f64)> = footprints.iter().map(|f| (f.size.x, f.size.y)).collect();
        let params = params_for(ctx, gid);
        let mut centers = engine::settle(
            &Input {
                sizes: &sizes,
                fixed: &fixed,
                edges: &edges,
                clearance: &clearances,
                downward: &downward,
                initial: Some(&current),
                is_group: &is_group,
                is_virtual: &[],
                tether_to_initial: false,
            },
            &params,
        );
        let min = centers.iter().zip(&footprints).fold(V2::new(f64::INFINITY, f64::INFINITY), |m, (c, f)| {
            let top_left = *c - f.size * 0.5;
            V2::new(m.x.min(top_left.x), m.y.min(top_left.y))
        });
        let shift = V2::new(GROUP_PADDING as f64, GROUP_PADDING as f64) - min;
        centers.iter_mut().for_each(|c| *c = *c + shift);
        for (i, &item) in items.iter().enumerate() {
            let top_left = centers[i] - footprints[i].size * 0.5 - footprints[i].offset;
            local.set_pos(item, IPt { x: top_left.x.round() as i32, y: top_left.y.round() as i32 });
        }

        let relaxed_b = group_local_bounds(ctx, local, gid);
        local.group_bounds[gid.0] = relaxed_b;
        if gid != diagram.root {
            let old_pos = local.group_pos[gid.0];
            let old_cx2 = old_pos.x * 2 + old_b.x * 2 + old_b.w;
            let old_cy2 = old_pos.y * 2 + old_b.y * 2 + old_b.h;
            local.group_pos[gid.0] =
                IPt { x: (old_cx2 - relaxed_b.x * 2 - relaxed_b.w) / 2, y: (old_cy2 - relaxed_b.y * 2 - relaxed_b.h) / 2 };
        }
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
        let arrow = |token| crate::diagrams::class::vocab::arrow_from_token(token).unwrap().parent_is_target();
        // `0 --|> 1` and `1 <|-- 0` both make item 1 the parent of item 0.
        assert_eq!(parent_child(arrow("--|>"), 0, 1), Some((1, 0)));
        assert_eq!(parent_child(arrow("<|--"), 1, 0), Some((1, 0)));
        assert_eq!(parent_child(arrow("-->"), 0, 1), None);
    }

    #[test]
    fn group_chain_does_not_stretch_into_a_wide_ribbon() {
        let mut b = Builder::new(Algorithm::Organic);
        let root = b.root();
        let mut groups = Vec::new();
        let mut heads = Vec::new();
        for g in 0..4 {
            let gid = b.group(root);
            let mut nodes = Vec::new();
            for i in 0..5 {
                nodes.push(b.node(gid, &format!("G{g}_{i}"), 150.0, 56.0));
            }
            for i in 1..5 {
                b.edge(nodes[0], nodes[i], "-->");
            }
            groups.push(gid);
            heads.push(nodes[0]);
        }
        for g in 0..3 {
            b.edge(heads[g], heads[g + 1], "-->");
        }
        let (diagram, sizes) = b.build();
        let placed = layout_diagram(&diagram, &sizes);
        assert_eq!(placed, layout_diagram(&diagram, &sizes));

        let bounds = placed.group_world[root.0];
        let aspect = bounds.w / bounds.h;
        assert!(aspect < 3.0, "group chain is too wide: {aspect:.2} ({:.0}x{:.0})", bounds.w, bounds.h);
        for (i, a) in placed.node_world.iter().enumerate() {
            for b in &placed.node_world[i + 1..] {
                assert!(!a.overlaps(b), "nodes overlap: {a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn top_down_ports_untangle_cross_group_matching_edges() {
        let mut b = Builder::new(Algorithm::Organic);
        let root = b.root();
        let left = b.group(root);
        let right = b.group(root);
        let l: Vec<NodeId> = (0..4).map(|i| b.node(left, &format!("L{i}"), 120.0, 50.0)).collect();
        // Declare right nodes in reverse order so blind bottom-up layout would cross every pair.
        let r: Vec<NodeId> = (0..4).rev().map(|i| b.node(right, &format!("R{i}"), 120.0, 50.0)).collect();
        for i in 0..4 {
            b.edge(l[i], r[3 - i], "-->");
        }
        let (diagram, sizes) = b.build();
        let placed = layout_diagram(&diagram, &sizes);

        let mut crossings = 0;
        for i in 0..diagram.edges.len() {
            let (a, b_id) = (diagram.edges[i].from, diagram.edges[i].to);
            let (pa, pb) = (placed.node_world[a.0].center(), placed.node_world[b_id.0].center());
            for j in i + 1..diagram.edges.len() {
                let (c, d) = (diagram.edges[j].from, diagram.edges[j].to);
                let (pc, pd) = (placed.node_world[c.0].center(), placed.node_world[d.0].center());
                if geom::segments_cross(V2::new(pa.x, pa.y), V2::new(pb.x, pb.y), V2::new(pc.x, pc.y), V2::new(pd.x, pd.y)) {
                    crossings += 1;
                }
            }
        }
        assert_eq!(crossings, 0, "expected parallel cross-group edges to untangle");
    }

    #[test]
    fn top_down_refinement_preserves_locked_groups_and_children() {
        let mut b = Builder::new(Algorithm::Organic);
        let root = b.root();
        let g1 = b.group(root);
        let g2 = b.group(root);
        b.lock_group(g1, 40.0, 40.0);
        let a1 = b.node(g1, "A1", 120.0, 50.0);
        let a2 = b.node(g1, "A2", 120.0, 50.0);
        b.lock_node(a1, 20.0, 20.0);
        let b1 = b.node(g2, "B1", 120.0, 50.0);
        let b2 = b.node(g2, "B2", 120.0, 50.0);
        b.edge(a1, b1, "-->");
        b.edge(a2, b2, "-->");
        let (diagram, sizes) = b.build();
        let placed = layout_diagram(&diagram, &sizes);

        assert_eq!(placed.node_world[a1.0].x, 60.0);
        assert_eq!(placed.node_world[a1.0].y, 60.0);
        assert!(!placed.group_world[g1.0].overlaps(&placed.group_world[g2.0]));
    }

    #[test]
    fn dragging_node_inside_refined_group_does_not_flip_group() {
        let make = |lock_r0: Option<(f64, f64)>| {
            let mut b = Builder::new(Algorithm::Organic);
            let root = b.root();
            let left = b.group(root);
            let right = b.group(root);
            let l: Vec<NodeId> = (0..4).map(|i| b.node(left, &format!("L{i}"), 120.0, 50.0)).collect();
            let r: Vec<NodeId> = (0..4).rev().map(|i| b.node(right, &format!("R{i}"), 120.0, 50.0)).collect();
            for i in 0..4 {
                b.edge(l[i], r[3 - i], "-->");
            }
            if let Some((x, y)) = lock_r0 {
                b.lock_node(r[0], x, y);
            }
            let (diagram, sizes) = b.build();
            (right, r, layout_diagram(&diagram, &sizes))
        };

        let (right, r, before) = make(None);
        let r0_local_x = before.node_world[r[0].0].x - before.group_origin[right.0].x;
        let r0_local_y = before.node_world[r[0].0].y - before.group_origin[right.0].y;
        let (_, _, after) = make(Some((r0_local_x + 15.0, r0_local_y + 10.0)));

        // None of the untouched siblings in `right` or nodes in `left` should flip or jump.
        for i in 0..before.node_world.len() {
            if i == r[0].0 {
                continue;
            }
            let a = before.node_world[i].center();
            let b = after.node_world[i].center();
            let moved = (V2::new(b.x, b.y) - V2::new(a.x, a.y)).len();
            assert!(moved < 30.0, "node {i} jumped {moved:.1}px when nudging one child in a refined group");
        }
        for (i, a) in after.node_world.iter().enumerate() {
            for b in &after.node_world[i + 1..] {
                assert!(!a.overlaps(b), "nodes overlap after drag: {a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn dragging_satellite_leaves_core_in_place() {
        let mut b = Builder::new(Algorithm::Organic);
        let root = b.root();
        let student = b.node(root, "Student", 120.0, 60.0);
        let course = b.node(root, "Course", 120.0, 60.0);
        let program = b.node(root, "Program", 120.0, 60.0);
        let takes = b.node(root, "Takes", 80.0, 80.0);
        let idnr = b.node(root, "idnr", 60.0, 60.0);
        let name = b.node(root, "name", 60.0, 60.0);
        for (from, to) in [(student, takes), (takes, course), (student, program), (program, course), (idnr, student), (name, student)] {
            b.edge(from, to, "---");
        }
        let (diagram, sizes) = b.build();
        let before = layout_diagram(&diagram, &sizes);

        // Lock satellite `idnr` 50px away from its unlocked spot (clear of other nodes).
        let mut moved_diagram = diagram;
        let idnr_rect = before.node_world[idnr.0];
        let dir = V2::new(
            idnr_rect.center().x - before.node_world[student.0].center().x,
            idnr_rect.center().y - before.node_world[student.0].center().y,
        );
        let u = dir * (1.0 / dir.len());
        moved_diagram.nodes[idnr.0].pos =
            Some(crate::geometry::Pt::new((idnr_rect.x + u.x * 50.0).round(), (idnr_rect.y + u.y * 50.0).round()));
        let after = layout_diagram(&moved_diagram, &sizes);

        for core_node in [student, course, program, takes, name] {
            let a = before.node_world[core_node.0].center();
            let b = after.node_world[core_node.0].center();
            let moved = (V2::new(b.x, b.y) - V2::new(a.x, a.y)).len();
            assert!(moved < 1.0, "node {} moved {moved:.1}px when dragging satellite idnr", moved_diagram.nodes[core_node.0].id);
        }
    }

    #[test]
    fn dragging_core_node_moves_neighbours_smoothly() {
        let (ids, before) = er(None);
        let course_idx = ids.iter().position(|id| id == "Course").unwrap();
        let start = before.node_world[course_idx];

        let mut b = Builder::new(Algorithm::Organic);
        let root = b.root();
        let student = b.node(root, "Student", 120.0, 60.0);
        let course = b.node(root, "Course", 120.0, 60.0);
        let program = b.node(root, "Program", 120.0, 60.0);
        let takes = b.node(root, "Takes", 80.0, 80.0);
        let teaches = b.node(root, "Teaches", 80.0, 80.0);
        let in_ = b.node(root, "In", 80.0, 80.0);
        let teacher = b.node(root, "Teacher", 120.0, 60.0);
        let idnr = b.node(root, "idnr", 60.0, 60.0);
        let name = b.node(root, "name", 60.0, 60.0);
        let code = b.node(root, "code", 60.0, 60.0);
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
        let (mut diagram, sizes) = b.build();

        let mut prev = before;
        for step in 1..=15 {
            diagram.nodes[course.0].pos = Some(crate::geometry::Pt::new(start.x + (step as f64) * 15.0, start.y + (step as f64) * 8.0));
            let next = layout_diagram(&diagram, &sizes);
            for (i, a) in next.node_world.iter().enumerate() {
                for b in &next.node_world[i + 1..] {
                    assert!(!a.overlaps(b), "step {step}: overlap between {} and {}", ids[i], ids[i + 1]);
                }
            }
            for (i, id) in ids.iter().enumerate() {
                if i == course.0 {
                    continue;
                }
                let p0 = prev.node_world[i].center();
                let p1 = next.node_world[i].center();
                let jump = (V2::new(p1.x, p1.y) - V2::new(p0.x, p0.y)).len();
                assert!(jump < 60.0, "step {step}: {id} jumped {jump:.1}px on a 17px drag step");
            }
            prev = next;
        }
    }

    #[test]
    fn dragging_group_slightly_does_not_mirror_sibling_group() {
        let mut b = Builder::new(Algorithm::Organic);
        let root = b.root();
        let left = b.group(root);
        let right = b.group(root);
        let l: Vec<NodeId> = (0..4).map(|i| b.node(left, &format!("L{i}"), 120.0, 50.0)).collect();
        let r: Vec<NodeId> = (0..4).rev().map(|i| b.node(right, &format!("R{i}"), 120.0, 50.0)).collect();
        for i in 0..4 {
            b.edge(l[i], r[3 - i], "-->");
        }
        let (mut diagram, sizes) = b.build();
        let before = layout_diagram(&diagram, &sizes);

        let left_origin = before.group_origin[left.0];
        diagram.groups[left.0].pos = Some(crate::geometry::Pt::new(left_origin.x + 20.0, left_origin.y + 15.0));
        let after = layout_diagram(&diagram, &sizes);

        for &nid in &r {
            let a = before.node_world[nid.0].center();
            let b = after.node_world[nid.0].center();
            let moved = (V2::new(b.x, b.y) - V2::new(a.x, a.y)).len();
            assert!(moved < 40.0, "sibling group node jumped {moved:.1}px on a small group drag");
        }
        assert!(!after.group_world[left.0].overlaps(&after.group_world[right.0]));
    }

    #[test]
    fn group_with_large_satellites_packs_compactly() {
        let mut b = Builder::new(Algorithm::Organic);
        let root = b.root();
        let shop = b.group(root);
        let account = b.node(shop, "Account", 172.0, 114.0);
        let customer = b.node(shop, "Customer", 159.0, 86.0);
        let tier = b.node(shop, "Tier", 120.0, 86.0);
        let order = b.node(shop, "Order", 132.0, 72.0);
        let line_item = b.node(shop, "LineItem", 120.0, 86.0);
        let payable = b.node(root, "Payable", 220.0, 72.0);
        b.edge(customer, account, "--|>");
        b.edge(order, payable, "..|>");
        b.edge(order, line_item, "*--");
        b.edge(customer, order, "-->");
        b.edge(customer, tier, "..>");

        let (diagram, sizes) = b.build();
        let placed = layout_diagram(&diagram, &sizes);
        for (i, a) in placed.node_world.iter().enumerate() {
            for b in &placed.node_world[i + 1..] {
                assert!(!a.overlaps(b), "nodes overlap: {a:?} vs {b:?}");
            }
        }
        let shop_box = placed.group_world[shop.0];
        let node_area: f64 =
            [account, customer, tier, order, line_item].iter().map(|n| placed.node_world[n.0].w * placed.node_world[n.0].h).sum();
        let fill = node_area / (shop_box.w * shop_box.h);
        assert!(fill > 0.28, "Shop group is too sparse: fill {fill:.2} ({:.0}x{:.0})", shop_box.w, shop_box.h);
    }

    #[test]
    fn co_ported_and_isolated_nodes_stay_compact_in_groups() {
        let mut b = Builder::new(Algorithm::Organic);
        let root = b.root();
        let economy = b.group(root);
        let plant_group = b.group(root);

        let app_user = b.node(economy, "AppUser", 152.0, 100.0);
        let gacha = b.node(economy, "GachaService", 324.0, 58.0);
        let seed_pack = b.node(economy, "SeedPack", 226.0, 128.0);
        let family = b.node(economy, "PlantFamily", 294.0, 114.0);
        let rarity = b.node(economy, "Rarity", 120.0, 100.0);
        let valuator = b.node(economy, "PlantValuator", 220.0, 72.0);
        b.edge(gacha, seed_pack, "..>");
        b.edge(seed_pack, family, "-->");

        let plant = b.node(plant_group, "Plant", 199.0, 184.0);
        let genome = b.node(plant_group, "Genome", 213.0, 156.0);
        b.edge(plant, genome, "*--");

        b.edge(app_user, plant, "*--");
        b.edge(gacha, plant, "..>");
        b.edge(family, genome, "..>");
        b.edge(valuator, plant, "..>");

        let (diagram, sizes) = b.build();
        let placed = layout_diagram(&diagram, &sizes);
        for (i, a) in placed.node_world.iter().enumerate() {
            for b in &placed.node_world[i + 1..] {
                assert!(!a.overlaps(b), "nodes overlap: {a:?} vs {b:?}");
            }
        }
        let econ_box = placed.group_world[economy.0];
        let econ_nodes = [app_user, gacha, seed_pack, family, rarity, valuator];
        let node_area: f64 = econ_nodes.iter().map(|n| placed.node_world[n.0].w * placed.node_world[n.0].h).sum();
        let fill = node_area / (econ_box.w * econ_box.h);
        assert!(fill > 0.30, "Economy group is too sparse: fill {fill:.2} ({:.0}x{:.0})", econ_box.w, econ_box.h);
    }
}
