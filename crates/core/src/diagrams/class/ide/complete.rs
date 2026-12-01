//! Completion: what may be written at the cursor. The context comes from the text before the
//! cursor on its line and from the block the cursor is in. Filtering by what was typed is left
//! to the client.

use crate::syntax::lines::{self, is_identifier};
use crate::syntax::text::{LineIndex, Position, Range, Span};

use super::super::build::SymbolKind;
use super::super::cst::{File, Item};
use super::super::vocab::{ARROW_TOKENS, Algorithm, DIRECTIVES, DirectiveDef, Doc, GROUP_DOC, MODIFIERS, NodeKind};
use super::Source;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    Keyword,
    Modifier,
    Directive,
    Snippet,
    Operator,
    Symbol,
    Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub label: String,
    pub kind: CompletionKind,
    pub detail: Option<String>,
    /// Markdown.
    pub documentation: String,
    pub insert_text: String,
    /// Whether `insert_text` uses snippet syntax (`$1`, `${2:name}`).
    pub snippet: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completions {
    /// What the chosen item replaces: the word being typed, or nothing.
    pub replace: Range,
    pub items: Vec<Completion>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    Top,
    Group,
    Node,
}

pub fn complete(src: &str, pos: Position) -> Completions {
    let index = LineIndex::new(src);
    let offset = index.offset(pos);
    let line_start = src[..offset].rfind('\n').map_or(0, |i| i + 1);
    let prefix = &src[line_start..offset];

    let nothing = Completions { replace: index.range(Span::empty(offset)), items: Vec::new() };
    let in_comment = lines::split(prefix).last().is_some_and(|l| l.comment.is_some());
    if in_comment || prefix.matches('"').count() % 2 == 1 {
        return nothing;
    }

    let scope = scope_at(&Source::new(src).file, offset, Scope::Top);
    let trimmed = prefix.trim_start();
    let reply = |from: usize, items: Vec<Completion>| Completions { replace: index.range(Span::new(from, offset)), items };
    let word_start = offset - trailing(prefix, |c| c.is_alphanumeric() || c == '_' || c == '@');

    if scope == Scope::Node {
        if trimmed.starts_with('@') && !trimmed.contains([' ', ':']) {
            return reply(word_start, directives(scope));
        }
        if is_word(trimmed) {
            let mut items = directives(scope);
            items.extend(member_snippets());
            return reply(word_start, items);
        }
        return nothing;
    }
    if let Some(typed) = trimmed.strip_prefix('@') {
        return match typed.split_once(':') {
            None => reply(word_start, directives(scope)),
            Some(("layout", value)) if scope == Scope::Top && value.trim_start().chars().all(char::is_alphanumeric) => {
                reply(offset - trailing(prefix, char::is_alphanumeric), layouts())
            }
            Some(_) => nothing,
        };
    }

    // Symbols come from the file without the line being typed, so a half-written name is
    // never offered back to its own author.
    let symbols = || endpoint_symbols(&without_line(src, line_start));
    if is_word(trimmed) {
        let mut items = directives(scope);
        items.extend(line_start_items());
        items.extend(symbols());
        return reply(word_start, items);
    }
    if let Some(typed) = after_arrow(trimmed) {
        return reply(offset - typed.len(), symbols());
    }
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    let all_identifiers = words.iter().all(|w| is_identifier(w));
    let known = |w: &str| MODIFIERS.iter().any(|(m, _)| *m == w);
    let kind_word = |w: &str| NodeKind::from_keyword(w).is_some() || w == "group";
    let after_space = trimmed.ends_with(char::is_whitespace);
    let partial_arrow = trailing(trimmed, |c| "-.<>|*()".contains(c));

    if after_space && all_identifiers && !words.iter().any(|w| kind_word(w)) {
        let first_is_symbol = words.len() == 1 && symbols().iter().any(|s| s.label == words[0]);
        let mut items = Vec::new();
        if !first_is_symbol {
            items.extend(kinds());
        }
        if words.len() == 1 && !known(words[0]) {
            items.extend(arrows());
        }
        return reply(offset, items);
    }
    if !after_space && partial_arrow > 0 && words.len() == 2 && is_identifier(words[0]) {
        return reply(offset - partial_arrow, arrows());
    }
    nothing
}

fn scope_at(file: &File, offset: usize, scope: Scope) -> Scope {
    fn inside(open: Span, close: Option<Span>, offset: usize) -> bool {
        offset > open.end && close.is_none_or(|c| offset <= c.start)
    }
    fn walk(items: &[Item], offset: usize, scope: Scope) -> Scope {
        for item in items {
            match item {
                Item::Group(g) if inside(g.open, g.close, offset) => return walk(&g.items, offset, Scope::Group),
                Item::Node(n) if n.block.as_ref().is_some_and(|b| inside(b.open, b.close, offset)) => return Scope::Node,
                _ => {}
            }
        }
        scope
    }
    walk(&file.items, offset, scope)
}

