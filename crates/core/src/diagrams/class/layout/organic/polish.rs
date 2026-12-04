//! Polishing a layout with groups, where every edge can be seen at once.
//!
//! Each group is laid out on its own and then treated as one rigid box, so the engine never
//! sees how an edge between two groups runs past the nodes inside them, and its stress model
//! leaves room between boxes of very different sizes. These passes work on the whole diagram
//! in world coordinates:
//!
//! - [`compact`] goes children first. Every child of a group (a node, or a group as one box)
//!   slides along x or y towards the middle of its group, as far as it can without crowding a
//!   sibling, shortening an edge below its clearance, or running an edge through a box. It
//!   may add crossings when the edges it shortens are worth more. Children only move towards
//!   the middle, so a group's box only shrinks and the levels above stay valid.
//! - [`unthread`] lets sibling nodes trade places where that untangles the diagram, then
//!   moves a box, or one end of an edge, sideways until the edge no longer runs through the
//!   box. A group may grow for that, as long as it stays clear of everything outside it.

use super::geom::{V2, box_overlap, ray_exit, segment_hits_box, segments_cross};
use super::{CROSSING_LENGTH, THROUGH_LENGTH, build_lifter, clearance, lifted_clearance};
use crate::diagrams::class::layout::{Ctx, GAP, IPt, IRect, Item, Local, group_local_bounds, post_order_groups, to_world};
use crate::diagrams::class::model::{GroupId, NodeId};

/// Edges may graze the corners of a box: shapes such as diamonds and ellipses don't fill them.
const THROUGH_INSET: f64 = 0.8;
/// Slack below an edge's clearance, for rounding.
const SLACK: f64 = 1.0;
/// The engine's least space between two boxes.
const BOX_GAP: f64 = GAP as f64 * 0.75;
/// Moves shorter than this aren't worth making.
const MIN_SHIFT: i32 = 2;

/// Passes over a group (each one along x, then along y) before compaction gives up on it.
const COMPACT_ROUNDS: usize = 8;
/// Fractions of the free distance tried when going the whole way breaks a rule.
const COMPACT_STEPS: [f64; 5] = [1.0, 0.75, 0.5, 0.25, 0.125];

/// Passes over the swaps, and over the edges that run through boxes.
const UNTHREAD_ROUNDS: usize = 4;
/// How far past a box's border an edge should pass once it is threaded out.
const UNTHREAD_MARGIN: f64 = 10.0;
/// Multiples of the shortest step that clears the box, tried in turn.
const UNTHREAD_STEPS: [f64; 3] = [1.0, 1.4, 2.0];
/// The furthest one step may move a node.
const UNTHREAD_REACH: f64 = 320.0;
/// How many of a node's nearest siblings it may trade places with.
const SWAP_NEIGHBOURS: usize = 6;
/// A trade of places has to be worth at least this much edge length.
const SWAP_MIN_GAIN: f64 = 40.0;
/// How many moves unthreading may weigh up. Counted rather than timed, so the result stays
/// deterministic; a diagram of a few dozen nodes needs well under a thousand.
const UNTHREAD_BUDGET: usize = 3000;

/// Moves every group's children towards the middle of the group, children first.
pub(super) fn compact(ctx: &Ctx, local: &mut Local) {
    let mut world = World::new(ctx, local);
    for gid in post_order_groups(ctx.diagram) {
        let mut items = ctx.children(gid);
        items.sort_by_key(|&item| ctx.order(item));
        if items.len() >= 2 {
            compact_group(ctx, local, &mut world, &items);
        }
        local.group_bounds[gid.0] = group_local_bounds(ctx, local, gid);
    }
}

/// Moves nodes so that fewer edges run through boxes, and the diagram untangles, for no
/// more crossings and length than that is worth.
pub(super) fn unthread(ctx: &Ctx, local: &mut Local) {
    let mut world = World::new(ctx, local);
    swap_siblings(ctx, local, &mut world);
    for _ in 0..UNTHREAD_ROUNDS {
        let mut any = false;
        for e in 0..world.edges.len() {
            for k in 0..world.centre.len() {
                if world.evaluations > UNTHREAD_BUDGET {
                    return;
                }
                let (a, b) = world.edges[e];
                if world.hits(a, b, k) && unthread_one(ctx, local, &mut world, e, k) {
                    any = true;
                }
            }
        }
        if !any {
            break;
        }
    }
}

