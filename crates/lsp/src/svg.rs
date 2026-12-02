//! Diagrams as SVG for JavaScript hosts that draw without a server round trip, such as the VS
//! Code preview and Markdown blocks. The same drawing as `trd render --format svg`.

use trident_core::svg::{self, SvgOpts, Theme};
use trident_core::{SceneOpts, scene};
use wasm_bindgen::prelude::*;

/// The source as a standalone SVG with a transparent background. `theme` is `"light"` or
/// `"dark"`, and `editable` marks nodes and groups with their keys and `@pos`.
#[wasm_bindgen(js_name = renderSvg)]
pub fn render_svg(src: &str, theme: &str, editable: bool) -> String {
    let theme = if theme == "dark" { Theme::Dark } else { Theme::Light };
    svg::render(&scene(src, &SceneOpts::default()), &SvgOpts { palette: theme.palette(), background: false, editable })
}
