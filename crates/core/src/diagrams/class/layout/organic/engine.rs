//! The organic layout engine, working on an abstract graph of boxes.
//!
//! Pipeline:
//! 1. Leaves hanging off a node with other connections (ER attributes, single-use
//!    helper classes, ...) are peeled off as *satellites* of that anchor node.
//!    The anchor reserves a halo of space for them.
//! 2. Each connected component of the remaining *core* is laid out with stress
//!    majorization: graph distances become geometric distances. An edge's ideal length is
//!    its visible clearance plus whatever the two boxes occupy along the edge, so the
//!    targets are recomputed from the current directions as the layout settles.
//!    It starts from classical MDS, so it is deterministic and needs no randomness.
//! 3. Crossings and edges running through boxes are removed with local moves
//!    (re-placing a node around its neighbours, or swapping two nodes), followed by
//!    stress polishing that is not allowed to bring the crossings back.
//! 4. Satellites are fanned out into the widest free angular gaps around their anchor.
//! 5. Components are packed into rows, then boxes that overlap or sit closer than their
//!    edge's clearance are pushed apart.
//!
//! Fixed (locked) boxes never move; the free boxes are laid out around them.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};
use std::f64::consts::{PI, TAU};

use crate::math;

use super::geom::{V2, box_overlap, ray_exit, segment_hits_box, segments_cross};

pub struct Input<'a> {
    /// Width and height of every box.
    pub sizes: &'a [(f64, f64)],
    /// Center position of boxes that must not move.
    pub fixed: &'a [Option<V2>],
    /// Undirected connections between boxes (duplicates and self loops are fine).
    pub edges: &'a [(usize, usize)],
    /// For every edge, the visible length it needs between the two box borders, measured
    /// along the line between the centres: arrowheads, a stem and the label.
    pub clearance: &'a [f64],
    /// `(upper, lower)` pairs that should preferably point downward (inheritance).
    pub downward: &'a [(usize, usize)],
    /// Where the free boxes would be if nothing were fixed. Used as the starting point
    /// so that locking (dragging) one box leaves the rest of the layout where it was.
    pub initial: Option<&'a [V2]>,
    /// Boxes that represent child groups (never peeled off as satellites).
    pub is_group: &'a [bool],
    /// Dimensionless fixed external anchor points used to orient a group toward outside edges.
    pub is_virtual: &'a [bool],
    /// Whether `initial` acts as a tether (drag stability) rather than just a warm start.
    pub tether_to_initial: bool,
}

#[derive(Debug, Clone)]
pub struct Params {
    /// Minimum distance between any two boxes.
    pub gap: f64,
    /// Spacing between packed components.
    pub component_gap: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self { gap: 16.0, component_gap: 60.0 }
    }
}

const STRESS_WEIGHT: f64 = 1.0;
const CROSS_COST: f64 = 3.0;
const THROUGH_COST: f64 = 4.0;
const OVERLAP_COST: f64 = 6.0;
/// An edge passing close by a box it doesn't belong to.
const NEAR_COST: f64 = 1.2;
/// Two edges leaving a box at almost the same angle.
const ANGLE_COST: f64 = 1.5;
const MIN_ANGLE: f64 = PI / 7.0;
/// How strongly boxes stick to their unlocked position when something is locked,
/// relative to the pull of all other boxes together.
const TETHER: f64 = 0.4;
/// Stress iterations between recomputing the ideal distances from the current directions.
const REFRESH_EVERY: usize = 16;
/// Shortfalls and overlaps smaller than this are left alone, so the relaxation settles.
const RELAX_TOLERANCE: f64 = 0.5;
/// Rounds the final relaxation spends pushing boxes apart.
const RELAX_ROUNDS: usize = 300;
/// How far a satellite may sit beyond its clearance, as multiples of it, when the nearest
/// spot is taken.
const SATELLITE_STRETCH: [f64; 3] = [1.0, 1.5, 2.5];
/// Moves that improve the energy less than this aren't worth disturbing the layout for.
const MIN_GAIN: f64 = 0.05;
/// Higher bar while tethered to an existing layout, so small drags don't cause jumps.
const TETHERED_MIN_GAIN: f64 = 0.5;
/// Components bigger than this only get one starting shape.
const MULTI_START_LIMIT: usize = 60;
/// Roughly how many segment tests untangling may spend per component before it stops
/// early. Counted rather than timed, so the result stays deterministic.
const UNTANGLE_BUDGET: usize = 2_000_000;
/// Edges may graze the corners of a box's bounding rectangle: shapes such as diamonds
/// and ellipses don't fill them.
const THROUGH_INSET: f64 = 0.8;
/// Clearance an edge should keep from boxes it passes by.
const NEAR_MARGIN: f64 = 14.0;
/// Cap on per-edge multiplicity when weighting crossings and through-box conflicts.
const MAX_CONFLICT_WEIGHT: usize = 8;
/// How strongly virtual external ports pull in stress relative to internal edges.
const PORT_STRESS_SCALE: f64 = 0.30;
/// Preferred width-to-height ratio when orienting components or packing rows.
const TARGET_ASPECT: f64 = 1.3;

/// What is wrong around one node.
#[derive(Debug, Clone, Copy, Default)]
struct Conflicts {
    /// Edge crossings.
    cross: usize,
    /// Edges running through a box.
    through: usize,
    /// Edges passing uncomfortably close to a box.
    near: usize,
    /// Box overlap, roughly one per overlapping pair.
    overlap: f64,
}

impl Conflicts {
    /// Hard problems, the ones polishing must never make worse.
    fn hard(&self) -> usize {
        self.cross + self.through
    }

    fn is_clean(&self) -> bool {
        self.cross == 0 && self.through == 0 && self.near == 0 && self.overlap <= 0.0
    }

    fn cost(&self) -> f64 {
        CROSS_COST * self.cross as f64 + THROUGH_COST * self.through as f64 + NEAR_COST * self.near as f64 + OVERLAP_COST * self.overlap
    }
}

/// Lay out the graph; returns the center of every box.
pub fn layout(input: &Input, params: &Params) -> Vec<V2> {
    let mut engine = Engine::new(input, params);
    if let Some(initial) = input.initial {
        for (v, &p) in initial.iter().enumerate().take(engine.n) {
            if engine.is_free(v) {
                engine.pos[v] = p;
            }
        }
    }
    engine.run(input.initial.is_some() && input.tether_to_initial);
    engine.pos
}

/// Starting from `input.initial`, only push apart boxes that overlap and edges that are too
/// short; everything else stays exactly where it is.
pub fn separate(input: &Input, params: &Params) -> Vec<V2> {
    let mut engine = Engine::new(input, params);
    if let Some(initial) = input.initial {
        for (v, &p) in initial.iter().enumerate().take(engine.n) {
            if engine.is_free(v) {
                engine.pos[v] = p;
            }
        }
    }
    engine.relax();
    engine.pos
}

/// Settle positions starting from `input.initial` after child groups changed size: runs
/// direction-aware stress majorization (preserving the existing relative arrangement),
/// quick guarded untangling, packing of any disconnected components, and overlap relaxation.
pub fn settle(input: &Input, params: &Params) -> Vec<V2> {
    let mut engine = Engine::new(input, params);
    if let Some(initial) = input.initial {
        for (v, &p) in initial.iter().enumerate().take(engine.n) {
            if engine.is_free(v) {
                engine.pos[v] = p;
            }
        }
    }
    engine.settle();
    engine.pos
}

struct Engine<'a> {
    p: &'a Params,
    n: usize,
    half: Vec<V2>,
    fixed: Vec<Option<V2>>,
    is_group: Vec<bool>,
    is_virtual: Vec<bool>,
    tether_to_initial: bool,
    nbrs: Vec<Vec<usize>>,
    edges: Vec<(usize, usize)>,
    /// Clearance of every neighbour in `nbrs`, in the same order.
    nbr_clearance: Vec<Vec<f64>>,
    /// Edge multiplicity of every neighbour in `nbrs`, in the same order.
    nbr_weight: Vec<Vec<usize>>,
    /// Edge multiplicity of every edge in `edges`.
    edge_weight: Vec<usize>,
    downward: Vec<(usize, usize)>,
    /// For satellites: the node they hang off.
    anchor: Vec<Option<usize>>,
    satellites: Vec<Vec<usize>>,
    /// Radius of the box itself, between its inscribed and circumscribed circle.
    own_radius: Vec<f64>,
    /// Extra room around a node for its satellites and for edges to keep apart.
    halo: Vec<f64>,
    pos: Vec<V2>,

    // The "scene" conflicts are counted against: which nodes and edges exist right now.
    active: Vec<bool>,
    scene_edges: Vec<(usize, usize)>,
    scene_edge_weights: Vec<usize>,
    incident: Vec<Vec<usize>>,
    /// Energy evaluations spent on the current component.
    evaluations: usize,
    /// The unlocked layout; set while stress should stay close to it.
    initial: Option<Vec<V2>>,
    tether: Option<Vec<V2>>,
}

/// Ideal distances between the core nodes of one component.
struct Distances {
    local: Vec<usize>,
    m: usize,
    d: Vec<f64>,
    /// Stress weights, `1 / d²`.
    w: Vec<f64>,
}

impl Distances {
    fn get(&self, a: usize, b: usize) -> f64 {
        self.d[self.local[a] * self.m + self.local[b]]
    }

    fn weight(&self, a: usize, b: usize) -> f64 {
        self.w[self.local[a] * self.m + self.local[b]]
    }
}

