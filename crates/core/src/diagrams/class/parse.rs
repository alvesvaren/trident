//! Parses class content line by line. A line that fails becomes an error item with a
//! diagnostic, and parsing carries on with the next line, so one mistake never hides the rest.

use crate::syntax::diagnostic::Diagnostic;
use crate::syntax::lines::{self, SourceLine, Token, edit_distance, is_identifier};
use crate::syntax::markup::parse_name;
use crate::syntax::text::Span;

use super::cst::{BodyLine, Directive, File, GroupDecl, Item, NodeBlock, NodeDecl, Relation, Word};
use super::vocab::{ARROW_TOKENS, NodeKind};

pub fn parse(src: &str) -> (File, Vec<Diagnostic>) {
    let mut p = Parser { src, lines: lines::split(src), next: 0, diagnostics: Vec::new() };
    let items = p.items(None);
    (File { items }, p.diagnostics)
}

struct Parser<'a> {
    src: &'a str,
    lines: Vec<SourceLine<'a>>,
    next: usize,
    diagnostics: Vec<Diagnostic>,
}

/// How a line that opens a block ends.
#[derive(Clone, Copy)]
enum Opener {
    None,
    /// `{`, with its span.
    Open(Span),
    /// `{}` on the same line.
    Empty(Span),
}

