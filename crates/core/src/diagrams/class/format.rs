//! The formatter. It prints the syntax tree back as text with one canonical layout, and it
//! never changes what a comment says or where it is. Lines that did not parse are copied
//! as they are, and so is a declaration with text the parser would otherwise drop.

use crate::syntax::lines::{self, SourceLine};
use crate::syntax::text::LineIndex;

use super::cst::{BodyLine, Directive, GroupDecl, Item, NodeBlock, NodeDecl, Relation};
use super::parse::parse;

const INDENT: &str = "    ";

/// The source in canonical form.
pub fn format_text(src: &str) -> String {
    let (file, _) = parse(src);
    let mut f = Formatter { src, lines: lines::split(src), out: Output::default() };
    f.items(&file.items, 0);
    f.out.finish()
}

/// The first line (0-based) of the innermost block that the `}` on `line` closes, if any.
pub fn block_start_line(src: &str, line: usize) -> Option<usize> {
    fn walk(items: &[Item], line: usize, line_of: &dyn Fn(usize) -> usize) -> Option<usize> {
        items.iter().find_map(|item| match item {
            Item::Node(NodeDecl { line: decl, block: Some(NodeBlock { close: Some(c), .. }), .. }) if line_of(c.start) == line => {
                Some(line_of(decl.start))
            }
            Item::Group(g) => match g.close {
                Some(c) if line_of(c.start) == line => Some(line_of(g.line.start)),
                _ => walk(&g.items, line, line_of),
            },
            _ => None,
        })
    }
    let (file, _) = parse(src);
    let index = LineIndex::new(src);
    walk(&file.items, line, &|offset| index.position(offset).line as usize)
}

/// Output lines, with blank lines held back until a line follows them.
#[derive(Default)]
struct Output {
    lines: Vec<String>,
    pending_blank: bool,
    after_open: bool,
}

impl Output {
    fn push(&mut self, text: String) {
        if self.pending_blank {
            self.lines.push(String::new());
        }
        self.pending_blank = false;
        self.after_open = false;
        self.lines.push(text);
    }

    fn open(&mut self, text: String) {
        self.push(text);
        self.after_open = true;
    }

    fn close(&mut self, text: String) {
        self.pending_blank = false;
        self.push(text);
        self.pending_blank = true;
    }

    /// Blank lines collapse to one, and never come first or right after `{`.
    fn blank(&mut self) {
        self.pending_blank = !self.lines.is_empty() && !self.after_open;
    }

    fn finish(self) -> String {
        self.lines.iter().map(|l| format!("{l}\n")).collect()
    }
}

struct Formatter<'a> {
    src: &'a str,
    lines: Vec<SourceLine<'a>>,
    out: Output,
}

fn indent(depth: usize) -> String {
    INDENT.repeat(depth)
}

/// Whether a block opens and closes on the same line, as in `class A {}`.
fn is_inline(open: crate::syntax::text::Span, close: Option<crate::syntax::text::Span>) -> bool {
    close.is_some_and(|c| c.start == open.end)
}

impl<'a> Formatter<'a> {
    /// A closed block with nothing but blank lines inside and no comment on its `}` line. It
    /// prints on one line, or for a node not at all, without losing anything.
    fn is_empty_block(&self, close: Option<crate::syntax::text::Span>, blank_only: bool) -> bool {
        close.is_some_and(|c| blank_only && self.line_at(c.start).comment.is_none())
    }
}

