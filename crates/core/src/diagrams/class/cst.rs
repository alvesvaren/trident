//! The syntax tree of class content. It is lossless at the line level: every line of the
//! source belongs to exactly one item, comments and blank lines included, and every part that
//! an edit may touch keeps its byte span.

use crate::syntax::text::Span;

use super::vocab::{Arrow, NodeKind};

#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Node(NodeDecl),
    Group(GroupDecl),
    Relation(Relation),
    Directive(Directive),
    /// A line holding only a comment.
    Comment(Span),
    Blank(Span),
    /// `classDiagram`, accepted and ignored.
    Header(Span),
    /// A line that could not be parsed. Its diagnostic is reported separately.
    Error(Span),
}

/// A piece of source text and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeDecl {
    /// The declaration line, without its line break.
    pub line: Span,
    /// Where the code on the declaration line ends, before any trailing comment.
    pub code_end: usize,
    pub indent: String,
    pub modifiers: Vec<Word>,
    pub kind: NodeKind,
    pub kind_word: Word,
    /// The name as written, markup included, such as `*Shape*`.
    pub name: Word,
    /// The identifier inside the name.
    pub id: Word,
    /// The label without its quotes.
    pub label: Option<Word>,
    pub block: Option<NodeBlock>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeBlock {
    pub open: Span,
    /// `None` when the block is never closed.
    pub close: Option<Span>,
    pub lines: Vec<BodyLine>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BodyLine {
    Directive(Directive),
    /// A member or separator line, as written.
    Member(Word),
    Comment(Span),
    Blank(Span),
    /// A line that could not be parsed, such as a malformed directive.
    Error(Span),
}

/// `@name: value`
#[derive(Debug, Clone, PartialEq)]
pub struct Directive {
    pub line: Span,
    pub indent: String,
    pub name: Word,
    pub value: Word,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupDecl {
    pub line: Span,
    pub indent: String,
    pub name: Option<Word>,
    pub open: Span,
    pub close: Option<Span>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Relation {
    pub line: Span,
    pub from: Word,
    pub arrow: Arrow,
    pub arrow_span: Span,
    pub to: Word,
    pub label: Option<Word>,
}

impl NodeBlock {
    pub fn directives(&self) -> impl Iterator<Item = &Directive> {
        self.lines.iter().filter_map(|l| match l {
            BodyLine::Directive(d) => Some(d),
            _ => None,
        })
    }
}

impl GroupDecl {
    pub fn directives(&self) -> impl Iterator<Item = &Directive> {
        self.items.iter().filter_map(|i| match i {
            Item::Directive(d) => Some(d),
            _ => None,
        })
    }
}

impl File {
    /// Every node declaration, groups included, in source order.
    pub fn nodes(&self) -> Vec<&NodeDecl> {
        fn walk<'a>(items: &'a [Item], out: &mut Vec<&'a NodeDecl>) {
            for item in items {
                match item {
                    Item::Node(n) => out.push(n),
                    Item::Group(g) => walk(&g.items, out),
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.items, &mut out);
        out
    }

    /// Every group declaration, in source order (parents before children).
    pub fn groups(&self) -> Vec<&GroupDecl> {
        fn walk<'a>(items: &'a [Item], out: &mut Vec<&'a GroupDecl>) {
            for item in items {
                if let Item::Group(g) = item {
                    out.push(g);
                    walk(&g.items, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.items, &mut out);
        out
    }
}