impl<'a> Parser<'a> {
    fn take_line(&mut self) -> Option<SourceLine<'a>> {
        let line = self.lines.get(self.next).copied();
        self.next += 1;
        line
    }

    fn word(&self, span: Span) -> Word {
        Word { text: span.text(self.src).to_string(), span }
    }

    /// Items up to the `}` that closes `open`, or to the end of the file at the top level.
    /// Returns the closing brace's span.
    fn items_until_close(&mut self, open: Span) -> (Vec<Item>, Option<Span>) {
        let mut items = Vec::new();
        while let Some(line) = self.take_line() {
            if line.code == "}" {
                return (items, Some(line.code_span));
            }
            items.push(self.item(line));
        }
        self.diagnostics.push(Diagnostic::error(open, "unclosed-block", "This `{` is never closed."));
        (items, None)
    }

    fn items(&mut self, _top: Option<()>) -> Vec<Item> {
        let mut items = Vec::new();
        while let Some(line) = self.take_line() {
            if line.code == "}" {
                self.diagnostics.push(Diagnostic::error(line.code_span, "unexpected-brace", "This `}` has no matching `{`."));
                items.push(Item::Error(line.span));
                continue;
            }
            items.push(self.item(line));
        }
        items
    }

    fn item(&mut self, line: SourceLine<'a>) -> Item {
        if line.is_blank() {
            return Item::Blank(line.span);
        }
        if line.is_comment_only() {
            return Item::Comment(line.span);
        }
        if line.code == "classDiagram" {
            return Item::Header(line.span);
        }
        if line.code.starts_with('@') {
            return match self.directive(line) {
                Some(d) => Item::Directive(d),
                None => Item::Error(line.span),
            };
        }
        let (code, opener) = split_opener(line);
        let toks = lines::tokens(code, line.code_span.start);
        if toks.first().is_some_and(|t| t.text == "group") {
            return self.group(line, &toks, opener);
        }
        if let Some(node) = self.node(line, &toks, opener) {
            return Item::Node(node);
        }
        if let (Opener::None, Some(rel)) = (opener, self.relation(line)) {
            return Item::Relation(rel);
        }
        self.diagnostics.push(statement_error(line, &toks));
        Item::Error(line.span)
    }

    fn directive(&mut self, line: SourceLine<'a>) -> Option<Directive> {
        let body = &line.code[1..];
        let name_len = body.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(body.len());
        let after = body[name_len..].trim_start();
        let Some(value) = after.strip_prefix(':').filter(|_| name_len > 0) else {
            self.diagnostics.push(Diagnostic::error(
                line.code_span,
                "invalid-directive",
                "A directive looks like `@name: value`, for example `@pos: (10, 20)`.",
            ));
            return None;
        };
        let start = line.code_span.start;
        let value_trimmed = value.trim();
        let value_start = line.code_span.end - value.trim_start().len();
        Some(Directive {
            line: line.span,
            indent: line.indent.to_string(),
            name: self.word(Span::new(start + 1, start + 1 + name_len)),
            value: self.word(Span::new(value_start, value_start + value_trimmed.len())),
        })
    }

    fn group(&mut self, line: SourceLine<'a>, toks: &[Token], opener: Opener) -> Item {
        let name = match toks {
            [_] => None,
            [_, name] if is_identifier(name.text) => Some(self.word(name.span)),
            _ => {
                let span = toks.get(1).map_or(line.code_span, |t| t.span);
                self.diagnostics.push(Diagnostic::error(span, "invalid-group", "A group looks like `group Name {` or `group {`."));
                return Item::Error(line.span);
            }
        };
        let (open, close, items) = match opener {
            Opener::Open(open) => {
                let (items, close) = self.items_until_close(open);
                (open, close, items)
            }
            Opener::Empty(braces) => (Span::new(braces.start, braces.start + 1), Some(Span::new(braces.end - 1, braces.end)), Vec::new()),
            Opener::None => {
                self.diagnostics.push(Diagnostic::error(
                    line.code_span,
                    "group-without-block",
                    "A group needs a body: add `{` at the end of the line.",
                ));
                return Item::Error(line.span);
            }
        };
        Item::Group(GroupDecl { line: line.span, indent: line.indent.to_string(), name, open, close, items })
    }

    /// `modifier* kind Name "label"? {?`. Returns `None` when the line is not a declaration.
    fn node(&mut self, line: SourceLine<'a>, toks: &[Token], opener: Opener) -> Option<NodeDecl> {
        let k = toks.iter().position(|t| NodeKind::from_keyword(t.text).is_some())?;
        if !toks[..k].iter().all(|t| is_identifier(t.text)) {
            return None;
        }
        let kind_tok = toks[k];
        let name_tok = toks.get(k + 1)?;
        let (id, markup) = parse_name(name_tok.text).filter(|(id, _)| is_identifier(id))?;
        let id_start = name_tok.span.start + markup.open.len();

        let mut rest = &toks[k + 2..];
        let label = match rest.first() {
            Some(t) if t.text.len() >= 2 && t.text.starts_with('"') && t.text.ends_with('"') => {
                rest = &rest[1..];
                Some(self.word(Span::new(t.span.start + 1, t.span.end - 1)))
            }
            _ => None,
        };
        if let Some(extra) = rest.first() {
            self.diagnostics.push(Diagnostic::error(
                Span::new(extra.span.start, rest.last().unwrap().span.end),
                "unexpected-text",
                "Unexpected text after the declaration. A label goes in quotes, and a body starts with `{`.",
            ));
        }

        let block = match opener {
            Opener::None => None,
            Opener::Empty(braces) => Some(NodeBlock {
                open: Span::new(braces.start, braces.start + 1),
                close: Some(Span::new(braces.end - 1, braces.end)),
                lines: Vec::new(),
            }),
            Opener::Open(open) => Some(self.node_block(open)),
        };
        Some(NodeDecl {
            line: line.span,
            code_end: line.code_span.end,
            indent: line.indent.to_string(),
            modifiers: toks[..k].iter().map(|t| self.word(t.span)).collect(),
            kind: NodeKind::from_keyword(kind_tok.text)?,
            kind_word: self.word(kind_tok.span),
            name: self.word(name_tok.span),
            id: Word { text: id.clone(), span: Span::new(id_start, id_start + id.len()) },
            label,
            block,
        })
    }

    fn node_block(&mut self, open: Span) -> NodeBlock {
        let mut lines = Vec::new();
        while let Some(line) = self.take_line() {
            let body_line = if line.is_blank() {
                BodyLine::Blank(line.span)
            } else if line.is_comment_only() {
                BodyLine::Comment(line.span)
            } else if line.code == "}" {
                return NodeBlock { open, close: Some(line.code_span), lines };
            } else if line.code.starts_with('@') {
                match self.directive(line) {
                    Some(d) => BodyLine::Directive(d),
                    None => BodyLine::Error(line.span),
                }
            } else {
                BodyLine::Member(self.word(line.code_span))
            };
            lines.push(body_line);
        }
        self.diagnostics.push(Diagnostic::error(open, "unclosed-block", "This `{` is never closed."));
        NodeBlock { open, close: None, lines }
    }

    /// `From <arrow> To (: label)?`, with or without spaces around the arrow.
    fn relation(&self, line: SourceLine<'a>) -> Option<Relation> {
        let code = line.code;
        let base = line.code_span.start;
        let (head, label) = match code.find(':') {
            Some(c) => (&code[..c], Some(c)),
            None => (code, None),
        };
        for (i, _) in head.char_indices() {
            for (token, arrow) in ARROW_TOKENS.iter() {
                if !head[i..].starts_with(token) {
                    continue;
                }
                let left = head[..i].trim_end();
                let right_raw = &head[i + token.len()..];
                let right = right_raw.trim();
                if !is_identifier(left) || !is_identifier(right) {
                    continue;
                }
                let right_start = base + i + token.len() + (right_raw.len() - right_raw.trim_start().len());
                let label = label.and_then(|c| {
                    let raw = &code[c + 1..];
                    let text = raw.trim();
                    let start = base + c + 1 + (raw.len() - raw.trim_start().len());
                    (!text.is_empty()).then(|| self.word(Span::new(start, start + text.len())))
                });
                return Some(Relation {
                    line: line.span,
                    from: self.word(Span::new(base, base + left.len())),
                    arrow: *arrow,
                    arrow_span: Span::new(base + i, base + i + token.len()),
                    to: self.word(Span::new(right_start, right_start + right.len())),
                    label,
                });
            }
        }
        None
    }
}

