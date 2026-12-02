//! `trd completions`, and the completion requests its scripts send back to `trd`.

use std::path::Path;
use std::process::Command;

use crate::{out_dir, trd};

/// What `trd` suggests for the last word of `words`, asked the way the fish script asks.
fn complete(dir: &Path, words: &[&str]) -> Vec<String> {
    let output =
        Command::new(env!("CARGO_BIN_EXE_trd")).env("COMPLETE", "fish").arg("--").args(words).current_dir(dir).output().expect("run trd");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap().lines().map(|line| line.split('\t').next().unwrap().to_owned()).collect()
}

#[test]
fn every_shell_gets_a_script() {
    for shell in ["bash", "zsh", "fish", "elvish", "powershell"] {
        let result = trd(&["completions", shell], None);
        assert!(result.status.success(), "{shell}: {}", String::from_utf8_lossy(&result.stderr));
        assert!(String::from_utf8_lossy(&result.stdout).contains("COMPLETE"), "{shell} script does not call back");
    }
    assert!(!trd(&["completions", "cmd"], None).status.success());
}

#[test]
fn completes_subcommands_and_values() {
    let dir = out_dir("completions-values");
    let subcommands = complete(&dir, &["trd", ""]);
    for subcommand in ["render", "check", "fmt", "lsp", "completions"] {
        assert!(subcommands.iter().any(|s| s == subcommand), "{subcommands:?} lacks {subcommand}");
    }
    assert_eq!(complete(&dir, &["trd", "render", "a.trd", "--theme", ""]), ["light", "dark"]);
    assert_eq!(complete(&dir, &["trd", "render", "a.trd", "--format", ""]), ["png", "svg"]);
}

#[test]
fn diagram_arguments_suggest_only_diagrams_and_directories() {
    let dir = out_dir("completions-paths");
    std::fs::write(dir.join("a.trd"), "").unwrap();
    std::fs::write(dir.join("a.png"), "").unwrap();
    std::fs::create_dir(dir.join("docs")).unwrap();
    for subcommand in ["render", "check", "fmt"] {
        let suggested = complete(&dir, &["trd", subcommand, "a"]);
        assert_eq!(suggested, ["a.trd"], "{subcommand}");
        assert_eq!(complete(&dir, &["trd", subcommand, "d"]), ["docs/"], "{subcommand}");
    }
    let outputs = complete(&dir, &["trd", "render", "a.trd", "-o", "a"]);
    assert_eq!(outputs, ["a.png", "a.trd"]);
}