/// The byte length of the longest suffix whose characters all satisfy `pred`.
fn trailing(text: &str, pred: impl Fn(char) -> bool) -> usize {
    text.len() - text.trim_end_matches(&pred).len()
}

fn is_word(text: &str) -> bool {
    text.chars().all(|c| c.is_alphanumeric() || c == '_')
}

fn without_line(src: &str, line_start: usize) -> String {
    let line_end = src[line_start..].find('\n').map_or(src.len(), |i| line_start + i);
    format!("{}{}", &src[..line_start], &src[line_end..])
}

/// The partly typed endpoint after a complete arrow, such as `Or` in `A --> Or`.
fn after_arrow(trimmed: &str) -> Option<&str> {
    if trimmed.contains(':') {
        return None;
    }
    trimmed.char_indices().find_map(|(i, _)| {
        let (token, _) = ARROW_TOKENS.iter().find(|(t, _)| trimmed[i..].starts_with(t))?;
        let typed = trimmed[i + token.len()..].trim_start();
        (is_identifier(trimmed[..i].trim_end()) && is_word(typed)).then_some(typed)
    })
}

fn doc_markdown(doc: Doc) -> String {
    format!("{}\n\n```trident\n{}\n```", doc.summary, doc.example)
}

fn directive_item(d: &DirectiveDef) -> Completion {
    Completion {
        label: format!("@{}", d.name),
        kind: CompletionKind::Directive,
        detail: None,
        documentation: doc_markdown(d.doc),
        insert_text: d.snippet.to_string(),
        snippet: true,
    }
}

fn directives(scope: Scope) -> Vec<Completion> {
    let allowed = |d: &&DirectiveDef| match scope {
        Scope::Top => d.at_top,
        Scope::Group => d.in_group,
        Scope::Node => d.in_node,
    };
    DIRECTIVES.iter().filter(allowed).map(directive_item).collect()
}

fn layouts() -> Vec<Completion> {
    Algorithm::ALL
        .iter()
        .map(|a| Completion {
            label: a.name().to_string(),
            kind: CompletionKind::Value,
            detail: None,
            documentation: doc_markdown(a.doc()),
            insert_text: a.name().to_string(),
            snippet: false,
        })
        .collect()
}

fn kinds() -> Vec<Completion> {
    NodeKind::ALL
        .iter()
        .map(|k| Completion {
            label: k.keyword().to_string(),
            kind: CompletionKind::Keyword,
            detail: Some(if k.is_shape() { "shape" } else { "class kind" }.to_string()),
            documentation: doc_markdown(k.doc()),
            insert_text: format!("{} ${{1:Name}}", k.keyword()),
            snippet: true,
        })
        .collect()
}

fn modifiers() -> Vec<Completion> {
    MODIFIERS
        .iter()
        .map(|(name, doc)| Completion {
            label: name.to_string(),
            kind: CompletionKind::Modifier,
            detail: Some("modifier".to_string()),
            documentation: doc_markdown(*doc),
            insert_text: name.to_string(),
            snippet: false,
        })
        .collect()
}

fn snippet_item(label: &str, detail: &str, doc: Doc, insert_text: &str) -> Completion {
    Completion {
        label: label.to_string(),
        kind: CompletionKind::Snippet,
        detail: Some(detail.to_string()),
        documentation: doc_markdown(doc),
        insert_text: insert_text.to_string(),
        snippet: true,
    }
}

fn member_snippets() -> Vec<Completion> {
    vec![
        snippet_item(
            "field",
            "member field",
            Doc { summary: "A class attribute with visibility (+, -, #, ~).", example: "+ id: string" },
            "${1|+,-,#,~|} ${2:name}: ${3:type}",
        ),
        snippet_item(
            "method",
            "member method",
            Doc { summary: "A class method with visibility, parameters and return type.", example: "+ total(): number" },
            "${1|+,-,#,~|} ${2:name}(${3}): ${4:void}",
        ),
        snippet_item(
            "separator",
            "horizontal divider",
            Doc {
                summary: "Draws a horizontal rule inside a class box, e.g. between fields and methods.",
                example: "class Order {\n    + id: string\n    ---\n    + total(): number\n}",
            },
            "---",
        ),
    ]
}