/// Splits a trailing `{` or `{}` off a line's code.
fn split_opener(line: SourceLine<'_>) -> (&str, Opener) {
    let code = line.code;
    let end = line.code_span.end;
    if let Some(rest) = code.strip_suffix("{}") {
        return (rest.trim_end(), Opener::Empty(Span::new(end - 2, end)));
    }
    if let Some(rest) = code.strip_suffix('{') {
        return (rest.trim_end(), Opener::Open(Span::new(end - 1, end)));
    }
    (code, Opener::None)
}

/// The keyword a misspelt first word most likely meant.
pub fn suggest_keyword(word: &str) -> Option<&'static str> {
    let keywords = NodeKind::ALL.iter().map(|k| k.keyword()).chain(["group"]);
    let close = keywords.map(|k| (edit_distance(word, k), k)).filter(|(d, _)| *d <= 2).min();
    close.filter(|_| word.len() >= 3).map(|(_, k)| k)
}

/// The most helpful message for a line that is neither a declaration nor a relation.
fn statement_error(line: SourceLine<'_>, toks: &[Token]) -> Diagnostic {
    if let Some((first, keyword)) = toks.first().and_then(|t| Some((t, suggest_keyword(t.text)?))) {
        return Diagnostic::error(first.span, "unknown-keyword", format!("Unknown keyword `{}`. Did you mean `{keyword}`?", first.text));
    }
    if line.code.contains(['-', '.', '<', '>', '|', '*']) {
        return Diagnostic::error(
            line.code_span,
            "invalid-relation",
            "This is not a valid relation. Write it like `A --> B`; hover an arrow to see what it means.",
        );
    }
    Diagnostic::error(line.code_span, "invalid-statement", "Expected a declaration such as `class A`, or a relation such as `A --> B`.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_ok(src: &str) -> File {
        let (file, diags) = parse(src);
        assert_eq!(diags, vec![], "unexpected diagnostics");
        file
    }

    #[test]
    fn declarations_keep_their_parts() {
        let src = "abstract class *Shape* \"The shape\" {\n    + area(): number\n    @pos: (10, -20)\n}\n";
        let file = parse_ok(src);
        let Item::Node(n) = &file.items[0] else { panic!("not a node: {:?}", file.items[0]) };
        assert_eq!(n.kind, NodeKind::Class);
        assert_eq!(n.modifiers[0].text, "abstract");
        assert_eq!(n.id.text, "Shape");
        assert_eq!(n.id.span.text(src), "Shape");
        assert_eq!(n.label.as_ref().unwrap().text, "The shape");
        let block = n.block.as_ref().unwrap();
        assert_eq!(block.close.unwrap().text(src), "}");
        let pos = block.directives().next().unwrap();
        assert_eq!((pos.name.text.as_str(), pos.value.text.as_str()), ("pos", "(10, -20)"));
        assert_eq!(pos.value.span.text(src), "(10, -20)");
    }

    #[test]
    fn relations_parse_with_and_without_spaces() {
        let file = parse_ok("A-->B\nA <|-- B : is a\nA o-- B\nBo-->C\n");
        let rels: Vec<(String, &str, String, Option<String>)> = file
            .items
            .iter()
            .map(|i| match i {
                Item::Relation(r) => (r.from.text.clone(), r.arrow.token(), r.to.text.clone(), r.label.as_ref().map(|l| l.text.clone())),
                other => panic!("not a relation: {other:?}"),
            })
            .collect();
        assert_eq!(
            rels,
            [
                ("A".into(), "-->", "B".into(), None),
                ("A".into(), "<|--", "B".into(), Some("is a".into())),
                ("A".into(), "o--", "B".into(), None),
                ("Bo".into(), "-->", "C".into(), None),
            ]
        );
    }

    #[test]
    fn a_bad_line_does_not_hide_the_rest() {
        let (file, diags) = parse("class A\nclas B\nclass C\nA --> C\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "unknown-keyword");
        assert!(diags[0].message.contains("`class`"));
        let nodes: Vec<&str> = file.nodes().iter().map(|n| n.id.text.as_str()).collect();
        assert_eq!(nodes, ["A", "C"]);
        assert!(matches!(file.items[3], Item::Relation(_)));
    }

    #[test]
    fn an_unclosed_block_is_reported_at_its_brace() {
        let src = "class A {\n    + field: string\nclass B\n";
        let (_, diags) = parse(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "unclosed-block");
        assert_eq!(diags[0].span.text(src), "{");
    }

    #[test]
    fn comments_and_blank_lines_stay_in_the_tree() {
        let src = "%% top\n\nclass B   %% trailing\ngroup G {\n    %% inside\n    class C\n}\n";
        let file = parse_ok(src);
        assert!(matches!(file.items[0], Item::Comment(_)));
        assert!(matches!(file.items[1], Item::Blank(_)));
        let Item::Node(b) = &file.items[2] else { panic!() };
        assert_eq!(&src[b.line.start..b.code_end], "class B");
        let Item::Group(g) = &file.items[3] else { panic!() };
        assert!(matches!(g.items[0], Item::Comment(_)));
        assert_eq!(g.name.as_ref().unwrap().text, "G");
    }

    #[test]
    fn groups_nest_and_may_be_anonymous() {
        let file = parse_ok("group {\n    group Inner {\n        class X\n    }\n}\n");
        let groups = file.groups();
        assert_eq!(groups.len(), 2);
        assert!(groups[0].name.is_none());
        assert_eq!(groups[1].name.as_ref().unwrap().text, "Inner");
    }

    #[test]
    fn stray_closing_braces_are_errors() {
        let (_, diags) = parse("class A\n}\n");
        assert_eq!(diags[0].code, "unexpected-brace");
    }
}
