//! `trd completions`: prints the script that hooks a shell's tab completion up to `trd`.
//!
//! The script calls back into `trd` on every tab (see `CompleteEnv` in `main`), which completes
//! from the same definitions clap parses with and only suggests `.trd` files where a diagram is
//! expected. The protocol between script and binary may change between clap versions, so the
//! script is meant to be sourced on shell startup rather than saved.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::Args;
use clap_complete::env::Shells;
use clap_complete::{ArgValueCompleter, PathCompleter, Shell};

/// The environment variable that switches `trd` into answering a completion request.
pub const VAR: &str = "COMPLETE";

#[derive(Debug, Args)]
pub struct CompletionsArgs {
    /// The shell to print the script for.
    shell: Shell,
}

pub fn run(args: CompletionsArgs) -> Result<ExitCode> {
    let shells = Shells::builtins();
    let shell = shells.completer(&args.shell.to_string()).context("unsupported shell")?;
    let completer = completer_path().context("could not find the trd binary")?;
    shell.write_registration(VAR, "trd", "trd", &completer.to_string_lossy(), &mut std::io::stdout())?;
    Ok(ExitCode::SUCCESS)
}

/// How the script should call `trd`: as it was called now, made absolute if it was a relative
/// path such as `target/debug/trd`, so completion keeps working from other directories.
fn completer_path() -> Option<PathBuf> {
    let invoked = PathBuf::from(std::env::args_os().next()?);
    if invoked.components().count() > 1 { std::env::current_dir().ok().map(|dir| dir.join(&invoked)) } else { Some(invoked) }
}

/// Completes `.trd` files, directories to look in, and `-` for stdin.
pub fn diagrams() -> ArgValueCompleter {
    ArgValueCompleter::new(PathCompleter::any().filter(is_diagram_or_dir).stdio())
}

/// Completes any path, and `-` for stdout.
pub fn output() -> ArgValueCompleter {
    ArgValueCompleter::new(PathCompleter::any().stdio())
}

fn is_diagram_or_dir(path: &Path) -> bool {
    path.is_dir() || path.extension() == Some(OsStr::new("trd"))
}