// ----------------------------------------------------------------------
// The diagram in world coordinates
// ----------------------------------------------------------------------

/// Where everything is in world coordinates, kept up to date as items move.
struct World {
    centre: Vec<V2>,
    half: Vec<V2>,
    /// The point each group's children are measured from.
    origin: Vec<V2>,
    edges: Vec<(usize, usize)>,
    clearance: Vec<f64>,
    /// The edges at each node.
    incident: Vec<Vec<usize>>,
    /// Every node inside each group, nested ones included, sorted.
    nodes_in: Vec<Vec<usize>>,
    /// Every group inside each group, itself included, sorted.
    groups_in: Vec<Vec<usize>>,
    /// Moves weighed up so far, against [`UNTHREAD_BUDGET`].
    evaluations: usize,
}

impl World {
    fn new(ctx: &Ctx, local: &Local) -> Self {
        let diagram = ctx.diagram;
        let placed = to_world(ctx, local);
        let centre: Vec<V2> = placed.node_world.iter().map(|r| V2::new(r.x + r.w / 2.0, r.y + r.h / 2.0)).collect();
        let half = placed.node_world.iter().map(|r| V2::new(r.w / 2.0, r.h / 2.0)).collect();
        let origin = placed.group_origin.iter().map(|p| V2::new(p.x, p.y)).collect();

        let mut edges = Vec::new();
        let mut clearances = Vec::new();
        let mut incident = vec![Vec::new(); centre.len()];
        for edge in diagram.edges.iter().filter(|e| e.from != e.to) {
            incident[edge.from.0].push(edges.len());
            incident[edge.to.0].push(edges.len());
            edges.push((edge.from.0, edge.to.0));
            clearances.push(clearance(edge));
        }

        let mut nodes_in = vec![Vec::new(); diagram.groups.len()];
        let mut groups_in = vec![Vec::new(); diagram.groups.len()];
        for g in &diagram.groups {
            let mut at = Some(g.gid);
            while let Some(a) = at {
                nodes_in[a.0].extend(g.children_nodes.iter().map(|n| n.0));
                groups_in[a.0].push(g.gid.0);
                at = diagram.groups[a.0].parent;
            }
        }
        nodes_in.iter_mut().chain(groups_in.iter_mut()).for_each(|list| list.sort_unstable());

        Self { centre, half, origin, edges, clearance: clearances, incident, nodes_in, groups_in, evaluations: 0 }
    }

    /// The box an item occupies, as its lowest and highest corner.
    fn bounds(&self, local: &Local, item: Item) -> (V2, V2) {
        match item {
            Item::Node(n) => (self.centre[n.0] - self.half[n.0], self.centre[n.0] + self.half[n.0]),
            Item::Group(g) => {
                let b: IRect = local.group_bounds[g.0];
                let o = self.origin[g.0];
                (V2::new(o.x + b.x as f64, o.y + b.y as f64), V2::new(o.x + b.right() as f64, o.y + b.bottom() as f64))
            }
        }
    }

    fn nodes_of(&self, item: Item) -> Vec<usize> {
        match item {
            Item::Node(n) => vec![n.0],
            Item::Group(g) => self.nodes_in[g.0].clone(),
        }
    }

