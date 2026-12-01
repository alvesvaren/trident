//! The formatter through the public API: idempotence and comment safety over the shared
//! corpus, and how much of the text each entry point may touch.

use std::fs;
use std::path::{Path, PathBuf};

use trident_core::syntax::text::apply_edits;
use trident_core::{Position, TextEdit, format, format_on_type};

fn sources() -> Vec<(PathBuf, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut out = Vec::new();
    for dir in ["diagrams", "errors"] {
        for entry in fs::read_dir(root.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "trd") {
                let text = fs::read_to_string(&path).unwrap();
                out.push((path, text));
            }
        }
    }
    assert!(!out.is_empty());
    out
}

fn formatted(src: &str) -> String {
    apply_edits(src, &format(src))
}

fn comments(src: &str) -> Vec<String> {
    let mut found: Vec<String> = src.lines().filter_map(|l| l.find("%%").map(|i| l[i..].trim_end().to_string())).collect();
    found.sort();
    found
}

#[test]
fn formatting_is_idempotent_on_every_fixture() {
    for (path, src) in sources() {
        let once = formatted(&src);
        assert!(format(&once).is_empty(), "{} changes when formatted twice", path.display());
        assert!(once.ends_with('\n') || once.is_empty());
    }
}

#[test]
fn no_comment_is_lost_or_rewritten() {
    for (path, src) in sources() {
        assert_eq!(comments(&src), comments(&formatted(&src)), "comments differ in {}", path.display());
    }
}

#[test]
fn only_the_changed_lines_are_edited() {
    let src = "class A\nclass  B\nclass C\n";
    let edits = format(src);
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0].range.start, Position { line: 1, character: 0 });
    assert_eq!(edits[0].range.end, Position { line: 2, character: 0 });
}

#[test]
fn parse_error_lines_are_untouched() {
    let src = "class A\nclas   B  \n  A -- > B\nclass   C\n";
    assert_eq!(formatted(src), "class A\nclas   B  \n  A -- > B\nclass C\n");
}

fn on_type(src: &str, line: u32, ch: &str) -> String {
    let edits: Vec<TextEdit> = format_on_type(src, Position { line, character: 0 }, ch);
    // The cursor line is never part of an edit.
    for e in &edits {
        assert!(e.range.end.line <= line, "{e:?} reaches the cursor line");
    }
    apply_edits(src, &edits)
}

#[test]
fn a_newline_formats_only_the_previous_statement() {
    let src = "class  A\nclass  B\nclass  C\n";
    assert_eq!(on_type(src, 1, "\n"), "class A\nclass  B\nclass  C\n");
}

#[test]
fn a_closing_brace_formats_the_block_it_closes() {
    let src = "class  Other\nclass A{\n+ x\n}\nclass  Later\n";
    assert_eq!(on_type(src, 3, "}"), "class  Other\nclass A {\n    + x\n}\nclass  Later\n");
}

#[test]
fn a_closing_brace_leaves_its_own_line_alone() {
    let src = "class A{\n+ x\n   }";
    assert_eq!(on_type(src, 2, "}"), "class A {\n    + x\n   }");
}

#[test]
fn other_characters_format_nothing() {
    assert!(format_on_type("class  A\n", Position { line: 1, character: 0 }, "a").is_empty());
}

#[test]
fn a_block_being_typed_into_is_never_collapsed() {
    // `class A {` and Enter, with the editor's auto-closed `}` below the cursor.
    let src = "class A {\n    \n}\n";
    assert_eq!(on_type(src, 1, "\n"), src);
    // Typing the `}` of an empty block leaves it until the line is finished.
    let src = "class A {\n}";
    assert_eq!(on_type(src, 1, "}"), src);
}

#[test]
fn an_empty_block_collapses_once_its_line_is_finished() {
    assert_eq!(on_type("class A {\n}\n\nclass B\n", 2, "\n"), "class A\n\nclass B\n");
}

#[test]
fn pressing_enter_on_blank_lines_is_not_stripped() {
    // Trailing blank lines at end of file stay while the user adds space.
    let eof = "class A\n\n";
    assert_eq!(on_type(eof, 2, "\n"), eof);
    let eof_three = "class A\n\n\n";
    assert_eq!(on_type(eof_three, 3, "\n"), eof_three);
    // Extra blank lines in the middle of a file stay while the user splits blocks apart.
    let middle = "class A\n\n\nclass B\n";
    assert_eq!(on_type(middle, 2, "\n"), middle);
}
