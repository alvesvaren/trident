//! Rasterizes the SVG with resvg. Fonts are embedded, so the output is the same on every machine
//! and matches the text widths the core measured.

use anyhow::{Context, Result, anyhow};
use resvg::{tiny_skia, usvg};
use trident_core::svg::FONT_FAMILY;

const FONTS: [&[u8]; 4] = [
    include_bytes!("../fonts/FiraCode-Regular.ttf"),
    include_bytes!("../fonts/FiraCode-Bold.ttf"),
    include_bytes!("../fonts/FiraCode-Italic.ttf"),
    include_bytes!("../fonts/FiraCode-BoldItalic.ttf"),
];

pub fn render(svg: &str, scale: f32) -> Result<Vec<u8>> {
    let mut opts = usvg::Options { font_family: FONT_FAMILY.into(), ..Default::default() };
    let fonts = opts.fontdb_mut();
    for font in FONTS {
        fonts.load_font_data(font.to_vec());
    }
    fonts.set_monospace_family(FONT_FAMILY);

    let tree = usvg::Tree::from_str(svg, &opts).context("could not read the generated SVG")?;
    let size = tree.size().to_int_size().scale_by(scale).ok_or_else(|| anyhow!("the image would be empty at scale {scale}"))?;
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| anyhow!("the image is too large ({}x{} px)", size.width(), size.height()))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap.encode_png().context("could not encode the PNG")
}