impl<'a> Formatter<'a> {
    fn line_at(&self, offset: usize) -> SourceLine<'a> {
        self.lines[self.lines.partition_point(|l| l.span.start <= offset) - 1]
    }

    /// ` %% text` for the comment on the line holding `offset`, or nothing.
    fn trailing(&self, offset: usize) -> String {
        self.line_at(offset).comment.map(|c| format!(" {}", c.text(self.src).trim_end())).unwrap_or_default()
    }

    fn items(&mut self, items: &[Item], depth: usize) {
        for item in items {
            match item {
                Item::Blank(_) => self.out.blank(),
                Item::Comment(span) => self.comment_line(span.start, depth),
                Item::Header(span) => {
                    let text = format!("{}classDiagram{}", indent(depth), self.trailing(span.start));
                    self.out.push(text);
                }
                Item::Error(span) => self.out.push(span.text(self.src).to_string()),
                Item::Directive(d) => self.directive(d, depth),
                Item::Relation(r) => self.relation(r, depth),
                Item::Node(n) => self.node(n, depth),
                Item::Group(g) => self.group(g, depth),
            }
        }
    }

    fn comment_line(&mut self, offset: usize, depth: usize) {
        let comment = self.line_at(offset).comment.expect("a comment line has a comment");
        self.out.push(format!("{}{}", indent(depth), comment.text(self.src).trim_end()));
    }

    fn directive(&mut self, d: &Directive, depth: usize) {
        let value = if d.name.text == "pos" { spaced_pair(&d.value.text) } else { d.value.text.clone() };
        let text = format!("{}@{}: {}{}", indent(depth), d.name.text, value, self.trailing(d.line.start));
        self.out.push(text);
    }

    fn relation(&mut self, r: &Relation, depth: usize) {
        let label = r.label.as_ref().map(|l| format!(" : {}", l.text)).unwrap_or_default();
        let text = format!("{}{} {} {}{}{}", indent(depth), r.from.text, r.arrow.token(), r.to.text, label, self.trailing(r.line.start));
        self.out.push(text);
    }

    fn node(&mut self, n: &NodeDecl, depth: usize) {
        let mut words: Vec<String> = n.modifiers.iter().map(|m| m.text.clone()).collect();
        words.push(n.kind_word.text.clone());
        words.push(n.name.text.clone());
        words.extend(n.label.as_ref().map(|l| format!("\"{}\"", l.text)));
        let head = words.join(" ");

        // A declaration with text the tree does not hold, such as a stray word, is kept as written.
        let head_end = n.block.as_ref().map_or(n.code_end, |b| b.open.start);
        let head_start = n.line.start + n.indent.len();
        let written: Vec<&str> = lines::tokens(&self.src[head_start..head_end], 0).iter().map(|t| t.text).collect();
        // An empty block says nothing, so `class A {}` prints as `class A`.
        let block = n.block.as_ref().filter(|b| !self.is_empty_block(b.close, b.lines.iter().all(|l| matches!(l, BodyLine::Blank(_)))));
        let inline = block.is_some_and(|b| is_inline(b.open, b.close));
        let text = if written.join(" ") == head {
            let opener = match block {
                None => "",
                Some(_) if inline => " {}",
                Some(_) => " {",
            };
            format!("{}{head}{opener}{}", indent(depth), self.trailing(n.line.start))
        } else {
            n.line.text(self.src).to_string()
        };
        match block {
            Some(b) if !inline => {
                self.out.open(text);
                self.body(b, depth + 1);
                self.closer(b.close.map(|c| c.start), depth);
            }
            _ => self.out.push(text),
        }
    }

    fn body(&mut self, block: &NodeBlock, depth: usize) {
        for line in &block.lines {
            match line {
                BodyLine::Blank(_) => self.out.blank(),
                BodyLine::Comment(span) => self.comment_line(span.start, depth),
                BodyLine::Error(span) => self.out.push(span.text(self.src).to_string()),
                BodyLine::Directive(d) => self.directive(d, depth),
                BodyLine::Member(word) => {
                    let line = self.line_at(word.span.start);
                    self.out.push(format!("{}{}", indent(depth), line.span.text(self.src).trim()));
                }
            }
        }
    }

    fn group(&mut self, g: &GroupDecl, depth: usize) {
        let name = g.name.as_ref().map(|n| format!(" {}", n.text)).unwrap_or_default();
        // A group needs a body, so an empty one prints as `group G {}`.
        let inline = is_inline(g.open, g.close) || self.is_empty_block(g.close, g.items.iter().all(|i| matches!(i, Item::Blank(_))));
        let text = format!("{}group{name} {}{}", indent(depth), if inline { "{}" } else { "{" }, self.trailing(g.line.start));
        if inline {
            return self.out.push(text);
        }
        self.out.open(text);
        self.items(&g.items, depth + 1);
        self.closer(g.close.map(|c| c.start), depth);
    }

    /// The `}` line of a block. A block that is never closed has none.
    fn closer(&mut self, close: Option<usize>, depth: usize) {
        if let Some(at) = close {
            self.out.close(format!("{}}}{}", indent(depth), self.trailing(at)));
        }
    }
}

