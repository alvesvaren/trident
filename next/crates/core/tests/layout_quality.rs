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
    for dir in ["diagrams", "scale"] {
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
    let dir = path
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy();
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
            let heads = [edge.start, edge.end]
                .into_iter()
                .filter(|&h| has_head(h))
                .count() as f64
                * SHORTEST_HEAD;
            let label = edge.label.as_ref().map_or(0.0, |l| l.rect.w);
            let clearance = STEM + heads + label;
            assert!(
                gap >= clearance - SLACK,
                "{key}: edge {} to {} shows {gap:.1}px, needs {clearance:.1}px",
                edge.from,
                edge.to
            );
        }
    }
}

#[test]
fn layouts_fill_their_box_at_least_as_well_as_before() {
    let baselines = baselines();
    for path in fixtures() {
        let key = baseline_key(&path);
        let src = metrics::without_pos(&fs::read_to_string(&path).unwrap());
        // This file asked for a layout that no longer exists, and the grid layout is not
        // organic: its fill is not what this test is about.
        if src
            .lines()
            .any(|l| matches!(l.trim(), "@layout: hierarchical" | "@layout: grid"))
        {
            continue;
        }
        let old = baselines["metrics"][&key]["fill"]
            .as_f64()
            .unwrap_or_else(|| panic!("no baseline for {key}"));
        let measured = metrics::measure(&scene(&src, &SceneOpts::default()));
        let wanted = if measured.nodes < SMALL_DIAGRAM {
            old * SMALL_DIAGRAM_FILL
        } else {
            old
        };
        assert!(
            measured.fill >= wanted,
            "{key}: fill {:.2} is below {wanted:.2}",
            measured.fill
        );
    }
}
