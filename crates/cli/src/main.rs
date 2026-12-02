//! `trd`, the Trident command line. Each subcommand is a module with its own `Args` and `run`.

mod check;
mod completions;
mod files;
mod fmt;
mod lsp;
mod png;
mod render;
mod svg;
mod theme;

use std::process::ExitCode;

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::CompleteEnv;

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
    /// Prints a tab-completion script for a shell.
    Completions(completions::CompletionsArgs),
}

fn main() -> anyhow::Result<ExitCode> {
    // Answers a tab-completion request from the shell, if this is one, and exits.
    CompleteEnv::with_factory(Cli::command).var(completions::VAR).complete();
    match Cli::parse().command {
        Command::Render(args) => render::run(args).map(|()| ExitCode::SUCCESS),
        Command::Check(args) => check::run(args),
        Command::Fmt(args) => fmt::run(args),
        Command::Lsp(args) => lsp::run(args),
        Command::Completions(args) => completions::run(args),
    }
}