/// `(1,2)` as `(1, 2)`. Anything else is returned as written.
fn spaced_pair(value: &str) -> String {
    let pair = value.strip_prefix('(').and_then(|v| v.strip_suffix(')')).and_then(|v| v.split_once(','));
    match pair {
        Some((x, y)) if !x.contains(',') && !y.contains(',') && !x.trim().is_empty() && !y.trim().is_empty() => {
            format!("({}, {})", x.trim(), y.trim())
        }
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt(src: &str) -> String {
        format_text(src)
    }

    #[test]
    fn declarations_and_blocks_get_canonical_spacing_and_indent() {
        let src = "abstract   class Shape  \"Label\"{\n  + area(): number   \n@pos:(1,2)\n    @width:  90\n  }\n";
        assert_eq!(fmt(src), "abstract class Shape \"Label\" {\n    + area(): number\n    @pos: (1, 2)\n    @width: 90\n}\n");
    }

    #[test]
    fn relations_have_one_space_around_the_arrow_and_before_a_label() {
        assert_eq!(fmt("A-->B\nA  <|--  B:is a\n"), "A --> B\nA <|-- B : is a\n");
    }

    #[test]
    fn groups_indent_their_items_and_comments() {
        let src = "group G {\n%% inside\nclass C\n group {\nclass D\n}\n}\n";
        assert_eq!(fmt(src), "group G {\n    %% inside\n    class C\n    group {\n        class D\n    }\n}\n");
    }

    #[test]
    fn trailing_comments_are_kept_after_one_space() {
        assert_eq!(
            fmt("class A     %% note  \nA --> B%%x\nclass C {   %% open\n}   %% done\n"),
            "class A %% note\nA --> B %%x\nclass C { %% open\n} %% done\n"
        );
    }

    #[test]
    fn blank_lines_collapse_and_hug_no_brace() {
        let src = "\n\nclass A {\n\n    + x\n\n\n    + y\n\n}\n\n\n\nclass B\n\n\n";
        assert_eq!(fmt(src), "class A {\n    + x\n\n    + y\n}\n\nclass B\n");
    }

    #[test]
    fn empty_blocks_collapse() {
        assert_eq!(fmt("class A{}\ngroup   G{}\n"), "class A\ngroup G {}\n");
        assert_eq!(fmt("class A {   %% note\n\n}\ngroup G {\n\n}\n"), "class A %% note\ngroup G {}\n");
    }

    #[test]
    fn a_comment_keeps_its_block() {
        let src = "class A {\n    %% inside\n}\n\nclass B {\n} %% after\n";
        assert_eq!(fmt(src), src);
    }

    #[test]
    fn closed_blocks_are_followed_by_a_blank_line_except_before_another_brace_or_eof() {
        assert_eq!(fmt("class A {\n    + x\n}\nclass B\n"), "class A {\n    + x\n}\n\nclass B\n");
        assert_eq!(
            fmt("group G {\n    class A {\n        + x\n    }\n    class B {\n        + y\n    }\n}\n"),
            "group G {\n    class A {\n        + x\n    }\n\n    class B {\n        + y\n    }\n}\n"
        );
    }

    #[test]
    fn lines_that_do_not_parse_are_left_alone() {
        let src = "clas  B  \nclass A {\n      @pos 1  \n}\n\n    A -- >  B\nclass C extra\n";
        assert_eq!(fmt(src), src);
    }

    #[test]
    fn an_unclosed_block_stays_unclosed() {
        assert_eq!(fmt("class A {\n+ x\n"), "class A {\n    + x\n");
    }

    #[test]
    fn formatting_twice_changes_nothing() {
        let once = fmt("class A{\n @pos:(3 ,4)\n+ x\n}\nA-->B : l   %% c\n");
        assert_eq!(fmt(&once), once);
    }

    #[test]
    fn finds_the_block_a_brace_closes() {
        let src = "group G {\n    class A {\n        + x\n    }\n}\n";
        assert_eq!(block_start_line(src, 3), Some(1));
        assert_eq!(block_start_line(src, 4), Some(0));
        assert_eq!(block_start_line(src, 2), None);
    }
}