    /// The edges at any of `nodes`, each once.
    fn edges_at(&self, nodes: impl IntoIterator<Item = usize>) -> Vec<usize> {
        let mut out: Vec<usize> = nodes.into_iter().flat_map(|n| self.incident[n].iter().copied()).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    fn translate(&mut self, local: &mut Local, item: Item, by: IPt) {
        let d = V2::new(by.x as f64, by.y as f64);
        match item {
            Item::Node(n) => {
                local.node_pos[n.0] = IPt { x: local.node_pos[n.0].x + by.x, y: local.node_pos[n.0].y + by.y };
                self.centre[n.0] = self.centre[n.0] + d;
            }
            Item::Group(g) => {
                local.group_pos[g.0] = IPt { x: local.group_pos[g.0].x + by.x, y: local.group_pos[g.0].y + by.y };
                for &n in &self.nodes_in[g.0] {
                    self.centre[n] = self.centre[n] + d;
                }
                for &sub in &self.groups_in[g.0] {
                    self.origin[sub] = self.origin[sub] + d;
                }
            }
        }
    }

    /// Whether the edge from `a` to `b` runs through box `k`.
    fn hits(&self, a: usize, b: usize, k: usize) -> bool {
        k != a && k != b && segment_hits_box(self.centre[a], self.centre[b], self.centre[k], self.half[k] * THROUGH_INSET)
    }

    /// The visible length of edge `e` between its two boxes.
    fn visible(&self, e: usize) -> f64 {
        let (a, b) = self.edges[e];
        let delta = self.centre[b] - self.centre[a];
        let len = delta.len();
        if len < 1e-9 {
            return 0.0;
        }
        let u = delta * (1.0 / len);
        len - ray_exit(self.half[a], u) - ray_exit(self.half[b], u)
    }

    /// How tangled the `moving` nodes and their `edges` are: the edges through boxes they are
    /// involved in, and their crossings and edge lengths as one cost.
    fn score(&self, moving: &[bool], edges: &[usize]) -> (usize, f64) {
        let movers: Vec<usize> = (0..self.centre.len()).filter(|&k| moving[k]).collect();
        let edge_moves = |f: usize| moving[self.edges[f].0] || moving[self.edges[f].1];
        let (mut cross, mut through) = (0, 0);
        let mut length = 0.0;
        for &e in edges {
            let (a, b) = self.edges[e];
            length += (self.centre[b] - self.centre[a]).len();
            for (f, &(c, d)) in self.edges.iter().enumerate() {
                // Pairs of moving edges are counted once, from the lower index.
                if f == e || (f < e && edge_moves(f)) || a == c || a == d || b == c || b == d {
                    continue;
                }
                if segments_cross(self.centre[a], self.centre[b], self.centre[c], self.centre[d]) {
                    cross += 1;
                }
            }
            through += (0..self.centre.len()).filter(|&k| self.hits(a, b, k)).count();
        }
        for (f, &(c, d)) in self.edges.iter().enumerate() {
            if !edge_moves(f) {
                through += movers.iter().filter(|&&k| self.hits(c, d, k)).count();
            }
        }
        (through, cross as f64 * CROSSING_LENGTH + length)
    }
}

// ----------------------------------------------------------------------
// Compaction
// ----------------------------------------------------------------------

/// An edge between two siblings, as the engine saw it: between their boxes.
struct Lifted {
    a: usize,
    b: usize,
    clearance: f64,
}

fn compact_group(ctx: &Ctx, local: &mut Local, world: &mut World, items: &[Item]) {
    let lift = build_lifter(ctx, items);
    let mut lifted = Vec::new();
    for edge in &ctx.diagram.edges {
        if let (Some((a, da)), Some((b, db))) = (lift(edge.from), lift(edge.to))
            && a != b
        {
            lifted.push(Lifted { a, b, clearance: lifted_clearance(edge, da, db) });
        }
    }

    let gap = GAP as f64;
    for _ in 0..COMPACT_ROUNDS {
        let mut moved = 0;
        for axis in [Axis::X, Axis::Y] {
            let boxes: Vec<(V2, V2)> = items.iter().map(|&item| world.bounds(local, item)).collect();
            let lo = boxes.iter().fold(V2::new(f64::INFINITY, f64::INFINITY), |m, b| V2::new(m.x.min(b.0.x), m.y.min(b.0.y)));
            let hi = boxes.iter().fold(V2::new(f64::NEG_INFINITY, f64::NEG_INFINITY), |m, b| V2::new(m.x.max(b.1.x), m.y.max(b.1.y)));
            let middle = axis.of((lo + hi) * 0.5);

            // The ones nearest the middle go first, so the ones further out can follow them in.
            let mut order: Vec<usize> = (0..items.len()).collect();
            let off_middle = |i: usize| (axis.of((boxes[i].0 + boxes[i].1) * 0.5) - middle).abs();
            order.sort_by(|&i, &j| off_middle(i).total_cmp(&off_middle(j)).then(i.cmp(&j)));

            for i in order {
                let (ilo, ihi) = world.bounds(local, items[i]);
                let toward = middle - axis.of((ilo + ihi) * 0.5);
                if toward.abs() < MIN_SHIFT as f64 {
                    continue;
                }
                let sign = toward.signum();
                // How far it can go before it comes within `gap` of a sibling in its way.
                let mut free = toward.abs();
                for (j, &other) in items.iter().enumerate() {
                    if j == i {
                        continue;
                    }
                    let (jlo, jhi) = world.bounds(local, other);
                    let across = axis.other().of(ihi).min(axis.other().of(jhi)) - axis.other().of(ilo).max(axis.other().of(jlo));
                    if across <= -gap {
                        continue; // Beside its path, not in it.
                    }
                    let room = if sign > 0.0 { axis.of(jlo) - axis.of(ihi) } else { axis.of(ilo) - axis.of(jhi) };
                    if room > -gap * 0.5 {
                        free = free.min((room - gap).max(0.0));
                    }
                }
                if free >= MIN_SHIFT as f64
                    && let Some(shift) = try_shift(local, world, items, &lifted, i, axis.step(sign), free)
                {
                    moved += shift;
                }
            }
        }
        if moved == 0 {
            break;
        }
    }
}

/// Moves item `i` along the unit step `dir` by the largest of [`COMPACT_STEPS`] of `free` that
/// breaks no rule; returns how far it went.
fn try_shift(local: &mut Local, world: &mut World, items: &[Item], lifted: &[Lifted], i: usize, dir: IPt, free: f64) -> Option<i32> {
    let item = items[i];
    let mut moving = vec![false; world.centre.len()];
    let nodes = world.nodes_of(item);
    for &n in &nodes {
        moving[n] = true;
    }
    let edges = world.edges_at(nodes);
    // Edges inside the item move along with it and keep their length.
    let leaving: Vec<usize> = edges.iter().copied().filter(|&e| moving[world.edges[e].0] != moving[world.edges[e].1]).collect();
    let mine: Vec<&Lifted> = lifted.iter().filter(|l| l.a == i || l.b == i).collect();

    let (through_before, cost_before) = world.score(&moving, &edges);
    let visible_before: Vec<f64> = leaving.iter().map(|&e| world.visible(e)).collect();
    let sibling_gap_before: Vec<f64> = mine.iter().map(|l| sibling_gap(world, local, items, l)).collect();

    let mut tried = Vec::new();
    for step in COMPACT_STEPS {
        let dist = (free * step).floor() as i32;
        if dist < MIN_SHIFT || tried.contains(&dist) {
            continue;
        }
        tried.push(dist);
        let by = IPt { x: dir.x * dist, y: dir.y * dist };
        world.translate(local, item, by);

        let clear = leaving.iter().zip(&visible_before).all(|(&e, &before)| world.visible(e) >= (world.clearance[e] - SLACK).min(before))
            && mine
                .iter()
                .zip(&sibling_gap_before)
                .all(|(l, &before)| sibling_gap(world, local, items, l) >= (l.clearance - SLACK).min(before));
        if clear {
            let (through, cost) = world.score(&moving, &edges);
            if through <= through_before && cost <= cost_before + 1e-6 {
                return Some(dist);
            }
        }
        world.translate(local, item, IPt { x: -by.x, y: -by.y });
    }
    None
}

/// The visible length of a lifted edge between the boxes of two siblings.
fn sibling_gap(world: &World, local: &Local, items: &[Item], l: &Lifted) -> f64 {
    let (alo, ahi) = world.bounds(local, items[l.a]);
    let (blo, bhi) = world.bounds(local, items[l.b]);
    let delta = (blo + bhi) * 0.5 - (alo + ahi) * 0.5;
    let len = delta.len();
    if len < 1e-9 {
        return 0.0;
    }
    let u = delta * (1.0 / len);
    len - ray_exit((ahi - alo) * 0.5, u) - ray_exit((bhi - blo) * 0.5, u)
}

#[derive(Clone, Copy)]
enum Axis {
    X,
    Y,
}

impl Axis {
    fn of(self, v: V2) -> f64 {
        match self {
            Axis::X => v.x,
            Axis::Y => v.y,
        }
    }

