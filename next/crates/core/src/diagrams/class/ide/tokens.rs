//! The meaningful words of a source file, in order. Hover, definition, references, rename and
//! semantic highlighting all start from this one list, so they agree on what a word is.

use crate::syntax::lines;
use crate::syntax::text::Span;

use super::super::cst::{Directive, File, Item};
use super::super::vocab::{Algorithm, Arrow, NodeKind};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum What<'a> {
    Header,
    Group,
    Kind(NodeKind),
    Modifier(&'a str),
    Arrow(Arrow),
    /// The name of a directive, `@` included in the span.
    Directive(&'a str),
    /// The value of `@layout` when it names an algorithm.
    Layout(Algorithm),
    /// A node or group name, where it is declared or used.
    Symbol(&'a str),
    /// A quoted label or a relation label.
    Label,
    Comment,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tok<'a> {
    pub span: Span,
    pub what: What<'a>,
}

/// The semantic token types, in legend order. The names are standard LSP token types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    Keyword,
    Type,
    Modifier,
    Operator,
    Macro,
    Variable,
    String,
    Comment,
}

impl TokenType {
    pub const ALL: [TokenType; 8] = [
        TokenType::Keyword,
        TokenType::Type,
        TokenType::Modifier,
        TokenType::Operator,
        TokenType::Macro,
        TokenType::Variable,
        TokenType::String,
        TokenType::Comment,
    ];

    pub fn name(self) -> &'static str {
        match self {
            TokenType::Keyword => "keyword",
            TokenType::Type => "type",
            TokenType::Modifier => "modifier",
            TokenType::Operator => "operator",
            TokenType::Macro => "macro",
            TokenType::Variable => "variable",
            TokenType::String => "string",
            TokenType::Comment => "comment",
        }
    }
}

/// The token type names, in the order the encoded tokens index them. Servers advertise this
/// as the legend and clients read it back from the initialize result.
pub fn legend() -> Vec<&'static str> {
    TokenType::ALL.iter().map(|t| t.name()).collect()
}

impl What<'_> {
    pub fn token_type(&self) -> Option<TokenType> {
        match self {
            What::Header | What::Group => Some(TokenType::Keyword),
            What::Kind(_) => Some(TokenType::Type),
            What::Modifier(_) => Some(TokenType::Modifier),
            What::Arrow(_) => Some(TokenType::Operator),
            What::Directive(_) => Some(TokenType::Macro),
            What::Symbol(_) => Some(TokenType::Variable),
            What::Label => Some(TokenType::String),
            What::Comment => Some(TokenType::Comment),
            What::Layout(_) => None,
        }
    }
}

pub fn tokens<'a>(src: &'a str, file: &'a File) -> Vec<Tok<'a>> {
    let mut out: Vec<Tok<'a>> = lines::split(src)
        .iter()
        .filter_map(|l| l.comment)
        .map(|span| Tok { span, what: What::Comment })
        .collect();
    walk(src, &file.items, &mut out);
    out.sort_by_key(|t| t.span.start);
    out
}

fn walk<'a>(src: &'a str, items: &'a [Item], out: &mut Vec<Tok<'a>>) {
    for item in items {
        match item {
            Item::Header(line) => {
                let text = line.text(src);
                let start = line.start + text.len() - text.trim_start().len();
                out.push(Tok { span: Span::new(start, start + "classDiagram".len()), what: What::Header });
            }
            Item::Directive(d) => directive(d, out),
            Item::Node(n) => {
                out.extend(n.modifiers.iter().map(|m| Tok { span: m.span, what: What::Modifier(&m.text) }));
                out.push(Tok { span: n.kind_word.span, what: What::Kind(n.kind) });
                out.push(Tok { span: n.id.span, what: What::Symbol(&n.id.text) });
                if let Some(label) = &n.label {
                    out.push(Tok { span: Span::new(label.span.start - 1, label.span.end + 1), what: What::Label });
                }
                for d in n.block.iter().flat_map(|b| b.directives()) {
                    directive(d, out);
                }
            }
            Item::Group(g) => {
                let start = g.line.start + g.indent.len();
                out.push(Tok { span: Span::new(start, start + "group".len()), what: What::Group });
                if let Some(name) = &g.name {
                    out.push(Tok { span: name.span, what: What::Symbol(&name.text) });
                }
                walk(src, &g.items, out);
            }
            Item::Relation(r) => {
                out.push(Tok { span: r.from.span, what: What::Symbol(&r.from.text) });
                out.push(Tok { span: r.arrow_span, what: What::Arrow(r.arrow) });
                out.push(Tok { span: r.to.span, what: What::Symbol(&r.to.text) });
                if let Some(label) = &r.label {
                    out.push(Tok { span: label.span, what: What::Label });
                }
            }
            Item::Comment(_) | Item::Blank(_) | Item::Error(_) => {}
        }
    }
}

fn directive<'a>(d: &'a Directive, out: &mut Vec<Tok<'a>>) {
    out.push(Tok { span: Span::new(d.name.span.start - 1, d.name.span.end), what: What::Directive(&d.name.text) });
    if d.name.text == "layout"
        && let Some(a) = Algorithm::from_name(&d.value.text)
    {
        out.push(Tok { span: d.value.span, what: What::Layout(a) });
    }
}

/// The token under an offset. A token that starts at the offset wins over one that ends there.
pub fn at<'a, 'b>(tokens: &'b [Tok<'a>], offset: usize) -> Option<&'b Tok<'a>> {
    tokens
        .iter()
        .find(|t| t.span.start <= offset && offset < t.span.end)
        .or_else(|| tokens.iter().find(|t| t.span.end == offset && t.span.start < t.span.end))
}
