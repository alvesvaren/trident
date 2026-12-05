//! `trd render`: a `.trd` file to an SVG or PNG image.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, bail};
use clap::{Args, ValueEnum};
use trident_core::svg::{self, SvgOpts};
use trident_core::{SceneOpts, analyze, scene};

use crate::theme::Theme;
use crate::{completions, files};

#[derive(Debug, Args)]
pub struct RenderArgs {
    /// The diagram to render, or `-` for stdin.
    #[arg(add = completions::diagrams())]
    input: PathBuf,
    /// Where to write the image, or `-` for stdout. Defaults to the input with the format's
    /// extension, or stdout when reading stdin.
    #[arg(short, long, add = completions::output())]
    output: Option<PathBuf>,
    /// The image format. Defaults to the output's extension, or PNG.
    #[arg(short, long)]
    format: Option<Format>,
    /// The colours to draw with.
    #[arg(short, long, default_value = "light")]
    theme: Theme,
    /// Pixels per diagram unit, for PNG.
    #[arg(short, long, default_value_t = 2.0)]
    scale: f32,
    /// Fills the background with the theme's canvas colour instead of leaving it transparent.
    #[arg(short, long)]
    background: bool,
    /// Marks each node and group in an SVG with its key and `@pos`, so an editor can move it.
    #[arg(long)]
    editable: bool,
    /// Renders again whenever the input changes, until interrupted.
    #[arg(short, long)]
    watch: bool,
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
    let stdin = files::is_stdin(&args.input);
    let format = args.format.or_else(|| args.output.as_deref().and_then(Format::from_path)).unwrap_or(Format::Png);
    let output = match &args.output {
        Some(path) => path.clone(),
        None if stdin => "-".into(),
        None => args.input.with_extension(format.extension()),
    };
    if args.watch && (stdin || files::is_stdin(&output)) {
        bail!("--watch needs a file to read and a file to write");
    }

    render(&args, format, &output)?;
    if args.watch {
        watch(&args, format, &output);
    }
    Ok(())
}

fn render(args: &RenderArgs, format: Format, output: &Path) -> Result<()> {
    let src = files::read(&args.input)?;
    files::report(&files::name(&args.input), &analyze(&src).diagnostics);

    let svg = svg::render(
        &scene(&src, &SceneOpts::default()),
        &SvgOpts { palette: svg::Theme::from(args.theme).palette(), background: args.background, editable: args.editable },
    );
    let bytes = match format {
        Format::Svg => svg.into_bytes(),
        Format::Png => crate::png::render(&svg, args.scale)?,
    };

    if files::is_stdin(output) {
        std::io::stdout().lock().write_all(&bytes).context("could not write to stdout")?;
    } else {
        write_replacing(output, &bytes).with_context(|| format!("could not write {}", output.display()))?;
    }
    Ok(())
}

/// Writes next to the file and renames over it, so a viewer that reloads on change never reads
/// half an image.
fn write_replacing(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let tmp = path.with_file_name(name);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Polls the input, which also works for editors that save by replacing the file. Problems are
/// printed and the watch goes on, so a half-typed file never stops it.
fn watch(args: &RenderArgs, format: Format, output: &Path) -> ! {
    let stamp = |path: &Path| -> Option<(SystemTime, u64)> {
        let meta = std::fs::metadata(path).ok()?;
        Some((meta.modified().ok()?, meta.len()))
    };
    eprintln!("watching {}, writing {}", args.input.display(), output.display());
    let mut last = stamp(&args.input);
    loop {
        std::thread::sleep(Duration::from_millis(150));
        let now = stamp(&args.input);
        if now.is_none() || now == last {
            continue;
        }
        last = now;
        match render(args, format, output) {
            Ok(()) => eprintln!("rendered {}", output.display()),
            Err(e) => eprintln!("error: {e:#}"),
        }
    }
}