    fn other(self) -> Axis {
        match self {
            Axis::X => Axis::Y,
            Axis::Y => Axis::X,
        }
    }

    /// One pixel along this axis, in the direction of `sign`.
    fn step(self, sign: f64) -> IPt {
        let d = if sign < 0.0 { -1 } else { 1 };
        match self {
            Axis::X => IPt { x: d, y: 0 },
            Axis::Y => IPt { x: 0, y: d },
        }
    }
}

// ----------------------------------------------------------------------
// Unthreading
// ----------------------------------------------------------------------

/// Nodes moving together, each by its own step.
type Moves = Vec<(usize, IPt)>;

/// Lets sibling nodes trade places wherever that makes for fewer crossings and shorter edges.
fn swap_siblings(ctx: &Ctx, local: &mut Local, world: &mut World) {
    for _ in 0..UNTHREAD_ROUNDS {
        let mut any = false;
        for x in 0..world.centre.len() {
            let mut best: Option<(f64, Moves)> = None;
            for y in nearest_siblings(ctx, world, x) {
                if world.evaluations > UNTHREAD_BUDGET {
                    return;
                }
                let moves = with_clearance(local, world, swap(world, x, y));
                if let Some(gain) = gain_of(ctx, local, world, &moves, false)
                    && best.as_ref().is_none_or(|(g, _)| gain > g + 1e-6)
                {
                    best = Some((gain, moves));
                }
            }
            if let Some((_, moves)) = best {
                apply(ctx, local, world, &moves);
                any = true;
            }
        }
        if !any {
            break;
        }
    }
}

/// Tries to get edge `e` out of box `k`, by moving `k` or one end of `e` sideways, or by
/// letting one of them trade places with a sibling.
fn unthread_one(ctx: &Ctx, local: &mut Local, world: &mut World, e: usize, k: usize) -> bool {
    let (a, b) = world.edges[e];
    let (pa, pb, pk) = (world.centre[a], world.centre[b], world.centre[k]);
    let len = (pb - pa).len();
    if len < 1e-9 {
        return false;
    }
    let dir = (pb - pa) * (1.0 / len);
    let normal = V2::new(-dir.y, dir.x);
    let off = dot(pk - pa, normal);
    let side = if off >= 0.0 { 1.0 } else { -1.0 };
    let reach = normal.x.abs() * world.half[k].x + normal.y.abs() * world.half[k].y;
    // How far the line has to move, relative to `k`, to pass beside it.
    let need = reach + UNTHREAD_MARGIN - off.abs();
    if need <= 0.0 {
        return false;
    }
    let t = (dot(pk - pa, dir) / len).clamp(0.05, 0.95);

    // `k` steps away from the line; an end steps the other way, by more the further it is
    // from `k`. Each step goes straight off the line, or along whichever axis does the same.
    let mut candidates: Vec<Moves> = Vec::new();
    for (node, toward, scale) in [(k, side, 1.0), (a, -side, 1.0 / (1.0 - t)), (b, -side, 1.0 / t)] {
        for step in UNTHREAD_STEPS {
            let amount = toward * need * scale * step;
            let mut steps = vec![normal * amount];
            if normal.x.abs() > 0.2 {
                steps.push(V2::new(amount / normal.x, 0.0));
            }
            if normal.y.abs() > 0.2 {
                steps.push(V2::new(0.0, amount / normal.y));
            }
            for d in steps {
                if d.len() <= UNTHREAD_REACH && d.len() >= MIN_SHIFT as f64 {
                    candidates.push(vec![(node, IPt { x: d.x.round() as i32, y: d.y.round() as i32 })]);
                }
            }
        }
    }
    for x in [k, a, b] {
        candidates.extend(nearest_siblings(ctx, world, x).into_iter().map(|y| swap(world, x, y)));
    }

    let mut best: Option<(f64, Moves)> = None;
    for moves in candidates {
        let moves = with_clearance(local, world, moves);
        if let Some(gain) = gain_of(ctx, local, world, &moves, true)
            && best.as_ref().is_none_or(|(g, _)| gain > g + 1e-6)
        {
            best = Some((gain, moves));
        }
    }
    let Some((_, moves)) = best else {
        return false;
    };
    apply(ctx, local, world, &moves);
    true
}

fn dot(a: V2, b: V2) -> f64 {
    a.x * b.x + a.y * b.y
}

/// The nodes in the same group as `x` that are nearest to it, nearest first.
fn nearest_siblings(ctx: &Ctx, world: &World, x: usize) -> Vec<usize> {
    let group = ctx.diagram.nodes[x].group;
    let mut out: Vec<usize> = ctx.diagram.groups[group.0].children_nodes.iter().map(|n| n.0).filter(|&y| y != x).collect();
    let at = world.centre[x];
    out.sort_by(|&p, &q| (world.centre[p] - at).len().total_cmp(&(world.centre[q] - at).len()).then(p.cmp(&q)));
    out.truncate(SWAP_NEIGHBOURS);
    out
}

/// The moves that make `x` and `y` trade centres.
fn swap(world: &World, x: usize, y: usize) -> Moves {
    let d = world.centre[y] - world.centre[x];
    let by = IPt { x: d.x.round() as i32, y: d.y.round() as i32 };
    vec![(x, by), (y, IPt { x: -by.x, y: -by.y })]
}

/// `moves`, with each moving node pushed further along any of its edges to a node that stays,
/// where the move left that edge shorter than its clearance.
fn with_clearance(local: &mut Local, world: &mut World, mut moves: Moves) -> Moves {
    let index_of = |moves: &Moves, n: usize| moves.iter().position(|&(m, _)| m == n);
    let edges = world.edges_at(moves.iter().map(|&(n, _)| n));
    for _ in 0..3 {
        for &(node, by) in &moves {
            world.translate(local, Item::Node(NodeId(node)), by);
        }
        let mut push = vec![V2::default(); moves.len()];
        for &e in &edges {
            let (a, b) = world.edges[e];
            let (i, other) = match (index_of(&moves, a), index_of(&moves, b)) {
                (Some(i), None) => (i, b),
                (None, Some(i)) => (i, a),
                _ => continue,
            };
            let short = world.clearance[e] - world.visible(e);
            if short > 0.0 {
                let away = world.centre[moves[i].0] - world.centre[other];
                push[i] = push[i] + away * ((short + 1.0) / away.len().max(1e-9));
            }
        }
        for &(node, by) in &moves {
            world.translate(local, Item::Node(NodeId(node)), IPt { x: -by.x, y: -by.y });
        }
        if push.iter().all(|p| p.len() < 0.5) {
            break;
        }
        for (m, p) in moves.iter_mut().zip(push) {
            m.1 = IPt { x: m.1.x + p.x.round() as i32, y: m.1.y + p.y.round() as i32 };
        }
    }
    moves
}

fn apply(ctx: &Ctx, local: &mut Local, world: &mut World, moves: &[(usize, IPt)]) {
    for &(node, by) in moves {
        world.translate(local, Item::Node(NodeId(node)), by);
    }
    for &(node, _) in moves {
        refit(ctx, local, ctx.diagram.nodes[node].group);
    }
}

/// What `moves` is worth, when it is allowed: the edges through boxes it removes, less the
/// crossings and length it adds. With `unthreads` it must remove an edge through a box;
/// otherwise it must not add one, and must be worth at least [`SWAP_MIN_GAIN`]. Leaves
/// everything where it was.
fn gain_of(ctx: &Ctx, local: &mut Local, world: &mut World, moves: &[(usize, IPt)], unthreads: bool) -> Option<f64> {
    world.evaluations += 1;
    let mut moving = vec![false; world.centre.len()];
    for &(node, _) in moves {
        moving[node] = true;
    }
    let edges = world.edges_at(moves.iter().map(|&(n, _)| n));
    let (through_before, cost_before) = world.score(&moving, &edges);
    let visible_before: Vec<f64> = edges.iter().map(|&e| world.visible(e)).collect();
    let mut saved: Vec<(usize, IRect)> = Vec::new();
    for &(node, _) in moves {
        for g in enclosing(ctx, ctx.diagram.nodes[node].group) {
            if !saved.iter().any(|&(s, _)| s == g.0) {
                saved.push((g.0, local.group_bounds[g.0]));
            }
        }
    }

    apply(ctx, local, world, moves);
    let mut gain = None;
    let clear = edges.iter().zip(&visible_before).all(|(&e, &before)| world.visible(e) >= (world.clearance[e] - SLACK).min(before));
    if clear && moves.iter().all(|&(node, _)| fits(ctx, local, world, node)) {
        let (through, cost) = world.score(&moving, &edges);
        let value = (through_before as f64 - through as f64) * THROUGH_LENGTH - (cost - cost_before);
        let wanted = if unthreads { through < through_before && value > 0.0 } else { through <= through_before && value > SWAP_MIN_GAIN };
        if wanted {
            gain = Some(value);
        }
    }
    for &(node, by) in moves {
        world.translate(local, Item::Node(NodeId(node)), IPt { x: -by.x, y: -by.y });
    }
    for (g, b) in saved {
        local.group_bounds[g] = b;
    }
    gain
}

/// `group` and the groups around it, up to but not including the root.
fn enclosing<'a>(ctx: &'a Ctx, group: GroupId) -> impl Iterator<Item = GroupId> + 'a {
    std::iter::successors(Some(group), |g| ctx.diagram.groups[g.0].parent).filter(|&g| g != ctx.diagram.root)
}

