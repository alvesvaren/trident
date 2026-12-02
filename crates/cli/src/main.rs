//! `trd`, the Trident command line. Each subcommand is a module with its own `Args` and `run`.

mod png;
mod render;
mod svg;
mod theme;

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
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Render(args) => render::run(args),
    }
}