fn line_start_items() -> Vec<Completion> {
    let mut items = kinds();
    items.extend(modifiers());
    items.extend([
        snippet_item(
            "class {}",
            "class with body",
            NodeKind::Class.doc(),
            "class ${1:Name} {\n    + ${2:field}: ${3:type}\n    $0\n}",
        ),
        snippet_item(
            "interface {}",
            "interface with body",
            NodeKind::Interface.doc(),
            "interface ${1:Name} {\n    + ${2:method}(): ${3:void}\n    $0\n}",
        ),
        snippet_item(
            "enum {}",
            "enum with values",
            NodeKind::Enum.doc(),
            "enum ${1:Name} {\n    ${2:Value1}\n    ${3:Value2}\n}",
        ),
        snippet_item(
            "struct {}",
            "struct with body",
            NodeKind::Struct.doc(),
            "struct ${1:Name} {\n    + ${2:field}: ${3:type}\n}",
        ),
        snippet_item(
            "abstract class {}",
            "abstract class with body",
            Doc { summary: "An abstract class with a body of members.", example: "abstract class Shape {\n    + area(): number\n}" },
            "abstract class ${1:Name} {\n    + ${2:method}(): ${3:void}\n    $0\n}",
        ),
        snippet_item("group", "group block", GROUP_DOC, "group ${1:Name} {\n    $0\n}"),
        snippet_item(
            "relation",
            "A --> B",
            Doc { summary: "Connects two nodes. Hover an arrow to see what it means.", example: "Order --> Customer" },
            "${1:From} --> ${2:To}",
        ),
        snippet_item(
            "relation-label",
            "A --> B : label",
            Doc { summary: "Connects two nodes with a label on the edge.", example: "Order --> Customer : placed by" },
            "${1:From} --> ${2:To} : ${3:label}",
        ),
        snippet_item(
            "extends",
            "Child --|> Parent",
            Doc { summary: "Inheritance: the child extends the parent.", example: "Dog --|> Animal" },
            "${1:Child} --|> ${2:Parent}",
        ),
        snippet_item(
            "implements",
            "Impl ..|> Interface",
            Doc { summary: "Realization: a class implements an interface.", example: "Circle ..|> Drawable" },
            "${1:Impl} ..|> ${2:Interface}",
        ),
        snippet_item(
            "composes",
            "Owner *-- Part",
            Doc { summary: "Composition: the owner owns the part.", example: "Order *-- LineItem" },
            "${1:Owner} *-- ${2:Part}",
        ),
        snippet_item(
            "er-entity",
            "ER entity + attribute",
            Doc {
                summary: "An ER entity rectangle linked to an attribute ellipse.",
                example: "rectangle Customer\ncircle Name\nCustomer --- Name",
            },
            "rectangle ${1:Entity}\ncircle ${2:Attribute}\n${1:Entity} --- ${2:Attribute}",
        ),
        snippet_item(
            "er-relation",
            "ER relationship",
            Doc {
                summary: "Two ER entities connected through a diamond relationship with cardinalities.",
                example: "rectangle Customer\ndiamond Places\nrectangle Order\nCustomer --- Places : 1\nPlaces --- Order : N",
            },
            "rectangle ${1:EntityA}\ndiamond ${2:Relates}\nrectangle ${3:EntityB}\n${1:EntityA} --- ${2:Relates} : ${4:1}\n${2:Relates} --- ${3:EntityB} : ${5:N}",
        ),
    ]);
    items
}

fn arrows() -> Vec<Completion> {
    ARROW_TOKENS
        .iter()
        .map(|(token, arrow)| {
            let reads_as =
                if arrow.reversed { format!("Written right to left: reads as `{}`.\n\n", arrow.def.token) } else { String::new() };
            Completion {
                label: token.to_string(),
                kind: CompletionKind::Operator,
                detail: Some(arrow.def.name.to_string()),
                documentation: format!("{reads_as}{}", doc_markdown(arrow.def.doc)),
                insert_text: token.to_string(),
                snippet: false,
            }
        })
        .collect()
}

