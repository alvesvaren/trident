//! `trd`, the Trident command line. Each subcommand is a module with its own `Args` and `run`.

mod check;
mod files;
mod fmt;
mod lsp;
mod png;
mod render;
mod svg;
mod theme;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "trd", version, about = "Trident diagrams from the command line")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Renders a diagram to PNG or SVG.
    Render(render::RenderArgs),
    /// Reports errors and warnings, and fails if there are errors.
    Check(check::CheckArgs),
    /// Formats files in place, or checks that they are formatted.
    Fmt(fmt::FmtArgs),
    /// Runs the language server over stdio.
    Lsp(lsp::LspArgs),
}

fn main() -> anyhow::Result<ExitCode> {
    match Cli::parse().command {
        Command::Render(args) => render::run(args).map(|()| ExitCode::SUCCESS),
        Command::Check(args) => check::run(args),
        Command::Fmt(args) => fmt::run(args),
        Command::Lsp(args) => lsp::run(args),
    }
}
