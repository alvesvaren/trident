//! Lays out `.trd` files natively and reports layout quality, optionally writing SVG previews.
//!
//! Usage: cargo run --release --example layout_preview -- [--unlock] [--runs N] [--pin KEY=X,Y] [--svg DIR] [FILE...]
//!
//! With no files, every fixture in `next/fixtures/{diagrams,scale}` is used. `--unlock` strips
//! every `@pos` first, like "Remove All Locks" in the editor. `--runs` repeats each layout and reports the fastest time. `--pin` holds one node at a position,
//! like dragging it in the editor.

#[path = "../tests/support/metrics.rs"]
#[allow(dead_code)]
mod metrics;

use std::path::{Path, PathBuf};
use std::time::Instant;

use trident_core::scene::{Outline, Role, Scene};
use trident_core::{Pin, SceneOpts, scene};

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn fixture_files() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut out = Vec::new();
    for dir in ["diagrams", "scale"] {
        let mut files: Vec<PathBuf> = std::fs::read_dir(root.join(dir))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "trd"))
            .collect();
        files.sort();
        out.extend(files);
    }
    out
}

fn svg(scene: &Scene) -> String {
    let pad = 20.0;
    let b = scene.bounds;
    let mut s = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='{} {} {} {}' width='{}' height='{}' font-family='monospace' font-size='11'>\n<rect x='{}' y='{}' width='100%' height='100%' fill='white'/>\n",
        b.x - pad,
        b.y - pad,
        b.w + 2.0 * pad,
        b.h + 2.0 * pad,
        b.w + 2.0 * pad,
        b.h + 2.0 * pad,
        b.x - pad,
        b.y - pad
    );
    for g in scene.items.iter().filter(|i| i.role == Role::Group) {
        let r = g.rect;
        s += &format!(
            "<rect x='{}' y='{}' width='{}' height='{}' fill='#f4f4ff' stroke='#99a' stroke-dasharray='4 3'/>\n",
            r.x, r.y, r.w, r.h
        );
    }
    for e in &scene.edges {
        s += &format!("<path d='{}' fill='none' stroke='#333'/>\n", e.d);
    }
    for n in metrics::nodes(scene) {
        let (r, c) = (n.rect, n.rect.center());
        let style = "fill='white' stroke='black' stroke-width='1.5'";
        s += &match n.outline {
            Outline::Ellipse => format!(
                "<ellipse cx='{}' cy='{}' rx='{}' ry='{}' {style}/>",
                c.x,
                c.y,
                r.w / 2.0,
                r.h / 2.0
            ),
            Outline::Diamond => format!(
                "<polygon points='{},{} {},{} {},{} {},{}' {style}/>",
                c.x,
                r.y,
                r.x + r.w,
                c.y,
                c.x,
                r.y + r.h,
                r.x,
                c.y
            ),
            Outline::Triangle => format!(
                "<polygon points='{},{} {},{} {},{}' {style}/>",
                c.x,
                r.y,
                r.x + r.w,
                r.y + r.h,
                r.x,
                r.y + r.h
            ),
            Outline::Rect { .. } => format!(
                "<rect x='{}' y='{}' width='{}' height='{}' {style}/>",
                r.x, r.y, r.w, r.h
            ),
        };
        s += &format!(
            "<text x='{}' y='{}' text-anchor='middle'>{}</text>\n",
            c.x,
            c.y + 4.0,
            escape(&n.key)
        );
    }
    s + "</svg>\n"
}

fn main() {
    let mut unlock = false;
    let mut svg_dir: Option<String> = None;
    let mut pins: Vec<Pin> = Vec::new();
    let mut runs = 1;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--unlock" => unlock = true,
            "--runs" => {
                runs = args
                    .next()
                    .and_then(|n| n.parse().ok())
                    .expect("--runs needs a number")
            }
            "--svg" => svg_dir = args.next(),
            "--pin" => {
                let arg = args.next().expect("--pin needs KEY=X,Y");
                let (key, at) = arg.split_once('=').expect("--pin needs KEY=X,Y");
                let (x, y) = at.split_once(',').expect("--pin needs KEY=X,Y");
                pins.push(Pin {
                    key: key.into(),
                    x: x.parse().expect("x"),
                    y: y.parse().expect("y"),
                    w: None,
                    h: None,
                });
            }
            _ => files.push(a.into()),
        }
    }
    let unlock = unlock || files.is_empty();
    if files.is_empty() {
        files = fixture_files();
    }

    println!(
        "{:<26} {:>5} {:>5} {:>5} {:>5} {:>5} {:>7} {:>7} {:>7} {:>6} {:>8}",
        "file",
        "nodes",
        "edges",
        "cross",
        "ovlap",
        "thru",
        "minGap",
        "p10Gap",
        "medGap",
        "fill",
        "ms"
    );
    for file in files {
        let mut src = std::fs::read_to_string(&file).expect("read file");
        if unlock {
            src = metrics::without_pos(&src);
        }
        let opts = SceneOpts { pins: pins.clone() };
        let mut ms = f64::INFINITY;
        let mut result = scene(&src, &opts);
        for _ in 0..runs {
            let started = Instant::now();
            result = scene(&src, &opts);
            ms = ms.min(started.elapsed().as_secs_f64() * 1000.0);
        }
        let m = metrics::measure(&result);
        let name = file.file_stem().unwrap().to_string_lossy().to_string();
        println!(
            "{:<26} {:>5} {:>5} {:>5} {:>5} {:>5} {:>7.1} {:>7.1} {:>7.1} {:>6.2} {:>8.1}",
            name,
            m.nodes,
            m.edges,
            m.crossings,
            m.overlaps,
            m.through,
            m.min_gap,
            m.p10_gap,
            m.median_gap,
            m.fill,
            ms
        );
        if let Some(dir) = &svg_dir {
            std::fs::write(format!("{dir}/{name}.svg"), svg(&result)).unwrap();
        }
    }
}