impl<'a> Engine<'a> {
    fn new(input: &Input, p: &'a Params) -> Self {
        let n = input.sizes.len();
        let half: Vec<V2> = input.sizes.iter().map(|&(w, h)| V2::new(w / 2.0, h / 2.0)).collect();
        let is_group: Vec<bool> = if input.is_group.len() == n { input.is_group.to_vec() } else { vec![false; n] };
        let is_virtual: Vec<bool> = if input.is_virtual.len() == n { input.is_virtual.to_vec() } else { vec![false; n] };

        // Parallel edges between two boxes share the largest clearance among them and track multiplicity.
        let mut edge_info: BTreeMap<(usize, usize), (f64, usize)> = BTreeMap::new();
        for (&(a, b), &c) in input.edges.iter().zip(input.clearance) {
            if a != b && a < n && b < n {
                let entry = edge_info.entry((a.min(b), a.max(b))).or_insert((0.0, 0));
                entry.0 = entry.0.max(c);
                entry.1 += 1;
            }
        }
        let mut nbrs = vec![Vec::new(); n];
        for &(a, b) in edge_info.keys() {
            nbrs[a].push(b);
            nbrs[b].push(a);
        }
        for list in &mut nbrs {
            list.sort_unstable();
        }
        let nbr_clearance: Vec<Vec<f64>> = (0..n).map(|a| nbrs[a].iter().map(|&b| edge_info[&(a.min(b), a.max(b))].0).collect()).collect();
        let nbr_weight: Vec<Vec<usize>> = (0..n).map(|a| nbrs[a].iter().map(|&b| edge_info[&(a.min(b), a.max(b))].1).collect()).collect();
        let edges: Vec<(usize, usize)> = (0..n).flat_map(|a| nbrs[a].iter().filter(move |&&b| a < b).map(move |&b| (a, b))).collect();
        let edge_weight: Vec<usize> = edges.iter().map(|&(a, b)| edge_info[&(a, b)].1).collect();

        let keep_fixed_satellites = input.initial.is_some() && input.tether_to_initial;
        let anchor: Vec<Option<usize>> = (0..n)
            .map(|i| match nbrs[i].as_slice() {
                [a] if !is_group[i]
                    && !is_virtual[i]
                    && !is_virtual[*a]
                    && (input.fixed[i].is_none() || keep_fixed_satellites)
                    && nbrs[*a].len() > 1 =>
                {
                    Some(*a)
                }
                _ => None,
            })
            .collect();
        let mut satellites = vec![Vec::new(); n];
        for (i, a) in anchor.iter().enumerate() {
            if let Some(a) = *a {
                satellites[a].push(i);
            }
        }

        let own_radius: Vec<f64> = (0..n)
            .map(|i| {
                // Between the inscribed and circumscribed circle: shapes rarely fill their box.
                0.5 * (half[i].len() + half[i].x.max(half[i].y))
            })
            .collect();
        let halo = (0..n)
            .map(|i| {
                if is_virtual[i] {
                    return 0.0;
                }
                // Busy nodes need room around them to keep their edges apart.
                let real_deg = nbrs[i].iter().filter(|&&u| !is_virtual[u]).count();
                let busy = 6.0 * real_deg.saturating_sub(3) as f64;
                let sats = &satellites[i];
                let core_deg = nbrs[i].iter().filter(|&&u| !is_virtual[u] && anchor[u].is_none()).count();
                // Core leaves have most of the circle open on the outside, so a few satellites
                // (or more on a wide anchor) don't need to push their single core edge away.
                if sats.is_empty() || (core_deg <= 1 && (sats.len() <= 3 || (sats.len() <= 5 && own_radius[i] >= 90.0))) {
                    return busy;
                }
                let sat_r = sats.iter().map(|&s| half[s].len()).fold(0.0, f64::max);
                let sat_clearance = sats.iter().map(|&s| nbr_clearance[i][nbrs[i].binary_search(&s).unwrap()]).fold(0.0, f64::max);
                busy + (2.0 * sat_r + sat_clearance) * (0.12 + 0.05 * sats.len().min(5) as f64)
            })
            .collect();

        Self {
            p,
            n,
            half,
            fixed: input.fixed.to_vec(),
            is_group,
            is_virtual,
            tether_to_initial: input.tether_to_initial,
            nbrs,
            edges,
            nbr_clearance,
            nbr_weight,
            edge_weight,
            downward: input.downward.to_vec(),
            anchor,
            satellites,
            own_radius,
            halo,
            pos: input.fixed.iter().map(|f| f.unwrap_or_default()).collect(),
            active: vec![false; n],
            scene_edges: Vec::new(),
            scene_edge_weights: Vec::new(),
            incident: vec![Vec::new(); n],
            evaluations: 0,
            initial: input.initial.map(<[V2]>::to_vec),
            tether: None,
        }
    }

    fn is_core(&self, i: usize) -> bool {
        self.anchor[i].is_none()
    }

    fn is_free(&self, i: usize) -> bool {
        self.fixed[i].is_none()
    }

    fn run(&mut self, tethered: bool) {
        let components = self.core_components();
        for core in &components {
            if tethered && core.iter().all(|&v| self.is_free(v)) {
                continue; // Nothing fixed here: it would come out exactly as it starts.
            }
            self.layout_core(core);
            self.place_satellites(core);
        }
        let full: Vec<Vec<usize>> = components
            .iter()
            .map(|core| {
                let mut all: Vec<usize> = core.iter().flat_map(|&c| std::iter::once(c).chain(self.satellites[c].iter().copied())).collect();
                all.sort_unstable();
                all
            })
            .collect();
        if !tethered {
            self.separate_port_components(&full);
            self.pack(&full);
        }
        self.relax();
    }

    /// Re-settle from current positions after box sizes changed, keeping the relative topology.
    fn settle(&mut self) {
        let components = self.core_components();
        let tethered = self.tether_to_initial && self.initial.is_some();
        for core in &components {
            if core.len() > 1 {
                self.evaluations = 0;
                self.set_scene(core);
                if tethered {
                    self.tether = self.initial.clone();
                }
                let mut dist = self.ideal_distances(core, true);
                // Pull boxes tightly into their updated sizes without flipping topology.
                self.stress(core, &mut dist, 80, false);
                dist = self.ideal_distances(core, true);
                let improved = self.untangle(core, &dist);
                if improved {
                    self.stress(core, &mut dist, 30, true);
                }
                self.tether = None;
            }
            self.place_satellites(core);
        }
        let full: Vec<Vec<usize>> = components
            .iter()
            .map(|core| {
                let mut all: Vec<usize> = core.iter().flat_map(|&c| std::iter::once(c).chain(self.satellites[c].iter().copied())).collect();
                all.sort_unstable();
                all
            })
            .collect();
        if !tethered && !self.fixed.iter().any(Option::is_some) {
            self.pack(&full);
        }
        self.relax();
    }

    /// Connected components of the core graph, each sorted, in order of their first node.
    fn core_components(&self) -> Vec<Vec<usize>> {
        let mut seen = vec![false; self.n];
        let mut out = Vec::new();
        for start in 0..self.n {
            if seen[start] || !self.is_core(start) {
                continue;
            }
            seen[start] = true;
            let mut comp = vec![start];
            let mut i = 0;
            while i < comp.len() {
                let v = comp[i];
                i += 1;
                for &u in &self.nbrs[v] {
                    if !seen[u] && self.is_core(u) {
                        seen[u] = true;
                        comp.push(u);
                    }
                }
            }
            comp.sort_unstable();
            out.push(comp);
        }
        out
    }

    // ------------------------------------------------------------------
    // Core layout
    // ------------------------------------------------------------------

    fn layout_core(&mut self, core: &[usize]) {
        self.evaluations = 0;
        let has_fixed = core.iter().any(|&v| !self.is_free(v));
        if core.len() == 1 {
            return; // Either fixed already, or placed at the origin and packed later.
        }

        let mut dist = self.ideal_distances(core, false);
        self.set_scene(core);
        if has_fixed && self.tether_to_initial {
            if self.initial.is_some() {
                // Keep the existing arrangement and let stress smoothly adjust around the fixed boxes.
                self.tether = self.initial.clone();
                self.stress(core, &mut dist, 300, false);
                dist = self.ideal_distances(core, true);
            } else {
                // No reference layout was supplied; grow outwards from the fixed boxes.
                self.init_around_fixed(core, &dist);
                self.stress(core, &mut dist, 300, false);
                dist = self.ideal_distances(core, true);
            }
        } else if has_fixed {
            // Virtual-port refinement: try the best-aligned orthogonal orientation of the
            // initial layout alongside growing inward from the fixed ports.
            let mut best: Option<(usize, f64, Vec<V2>)> = None;
            let mut starts = self.oriented_initial_starts(core);
            self.init_around_fixed(core, &dist);
            starts.push(core.iter().map(|&v| self.pos[v]).collect());
            for start in starts {
                for (&v, &p) in core.iter().zip(&start) {
                    if self.is_free(v) {
                        self.pos[v] = p;
                    }
                }
                self.stress(core, &mut dist, 60, false);
                let tangle = self.tangle(core);
                let plen = self.port_edge_length(core);
                let better = best.as_ref().is_none_or(|&(bt, bp, _)| tangle < bt || (tangle == bt && plen < bp - 1e-6));
                if better {
                    best = Some((tangle, plen, core.iter().map(|&v| self.pos[v]).collect()));
                }
            }
            for (&v, &p) in core.iter().zip(&best.unwrap().2) {
                if self.is_free(v) {
                    self.pos[v] = p;
                }
            }
            self.stress(core, &mut dist, 80, false);
            dist = self.ideal_distances(core, true);
        } else {
            // Stress only finds a local optimum, so try a few starting shapes and keep the
            // one that ends up least tangled. Ties go to the first, which keeps the
            // choice from flipping back and forth on small edits.
            let mut best: Option<(usize, Vec<V2>)> = None;
            let mut starts = self.mds_starts(core, &dist);
            if core.len() > MULTI_START_LIMIT {
                starts.truncate(1); // Too expensive to try them all on big graphs.
            }
            for start in starts {
                for (&v, &p) in core.iter().zip(&start) {
                    self.pos[v] = p;
                }
                self.stress(core, &mut dist, 80, false);
                let tangle = self.tangle(core);
                if best.as_ref().is_none_or(|(t, _)| tangle < *t) {
                    best = Some((tangle, core.iter().map(|&v| self.pos[v]).collect()));
                }
            }
            for (&v, &p) in core.iter().zip(&best.unwrap().1) {
                self.pos[v] = p;
            }
            self.stress(core, &mut dist, 220, false);
            self.orient(core, &mut dist);
            dist = self.ideal_distances(core, true);
        }

        let untangle_rounds = if self.tether.is_some() {
            1
        } else if core.iter().any(|&v| self.is_virtual[v]) {
            2
        } else {
            3
        };
        for _ in 0..untangle_rounds {
            let improved = self.untangle(core, &dist);
            self.stress(core, &mut dist, 30, true);
            if !improved {
                break;
            }
        }
        self.tether = None;
    }

