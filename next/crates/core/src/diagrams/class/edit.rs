//! Source edits for canvas actions. Each edit touches only the lines it must, so comments,
//! blank lines and formatting everywhere else stay as written.

use crate::syntax::text::Span;

use super::cst::{BodyLine, Directive, File, GroupDecl, Item, NodeDecl};

const INDENT: &str = "    ";

/// A byte-range replacement. The caller turns these into editor positions.
pub type ByteEdit = (Span, String);

/// Sets an item's `@pos`, and for nodes optionally `@width` and `@height`. Existing directives
/// are rewritten in place. Missing ones are added to the block, which is created if needed.
/// Returns `None` when no declaration has this key.
pub fn set_rect(src: &str, file: &File, key: &str, x: f64, y: f64, w: Option<f64>, h: Option<f64>) -> Option<Vec<ByteEdit>> {
    let mut values = vec![("pos", format!("({}, {})", whole(x), whole(y)))];
    values.extend(w.map(|w| ("width", whole(w).to_string())));
    values.extend(h.map(|h| ("height", whole(h).to_string())));

    if let Some(node) = file.nodes().into_iter().find(|n| n.id.text == key) {
        return Some(set_on_node(src, node, &values));
    }
    let group = find_group(file, key)?;
    let existing: Vec<&Directive> = group.directives().collect();
    let first = group.items.iter().find_map(content_start);
    let indent = first.map_or_else(|| format!("{}{INDENT}", group.indent), |at| indent_at(src, at));
    Some(set_in_block(&existing, group.line.end, &indent, &values[..1]))
}

/// Positions and sizes are written as whole pixels.
fn whole(v: f64) -> i64 {
    v.round() as i64
}

/// A group by its scene key: its name, or `group#<n>` for the n-th anonymous group.
fn find_group<'a>(file: &'a File, key: &str) -> Option<&'a GroupDecl> {
    let groups = file.groups();
    if let Some(n) = key.strip_prefix("group#").and_then(|n| n.parse::<usize>().ok()) {
        return groups.into_iter().filter(|g| g.name.is_none()).nth(n.checked_sub(1)?);
    }
    groups.into_iter().find(|g| g.name.as_ref().is_some_and(|name| name.text == key))
}

fn set_on_node(src: &str, node: &NodeDecl, values: &[(&str, String)]) -> Vec<ByteEdit> {
    let Some(block) = &node.block else {
        // `class B   %% note` becomes `class B {   %% note` plus the new lines.
        let inner = format!("{}{INDENT}", node.indent);
        let lines: String = values.iter().map(|(name, value)| format!("\n{inner}@{name}: {value}")).collect();
        let tail = format!("{lines}\n{}}}", node.indent);
        if node.code_end == node.line.end {
            return vec![(Span::empty(node.line.end), format!(" {{{tail}"))];
        }
        return vec![(Span::empty(node.code_end), " {".into()), (Span::empty(node.line.end), tail)];
    };
    let existing: Vec<&Directive> = block.directives().collect();
    let first = block.lines.iter().find_map(|l| match l {
        BodyLine::Directive(d) => Some(d.line.start + d.indent.len()),
        BodyLine::Member(m) => Some(m.span.start),
        _ => None,
    });
    let indent = first.map_or_else(|| format!("{}{INDENT}", node.indent), |at| indent_at(src, at));
    set_in_block(&existing, node.line.end, &indent, values)
}

/// Rewrites existing directives and inserts the rest after the last directive, or after the
/// opening line when there is none.
fn set_in_block(existing: &[&Directive], open_line_end: usize, indent: &str, values: &[(&str, String)]) -> Vec<ByteEdit> {
    let mut edits = Vec::new();
    let mut inserted = String::new();
    for (name, value) in values {
        match existing.iter().find(|d| d.name.text == *name) {
            Some(d) => edits.push((d.value.span, value.clone())),
            None => inserted.push_str(&format!("\n{indent}@{name}: {value}")),
        }
    }
    if !inserted.is_empty() {
        let at = existing.last().map_or(open_line_end, |d| d.line.end);
        edits.push((Span::empty(at), inserted));
    }
    edits.sort_by_key(|(span, _)| span.start);
    edits
}

/// Where the code of a group item starts, for copying its indentation.
fn content_start(item: &Item) -> Option<usize> {
    match item {
        Item::Node(n) => Some(n.line.start + n.indent.len()),
        Item::Group(g) => Some(g.line.start + g.indent.len()),
        Item::Directive(d) => Some(d.line.start + d.indent.len()),
        Item::Relation(r) => Some(r.from.span.start),
        _ => None,
    }
}

/// The whitespace between the start of the line holding `offset` and `offset`.
fn indent_at(src: &str, offset: usize) -> String {
    let line_start = src[..offset].rfind('\n').map_or(0, |i| i + 1);
    src[line_start..offset].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagrams::class::parse::parse;

    fn apply(src: &str, edits: &[ByteEdit]) -> String {
        let mut out = src.to_string();
        for (span, text) in edits.iter().rev() {
            out.replace_range(span.start..span.end, text);
        }
        out
    }

    fn set(src: &str, key: &str, x: f64, y: f64, w: Option<f64>, h: Option<f64>) -> String {
        let (file, _) = parse(src);
        apply(src, &set_rect(src, &file, key, x, y, w, h).expect("key exists"))
    }

    #[test]
    fn adds_a_block_and_keeps_the_trailing_comment() {
        let src = "class A\nclass B   %% trailing comment\nA-->B : uses   %% after\n";
        assert_eq!(
            set(src, "B", 300.0, 40.0, None, None),
            "class A\nclass B {   %% trailing comment\n    @pos: (300, 40)\n}\nA-->B : uses   %% after\n"
        );
    }

    #[test]
    fn rewrites_only_the_value_of_an_existing_pos() {
        let src = "class A {\n  %% keep me\n  @pos: (1, 2)   %% and me\n\n  + field: string\n}\n";
        assert_eq!(set(src, "A", -5.4, 7.6, None, None), "class A {\n  %% keep me\n  @pos: (-5, 8)   %% and me\n\n  + field: string\n}\n");
    }

    #[test]
    fn inserts_missing_directives_with_the_block_indentation() {
        let src = "group G {\n\tclass A {\n\t\t+ x: int\n\t}\n}\n";
        assert_eq!(
            set(src, "A", 10.0, 20.0, Some(150.0), Some(60.0)),
            "group G {\n\tclass A {\n\t\t@pos: (10, 20)\n\t\t@width: 150\n\t\t@height: 60\n\t\t+ x: int\n\t}\n}\n"
        );
    }

    #[test]
    fn moves_named_and_anonymous_groups() {
        let src = "group {\n    class A\n}\ngroup Fixed {\n    @pos: (600, 40)\n    class B\n}\n";
        assert_eq!(set(src, "group#1", 5.0, 6.0, None, None), "group {\n    @pos: (5, 6)\n    class A\n}\ngroup Fixed {\n    @pos: (600, 40)\n    class B\n}\n");
        assert!(set(src, "Fixed", 900.0, 500.0, None, None).contains("@pos: (900, 500)"));
    }

    #[test]
    fn unknown_keys_are_not_edited() {
        let (file, _) = parse("class A\n");
        assert_eq!(set_rect("class A\n", &file, "Nope", 0.0, 0.0, None, None), None);
    }
}
