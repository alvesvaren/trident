//! Layout quality measured on a finished scene. Shared by the `layout_quality` test and the
//! `layout_preview` example so both report the same numbers.

use std::collections::HashMap;

use trident_core::geometry::{Pt, Rect};
use trident_core::scene::{EdgePath, Item, Role, Scene};

/// The source with every `@pos` line removed, like "Remove All Locks" in the editor.
pub fn without_pos(src: &str) -> String {
    let mut out: Vec<&str> = src
        .lines()
        .filter(|l| !l.trim_start().starts_with("@pos"))
        .collect();
    out.push("");
    out.join("\n")
}

pub struct Metrics {
    pub nodes: usize,
    pub edges: usize,
    pub crossings: usize,
    pub overlaps: usize,
    pub through: usize,
    /// Visible gap of the shortest edge, the 10th percentile and the median.
    pub min_gap: f64,
    pub p10_gap: f64,
    pub median_gap: f64,
    /// Node area divided by the area of the nodes' bounding box.
    pub fill: f64,
}

pub fn nodes(scene: &Scene) -> Vec<&Item> {
    scene
        .items
        .iter()
        .filter(|i| i.role == Role::Node)
        .collect()
}

fn centre(r: &Rect) -> Pt {
    r.center()
}

/// Distance from a box's centre to its border along the unit direction `(ux, uy)`.
fn exit(r: &Rect, ux: f64, uy: f64) -> f64 {
    let tx = if ux.abs() > 1e-9 {
        r.w / 2.0 / ux.abs()
    } else {
        f64::INFINITY
    };
    let ty = if uy.abs() > 1e-9 {
        r.h / 2.0 / uy.abs()
    } else {
        f64::INFINITY
    };
    tx.min(ty)
}

/// Each edge with its visible gap: the length of the line between the two boxes' centres that
/// lies outside both boxes.
pub fn edge_gaps(scene: &Scene) -> Vec<(&EdgePath, f64)> {
    let by_key: HashMap<&str, &Item> = nodes(scene)
        .into_iter()
        .map(|n| (n.key.as_str(), n))
        .collect();
    scene
        .edges
        .iter()
        .filter_map(|e| {
            let (a, b) = (by_key.get(e.from.as_str())?, by_key.get(e.to.as_str())?);
            let (p, q) = (centre(&a.rect), centre(&b.rect));
            let len = (q.x - p.x).hypot(q.y - p.y);
            let (ux, uy) = if len > 1e-9 {
                ((q.x - p.x) / len, (q.y - p.y) / len)
            } else {
                (1.0, 0.0)
            };
            Some((e, len - exit(&a.rect, ux, uy) - exit(&b.rect, ux, uy)))
        })
        .collect()
}

fn orient(p: Pt, q: Pt, r: Pt) -> f64 {
    (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x)
}

fn cross(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    orient(c, d, a) * orient(c, d, b) < 0.0 && orient(a, b, c) * orient(a, b, d) < 0.0
}

/// Does the segment pass through the box shrunk by `inset` on every side?
fn hits_box(p: Pt, q: Pt, r: &Rect, inset: f64) -> bool {
    let (x0, y0, x1, y1) = (
        r.x + inset,
        r.y + inset,
        r.x + r.w - inset,
        r.y + r.h - inset,
    );
    if x0 >= x1 || y0 >= y1 {
        return false;
    }
    let (dx, dy) = (q.x - p.x, q.y - p.y);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (pp, qq) in [
        (-dx, p.x - x0),
        (dx, x1 - p.x),
        (-dy, p.y - y0),
        (dy, y1 - p.y),
    ] {
        if pp == 0.0 {
            if qq < 0.0 {
                return false;
            }
        } else {
            let t = qq / pp;
            if pp < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
        }
    }
    t0 < t1
}

pub fn overlapping_pairs(scene: &Scene) -> Vec<(&str, &str)> {
    let nodes = nodes(scene);
    let mut out = Vec::new();
    for (i, a) in nodes.iter().enumerate() {
        for b in &nodes[i + 1..] {
            if a.rect.overlaps(&b.rect) {
                out.push((a.key.as_str(), b.key.as_str()));
            }
        }
    }
    out
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

pub fn measure(scene: &Scene) -> Metrics {
    let nodes = nodes(scene);
    let index: HashMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.key.as_str(), i))
        .collect();
    let links: Vec<(usize, usize)> = scene
        .edges
        .iter()
        .filter_map(|e| Some((*index.get(e.from.as_str())?, *index.get(e.to.as_str())?)))
        .collect();
    let centres: Vec<Pt> = nodes.iter().map(|n| centre(&n.rect)).collect();

    let mut crossings = 0;
    for (i, &(a, b)) in links.iter().enumerate() {
        for &(c, d) in &links[i + 1..] {
            if a != c
                && a != d
                && b != c
                && b != d
                && cross(centres[a], centres[b], centres[c], centres[d])
            {
                crossings += 1;
            }
        }
    }
    let through = links
        .iter()
        .map(|&(a, b)| {
            (0..nodes.len())
                .filter(|&k| {
                    let r = &nodes[k].rect;
                    k != a && k != b && hits_box(centres[a], centres[b], r, r.w.min(r.h) * 0.2)
                })
                .count()
        })
        .sum();

    let mut gaps: Vec<f64> = edge_gaps(scene).into_iter().map(|(_, g)| g).collect();
    gaps.sort_by(f64::total_cmp);
    let area: f64 = nodes.iter().map(|n| n.rect.w * n.rect.h).sum();
    let bounds = nodes
        .iter()
        .map(|n| n.rect)
        .reduce(|a, b| a.union(&b))
        .unwrap_or_default();
    Metrics {
        nodes: nodes.len(),
        edges: links.len(),
        crossings,
        overlaps: overlapping_pairs(scene).len(),
        through,
        min_gap: gaps.first().copied().unwrap_or(0.0),
        p10_gap: percentile(&gaps, 0.1),
        median_gap: percentile(&gaps, 0.5),
        fill: if bounds.w * bounds.h > 0.0 {
            area / (bounds.w * bounds.h)
        } else {
            0.0
        },
    }
}