/// Fits the boxes of `group` and the groups around it to what they hold.
fn refit(ctx: &Ctx, local: &mut Local, group: GroupId) {
    for g in enclosing(ctx, group).collect::<Vec<_>>() {
        local.group_bounds[g.0] = group_local_bounds(ctx, local, g);
    }
}

/// Whether `node`, and every group around it, keeps clear of everything it doesn't hold.
fn fits(ctx: &Ctx, local: &Local, world: &World, node: usize) -> bool {
    let pad = V2::new(BOX_GAP / 2.0, BOX_GAP / 2.0);
    let clear = |c1: V2, h1: V2, c2: V2, h2: V2| {
        let o = box_overlap(c1, h1 + pad, c2, h2 + pad);
        o.x <= 0.5 || o.y <= 0.5
    };
    let (c, h) = (world.centre[node], world.half[node]);
    if !(0..world.centre.len()).all(|u| u == node || clear(c, h, world.centre[u], world.half[u])) {
        return false;
    }
    let group_box = |g: usize| {
        let (lo, hi) = world.bounds(local, Item::Group(GroupId(g)));
        ((lo + hi) * 0.5, (hi - lo) * 0.5)
    };
    let root = ctx.diagram.root.0;
    let around: Vec<usize> = enclosing(ctx, ctx.diagram.nodes[node].group).map(|g| g.0).collect();
    for g in (0..ctx.diagram.groups.len()).filter(|&g| g != root && !around.contains(&g)) {
        let (gc, gh) = group_box(g);
        if !clear(c, h, gc, gh) {
            return false;
        }
    }
    // The groups around `node` may have grown; they must stay clear of what they don't hold.
    for &g in &around {
        let (gc, gh) = group_box(g);
        let holds = |u: usize| world.nodes_in[g].binary_search(&u).is_ok();
        if !(0..world.centre.len()).all(|u| holds(u) || clear(gc, gh, world.centre[u], world.half[u])) {
            return false;
        }
        let related = |o: usize| o == root || world.groups_in[g].binary_search(&o).is_ok() || world.groups_in[o].binary_search(&g).is_ok();
        for other in (0..ctx.diagram.groups.len()).filter(|&o| !related(o)) {
            let (oc, oh) = group_box(other);
            if !clear(gc, gh, oc, oh) {
                return false;
            }
        }
    }
    true
}
