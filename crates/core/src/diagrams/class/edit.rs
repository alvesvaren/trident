//! Source edits for canvas actions. Each edit touches only the lines it must, so comments,
//! blank lines and formatting everywhere else stay as written.

use crate::geometry::Size;
use crate::syntax::text::Span;

use super::cst::{BodyLine, Directive, File, GroupDecl, Item, NodeBlock, NodeDecl};

const INDENT: &str = "    ";

/// A byte-range replacement. The caller turns these into editor positions.
pub type ByteEdit = (Span, String);

enum PropChange {
    Set(String),
    Remove,
}

/// Target position and optional size for [`set_rect`]. When `natural` is given, a dimension
/// matching the node's auto-generated size is omitted (or removed if previously set).
pub struct RectEdit {
    pub x: f64,
    pub y: f64,
    pub w: Option<f64>,
    pub h: Option<f64>,
    pub natural: Option<Size>,
}

/// Sets an item's `@pos`, and for nodes optionally `@width` and `@height`. Existing directives
/// are rewritten in place, and missing ones are added to the block (which is created if needed).
/// Returns `None` when no declaration has this key.
pub fn set_rect(src: &str, file: &File, key: &str, rect: RectEdit) -> Option<Vec<ByteEdit>> {
    let mut changes = vec![("pos", PropChange::Set(format!("({}, {})", whole(rect.x), whole(rect.y))))];
    if let Some(w) = rect.w {
        changes.push(("width", size_change(w, rect.natural.map(|s| s.w))));
    }
    if let Some(h) = rect.h {
        changes.push(("height", size_change(h, rect.natural.map(|s| s.h))));
    }

    if let Some(node) = file.nodes().into_iter().find(|n| n.id.text == key) {
        return Some(set_on_node(src, node, &changes));
    }
    let group = find_group(file, key)?;
    let existing: Vec<&Directive> = group.directives().collect();
    let first = group.items.iter().find_map(content_start);
    let indent = first.map_or_else(|| format!("{}{INDENT}", group.indent), |at| indent_at(src, at));
    Some(set_in_block(src, &existing, group.line.end, &indent, &changes[..1]))
}

