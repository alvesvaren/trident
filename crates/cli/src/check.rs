//! `trd check`: reports problems without drawing anything, and fails when there are errors.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::Args;
use trident_core::analyze;

use crate::{completions, files};

#[derive(Debug, Args)]
pub struct CheckArgs {
    /// Files or directories to check (directories are searched for `.trd` files), or `-` for stdin.
    #[arg(required = true, add = completions::diagrams())]
    paths: Vec<PathBuf>,
    /// Fails on warnings too.
    #[arg(long)]
    deny_warnings: bool,
}

pub fn run(args: CheckArgs) -> Result<ExitCode> {
    let mut failed = false;
    for path in files::expand(&args.paths)? {
        let src = match files::read(&path) {
            Ok(src) => src,
            Err(e) => {
                eprintln!("error: {e:#}");
                failed = true;
                continue;
            }
        };
        let counts = files::report(&files::name(&path), &analyze(&src).diagnostics);
        failed |= counts.errors > 0 || (args.deny_warnings && counts.warnings > 0);
    }
    Ok(if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}
