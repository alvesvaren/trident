//! Layout quality over the fixture corpus, with every `@pos` removed so the layout decides
//! everything. Holds the organic layout to the visible edge clearance and to the fill of the
//! layout it replaced.

#[path = "support/metrics.rs"]
#[allow(dead_code)]
mod metrics;

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use trident_core::scene::Head;
use trident_core::{SceneOpts, scene};

/// The least visible line an edge needs, without heads or label.
const STEM: f64 = 24.0;
/// The shortest arrowhead.
const SHORTEST_HEAD: f64 = 8.0;
/// Slack for rounding to whole pixels and for the relaxation's own tolerance.
const SLACK: f64 = 1.0;
/// Diagrams with fewer nodes than this cannot fill their box as well as the old layout did,
/// because the old one let edges be shorter than their clearance. They keep this share of
/// the old fill.
const SMALL_DIAGRAM: usize = 12;
const SMALL_DIAGRAM_FILL: f64 = 0.75;

fn fixtures() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut out = Vec::new();
    for dir in ["diagrams", "layout", "scale"] {
        let mut files: Vec<PathBuf> = fs::read_dir(root.join(dir))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "trd"))
            .collect();
        files.sort();
        out.extend(files);
    }
    out
}

fn baselines() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/baselines.json");
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// The path as `baselines.json` names it, such as `diagrams/er.trd`.
fn baseline_key(path: &Path) -> String {
    let dir = path.parent().unwrap().file_name().unwrap().to_string_lossy();
    format!("{dir}/{}", path.file_name().unwrap().to_string_lossy())
}

fn has_head(head: Head) -> bool {
    head != Head::None
}

#[test]
fn layouts_are_clear_of_overlaps_and_edges_are_visible() {
    for path in fixtures() {
        let key = baseline_key(&path);
        let src = metrics::without_pos(&fs::read_to_string(&path).unwrap());
        let placed = scene(&src, &SceneOpts::default());

        let overlaps = metrics::overlapping_pairs(&placed);
        assert!(overlaps.is_empty(), "{key}: overlapping nodes {overlaps:?}");

        // The grid layout spaces boxes by its own rules.
        if src.lines().any(|l| l.trim() == "@layout: grid") {
            continue;
        }
        for (edge, gap) in metrics::edge_gaps(&placed) {
            let heads = [edge.start, edge.end].into_iter().filter(|&h| has_head(h)).count() as f64 * SHORTEST_HEAD;
            let label = edge.label.as_ref().map_or(0.0, |l| l.rect.w);
            let clearance = STEM + heads + label;
            assert!(gap >= clearance - SLACK, "{key}: edge {} to {} shows {gap:.1}px, needs {clearance:.1}px", edge.from, edge.to);
        }
    }
}

/// Each file in `fixtures/layout`, with the most crossings and edges through boxes it may show
/// and the least fill: what it reached when its layout was fixed, plus a little headroom.
const FIXED_LAYOUTS: [(&str, usize, usize, f64); 1] = [("plant-game.trd", 21, 5, 0.22)];

#[test]
fn layouts_that_were_fixed_stay_fixed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/layout");
    let mut listed: Vec<&str> = FIXED_LAYOUTS.iter().map(|&(file, ..)| file).collect();
    let mut found: Vec<String> = fs::read_dir(&root).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    listed.sort_unstable();
    found.sort_unstable();
    assert_eq!(listed, found, "every file in fixtures/layout needs limits in FIXED_LAYOUTS");

    for (file, crossings, through, fill) in FIXED_LAYOUTS {
        let src = metrics::without_pos(&fs::read_to_string(root.join(file)).unwrap());
        let m = metrics::measure(&scene(&src, &SceneOpts::default()));
        assert!(m.crossings <= crossings, "{file}: {} crossings, at most {crossings} allowed", m.crossings);
        assert!(m.through <= through, "{file}: {} edges through boxes, at most {through} allowed", m.through);
        assert!(m.fill >= fill, "{file}: fill {:.2} is below {fill:.2}", m.fill);
    }
}

/// Nudging a node inside a group may make room in the groups next to it, but most of the
/// diagram must stay put. Before, every nudge re-settled the whole diagram and the nodes
/// outside the group moved a median of 130px.
#[test]
fn nudging_a_node_in_a_group_leaves_the_other_groups_in_place() {
    const NUDGE: f64 = 20.0;
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/layout/plant-game.trd");
    let src = metrics::without_pos(&fs::read_to_string(path).unwrap());
    let before = scene(&src, &SceneOpts::default());
    let nodes = metrics::nodes(&before);
    let mut moves = Vec::new();
    for key in ["Plant", "PlantRepository", "Effect", "Traits", "Weather", "GameConfig"] {
        let node = nodes.iter().find(|n| n.key == key).unwrap();
        for (dx, dy) in [(NUDGE, 0.0), (0.0, NUDGE)] {
            let pin = trident_core::Pin { key: key.into(), x: node.local.x + dx, y: node.local.y + dy, w: None, h: None };
            let after = scene(&src, &SceneOpts { pins: vec![pin] });
            for moved in metrics::nodes(&after).into_iter().filter(|m| m.parent != node.parent) {
                let was = nodes.iter().find(|n| n.key == moved.key).unwrap().rect;
                moves.push((moved.rect.x - was.x).hypot(moved.rect.y - was.y));
            }
        }
    }
    moves.sort_by(f64::total_cmp);
    let at = |q: f64| moves[((moves.len() - 1) as f64 * q).round() as usize];
    assert!(at(0.5) <= 1.0, "nodes outside the nudged group moved a median of {:.0}px", at(0.5));
    assert!(at(0.9) <= NUDGE + 1.0, "a tenth of the nodes outside the nudged group moved over {:.0}px", at(0.9));
}

#[test]
fn layouts_fill_their_box_at_least_as_well_as_before() {
    let baselines = baselines();
    for path in fixtures() {
        let key = baseline_key(&path);
        let src = metrics::without_pos(&fs::read_to_string(&path).unwrap());
        // This file asked for a layout that no longer exists, and the grid layout is not
        // organic: its fill is not what this test is about.
        if src.lines().any(|l| matches!(l.trim(), "@layout: hierarchical" | "@layout: grid")) {
            continue;
        }
        let old = baselines["metrics"][&key]["fill"].as_f64().unwrap_or_else(|| panic!("no baseline for {key}"));
        let measured = metrics::measure(&scene(&src, &SceneOpts::default()));
        let wanted = if measured.nodes < SMALL_DIAGRAM { old * SMALL_DIAGRAM_FILL } else { old };
        assert!(measured.fill >= wanted, "{key}: fill {:.2} is below {wanted:.2}", measured.fill);
    }
}
