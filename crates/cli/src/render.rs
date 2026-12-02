//! `trd render`: a `.trd` file to an SVG or PNG image.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Args, ValueEnum};
use trident_core::syntax::diagnostic::{LocatedDiagnostic, Severity};
use trident_core::{SceneOpts, analyze, scene};

use crate::svg::{self, SvgOpts};
use crate::theme::Theme;

#[derive(Debug, Args)]
pub struct RenderArgs {
    /// The diagram to render, or `-` for stdin.
    input: PathBuf,
    /// Where to write the image, or `-` for stdout. Defaults to the input with the format's
    /// extension, or stdout when reading stdin.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// The image format. Defaults to the output's extension, or PNG.
    #[arg(short, long)]
    format: Option<Format>,
    #[arg(short, long, default_value = "light")]
    theme: Theme,
    /// Pixels per diagram unit, for PNG.
    #[arg(short, long, default_value_t = 2.0)]
    scale: f32,
    /// Fills the background with the theme's canvas colour instead of leaving it transparent.
    #[arg(short, long)]
    background: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Format {
    Png,
    Svg,
}

impl Format {
    fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        Self::from_str(&ext, true).ok()
    }

    fn extension(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Svg => "svg",
        }
    }
}

pub fn run(args: RenderArgs) -> Result<()> {
    if !(args.scale > 0.0 && args.scale.is_finite()) {
        bail!("--scale must be a positive number");
    }
    let stdin = args.input.as_os_str() == "-";
    let src = if stdin {
        let mut src = String::new();
        std::io::stdin().read_to_string(&mut src).context("could not read stdin")?;
        src
    } else {
        std::fs::read_to_string(&args.input).with_context(|| format!("could not read {}", args.input.display()))?
    };

    let format = args.format.or_else(|| args.output.as_deref().and_then(Format::from_path)).unwrap_or(Format::Png);
    let output = match args.output {
        Some(path) => path,
        None if stdin => "-".into(),
        None => args.input.with_extension(format.extension()),
    };

    let name = if stdin { "<stdin>".into() } else { args.input.display().to_string() };
    report(&name, &analyze(&src).diagnostics);

    let svg = svg::render(&scene(&src, &SceneOpts::default()), &SvgOpts { palette: args.theme.palette(), background: args.background });
    let bytes = match format {
        Format::Svg => svg.into_bytes(),
        Format::Png => crate::png::render(&svg, args.scale)?,
    };

    if output.as_os_str() == "-" {
        std::io::stdout().lock().write_all(&bytes).context("could not write to stdout")?;
    } else {
        std::fs::write(&output, bytes).with_context(|| format!("could not write {}", output.display()))?;
    }
    Ok(())
}

/// Problems go to stderr. Lines that fail to parse are left out of the drawing, so they never
/// stop the render.
fn report(name: &str, diagnostics: &[LocatedDiagnostic]) {
    for d in diagnostics {
        let severity = match d.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => continue,
        };
        let at = d.range.start;
        eprintln!("{name}:{}:{}: {severity}[{}]: {}", at.line + 1, at.character + 1, d.code, d.message);
    }
}