    /// Top orthogonal rotations/flips of `self.initial` that best align free nodes to their fixed ports.
    fn oriented_initial_starts(&self, core: &[usize]) -> Vec<Vec<V2>> {
        let Some(init) = &self.initial else {
            return Vec::new();
        };
        let free: Vec<usize> = core.iter().copied().filter(|&v| self.is_free(v)).collect();
        if free.len() < 2 {
            return Vec::new();
        }
        let centroid = free.iter().fold(V2::default(), |acc, &v| acc + init[v]) * (1.0 / free.len() as f64);
        let mut candidates: Vec<(f64, Vec<V2>)> = Vec::with_capacity(8);
        for rot in 0..4 {
            for flip_x in [false, true] {
                let transform = |d: V2| {
                    let d = if flip_x { V2::new(-d.x, d.y) } else { d };
                    match rot {
                        0 => d,
                        1 => V2::new(-d.y, d.x),
                        2 => V2::new(-d.x, -d.y),
                        _ => V2::new(d.y, -d.x),
                    }
                };
                let positions: Vec<V2> =
                    core.iter().map(|&v| if self.is_free(v) { transform(init[v] - centroid) } else { self.pos[v] }).collect();
                let pos_of = |v: usize| -> V2 {
                    let idx = core.binary_search(&v).unwrap();
                    positions[idx]
                };
                let mut score = 0.0;
                for &v in &free {
                    let pv = pos_of(v);
                    for (k, &u) in self.nbrs[v].iter().enumerate() {
                        if !self.is_free(u) && core.binary_search(&u).is_ok() {
                            let d = pv - self.pos[u];
                            score += (d.x * d.x + d.y * d.y) * (self.nbr_weight[v][k] as f64);
                        }
                    }
                }
                candidates.push((score, positions));
            }
        }
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        candidates.into_iter().take(3).map(|(_, p)| p).collect()
    }

    /// Weighted total length of edges between free nodes and fixed/virtual ports in `core`.
    fn port_edge_length(&self, core: &[usize]) -> f64 {
        let mut total = 0.0;
        for &v in core {
            if !self.is_free(v) {
                continue;
            }
            for (k, &u) in self.nbrs[v].iter().enumerate() {
                if !self.is_free(u) {
                    total += (self.pos[v] - self.pos[u]).len() * (self.nbr_weight[v][k] as f64);
                }
            }
        }
        total
    }

    /// How far box `i` reaches from its centre. Along `dir` when the direction is known,
    /// else as far as a circle that stands in for the box, plus room for its surroundings.
    fn reach(&self, i: usize, dir: Option<V2>) -> f64 {
        if self.is_virtual[i] {
            return 0.0;
        }
        dir.map_or(self.own_radius[i], |u| ray_exit(self.half[i], u)) + self.halo[i]
    }

    /// The direction from `a` to `b` in the current layout, when `aware`.
    fn direction(&self, a: usize, b: usize, aware: bool) -> Option<V2> {
        let delta = self.pos[b] - self.pos[a];
        (aware && delta.len() > 1e-9).then(|| delta * (1.0 / delta.len()))
    }

    /// All-pairs shortest paths where an edge is as long as its endpoints need to be apart:
    /// both boxes' reach plus the edge's clearance. With `aware`, the reach is measured along
    /// the edge as currently placed, so a wide box stacked above another needs little height.
    fn ideal_distances(&self, core: &[usize], aware: bool) -> Distances {
        let m = core.len();
        let mut local = vec![usize::MAX; self.n];
        for (li, &v) in core.iter().enumerate() {
            local[v] = li;
        }
        let edge_len = |a: usize, k: usize| {
            let b = self.nbrs[a][k];
            let dir = self.direction(a, b, aware);
            if self.is_virtual[a] || self.is_virtual[b] {
                // Co-ported siblings sit side-by-side *along* the perimeter (perpendicular to the
                // port direction), so measure each box's extent along that perpendicular axis.
                let real = if self.is_virtual[a] { b } else { a };
                let tangent = match dir {
                    Some(u) => ray_exit(self.half[real], V2::new(-u.y, u.x)),
                    None => self.half[real].x.min(self.half[real].y),
                };
                tangent + self.halo[real] + self.p.gap * 0.5
            } else {
                self.reach(a, dir) + self.reach(b, dir) + self.nbr_clearance[a][k]
            }
        };

        let mut d = vec![f64::INFINITY; m * m];
        for (si, &s) in core.iter().enumerate() {
            if self.is_virtual[s] {
                d[si * m + si] = 0.0;
                continue;
            }
            let row = &mut d[si * m..(si + 1) * m];
            let mut heap = BinaryHeap::new();
            row[si] = 0.0;
            heap.push((Reverse(0u64), s));
            while let Some((Reverse(bits), v)) = heap.pop() {
                let dv = f64::from_bits(bits);
                if dv > row[local[v]] {
                    continue;
                }
                for (k, &u) in self.nbrs[v].iter().enumerate() {
                    if local[u] == usize::MAX {
                        continue;
                    }
                    let du = dv + edge_len(v, k);
                    if du < row[local[u]] {
                        row[local[u]] = du;
                        heap.push((Reverse(du.to_bits()), u));
                    }
                }
            }
        }
        // Symmetrize entries involving virtual ports (we skipped Dijkstra from virtual sources).
        for i in 0..m {
            if !self.is_virtual[core[i]] {
                continue;
            }
            for j in 0..m {
                if !self.is_virtual[core[j]] {
                    d[i * m + j] = d[j * m + i];
                }
            }
        }
        // Direct (real, virtual) edges pull the real node to the perimeter at `r_outer - r_inner`.
        for i in 0..m {
            let vi = core[i];
            if self.is_virtual[vi] {
                continue;
            }
            for (k, &vj) in self.nbrs[vi].iter().enumerate() {
                let j = local[vj];
                if j != usize::MAX && self.is_virtual[vj] {
                    let dir = self.direction(vi, vj, aware);
                    let target = self.nbr_clearance[vi][k].max(self.reach(vi, dir) + 8.0);
                    d[i * m + j] = target;
                    d[j * m + i] = target;
                }
            }
        }
        // Non-adjacent real boxes must at least clear each other.
        for i in 0..m {
            if self.is_virtual[core[i]] {
                continue;
            }
            for j in 0..m {
                if i != j && !self.is_virtual[core[j]] {
                    let dir = self.direction(core[i], core[j], aware);
                    let min = self.reach(core[i], dir) + self.reach(core[j], dir) + self.p.gap;
                    d[i * m + j] = d[i * m + j].max(min);
                }
            }
        }
        let mut w = vec![0.0; m * m];
        for i in 0..m {
            let vi = core[i];
            if self.is_virtual[vi] {
                continue;
            }
            for j in 0..m {
                if i == j {
                    continue;
                }
                let vj = core[j];
                let dij = d[i * m + j];
                if !dij.is_finite() || dij <= 0.0 {
                    continue;
                }
                if self.is_virtual[vj] {
                    // Virtual ports only exert stress along direct edges so unrelated ports never distort the group.
                    if let Ok(k) = self.nbrs[vi].binary_search(&vj) {
                        w[i * m + j] = (PORT_STRESS_SCALE * (self.nbr_weight[vi][k] as f64).sqrt()) / (dij * dij);
                    }
                } else {
                    let boost = self.nbrs[vi].binary_search(&vj).map_or(1.0, |k| (self.nbr_weight[vi][k] as f64).sqrt());
                    w[i * m + j] = boost / (dij * dij);
                }
            }
        }
        Distances { local, m, d, w }
    }

