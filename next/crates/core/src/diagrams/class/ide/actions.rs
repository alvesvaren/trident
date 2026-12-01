//! Quick fixes, keyed by the code of the diagnostic they answer.

use crate::syntax::diagnostic::{Diagnostic, LocatedDiagnostic};
use crate::syntax::lines;
use crate::syntax::text::{LineIndex, Range, Span, TextEdit};

use super::super::parse::suggest_keyword;
use super::super::vocab::Algorithm;
use super::super::diagnostics;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeAction {
    pub title: String,
    /// The diagnostic this action fixes.
    pub diagnostic: LocatedDiagnostic,
    pub edits: Vec<TextEdit>,
}

/// The fixes for every diagnostic that touches `range`.
pub fn code_actions(src: &str, range: Range) -> Vec<CodeAction> {
    let index = LineIndex::new(src);
    let (from, to) = (index.offset(range.start), index.offset(range.end));
    diagnostics(src)
        .into_iter()
        .filter(|d| d.span.start <= to && from <= d.span.end)
        .filter_map(|d| {
            let (title, edit) = fix(src, &index, &d)?;
            Some(CodeAction { title, diagnostic: d.located(&index), edits: vec![edit] })
        })
        .collect()
}

fn fix(src: &str, index: &LineIndex, d: &Diagnostic) -> Option<(String, TextEdit)> {
    match d.code {
        "unknown-keyword" => {
            let keyword = suggest_keyword(d.span.text(src))?;
            Some((format!("Change to `{keyword}`"), index.edit(d.span, keyword)))
        }
        "implicit-node" => {
            let name = d.span.text(src);
            let line = lines::split(src).into_iter().find(|l| l.span.contains(d.span.start))?;
            let declaration = format!("{}node {name}\n", line.indent);
            Some((format!("Declare `{name}` as a node"), index.edit(Span::empty(line.span.start), declaration)))
        }
        "removed-layout" | "unknown-layout" => {
            let organic = Algorithm::Organic.name();
            Some((format!("Use the `{organic}` layout"), index.edit(d.span, organic)))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::text::Position;

    fn everywhere() -> Range {
        Range { start: Position { line: 0, character: 0 }, end: Position { line: 99, character: 0 } }
    }

    fn apply(src: &str, action: &CodeAction) -> String {
        let index = LineIndex::new(src);
        let mut out = src.to_string();
        for e in &action.edits {
            out.replace_range(index.offset(e.range.start)..index.offset(e.range.end), &e.new_text);
        }
        out
    }

    #[test]
    fn a_misspelt_keyword_is_replaced_by_the_suggestion() {
        let src = "clas A\n";
        let actions = code_actions(src, everywhere());
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].diagnostic.code, "unknown-keyword");
        assert_eq!(apply(src, &actions[0]), "class A\n");
    }

    #[test]
    fn an_implicit_node_gets_a_declaration_before_its_first_use() {
        let src = "class A\ngroup G {\n    A --> B\n}\n";
        let actions = code_actions(src, everywhere());
        assert_eq!(apply(src, &actions[0]), "class A\ngroup G {\n    node B\n    A --> B\n}\n");
    }

    #[test]
    fn bad_layouts_become_organic() {
        for value in ["hierarchical", "zigzag"] {
            let src = format!("@layout: {value}\nclass A\n");
            let actions = code_actions(&src, everywhere());
            assert_eq!(apply(&src, &actions[0]), "@layout: organic\nclass A\n");
        }
    }

    #[test]
    fn only_diagnostics_at_the_range_are_fixed() {
        let src = "clas A\nA --> B\n";
        let line = |n| Range { start: Position { line: n, character: 0 }, end: Position { line: n, character: 0 } };
        assert_eq!(code_actions(src, line(0))[0].diagnostic.code, "unknown-keyword");
        assert_eq!(code_actions(src, line(1)).len(), 1);
        assert_eq!(code_actions(src, line(1))[0].diagnostic.code, "implicit-node");
    }
}