/// The nodes a relation may connect, in declaration order. Groups are not endpoints.
fn endpoint_symbols(src: &str) -> Vec<Completion> {
    let s = Source::new(src);
    s.built
        .symbols
        .iter()
        .filter(|sym| sym.kind == SymbolKind::Node)
        .filter_map(|sym| {
            let node = s.built.diagram.node(&sym.name)?;
            Some(Completion {
                label: sym.name.clone(),
                kind: CompletionKind::Symbol,
                detail: Some(if node.implicit { "implicit".to_string() } else { node.kind.keyword().to_string() }),
                documentation: node.kind.doc().summary.to_string(),
                insert_text: sym.name.clone(),
                snippet: false,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Completes at the `|` in `marked`, which is removed from the source.
    fn at(marked: &str) -> Completions {
        let offset = marked.find('|').expect("a cursor");
        let src = marked.replacen('|', "", 1);
        let pos = LineIndex::new(&src).position(offset);
        complete(&src, pos)
    }

    fn labels(c: &Completions) -> Vec<&str> {
        c.items.iter().map(|i| i.label.as_str()).collect()
    }

    fn has(c: &Completions, label: &str) -> bool {
        labels(c).contains(&label)
    }

    #[test]
    fn a_line_start_offers_declarations_snippets_and_symbols() {
        let c = at("class A\ngroup G {\n}\n|");
        for label in
            ["class", "class {}", "interface {}", "enum {}", "circle", "abstract", "weak", "group", "relation", "er-entity", "@layout", "A"]
        {
            assert!(has(&c, label), "missing {label} in {:?}", labels(&c));
        }
        assert!(!has(&c, "G"), "groups are not endpoints");
        assert!(!has(&c, "@pos"));
        assert!(c.items.iter().all(|i| !i.documentation.is_empty()));
        let group = c.items.iter().find(|i| i.label == "group").unwrap();
        assert!(group.snippet && group.insert_text.starts_with("group "));
    }

    #[test]
    fn the_replaced_range_covers_the_word_being_typed() {
        let c = at("class A\ncl|");
        assert_eq!((c.replace.start, c.replace.end), (Position { line: 1, character: 0 }, Position { line: 1, character: 2 }));
        let c = at("@po|");
        assert_eq!(c.replace.start.character, 0);
    }

    #[test]
    fn after_modifiers_only_node_kinds_follow() {
        for src in ["abstract |", "weak identifying |"] {
            let c = at(src);
            assert!(has(&c, "class") && has(&c, "rectangle"), "{src}");
            assert!(!has(&c, "group") && !has(&c, "abstract") && !has(&c, "-->"), "{src}: {:?}", labels(&c));
        }
    }

    #[test]
    fn a_node_block_offers_its_directives_and_member_snippets() {
        let c = at("class A {\n    |\n}\n");
        assert_eq!(labels(&c), ["@pos", "@width", "@height", "field", "method", "separator"]);
        assert_eq!(labels(&at("class A {\n    @w|\n}\n")), ["@pos", "@width", "@height"]);
        assert_eq!(at("class A {\n    + field|\n}\n").items, vec![]);
    }

    #[test]
    fn a_group_block_offers_pos_and_everything_from_a_line_start() {
        let c = at("class A\ngroup G {\n    |\n}\n");
        for label in ["@pos", "class", "group", "relation", "A"] {
            assert!(has(&c, label), "missing {label}");
        }
        assert!(!has(&c, "@layout") && !has(&c, "@width"));
    }

    #[test]
    fn layout_names_follow_the_layout_directive() {
        let c = at("@layout: |");
        assert_eq!(labels(&c), ["organic", "grid"]);
        let c = at("@layout: gr|");
        assert_eq!(c.replace.start.character, 9);
        assert!(at("@pos: |").items.is_empty());
        assert!(at("group G {\n    @layout: |\n}\n").items.is_empty());
    }

    #[test]
    fn a_relation_endpoint_offers_declared_nodes_but_not_the_half_typed_name() {
        let c = at("class A\nclass B\nA --> |");
        assert_eq!(labels(&c), ["A", "B"]);
        let c = at("class A\nA --> Ne|");
        assert_eq!(labels(&c), ["A"]);
        assert_eq!(c.replace.start.character, 6);
        let c = at("class A\nA ..>|");
        assert_eq!(labels(&c), ["A"]);
        assert!(at("class A\nA --> B : la|").items.is_empty());
    }

    #[test]
    fn after_a_symbol_and_a_space_come_the_arrows() {
        let c = at("class A\nA |");
        assert!(has(&c, "-->") && has(&c, "<|--") && has(&c, "o--"));
        assert!(!has(&c, "class"), "a declared name is not a modifier");
        let inheritance = c.items.iter().find(|i| i.label == "--|>").unwrap();
        assert!(inheritance.documentation.contains("Dog --|> Animal") && inheritance.detail.as_deref() == Some("inheritance"));
        let c = at("class A\nA -|");
        assert!(has(&c, "-->"));
        assert_eq!(c.replace.start.character, 2);
    }

    #[test]
    fn nothing_is_offered_in_comments_labels_or_members() {
        assert!(at("class A %% no|").items.is_empty());
        assert!(at("class A \"la|").items.is_empty());
        assert!(at("class A {\n    + x: |\n}\n").items.is_empty());
    }
}