    /// Classical multidimensional scaling: deterministic, globally sensible starts.
    /// Projects onto the top three eigenvector pairs: (1,2), (1,3) and (2,3).
    fn mds_starts(&self, core: &[usize], dist: &Distances) -> Vec<Vec<V2>> {
        let m = core.len();
        let mut b = vec![0.0; m * m];
        for i in 0..m {
            for j in 0..m {
                b[i * m + j] = dist.d[i * m + j] * dist.d[i * m + j];
            }
        }
        let row_mean: Vec<f64> = (0..m).map(|i| b[i * m..(i + 1) * m].iter().sum::<f64>() / m as f64).collect();
        let total_mean = row_mean.iter().sum::<f64>() / m as f64;
        for i in 0..m {
            for j in 0..m {
                b[i * m + j] = -0.5 * (b[i * m + j] - row_mean[i] - row_mean[j] + total_mean);
            }
        }

        let mul = |v: &[f64]| -> Vec<f64> { (0..m).map(|i| (0..m).map(|j| b[i * m + j] * v[j]).sum()).collect() };
        let normalize = |v: &mut Vec<f64>| {
            let len = v.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-12);
            v.iter_mut().for_each(|x| *x /= len);
        };
        // Power iteration, deflated against the eigenvectors found so far.
        let mut eigen: Vec<(Vec<f64>, f64)> = Vec::new();
        for seed in [37, 53, 71] {
            let mut v: Vec<f64> = (0..m).map(|i| ((i * seed + 11) % 97) as f64 / 97.0 - 0.5).collect();
            normalize(&mut v);
            for _ in 0..120 {
                let mut next = mul(&v);
                for (u, _) in &eigen {
                    let dot: f64 = next.iter().zip(u).map(|(a, b)| a * b).sum();
                    next.iter_mut().zip(u).for_each(|(a, b)| *a -= dot * b);
                }
                normalize(&mut next);
                v = next;
            }
            let lambda = v.iter().zip(&mul(&v)).map(|(a, b)| a * b).sum::<f64>().max(0.0);
            eigen.push((v, lambda.sqrt()));
        }