fn size_change(value: f64, natural: Option<f64>) -> PropChange {
    let rounded = whole(value);
    if natural.is_some_and(|n| rounded == whole(n)) { PropChange::Remove } else { PropChange::Set(rounded.to_string()) }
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

fn set_on_node(src: &str, node: &NodeDecl, changes: &[(&str, PropChange)]) -> Vec<ByteEdit> {
    let Some(block) = &node.block else {
        // `class B   %% note` becomes `class B {   %% note` plus the new lines.
        let inner = format!("{}{INDENT}", node.indent);
        let lines: String = changes
            .iter()
            .filter_map(|(name, change)| match change {
                PropChange::Set(value) => Some(format!("\n{inner}@{name}: {value}")),
                PropChange::Remove => None,
            })
            .collect();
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
    set_in_block(src, &existing, node.line.end, &indent, changes)
}

/// Rewrites or removes existing directives, and inserts missing ones after the last kept
/// directive (or after the opening line when none remain).
fn set_in_block(src: &str, existing: &[&Directive], open_line_end: usize, indent: &str, changes: &[(&str, PropChange)]) -> Vec<ByteEdit> {
    let mut edits = Vec::new();
    let mut inserted = String::new();
    let mut removed: Vec<Span> = Vec::new();
    for (name, change) in changes {
        let found = existing.iter().find(|d| d.name.text == *name);
        match (found, change) {
            (Some(d), PropChange::Set(value)) => edits.push((d.value.span, value.clone())),
            (None, PropChange::Set(value)) => inserted.push_str(&format!("\n{indent}@{name}: {value}")),
            (Some(d), PropChange::Remove) => {
                edits.push((whole_line(src, d.line), String::new()));
                removed.push(d.line);
            }
            (None, PropChange::Remove) => {}
        }
    }
    if !inserted.is_empty() {
        let at = existing.iter().rev().find(|d| !removed.contains(&d.line)).map_or(open_line_end, |d| d.line.end);
        edits.push((Span::empty(at), inserted));
    }
    edits.sort_by_key(|(span, _)| span.start);
    edits
}

/// Removes the `@pos` of the node or group with this key. A node block left holding only blank
/// lines is removed too, so `class A {` `@pos: (1, 2)` `}` becomes `class A`. Returns `None`
/// when no declaration has this key.
pub fn unpin(src: &str, file: &File, key: &str) -> Option<Vec<ByteEdit>> {
    if let Some(node) = file.nodes().into_iter().find(|n| n.id.text == key) {
        return Some(unpin_node(src, node));
    }
    Some(unpin_lines(src, find_group(file, key)?.directives()))
}

/// [`unpin`] for every node and group. A file without `@pos` yields no edits.
pub fn unpin_all(src: &str, file: &File) -> Vec<ByteEdit> {
    let mut edits: Vec<ByteEdit> = file.nodes().into_iter().flat_map(|n| unpin_node(src, n)).collect();
    edits.extend(file.groups().into_iter().flat_map(|g| unpin_lines(src, g.directives())));
    edits.sort_by_key(|(span, _)| span.start);
    edits
}

fn unpin_node(src: &str, node: &NodeDecl) -> Vec<ByteEdit> {
    let Some(block) = &node.block else { return Vec::new() };
    let is_pos = |d: &&Directive| d.name.text == "pos";
    let has_pos = block.directives().any(|d| d.name.text == "pos");
    let only_blank = block.lines.iter().all(|l| match l {
        BodyLine::Blank(_) => true,
        BodyLine::Directive(d) => d.name.text == "pos",
        _ => false,
    });
    let Some(close) = block.close.filter(|_| has_pos && only_blank) else {
        return unpin_lines(src, block.directives().filter(is_pos));
    };
    // The block goes: ` {` on the declaration line, then every line up to the closing brace.
    let before_brace = src[..block.open.start].trim_end_matches([' ', '\t']).len();
    vec![(Span::new(before_brace, node.code_end), String::new()), (Span::new(node.line.end, line_end(src, close.end)), String::new())]
}

/// Removes the `@pos` lines among `directives`, each with its line break.
fn unpin_lines<'a>(src: &str, directives: impl Iterator<Item = &'a Directive>) -> Vec<ByteEdit> {
    directives.filter(|d| d.name.text == "pos").map(|d| (whole_line(src, d.line), String::new())).collect()
}

/// A line widened to include its line break. The last line of a file has none after it, so
/// the one before it is taken instead.
fn whole_line(src: &str, line: Span) -> Span {
    let rest = &src[line.end..];
    if let Some(brk) = ["\r\n", "\n"].into_iter().find(|b| rest.starts_with(b)) {
        return Span::new(line.start, line.end + brk.len());
    }
    let before = &src[..line.start];
    let brk = ["\r\n", "\n"].into_iter().find(|b| before.ends_with(b)).map_or(0, str::len);
    Span::new(line.start - brk, line.end)
}

/// The end of the line holding `offset`, before its line break.
fn line_end(src: &str, offset: usize) -> usize {
    let end = src[offset..].find('\n').map_or(src.len(), |i| offset + i);
    end - usize::from(src[..end].ends_with('\r'))
}

/// Declares `id` as `node Id` with a `@pos` block, after the last top-level declaration or at
/// the top of the file when there is none. A declared `id` is left alone.
pub fn declare(src: &str, file: &File, id: &str, x: f64, y: f64) -> Vec<ByteEdit> {
    if file.nodes().iter().any(|n| n.id.text == id) {
        return Vec::new();
    }
    let block = |indent: &str| format!("{indent}node {id} {{\n{indent}{INDENT}@pos: ({}, {})\n{indent}}}", whole(x), whole(y));
    let last = file.items.iter().rev().find_map(|item| match item {
        Item::Node(n) => Some((&n.indent, node_end(src, n))),
        Item::Group(g) => Some((&g.indent, group_end(src, g))),
        _ => None,
    });
    match last {
        Some((indent, end)) => vec![(Span::empty(end), format!("\n{}", block(indent)))],
        None => vec![(Span::empty(0), format!("{}\n", block("")))],
    }
}

fn node_end(src: &str, node: &NodeDecl) -> usize {
    match &node.block {
        Some(NodeBlock { close: Some(close), .. }) => line_end(src, close.end),
        Some(_) => src.len(),
        None => node.line.end,
    }
}

fn group_end(src: &str, group: &GroupDecl) -> usize {
    match group.close {
        Some(close) => line_end(src, close.end),
        None => src.len(),
    }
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
        apply(src, &set_rect(src, &file, key, RectEdit { x, y, w, h, natural: None }).expect("key exists"))
    }

    fn set_with_natural(src: &str, key: &str, x: f64, y: f64, w: Option<f64>, h: Option<f64>, natural: Size) -> String {
        let (file, _) = parse(src);
        apply(src, &set_rect(src, &file, key, RectEdit { x, y, w, h, natural: Some(natural) }).expect("key exists"))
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
        assert_eq!(
            set(src, "group#1", 5.0, 6.0, None, None),
            "group {\n    @pos: (5, 6)\n    class A\n}\ngroup Fixed {\n    @pos: (600, 40)\n    class B\n}\n"
        );
        assert!(set(src, "Fixed", 900.0, 500.0, None, None).contains("@pos: (900, 500)"));
    }

    #[test]
    fn unknown_keys_are_not_edited() {
        let (file, _) = parse("class A\n");
        assert_eq!(set_rect("class A\n", &file, "Nope", RectEdit { x: 0.0, y: 0.0, w: None, h: None, natural: None }), None);
    }

    #[test]
    fn dimensions_matching_natural_size_are_omitted_and_removed() {
        let natural = Size::new(120.0, 58.0);
        // Single-axis resize: only width changed, so height stays auto-generated.
        assert_eq!(
            set_with_natural("class A\n", "A", 10.0, 20.0, Some(200.0), Some(58.0), natural),
            "class A {\n    @pos: (10, 20)\n    @width: 200\n}\n"
        );
        // Resizing width back to natural removes the existing @width and keeps @height.
        let src = "class A {\n    @pos: (10, 20)\n    @width: 200\n    @height: 100\n}\n";
        assert_eq!(
            set_with_natural(src, "A", 10.0, 20.0, Some(120.0), Some(100.0), natural),
            "class A {\n    @pos: (10, 20)\n    @height: 100\n}\n"
        );
        // Removing the only existing directive while inserting @pos leaves no overlap.
        let src = "class A {\n    @width: 200\n}\n";
        assert_eq!(set_with_natural(src, "A", 10.0, 20.0, Some(120.0), Some(58.0), natural), "class A {\n    @pos: (10, 20)\n}\n");
        // Plain move (w/h None) preserves existing @width/@height.
        let src = "class A {\n    @width: 120\n}\n";
        assert_eq!(set_with_natural(src, "A", 10.0, 20.0, None, None, natural), "class A {\n    @width: 120\n    @pos: (10, 20)\n}\n");
    }

    fn unpinned(src: &str, key: &str) -> String {
        let (file, _) = parse(src);
        apply(src, &unpin(src, &file, key).expect("key exists"))
    }

    fn unpinned_all(src: &str) -> String {
        let (file, _) = parse(src);
        apply(src, &unpin_all(src, &file))
    }

    fn declared(src: &str, id: &str) -> String {
        let (file, _) = parse(src);
        apply(src, &declare(src, &file, id, 12.4, -3.6))
    }

    #[test]
    fn unpinning_the_only_directive_removes_the_block() {
        assert_eq!(unpinned("class A {\n    @pos: (1, 2)\n}\nclass B\n", "A"), "class A\nclass B\n");
        assert_eq!(unpinned("class A {\n\n    @pos: (1, 2)\n\n}\n", "A"), "class A\n");
    }

    #[test]
    fn unpinning_keeps_the_declaration_comment() {
        assert_eq!(unpinned("class A {   %% note\n    @pos: (1, 2)\n}\n", "A"), "class A   %% note\n");
    }

    #[test]
    fn unpinning_keeps_blocks_with_other_content() {
        assert_eq!(unpinned("class A {\n    @pos: (1, 2)\n    + x: int\n}\n", "A"), "class A {\n    + x: int\n}\n");
        assert_eq!(unpinned("class A {\n    @pos: (1, 2)\n    %% hi\n}\n", "A"), "class A {\n    %% hi\n}\n");
        assert_eq!(unpinned("class A {\n    @pos: (1, 2)\n    @width: 90\n}\n", "A"), "class A {\n    @width: 90\n}\n");
    }

    #[test]
    fn unpinning_a_pos_on_the_last_line_without_a_break() {
        assert_eq!(unpinned("group {\n    class A\n    @pos: (1, 2)", "group#1"), "group {\n    class A");
    }

    #[test]
    fn unpinning_a_group_keeps_its_block() {
        assert_eq!(unpinned("group G {\n    @pos: (1, 2)\n    class A\n}\n", "G"), "group G {\n    class A\n}\n");
        assert_eq!(unpinned("group G {\n    @pos: (1, 2)\n}\n", "G"), "group G {\n}\n");
    }

    #[test]
    fn unpinning_something_unpinned_changes_nothing() {
        assert_eq!(unpinned("class A\n", "A"), "class A\n");
        let (file, _) = parse("class A\n");
        assert_eq!(unpin("class A\n", &file, "Nope"), None);
    }

    #[test]
    fn unpin_all_clears_nodes_and_groups() {
        let src =
            "group G {\n    @pos: (1, 2)\n    class A {\n        @pos: (3, 4)\n    }\n}\nclass B {\n    @pos: (5, 6)\n    + y: int\n}\n";
        assert_eq!(unpinned_all(src), "group G {\n    class A\n}\nclass B {\n    + y: int\n}\n");
    }

    #[test]
    fn unpin_all_leaves_a_file_without_pins_alone() {
        let src = "%% hi\nclass A {\n\n  + x: int\n}\ngroup {\n    class B   %% c\n}\n";
        assert_eq!(unpinned_all(src), src);
    }

    #[test]
    fn declare_goes_after_the_last_top_level_declaration() {
        let src = "class A {\n    + x: int\n}   %% end\nA --> B\n";
        assert_eq!(declared(src, "B"), "class A {\n    + x: int\n}   %% end\nnode B {\n    @pos: (12, -4)\n}\nA --> B\n");
        assert_eq!(declared("group G {\n    class A\n}", "B"), "group G {\n    class A\n}\nnode B {\n    @pos: (12, -4)\n}");
    }

    #[test]
    fn declare_without_declarations_goes_to_the_top() {
        assert_eq!(declared("A --> B\n", "A"), "node A {\n    @pos: (12, -4)\n}\nA --> B\n");
    }

    #[test]
    fn declaring_a_declared_node_does_nothing() {
        assert_eq!(declared("class A\n", "A"), "class A\n");
    }
}
