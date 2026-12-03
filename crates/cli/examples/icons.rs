//! Renders every icon from `assets/icon.svg`: the VS Code extension and file icons and the web
//! app's favicons. Run it from anywhere with `cargo run -p trident-cli --example icons`, after
//! changing the source, and commit what it writes.

use std::fs;
use std::path::{Path, PathBuf};

use resvg::{tiny_skia, usvg};

const BACKGROUND_PREFIX: &str = "<rect id=\"background\"";
const SIZE_ATTRS: &str = "viewBox=\"0 0 256 256\" width=\"256\" height=\"256\"";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The icon without its background, cropped to the mark, for places that draw their own.
fn mark_only(svg: &str) -> String {
    let kept: Vec<&str> = svg.lines().filter(|line| !line.trim_start().starts_with(BACKGROUND_PREFIX)).collect();
    assert!(kept.len() < svg.lines().count(), "assets/icon.svg has no line starting with {BACKGROUND_PREFIX}");
    with_size(&(kept.join("\n") + "\n"), "viewBox=\"30 30 196 196\" width=\"196\" height=\"196\"")
}

/// The icon with square corners, for platforms that round icons themselves.
fn square(svg: &str) -> String {
    let rounded = svg.lines().find(|l| l.trim_start().starts_with(BACKGROUND_PREFIX)).unwrap();
    let flat = rounded.replace(" rx=\"56\"", "");
    assert_ne!(rounded, flat, "the background rect has no rx=\"56\" to remove");
    svg.replace(rounded, &flat)
}

fn with_size(svg: &str, attrs: &str) -> String {
    assert!(svg.contains(SIZE_ATTRS), "assets/icon.svg must keep {SIZE_ATTRS}");
    svg.replace(SIZE_ATTRS, attrs)
}

fn png(svg: &str, size: u32) -> Vec<u8> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).expect("assets/icon.svg is not valid SVG");
    let mut pixmap = tiny_skia::Pixmap::new(size, size).unwrap();
    let scale = size as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap.encode_png().unwrap()
}

/// An .ico that holds one PNG per size, which every browser that still asks for one reads.
fn ico(svg: &str, sizes: &[u32]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| png(svg, s)).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (&size, image) in sizes.iter().zip(&images) {
        let side = if size >= 256 { 0 } else { size as u8 };
        out.extend_from_slice(&[side, side, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(image.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += image.len() as u32;
    }
    for image in images {
        out.extend_from_slice(&image);
    }
    out
}

fn write(path: &str, bytes: impl AsRef<[u8]>) {
    fs::write(root().join(path), bytes).unwrap_or_else(|e| panic!("could not write {path}: {e}"));
    println!("wrote {path}");
}

fn main() {
    let svg = fs::read_to_string(root().join("assets/icon.svg")).expect("could not read assets/icon.svg");

    write("editors/vscode/media/icon.png", png(&svg, 256));
    write("editors/vscode/media/trd-file.svg", mark_only(&svg));

    write("web/public/favicon.svg", &svg);
    write("web/public/favicon.ico", ico(&svg, &[16, 32, 48]));
    write("web/public/apple-touch-icon.png", png(&square(&svg), 180));
}