        let scale = dist.d.iter().cloned().fold(0.0, f64::max).max(1.0);
        let mut starts = Vec::new();
        for (a, c) in [(0, 1), (0, 2), (1, 2)] {
            let ((va, sa), (vc, sc)) = (&eigen[a], &eigen[c]);
            if *sc < 1e-6 * scale {
                continue; // The graph is too small or too flat for this pair.
            }
            starts.push(
                (0..m)
                    .map(|i| {
                        // A tiny deterministic wobble keeps degenerate (collinear) starts unfoldable.
                        let wobble = (((i * 7919) % 31) as f64 / 31.0 - 0.5) * 1e-3 * scale;
                        V2::new(va[i] * sa + wobble, vc[i] * sc - wobble)
                    })
                    .collect(),
            );
        }
        if starts.is_empty() {
            starts.push(
                (0..m).map(|i| V2::new(eigen[0].0[i] * eigen[0].1, (((i * 7919) % 31) as f64 / 31.0 - 0.5) * 1e-3 * scale)).collect(),
            );
        }
        starts
    }

    /// Grow the free nodes outwards from the fixed ones, breadth first.
    fn init_around_fixed(&mut self, core: &[usize], dist: &Distances) {
        let mut placed: Vec<bool> = (0..self.n).map(|v| !self.is_free(v)).collect();
        let mut remaining: Vec<usize> = core.iter().copied().filter(|&v| self.is_free(v)).collect();
        let golden = PI * (3.0 - 5f64.sqrt());
        let mut k = 0usize;
        while !remaining.is_empty() {
            let ready: Vec<usize> =
                remaining.iter().copied().filter(|&v| self.nbrs[v].iter().any(|&u| placed[u] && dist.local[u] != usize::MAX)).collect();
            if ready.is_empty() {
                break;
            }
            for &v in &ready {
                let around: Vec<usize> = self.nbrs[v].iter().copied().filter(|&u| placed[u] && dist.local[u] != usize::MAX).collect();
                let center = around.iter().fold(V2::default(), |acc, &u| acc + self.pos[u]) * (1.0 / around.len() as f64);
                let reach = around.iter().map(|&u| dist.get(u, v)).sum::<f64>() / around.len() as f64;
                k += 1;
                let all_virtual = around.iter().all(|&u| self.is_virtual[u]);
                if all_virtual && center.len() > 1e-6 {
                    // Place nodes on the interior side of virtual perimeter ports.
                    let inward = center * (-1.0 / center.len());
                    let perp = V2::new(-inward.y, inward.x);
                    let jitter = ((k % 7) as f64 - 3.0) * 6.0;
                    self.pos[v] = center + inward * reach + perp * jitter;
                } else {
                    self.pos[v] = center + V2::from_angle(golden * k as f64) * reach;
                }
            }
            for &v in &ready {
                placed[v] = true;
            }
            remaining.retain(|v| !placed[*v]);
        }
    }

    /// Localized stress majorization (Gauss–Seidel). With `guarded`, a node's update is
    /// rejected when it would add crossings or run edges through boxes.
    fn stress(&mut self, core: &[usize], dist: &mut Distances, iterations: usize, guarded: bool) {
        let scale = dist.d.iter().copied().filter(|d| d.is_finite()).fold(0.0, f64::max).max(1.0);
        for iteration in 0..iterations {
            if iteration % REFRESH_EVERY == 0 {
                *dist = self.ideal_distances(core, true);
            }
            let mut moved = 0.0;
            for &v in core {
                if !self.is_free(v) {
                    continue;
                }
                let pv = self.pos[v];
                let (mut num, mut den) = (V2::default(), 0.0);
                for &u in core {
                    if u == v {
                        continue;
                    }
                    let w = dist.weight(v, u);
                    if w <= 0.0 {
                        continue;
                    }
                    let d = dist.get(v, u);
                    let delta = pv - self.pos[u];
                    let len = delta.len();
                    let dir = if len > 1e-9 { delta * (1.0 / len) } else { V2::from_angle((v * 31 + u) as f64) };
                    num = num + (self.pos[u] + dir * d) * w;
                    den += w;
                }
                if den <= 0.0 {
                    continue;
                }
                if let Some(home) = self.tether.as_ref().map(|t| t[v]) {
                    // Pull towards where the box used to be, so it only moves as far as needed.
                    let pull = TETHER * den;
                    num = num + home * pull;
                    den += pull;
                }
                let target = num * (1.0 / den);
                if guarded {
                    let before = self.conflicts(v);
                    self.pos[v] = target;
                    let after = self.conflicts(v);
                    if after.hard() > before.hard() || after.overlap > before.overlap + 1e-9 {
                        self.pos[v] = pv;
                        continue;
                    }
                } else {
                    self.pos[v] = target;
                }
                moved += (target - pv).len();
            }
            if moved / (core.len() as f64) < 3e-4 * scale {
                break;
            }
        }
    }

    /// Align the principal axis horizontally or vertically to avoid overly wide ribbons
    /// (especially when arranging wide child groups), then flip so inheritance points down
    /// and earlier-declared nodes end up top-left.
    fn orient(&mut self, nodes: &[usize], dist: &mut Distances) {
        let count = nodes.len() as f64;
        let centroid = nodes.iter().fold(V2::default(), |acc, &v| acc + self.pos[v]) * (1.0 / count);
        let (mut cxx, mut cyy, mut cxy) = (0.0, 0.0, 0.0);
        for &v in nodes {
            let d = self.pos[v] - centroid;
            cxx += d.x * d.x;
            cyy += d.y * d.y;
            cxy += d.x * d.y;
        }
        let theta = 0.5 * math::atan2(2.0 * cxy, cxx - cyy);
        let (s, c) = (math::sin(-theta), math::cos(-theta));
        for &v in nodes {
            let d = self.pos[v] - centroid;
            self.pos[v] = V2::new(d.x * c - d.y * s, d.x * s + d.y * c);
        }

        let in_comp = |v: usize| nodes.binary_search(&v).is_ok();
        let has_groups = nodes.iter().any(|&v| self.is_group[v]);
        if nodes.len() >= 3 || has_groups {
            let aspect_cost = |w: f64, h: f64| -> f64 {
                let (w, h) = (w.max(1.0), h.max(1.0));
                (w / (h * TARGET_ASPECT)).max((h * TARGET_ASPECT) / w)
            };
            let (lo0, hi0) = self.bounds(nodes);
            let s0 = hi0 - lo0;
            let cost0 = aspect_cost(s0.x, s0.y);

            // Estimate the post-compression bounding box after a 90° rotation of node centers:
            // wide boxes stacked vertically compress vertically as `ray_exit` switches axes.
            let avg_w = nodes.iter().map(|&v| self.half[v].x * 2.0).sum::<f64>() / count;
            let avg_h = nodes.iter().map(|&v| self.half[v].y * 2.0).sum::<f64>() / count;
            let scale_y = ((avg_h + 40.0) / (avg_w + 40.0)).clamp(0.4, 2.2);
            let scale_x = ((avg_w + 40.0) / (avg_h + 40.0)).clamp(0.4, 2.2);
            let (mut lo90, mut hi90) = (V2::new(f64::INFINITY, f64::INFINITY), V2::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
            for &v in nodes {
                let p = V2::new(-self.pos[v].y * scale_x, self.pos[v].x * scale_y);
                let h = self.half[v];
                lo90 = V2::new(lo90.x.min(p.x - h.x), lo90.y.min(p.y - h.y));
                hi90 = V2::new(hi90.x.max(p.x + h.x), hi90.y.max(p.y + h.y));
            }
            let s90 = hi90 - lo90;
            let cost90 = aspect_cost(s90.x, s90.y);

            let down0: f64 = self
                .downward
                .iter()
                .filter(|(a, b)| in_comp(*a) && in_comp(*b))
                .map(|&(a, b)| self.pos[b].y - self.pos[a].y)
                .sum::<f64>()
                .abs();
            let down90: f64 = self
                .downward
                .iter()
                .filter(|(a, b)| in_comp(*a) && in_comp(*b))
                .map(|&(a, b)| self.pos[b].x - self.pos[a].x)
                .sum::<f64>()
                .abs();

            let prefer_vertical_inheritance = down90 > down0 * 1.25 + 1.0 && cost90 < cost0 * 1.5;
            let prefer_vertical_aspect = cost90 < cost0 * 0.92 && (down0 < 1.0 || down90 >= down0 * 0.8);
            if prefer_vertical_inheritance || prefer_vertical_aspect {
                for &v in nodes {
                    self.pos[v] = V2::new(-self.pos[v].y, self.pos[v].x);
                }
                // Let direction-aware distances compress in the new orientation.
                self.stress(nodes, dist, 80, false);
            }
        }

        let down: f64 = self.downward.iter().filter(|(a, b)| in_comp(*a) && in_comp(*b)).map(|&(a, b)| self.pos[b].y - self.pos[a].y).sum();
        let order_x: f64 = nodes.iter().enumerate().map(|(rank, &v)| (rank as f64 - count / 2.0) * self.pos[v].x).sum();
        let order_y: f64 = nodes.iter().enumerate().map(|(rank, &v)| (rank as f64 - count / 2.0) * self.pos[v].y).sum();
        let flip_y = if down.abs() > 1e-6 { down < 0.0 } else { order_y < 0.0 };
        let flip_x = order_x < 0.0;
        for &v in nodes {
            if flip_x {
                self.pos[v].x = -self.pos[v].x;
            }
            if flip_y {
                self.pos[v].y = -self.pos[v].y;
            }
        }
    }

    // ------------------------------------------------------------------
    // Conflict scoring
    // ------------------------------------------------------------------

    /// Make `nodes` (and the edges among them) the scene that conflicts are counted in.
    fn set_scene(&mut self, nodes: &[usize]) {
        self.active.iter_mut().for_each(|a| *a = false);
        for &v in nodes {
            self.active[v] = true;
        }
        self.scene_edges.clear();
        self.scene_edge_weights.clear();
        for (&(a, b), &w) in self.edges.iter().zip(&self.edge_weight) {
            if self.active[a] && self.active[b] {
                self.scene_edges.push((a, b));
                self.scene_edge_weights.push(w.min(MAX_CONFLICT_WEIGHT));
            }
        }
        self.rebuild_incident();
    }

    fn add_to_scene(&mut self, v: usize) {
        self.active[v] = true;
        for (k, &u) in self.nbrs[v].iter().enumerate() {
            if self.active[u] {
                self.scene_edges.push((v.min(u), v.max(u)));
                self.scene_edge_weights.push(self.nbr_weight[v][k].min(MAX_CONFLICT_WEIGHT));
            }
        }
        self.rebuild_incident();
    }

    fn rebuild_incident(&mut self) {
        self.incident.iter_mut().for_each(|l| l.clear());
        for (ei, &(a, b)) in self.scene_edges.iter().enumerate() {
            self.incident[a].push(ei);
            self.incident[b].push(ei);
        }
    }

    /// Crossings plus edges through boxes, over the whole scene.
    fn tangle(&self, nodes: &[usize]) -> usize {
        self.scene_edge_crossings() + nodes.iter().filter(|&&v| !self.is_virtual[v]).map(|&v| self.conflicts(v).through).sum::<usize>()
    }

    /// Total weighted number of crossings among the scene's edges.
    fn scene_edge_crossings(&self) -> usize {
        let edges = &self.scene_edges;
        let mut count = 0;
        for (i, &(a, b)) in edges.iter().enumerate() {
            let wi = self.scene_edge_weights[i];
            for (j, &(c, d)) in edges[i + 1..].iter().enumerate() {
                if a != c && a != d && b != c && b != d && segments_cross(self.pos[a], self.pos[b], self.pos[c], self.pos[d]) {
                    count += wi * self.scene_edge_weights[i + 1 + j];
                }
            }
        }
        count
    }

    /// Crossings, edges through or near boxes and box overlaps involving node `v`.
    fn conflicts(&self, v: usize) -> Conflicts {
        let mut c = Conflicts::default();
        let margin = V2::new(NEAR_MARGIN, NEAR_MARGIN);
        let check_box = |c: &mut Conflicts, pa: V2, pb: V2, k: usize, w: usize| {
            if self.is_virtual[k] {
                return;
            }
            // The near box contains the through box, so most boxes are ruled out in one test.
            if segment_hits_box(pa, pb, self.pos[k], self.half[k] + margin) {
                if segment_hits_box(pa, pb, self.pos[k], self.half[k] * THROUGH_INSET) {
                    c.through += w;
                } else {
                    c.near += w;
                }
            }
        };
        for &ei in &self.incident[v] {
            let (a, b) = self.scene_edges[ei];
            let wi = self.scene_edge_weights[ei];
            let (pa, pb) = (self.pos[a], self.pos[b]);
            for (ej, &(e, f)) in self.scene_edges.iter().enumerate() {
                if e == a || e == b || f == a || f == b {
                    continue;
                }
                if segments_cross(pa, pb, self.pos[e], self.pos[f]) {
                    c.cross += wi * self.scene_edge_weights[ej];
                }
            }
            for k in 0..self.n {
                if self.active[k] && k != a && k != b {
                    check_box(&mut c, pa, pb, k, wi);
                }
            }
        }
        if !self.is_virtual[v] {
            for (ej, &(e, f)) in self.scene_edges.iter().enumerate() {
                if e != v && f != v {
                    check_box(&mut c, self.pos[e], self.pos[f], v, self.scene_edge_weights[ej]);
                }
            }

            let pad = V2::new(self.p.gap / 2.0, self.p.gap / 2.0);
            for k in 0..self.n {
                if k != v && self.active[k] && !self.is_virtual[k] {
                    let o = box_overlap(self.pos[v], self.half[v] + pad, self.pos[k], self.half[k] + pad);
                    if o.x > 0.0 && o.y > 0.0 {
                        let smaller = (self.half[v].x * self.half[v].y).min(self.half[k].x * self.half[k].y).max(1.0);
                        c.overlap += 1.0 + (o.x * o.y / (4.0 * smaller)).min(1.0);
                    }
                }
            }
        }
        c
    }

    /// Penalty for edges at `v`, and edges into `v` at its neighbours, that leave a box
    /// at nearly the same angle.
    fn angle_penalty(&self, v: usize) -> f64 {
        let squeeze = |diff: f64| {
            let diff = diff.abs().rem_euclid(TAU);
            let diff = diff.min(TAU - diff);
            let short = (1.0 - diff / MIN_ANGLE).max(0.0);
            short * short
        };
        let other = |ei: usize, at: usize| {
            let (a, b) = self.scene_edges[ei];
            if a == at { b } else { a }
        };
        let mut penalty = 0.0;
        let at_v: Vec<f64> = self.incident[v].iter().map(|&ei| (self.pos[other(ei, v)] - self.pos[v]).angle()).collect();
        for i in 0..at_v.len() {
            for j in i + 1..at_v.len() {
                penalty += squeeze(at_v[i] - at_v[j]);
            }
        }
        for &ei in &self.incident[v] {
            let u = other(ei, v);
            if self.is_virtual[u] {
                continue;
            }
            let toward_v = (self.pos[v] - self.pos[u]).angle();
            for &ej in &self.incident[u] {
                if ej != ei {
                    penalty += squeeze(toward_v - (self.pos[other(ej, u)] - self.pos[u]).angle());
                }
            }
        }
        penalty
    }

    /// The stress part of [`Self::energy`]: how far `v` is from its ideal distances (and from its
    /// tether home, when tethered). Everything else in the energy is non-negative, so this is a
    /// lower bound for it.
    fn stress_of(&self, v: usize, dist: &Distances, core: &[usize]) -> f64 {
        let mut stress = 0.0;
        let mut den = 0.0;
        for &u in core {
            if u != v {
                let w = dist.weight(v, u);
                if w > 0.0 {
                    let e = (self.pos[v] - self.pos[u]).len() - dist.get(v, u);
                    stress += e * e * w;
                    den += w;
                }
            }
        }
        if let Some(home) = self.tether.as_ref().map(|t| t[v]) {
            let d = self.pos[v] - home;
            stress += (TETHER * den) * (d.x * d.x + d.y * d.y);
        }
        STRESS_WEIGHT * stress
    }

    fn energy(&mut self, v: usize, dist: &Distances, core: &[usize]) -> f64 {
        self.evaluations += 1;
        self.stress_of(v, dist, core) + self.conflicts(v).cost() + ANGLE_COST * self.angle_penalty(v)
    }

    // ------------------------------------------------------------------
    // Untangling
    // ------------------------------------------------------------------

    fn untangle(&mut self, core: &[usize], dist: &Distances) -> bool {
        let mut any = false;
        let tethered = self.tether.is_some();
        let max_passes = if tethered { 2 } else { 8 };
        // Nodes that found nothing better, and nothing has moved near them since.
        let mut settled = vec![false; self.n];
        for _ in 0..max_passes {
            if self.evaluations > self.evaluation_budget() {
                break;
            }
            let mut improved = false;
            for &v in core {
                if self.evaluations > self.evaluation_budget() {
                    break;
                }
                if !self.is_free(v) || settled[v] {
                    continue;
                }
                let conflicts = self.conflicts(v);
                if tethered {
                    if conflicts.hard() == 0 {
                        continue;
                    }
                } else if conflicts.is_clean() && self.angle_penalty(v) == 0.0 {
                    continue;
                }
                let before = self.pos[v];
                let moved = if self.try_relocate(v, core, dist, conflicts.hard()) {
                    Some((v, None))
                } else if !tethered && conflicts.hard() > 0 {
                    self.try_swap(v, core, dist).map(|u| (v, Some(u)))
                } else {
                    None
                };
                match moved {
                    None => settled[v] = true,
                    Some((v, u)) => {
                        improved = true;
                        let mut spots = vec![before, self.pos[v]];
                        if let Some(u) = u {
                            spots.push(self.pos[u]);
                        }
                        self.wake_around(&spots, v, core, dist, &mut settled);
                        if let Some(u) = u {
                            self.wake_around(&spots, u, core, dist, &mut settled);
                        }
                    }
                }
            }
            if !improved {
                break;
            }
            any = true;
        }
        any
    }

    /// Un-settle everything that `moved` (now or before) could affect: its neighbours'
    /// nodes and whatever lies within reach of the `spots` it moved between.
    fn wake_around(&self, spots: &[V2], moved: usize, core: &[usize], dist: &Distances, settled: &mut [bool]) {
        let reach =
            self.nbrs[moved].iter().filter(|&&u| dist.local[u] != usize::MAX).map(|&u| dist.get(moved, u)).fold(0.0, f64::max) * 1.5;
        for &k in core {
            if settled[k] && (self.nbrs[moved].contains(&k) || spots.iter().any(|&p| (self.pos[k] - p).len() < reach)) {
                settled[k] = false;
            }
        }
        for &u in &self.nbrs[moved] {
            for &k in &self.nbrs[u] {
                settled[k] = false;
            }
        }
    }

    /// How many energy evaluations fit in [`UNTANGLE_BUDGET`] for the current scene.
    fn evaluation_budget(&self) -> usize {
        let nodes = self.active.iter().filter(|a| **a).count().max(1);
        let edges = self.scene_edges.len();
        let per_eval = (2 * edges / nodes + 1) * (edges + nodes);
        let budget =
            if self.active.iter().enumerate().any(|(i, &a)| a && self.is_virtual[i]) { UNTANGLE_BUDGET / 16 } else { UNTANGLE_BUDGET };
        budget / per_eval.max(1)
    }

    fn candidates(&self, v: usize, dist: &Distances) -> Vec<V2> {
        let all_around: Vec<usize> = self.nbrs[v].iter().copied().filter(|&u| dist.local[u] != usize::MAX).collect();
        if all_around.is_empty() {
            return Vec::new();
        }
        let real_around: Vec<usize> = all_around.iter().copied().filter(|&u| !self.is_virtual[u]).collect();
        let around = if real_around.is_empty() { &all_around } else { &real_around };
        let mut out = Vec::new();
        let center = around.iter().fold(V2::default(), |acc, &u| acc + self.pos[u]) * (1.0 / around.len() as f64);
        let reach = around.iter().map(|&u| dist.get(u, v)).sum::<f64>() / around.len() as f64;
        let radii: &[f64] = if around.len() == 1 { &[1.0] } else { &[0.35, 0.8, 1.4] };
        for &r in radii {
            for k in 0..16 {
                out.push(center + V2::from_angle(TAU * k as f64 / 16.0) * (reach * r));
            }
        }
        out.push(center * 2.0 - self.pos[v]);
        for &u in real_around.iter().take(4) {
            let d = dist.get(u, v);
            for k in 0..8 {
                out.push(self.pos[u] + V2::from_angle(TAU * (k as f64 + 0.5) / 8.0) * d);
            }
        }
        out
    }

    fn try_relocate(&mut self, v: usize, core: &[usize], dist: &Distances, start_hard: usize) -> bool {
        let start = self.pos[v];
        let tethered = self.tether.is_some();
        let min_gain = if tethered { TETHERED_MIN_GAIN } else { MIN_GAIN };
        let mut best = (self.energy(v, dist, core), start);
        // Cheapest stress first; once the stress alone can't beat the best, nothing can.
        let mut cands: Vec<(f64, V2)> = self
            .candidates(v, dist)
            .into_iter()
            .map(|c| {
                self.pos[v] = c;
                (self.stress_of(v, dist, core), c)
            })
            .collect();
        cands.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (stress, cand) in cands {
            if stress >= best.0 - min_gain {
                break;
            }
            self.pos[v] = cand;
            if tethered {
                self.evaluations += 1;
                let conflicts = self.conflicts(v);
                if conflicts.hard() >= start_hard {
                    continue;
                }
                let e = stress + conflicts.cost() + ANGLE_COST * self.angle_penalty(v);
                if e < best.0 - min_gain {
                    best = (e, cand);
                }
            } else {
                let e = self.energy(v, dist, core);
                if e < best.0 - min_gain {
                    best = (e, cand);
                }
            }
        }
        self.pos[v] = best.1;
        best.1 != start
    }

    /// Swap `v` with a nearby node if that helps; returns the node it swapped with.
    fn try_swap(&mut self, v: usize, core: &[usize], dist: &Distances) -> Option<usize> {
        let mut others: Vec<usize> = core.iter().copied().filter(|&u| u != v && self.is_free(u)).collect();
        let pv = self.pos[v];
        others.sort_by(|&a, &b| (self.pos[a] - pv).len().total_cmp(&(self.pos[b] - pv).len()));
        let energy_v = self.energy(v, dist, core);
        for &u in others.iter().take(24) {
            self.pos.swap(v, u);
            let lower_bound = self.stress_of(v, dist, core) + self.stress_of(u, dist, core);
            self.pos.swap(v, u);
            let before = energy_v + self.stress_of(u, dist, core);
            if lower_bound >= before - MIN_GAIN {
                continue; // Can't win even before counting u's conflicts.
            }
            let before = energy_v + self.energy(u, dist, core);
            self.pos.swap(v, u);
            let after = self.energy(v, dist, core) + self.energy(u, dist, core);
            if after < before - MIN_GAIN {
                return Some(u);
            }
            self.pos.swap(v, u);
        }
        None
    }

    // ------------------------------------------------------------------
    // Satellites
    // ------------------------------------------------------------------

    fn place_satellites(&mut self, core: &[usize]) {
        self.set_scene(core);
        // Add fixed satellites first so free satellites avoid them without moving them.
        let fixed_sats: Vec<usize> = core.iter().flat_map(|&a| self.satellites[a].iter().copied()).filter(|&s| !self.is_free(s)).collect();
        for s in fixed_sats {
            self.add_to_scene(s);
        }
        for &a in core {
            let free_sats: Vec<usize> = self.satellites[a].iter().copied().filter(|&s| self.is_free(s)).collect();
            if free_sats.is_empty() {
                continue;
            }
            let pa = self.pos[a];
            let mut taken: Vec<f64> =
                self.nbrs[a].iter().filter(|&&u| self.is_core(u) || !self.is_free(u)).map(|&u| (self.pos[u] - pa).angle()).collect();
            taken.sort_by(f64::total_cmp);

            for (&s, angle) in free_sats.iter().zip(fan_out(&taken, free_sats.len())) {
                // Keep a satellite on the side it was on before something got locked.
                let angle =
                    if self.tether_to_initial { self.initial.as_ref().map_or(angle, |init| (init[s] - init[a]).angle()) } else { angle };
                self.place_satellite(s, a, angle);
                self.add_to_scene(s);
            }
        }
    }

    fn edge_clearance(&self, a: usize, s: usize) -> f64 {
        self.nbr_clearance[a][self.nbrs[a].binary_search(&s).unwrap()]
    }

    /// Put satellite `s` near `angle` around its anchor `a`, nudging it where it would
    /// collide with something. In unlocked layouts, prefer cardinal directions and spots that
    /// keep the group's bounding box compact.
    fn place_satellite(&mut self, s: usize, a: usize, angle: f64) {
        let at = |e: &Self, theta: f64, stretch: f64| {
            let u = V2::from_angle(theta);
            let reach = ray_exit(e.half[a], u) + ray_exit(e.half[s], u) + e.edge_clearance(a, s) * stretch;
            e.pos[a] + u * reach
        };
        let tethered = self.tether_to_initial && self.initial.is_some();

        // Measure the active scene's bounding box before adding `s`, so unlocked satellites can
        // tuck into empty pockets instead of inflating the group's corners.
        let mut scene_lo = V2::new(f64::INFINITY, f64::INFINITY);
        let mut scene_hi = V2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        if !tethered {
            for i in 0..self.n {
                if self.active[i] && !self.is_virtual[i] {
                    let (p, h) = (self.pos[i], self.half[i]);
                    scene_lo = V2::new(scene_lo.x.min(p.x - h.x), scene_lo.y.min(p.y - h.y));
                    scene_hi = V2::new(scene_hi.x.max(p.x + h.x), scene_hi.y.max(p.y + h.y));
                }
            }
        }
        let box_score = |w: f64, h: f64| -> f64 {
            let (w, h) = (w.max(1.0), h.max(1.0));
            let aspect_dev = (w / (h * TARGET_ASPECT)).max((h * TARGET_ASPECT) / w);
            w * h * (1.0 + 0.35 * (aspect_dev - 1.0))
        };
        let base_score = if scene_lo.x.is_finite() { box_score(scene_hi.x - scene_lo.x, scene_hi.y - scene_lo.y) } else { 0.0 };

        // Count the satellite's own edge too while scoring, without committing it.
        self.active[s] = true;
        self.scene_edges.push((a.min(s), a.max(s)));
        self.scene_edge_weights.push(1);
        let ei = self.scene_edges.len() - 1;
        self.incident[a].push(ei);
        self.incident[s].push(ei);

        let mut angles: Vec<f64> = Vec::with_capacity(40);
        if !tethered {
            angles.extend([0.0, PI / 2.0, PI, -PI / 2.0]);
        }
        for step in 0..36 {
            // 0, +10°, -10°, +20°, ... all the way around.
            let offset = (((step + 1) / 2) as f64) * (PI / 18.0) * if step % 2 == 1 { 1.0 } else { -1.0 };
            angles.push(angle + offset);
        }

        let mut best = (f64::INFINITY, V2::default());
        for theta in angles {
            let diff = (theta - angle).abs().rem_euclid(TAU);
            let diff = diff.min(TAU - diff);
            let cardinal = if tethered { 0.0 } else { 0.45 * math::sin(2.0 * theta).abs() };
            let angle_cost = diff * if tethered { 2.0 } else { 0.15 } + cardinal;
            for (si, stretch) in SATELLITE_STRETCH.into_iter().enumerate() {
                let pos = at(self, theta, stretch);
                self.pos[s] = pos;
                let bbox_cost = if !tethered && scene_lo.x.is_finite() {
                    let h = self.half[s];
                    let nw = scene_hi.x.max(pos.x + h.x) - scene_lo.x.min(pos.x - h.x);
                    let nh = scene_hi.y.max(pos.y + h.y) - scene_lo.y.min(pos.y - h.y);
                    1.3 * ((box_score(nw, nh) - base_score).max(0.0) / base_score.max(10_000.0))
                } else {
                    0.0
                };
                let cost = self.conflicts(s).cost() + ANGLE_COST * self.angle_penalty(s) + angle_cost + bbox_cost + si as f64 * 0.6;
                if cost < best.0 - 1e-9 {
                    best = (cost, pos);
                }
            }
        }
        self.pos[s] = best.1;

        self.incident[a].pop();
        self.incident[s].pop();
        self.scene_edges.pop();
        self.scene_edge_weights.pop();
        self.active[s] = false;
    }

    // ------------------------------------------------------------------
    // Packing and cleanup
    // ------------------------------------------------------------------

    fn bounds(&self, nodes: &[usize]) -> (V2, V2) {
        let mut lo = V2::new(f64::INFINITY, f64::INFINITY);
        let mut hi = V2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for &v in nodes {
            if self.is_virtual[v] {
                continue;
            }
            let (p, h) = (self.pos[v], self.half[v]);
            lo = V2::new(lo.x.min(p.x - h.x), lo.y.min(p.y - h.y));
            hi = V2::new(hi.x.max(p.x + h.x), hi.y.max(p.y + h.y));
        }
        (lo, hi)
    }

    /// Separate port-anchored components as rigid blocks so node-level relaxation does not
    /// scramble their internal layouts when two components pull toward nearby ports.
    fn separate_port_components(&mut self, components: &[Vec<usize>]) {
        let port_comps: Vec<Vec<usize>> = components
            .iter()
            .filter(|c| {
                let has_virtual = c.iter().any(|&v| self.is_virtual[v]);
                let has_locked_real = c.iter().any(|&v| !self.is_free(v) && !self.is_virtual[v]);
                let has_real = c.iter().any(|&v| !self.is_virtual[v]);
                has_virtual && has_real && !has_locked_real
            })
            .map(|c| c.iter().copied().filter(|&v| !self.is_virtual[v]).collect())
            .collect();
        if port_comps.len() < 2 {
            return;
        }
        let pad = V2::new(self.p.gap / 2.0, self.p.gap / 2.0);
        for _ in 0..40 {
            let mut moved = false;
            for i in 0..port_comps.len() {
                for j in i + 1..port_comps.len() {
                    let (lo_i, hi_i) = self.bounds(&port_comps[i]);
                    let (lo_j, hi_j) = self.bounds(&port_comps[j]);
                    let (ci, hi) = ((lo_i + hi_i) * 0.5, (hi_i - lo_i) * 0.5);
                    let (cj, hj) = ((lo_j + hi_j) * 0.5, (hi_j - lo_j) * 0.5);
                    let o = box_overlap(ci, hi + pad, cj, hj + pad);
                    if o.x <= RELAX_TOLERANCE || o.y <= RELAX_TOLERANCE {
                        continue;
                    }
                    let delta = cj - ci;
                    let push = if o.x < o.y {
                        V2::new(if delta.x >= 0.0 { o.x } else { -o.x }, 0.0)
                    } else {
                        V2::new(0.0, if delta.y >= 0.0 { o.y } else { -o.y })
                    };
                    for &v in &port_comps[i] {
                        self.pos[v] = self.pos[v] - push * 0.501;
                    }
                    for &v in &port_comps[j] {
                        self.pos[v] = self.pos[v] + push * 0.501;
                    }
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
    }

    /// Shelf-pack the components that contain no fixed boxes, choosing a compact row width.
    fn pack(&mut self, components: &[Vec<usize>]) {
        let mut movable: Vec<&Vec<usize>> =
            components.iter().filter(|c| c.iter().all(|&v| self.is_free(v)) && c.iter().any(|&v| !self.is_virtual[v])).collect();
        movable.sort_by_key(|c| (Reverse(c.len()), c[0]));
        if movable.is_empty() {
            return;
        }

        let mut in_movable = vec![false; self.n];
        for comp in &movable {
            for &v in *comp {
                in_movable[v] = true;
            }
        }
        let anchored_real: Vec<usize> = (0..self.n).filter(|&v| !self.is_virtual[v] && !in_movable[v]).collect();
        let has_virtual = self.is_virtual.iter().any(|&v| v);

        let box_score = |w: f64, h: f64| -> f64 {
            let (w, h) = (w.max(1.0), h.max(1.0));
            let target = 1.2;
            let aspect_dev = (w / (h * target)).max((h * target) / w);
            w * h * (1.0 + 0.35 * (aspect_dev - 1.0))
        };

        // If there are anchored boxes or multi-node components, tuck completely isolated single
        // nodes into empty pockets alongside them instead of expanding the outer bounding box.
        let has_multi = movable.iter().any(|c| c.len() > 1);
        let mut isolated: Vec<usize> = Vec::new();
        if !anchored_real.is_empty() || has_multi {
            let mut rest = Vec::with_capacity(movable.len());
            for comp in movable {
                if comp.len() == 1 && self.nbrs[comp[0]].is_empty() {
                    isolated.push(comp[0]);
                } else {
                    rest.push(comp);
                }
            }
            movable = rest;
        }

        if !movable.is_empty() {
            // Single-node components (e.g. nodes in a group without internal edges) pack tightly.
            let pack_gap =
                if movable.iter().all(|c| c.len() == 1) { (self.p.gap * 1.35).min(self.p.component_gap) } else { self.p.component_gap };

            let sizes: Vec<V2> = movable
                .iter()
                .map(|c| {
                    let (lo, hi) = self.bounds(c);
                    hi - lo
                })
                .collect();
            let area: f64 = sizes.iter().map(|s| (s.x + pack_gap) * (s.y + pack_gap)).sum();
            let widest = sizes.iter().map(|s| s.x).fold(0.0, f64::max);

            let shelf = |row_width: f64| -> (Vec<V2>, V2) {
                let mut offsets = Vec::with_capacity(sizes.len());
                let mut cursor = V2::default();
                let mut row_height: f64 = 0.0;
                let mut max_w: f64 = 0.0;
                for size in &sizes {
                    if cursor.x > 0.0 && cursor.x + size.x > row_width {
                        cursor = V2::new(0.0, cursor.y + row_height + pack_gap);
                        row_height = 0.0;
                    }
                    offsets.push(cursor);
                    cursor.x += size.x + pack_gap;
                    max_w = max_w.max(cursor.x - pack_gap);
                    row_height = row_height.max(size.y);
                }
                (offsets, V2::new(max_w, cursor.y + row_height))
            };

            let mut best_offsets = Vec::new();
            let mut best_size = V2::default();
            let mut best_score = f64::INFINITY;
            for factor in [0.65, 0.8, 0.95, 1.1, 1.25, 1.4, 1.6] {
                let row_width = widest.max(area.sqrt() * factor);
                let (offsets, total) = shelf(row_width);
                let score = box_score(total.x, total.y);
                if score < best_score - 1e-6 {
                    best_score = score;
                    best_offsets = offsets;
                    best_size = total;
                }
            }

            let origin = if anchored_real.is_empty() {
                V2::default()
            } else {
                let (a_lo, a_hi) = self.bounds(&anchored_real);
                let below = V2::new(a_lo.x, a_hi.y + pack_gap);
                if has_virtual {
                    let right = V2::new(a_hi.x + pack_gap, a_lo.y);
                    let combined_score = |o: V2| {
                        let lo = V2::new(a_lo.x.min(o.x), a_lo.y.min(o.y));
                        let hi = V2::new(a_hi.x.max(o.x + best_size.x), a_hi.y.max(o.y + best_size.y));
                        box_score(hi.x - lo.x, hi.y - lo.y)
                    };
                    if combined_score(right) < combined_score(below) { right } else { below }
                } else {
                    V2::new(a_lo.x, a_hi.y + self.p.component_gap)
                }
            };

            for (comp, offset) in movable.iter().zip(best_offsets) {
                let (lo, _) = self.bounds(comp);
                let shift = origin + offset - lo;
                for &v in comp.iter() {
                    self.pos[v] = self.pos[v] + shift;
                }
            }
        }

        if !isolated.is_empty() {
            let mut placed: Vec<usize> = anchored_real;
            for comp in &movable {
                for &v in *comp {
                    if !self.is_virtual[v] {
                        placed.push(v);
                    }
                }
            }
            self.tuck_isolated(&isolated, &mut placed, &box_score);
        }
    }

    /// Place isolated single nodes in empty pockets beside already-placed boxes so they don't
    /// unnecessarily expand a group's bounding box.
    fn tuck_isolated(&mut self, isolated: &[usize], placed: &mut Vec<usize>, box_score: &impl Fn(f64, f64) -> f64) {
        let gap = self.p.gap;
        let pad = V2::new(gap * 0.5, gap * 0.5);
        let edge_pad = V2::new(6.0, 6.0);
        for &v in isolated {
            let hv = self.half[v];
            let (lo, hi) = self.bounds(placed);
            let mut best: Option<(f64, V2)> = None;

            for &u in placed.iter() {
                let (pu, hu) = (self.pos[u], self.half[u]);
                let xs = [pu.x - hu.x + hv.x, pu.x, pu.x + hu.x - hv.x];
                let ys = [pu.y - hu.y + hv.y, pu.y, pu.y + hu.y - hv.y];
                let mut cands = [V2::default(); 12];
                for i in 0..3 {
                    cands[i] = V2::new(pu.x - hu.x - gap - hv.x, ys[i]);
                    cands[3 + i] = V2::new(pu.x + hu.x + gap + hv.x, ys[i]);
                    cands[6 + i] = V2::new(xs[i], pu.y - hu.y - gap - hv.y);
                    cands[9 + i] = V2::new(xs[i], pu.y + hu.y + gap + hv.y);
                }
                for cand in cands {
                    let overlaps = placed.iter().any(|&k| {
                        let o = box_overlap(cand, hv + pad, self.pos[k], self.half[k] + pad);
                        o.x > RELAX_TOLERANCE && o.y > RELAX_TOLERANCE
                    });
                    if overlaps {
                        continue;
                    }
                    let hits_edge = self.edges.iter().any(|&(a, b)| {
                        !self.is_virtual[a] && !self.is_virtual[b] && segment_hits_box(self.pos[a], self.pos[b], cand, hv + edge_pad)
                    });
                    if hits_edge {
                        continue;
                    }
                    let nw = hi.x.max(cand.x + hv.x) - lo.x.min(cand.x - hv.x);
                    let nh = hi.y.max(cand.y + hv.y) - lo.y.min(cand.y - hv.y);
                    let score = box_score(nw, nh);
                    if best.is_none_or(|(bs, _)| score < bs - 1e-6) {
                        best = Some((score, cand));
                    }
                }
            }
            if let Some((_, pos)) = best {
                self.pos[v] = pos;
            } else {
                self.pos[v] = V2::new(lo.x + hv.x, hi.y + gap + hv.y);
            }
            placed.push(v);
        }
    }

    /// Push apart boxes that overlap, and the ends of edges that are shorter than their
    /// clearance, until nothing moves. Overlaps go last so they win when the two compete.
    fn relax(&mut self) {
        for _ in 0..RELAX_ROUNDS {
            let stretched = self.stretch_short_edges();
            let separated = self.separate_overlaps();
            if !stretched && !separated {
                break;
            }
        }
    }

    /// How much of `delta` each end of a pair moves: free boxes share it, fixed ones stay.
    fn shares(&self, i: usize, j: usize) -> (f64, f64) {
        match (self.is_free(i), self.is_free(j)) {
            (true, true) => (0.5, 0.5),
            (true, false) => (1.0, 0.0),
            (false, true) => (0.0, 1.0),
            (false, false) => (0.0, 0.0),
        }
    }

    fn stretch_short_edges(&mut self) -> bool {
        let mut moved = false;
        for ei in 0..self.edges.len() {
            let (a, b) = self.edges[ei];
            if self.is_virtual[a] || self.is_virtual[b] {
                continue;
            }
            let (sa, sb) = self.shares(a, b);
            let delta = self.pos[b] - self.pos[a];
            let len = delta.len();
            let u = if len > 1e-9 { delta * (1.0 / len) } else { V2::new(1.0, 0.0) };
            let gap = len - ray_exit(self.half[a], u) - ray_exit(self.half[b], u);
            let deficit = self.edge_clearance(a, b) - gap;
            if deficit > RELAX_TOLERANCE && sa + sb > 0.0 {
                self.pos[a] = self.pos[a] - u * (deficit * sa);
                self.pos[b] = self.pos[b] + u * (deficit * sb);
                moved = true;
            }
        }
        moved
    }

    /// Push apart boxes that still overlap, along the axis of least overlap.
    fn separate_overlaps(&mut self) -> bool {
        let pad = V2::new(self.p.gap / 2.0, self.p.gap / 2.0);
        let mut moved = false;
        for i in 0..self.n {
            if self.is_virtual[i] {
                continue;
            }
            for j in i + 1..self.n {
                if self.is_virtual[j] {
                    continue;
                }
                let (si, sj) = self.shares(i, j);
                if si + sj == 0.0 {
                    continue;
                }
                let o = box_overlap(self.pos[i], self.half[i] + pad, self.pos[j], self.half[j] + pad);
                if o.x <= RELAX_TOLERANCE || o.y <= RELAX_TOLERANCE {
                    continue;
                }
                let delta = self.pos[j] - self.pos[i];
                let push = if o.x < o.y {
                    V2::new(if delta.x >= 0.0 { o.x } else { -o.x }, 0.0)
                } else {
                    V2::new(0.0, if delta.y >= 0.0 { o.y } else { -o.y })
                };
                self.pos[i] = self.pos[i] - push * (si + 1e-3);
                self.pos[j] = self.pos[j] + push * (sj + 1e-3);
                moved = true;
            }
        }
        moved
    }
}

/// Spread `count` directions into the widest gaps between the `taken` angles (sorted).
/// Directions come out clockwise, starting from the top.
fn fan_out(taken: &[f64], count: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(count);
    if taken.is_empty() {
        for i in 0..count {
            out.push(-PI / 2.0 + TAU * i as f64 / count as f64 + if count == 2 { PI / 2.0 } else { 0.0 });
        }
        return out;
    }
    // Gaps as (start angle, width).
    let gaps: Vec<(f64, f64)> = (0..taken.len())
        .map(|i| {
            let start = taken[i];
            let end = if i + 1 < taken.len() { taken[i + 1] } else { taken[0] + TAU };
            (start, end - start)
        })
        .collect();
    let mut per_gap = vec![0usize; gaps.len()];
    for _ in 0..count {
        let best = (0..gaps.len()).max_by(|&a, &b| {
            let fa = gaps[a].1 / (per_gap[a] + 2) as f64;
            let fb = gaps[b].1 / (per_gap[b] + 2) as f64;
            fa.total_cmp(&fb).then(b.cmp(&a))
        });
        per_gap[best.unwrap()] += 1;
    }
    for (g, &(start, width)) in gaps.iter().enumerate() {
        for k in 0..per_gap[g] {
            out.push(start + width * (k + 1) as f64 / (per_gap[g] + 1) as f64);
        }
    }
    // Clockwise from the top (screen coordinates: y grows downwards).
    let from_top = |a: f64| (a + PI / 2.0).rem_euclid(TAU);
    out.sort_by(|a, b| from_top(*a).total_cmp(&from_top(*b)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(sizes: &[(f64, f64)], edges: &[(usize, usize)], fixed: &[Option<V2>]) -> Vec<V2> {
        let clearance = vec![40.0; edges.len()];
        layout(
            &Input {
                sizes,
                fixed,
                edges,
                clearance: &clearance,
                downward: &[],
                initial: None,
                is_group: &[],
                is_virtual: &[],
                tether_to_initial: true,
            },
            &Params::default(),
        )
    }

    fn assert_no_overlaps(sizes: &[(f64, f64)], pos: &[V2]) {
        for i in 0..pos.len() {
            for j in i + 1..pos.len() {
                let h = |k: usize| V2::new(sizes[k].0 / 2.0, sizes[k].1 / 2.0);
                let o = box_overlap(pos[i], h(i), pos[j], h(j));
                assert!(o.x <= 0.0 || o.y <= 0.0, "boxes {i} and {j} overlap");
            }
        }
    }

    #[test]
    fn deterministic_and_overlap_free() {
        let sizes = vec![(80.0, 36.0); 8];
        let edges = [(0, 1), (1, 2), (2, 3), (3, 0), (0, 4), (4, 5), (5, 6), (6, 7), (7, 4), (2, 6)];
        let fixed = vec![None; 8];
        let a = run(&sizes, &edges, &fixed);
        let b = run(&sizes, &edges, &fixed);
        assert_eq!(a, b);
        assert_no_overlaps(&sizes, &a);
    }

    #[test]
    fn fixed_boxes_stay_put() {
        let sizes = vec![(60.0, 30.0); 4];
        let fixed = vec![Some(V2::new(500.0, 300.0)), None, None, None];
        let pos = run(&sizes, &[(0, 1), (1, 2), (2, 3)], &fixed);
        assert_eq!(pos[0], V2::new(500.0, 300.0));
        assert_no_overlaps(&sizes, &pos);
    }

    #[test]
    fn planar_cycle_has_no_crossings() {
        // A wheel: hub 0 connected to a 6-cycle.
        let sizes = vec![(70.0, 40.0); 7];
        let mut edges = vec![];
        for i in 1..=6 {
            edges.push((0, i));
            edges.push((i, if i == 6 { 1 } else { i + 1 }));
        }
        let pos = run(&sizes, &edges, &[None; 7]);
        for (i, &(a, b)) in edges.iter().enumerate() {
            for &(c, d) in &edges[i + 1..] {
                if a != c && a != d && b != c && b != d {
                    assert!(!segments_cross(pos[a], pos[b], pos[c], pos[d]));
                }
            }
        }
    }

    #[test]
    fn satellites_fan_into_free_gaps() {
        let taken = [0.0, PI / 2.0];
        let dirs = fan_out(&taken, 2);
        // Both satellites belong in the big 270° gap between 90° and 360°.
        for d in dirs {
            let a = d.rem_euclid(TAU);
            assert!(a > PI / 2.0 && a < TAU, "{a}");
        }
    }
}
