//! The editor grammars list Trident's node kinds, modifiers and arrows, which `vocab.rs` owns.
//! This test writes those lists into the Tree-sitter grammar and the TextMate grammar. When a
//! file is out of date it is rewritten and the test fails, so the change shows up in the diff.

use std::fs;
use std::path::{Path, PathBuf};

use trident_core::diagrams::class::vocab::{ARROW_TOKENS, MODIFIERS, NodeKind};

/// A name, with the markup it may carry (`*Shape*`, `__Config__`, `~~key~~`).
const NAME: &str = r"[*_~\\]*[A-Za-z0-9_][A-Za-z0-9_*~\\]*";

fn editors() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../editors")
}

fn kinds() -> Vec<&'static str> {
    NodeKind::ALL.iter().map(|k| k.keyword()).collect()
}

fn modifiers() -> Vec<&'static str> {
    MODIFIERS.iter().map(|(word, _)| *word).collect()
}

/// Longest first, so that `--|>` is never read as `--` and something else.
fn arrows() -> Vec<&'static str> {
    ARROW_TOKENS.iter().map(|(token, _)| *token).collect()
}

fn js_array(words: &[&str]) -> String {
    let quoted: Vec<String> = words.iter().map(|w| format!("{w:?}")).collect();
    format!("[{}]", quoted.join(", "))
}

fn regex_alternation(words: &[&str]) -> String {
    let escaped: Vec<String> = words
        .iter()
        .map(|w| w.chars().map(|c| if "\\|.()*+?[]{}^$".contains(c) { format!("\\{c}") } else { c.to_string() }).collect())
        .collect();
    escaped.join("|")
}

/// Replaces the line that starts with `prefix` (after indentation) with `prefix` + `rest`.
fn replace_line(text: &str, prefix: &str, rest: &str) -> String {
    let mut found = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            let indent = &line[..line.len() - line.trim_start().len()];
            if line.trim_start().starts_with(prefix) {
                assert!(!found, "more than one line starts with {prefix}");
                found = true;
                format!("{indent}{prefix}{rest}")
            } else {
                line.to_string()
            }
        })
        .collect();
    assert!(found, "no line starts with {prefix}");
    lines.join("\n") + "\n"
}

/// Replaces the `"match"` line right after the pattern whose `"comment"` starts with `comment`.
fn replace_match_after(text: &str, comment: &str, regex: &str) -> String {
    let marker = format!("\"comment\": \"{comment}");
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let at = lines.iter().position(|l| l.trim_start().starts_with(&marker)).unwrap_or_else(|| panic!("no pattern with comment {comment}"));
    let line = &mut lines[at + 1];
    assert!(line.trim_start().starts_with("\"match\": "), "the line after {comment} is not its match");
    let indent = &line[..line.len() - line.trim_start().len()];
    *line = format!("{indent}\"match\": {},", serde_json::to_string(regex).unwrap());
    lines.join("\n") + "\n"
}

/// Writes `want` to `path` if it differs, and fails so the update is noticed.
fn ensure(path: &Path, want: &str, then: &str) {
    let have = fs::read_to_string(path).unwrap();
    if have != want {
        fs::write(path, want).unwrap();
        panic!("{} was out of date with vocab.rs and has been rewritten. {then}", path.display());
    }
}

#[test]
fn tree_sitter_grammar_matches_vocab() {
    let path = editors().join("tree-sitter-trident/grammar.js");
    let mut text = fs::read_to_string(&path).unwrap();
    text = replace_line(&text, "const KINDS = ", &format!("{};", js_array(&kinds())));
    text = replace_line(&text, "const MODIFIERS = ", &format!("{};", js_array(&modifiers())));
    text = replace_line(&text, "const ARROWS = ", &format!("{};", js_array(&arrows())));
    ensure(
        &path,
        &text,
        "Run `tree-sitter generate` in editors/tree-sitter-trident, commit, and move `rev` in editors/zed/extension.toml.",
    );
}

#[test]
fn textmate_grammar_matches_vocab() {
    let path = editors().join("vscode/syntaxes/trident.tmLanguage.json");
    let mut text = fs::read_to_string(&path).unwrap();
    let relation = format!(r"({NAME})\s*({})\s*({NAME})(?:\s*(:)\s*([^%\n]*?))?(?=\s*(?:%%|$))", regex_alternation(&arrows()));
    let declaration = format!(r"\b((?:(?:{})\s+)*)({})\s+({NAME})", regex_alternation(&modifiers()), regex_alternation(&kinds()));
    text = replace_match_after(&text, "Relation:", &relation);
    text = replace_match_after(&text, "Declaration:", &declaration);
    ensure(&path, &text, "Commit the change.");
}
