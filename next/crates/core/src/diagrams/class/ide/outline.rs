//! The outline of a file: document symbols and folding ranges.

use crate::syntax::lines;
use crate::syntax::text::{Range, Span};

use super::super::cst::{Item, NodeDecl};
use super::super::vocab::NodeKind;
use super::Source;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Group,
    Node(NodeKind),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSymbol {
    pub name: String,
    pub kind: SymbolKind,
    /// The kind keyword and label, such as `interface`.
    pub detail: String,
    /// The whole declaration, block included.
    pub range: Range,
    /// The name.
    pub selection_range: Range,
    pub children: Vec<DocumentSymbol>,
}

/// Groups and nodes in source order, with nodes nested in the group that holds them.
pub fn document_symbols(src: &str) -> Vec<DocumentSymbol> {
    let s = Source::new(src);
    symbols(&s, &s.file.items)
}

fn symbols(s: &Source, items: &[Item]) -> Vec<DocumentSymbol> {
    items
        .iter()
        .filter_map(|item| match item {
            Item::Node(n) => Some(node_symbol(s, n)),
            Item::Group(g) => {
                let end = g.close.map_or(g.line.end, |c| c.end);
                let name = g.name.as_ref();
                Some(DocumentSymbol {
                    name: name.map_or_else(|| "group".to_string(), |n| n.text.clone()),
                    kind: SymbolKind::Group,
                    detail: "group".to_string(),
                    range: s.range(Span::new(g.line.start, end)),
                    selection_range: s.range(name.map_or(g.line, |n| n.span)),
                    children: symbols(s, &g.items),
                })
            }
            _ => None,
        })
        .collect()
}

fn node_symbol(s: &Source, n: &NodeDecl) -> DocumentSymbol {
    let end = n.block.as_ref().and_then(|b| b.close).map_or(n.line.end, |c| c.end);
    let detail = match &n.label {
        Some(label) => format!("{} \"{}\"", n.kind.keyword(), label.text),
        None => n.kind.keyword().to_string(),
    };
    DocumentSymbol {
        name: n.id.text.clone(),
        kind: SymbolKind::Node(n.kind),
        detail,
        range: s.range(Span::new(n.line.start, end)),
        selection_range: s.range(n.id.span),
        children: Vec::new(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldKind {
    Block,
    Comment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoldingRange {
    pub start_line: u32,
    pub end_line: u32,
    pub kind: FoldKind,
}

/// Every block from its `{` line to its `}` line, and every run of two or more comment lines.
pub fn folding_ranges(src: &str) -> Vec<FoldingRange> {
    let s = Source::new(src);
    let mut out = Vec::new();
    for group in s.file.groups() {
        if let Some(close) = group.close {
            out.push(block(&s, group.open, close));
        }
    }
    for node in s.file.nodes() {
        if let Some(b) = &node.block
            && let Some(close) = b.close
        {
            out.push(block(&s, b.open, close));
        }
    }
    let mut run_start: Option<usize> = None;
    let comment_lines: Vec<bool> = lines::split(src).iter().map(|l| l.is_comment_only()).collect();
    for (i, &is_comment) in comment_lines.iter().chain([&false]).enumerate() {
        match (is_comment, run_start) {
            (true, None) => run_start = Some(i),
            (false, Some(start)) => {
                if i - start >= 2 {
                    out.push(FoldingRange { start_line: start as u32, end_line: i as u32 - 1, kind: FoldKind::Comment });
                }
                run_start = None;
            }
            _ => {}
        }
    }
    out.retain(|r| r.end_line > r.start_line);
    out.sort_by_key(|r| (r.start_line, r.end_line));
    out
}

fn block(s: &Source, open: Span, close: Span) -> FoldingRange {
    FoldingRange {
        start_line: s.index.position(open.start).line,
        end_line: s.index.position(close.start).line,
        kind: FoldKind::Block,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_nest_nodes_in_groups_with_ranges() {
        let src = "interface I \"Thing\"\ngroup Model {\n    class A {\n        + x: int\n    }\n    group {\n        class B\n    }\n}\nA --> I\n";
        let syms = document_symbols(src);
        assert_eq!(syms.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["I", "Model"]);
        assert_eq!(syms[0].detail, "interface \"Thing\"");
        let model = &syms[1];
        assert_eq!((model.range.start.line, model.range.end.line, model.range.end.character), (1, 8, 1));
        assert_eq!(model.selection_range.start.character, 6);
        assert_eq!(model.children.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["A", "group"]);
        let a = &model.children[0];
        assert_eq!((a.range.start.line, a.range.end.line), (2, 4));
        assert_eq!(a.kind, SymbolKind::Node(NodeKind::Class));
        assert_eq!(model.children[1].children[0].name, "B");
    }

    #[test]
    fn folding_covers_blocks_and_comment_runs() {
        let src = "%% one\n%% two\nclass A {\n    + x\n}\n%% lone\ngroup G {\n    class B {\n    }\n}\nclass C {}\nclass D {\n";
        let ranges: Vec<_> = folding_ranges(src).iter().map(|r| (r.start_line, r.end_line, r.kind)).collect();
        assert_eq!(
            ranges,
            [
                (0, 1, FoldKind::Comment),
                (2, 4, FoldKind::Block),
                (6, 9, FoldKind::Block),
                (7, 8, FoldKind::Block),
            ]
        );
    }
}
