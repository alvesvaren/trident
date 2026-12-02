//! What the subcommands share: finding `.trd` files, reading them and reporting their problems.

use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use trident_core::syntax::diagnostic::{LocatedDiagnostic, Severity};

pub fn is_stdin(path: &Path) -> bool {
    path.as_os_str() == "-"
}

/// The name diagnostics use for the file.
pub fn name(path: &Path) -> String {
    if is_stdin(path) { "<stdin>".into() } else { path.display().to_string() }
}

/// Reads the file, or stdin for `-`.
pub fn read(path: &Path) -> Result<String> {
    if is_stdin(path) {
        let mut src = String::new();
        std::io::stdin().read_to_string(&mut src).context("could not read stdin")?;
        Ok(src)
    } else {
        std::fs::read_to_string(path).with_context(|| format!("could not read {}", path.display()))
    }
}

/// Replaces each directory with the `.trd` files under it, in a stable order. Hidden entries are
/// skipped. Files named directly are kept whatever their extension.
pub fn expand(paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for path in paths {
        if path.is_dir() { walk(path, &mut out)? } else { out.push(path.clone()) }
    }
    Ok(out)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| format!("could not read {}", dir.display()))?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    entries.sort();
    for path in entries {
        if path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
            continue;
        }
        if path.is_dir() {
            walk(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "trd") {
            out.push(path);
        }
    }
    Ok(())
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Counts {
    pub errors: usize,
    pub warnings: usize,
}

/// Prints the errors and warnings to stderr as `name:line:column: severity[code]: message`.
pub fn report(name: &str, diagnostics: &[LocatedDiagnostic]) -> Counts {
    let mut counts = Counts::default();
    for d in diagnostics {
        let severity = match d.severity {
            Severity::Error => {
                counts.errors += 1;
                "error"
            }
            Severity::Warning => {
                counts.warnings += 1;
                "warning"
            }
            Severity::Info => continue,
        };
        let at = d.range.start;
        eprintln!("{name}:{}:{}: {severity}[{}]: {}", at.line + 1, at.character + 1, d.code, d.message);
    }
    counts
}
