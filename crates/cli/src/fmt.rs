//! `trd fmt`: puts files into canonical form, the same as Format in the editor.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::Args;
use trident_core::format;
use trident_core::syntax::text::apply_edits;

use crate::{completions, files};

#[derive(Debug, Args)]
pub struct FmtArgs {
    /// Files or directories to format in place (directories are searched for `.trd` files), or
    /// `-` to format stdin to stdout.
    #[arg(required = true, add = completions::diagrams())]
    paths: Vec<PathBuf>,
    /// Changes nothing, and fails if any file is not formatted.
    #[arg(long)]
    check: bool,
}

pub fn run(args: FmtArgs) -> Result<ExitCode> {
    let mut failed = false;
    for path in files::expand(&args.paths)? {
        let result = (|| -> Result<bool> {
            let src = files::read(&path)?;
            let formatted = apply_edits(&src, &format(&src));
            let changed = formatted != src;
            if args.check {
                if changed {
                    eprintln!("{}: not formatted", files::name(&path));
                }
            } else if files::is_stdin(&path) {
                std::io::stdout().lock().write_all(formatted.as_bytes()).context("could not write to stdout")?;
            } else if changed {
                std::fs::write(&path, formatted).with_context(|| format!("could not write {}", path.display()))?;
            }
            Ok(args.check && changed)
        })();
        match result {
            Ok(unformatted) => failed |= unformatted,
            Err(e) => {
                eprintln!("error: {e:#}");
                failed = true;
            }
        }
    }
    Ok(if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}
