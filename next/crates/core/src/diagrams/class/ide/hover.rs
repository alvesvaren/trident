//! Hover: markdown for the word under the cursor.

use crate::scene::{Head, Line};
use crate::syntax::text::{Position, Range};

use super::super::vocab::{self, Arrow, Doc, MODIFIERS};
use super::tokens::{self, What};
use super::Source;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hover {
    pub contents: String,
    pub range: Range,
}

pub fn hover(src: &str, pos: Position) -> Option<Hover> {
    let s = Source::new(src);
    let toks = tokens::tokens(src, &s.file);
    let tok = tokens::at(&toks, s.offset(pos))?;
    let contents = match tok.what {
        What::Header => with_doc("classDiagram", vocab::HEADER_DOC),
        What::Group => with_doc("group", vocab::GROUP_DOC),
        What::Kind(kind) => with_doc(kind.keyword(), kind.doc()),
        What::Modifier(word) => match MODIFIERS.iter().find(|(name, _)| *name == word) {
            Some((_, doc)) => with_doc(word, *doc),
            None => format!("**{word}**\n\nNot a known modifier, so it is shown as a stereotype above the title."),
        },
        What::Arrow(arrow) => arrow_docs(arrow),
        What::Directive(name) => with_doc(&format!("@{name}"), vocab::directive(name)?.doc),
        What::Layout(algorithm) => with_doc(algorithm.name(), algorithm.doc()),
        What::Symbol(name) => symbol_docs(&s, name)?,
        What::Label | What::Comment => return None,
    };
    Some(Hover { contents, range: s.range(tok.span) })
}

fn with_doc(title: &str, doc: Doc) -> String {
    format!("**{title}**\n\n{}\n\n{}", doc.summary, example(doc))
}

fn example(doc: Doc) -> String {
    format!("```trident\n{}\n```", doc.example)
}

fn head_name(head: Head) -> &'static str {
    match head {
        Head::None => "no head",
        Head::Arrow => "an open arrowhead",
        Head::RoundedArrow => "a rounded arrowhead",
        Head::Triangle => "a hollow triangle",
        Head::DiamondFilled => "a filled diamond",
        Head::DiamondEmpty => "a hollow diamond",
    }
}

fn arrow_docs(arrow: Arrow) -> String {
    let def = arrow.def;
    let (from, to) = arrow.heads();
    let line = match def.line {
        Line::Solid => "solid",
        Line::Dashed => "dashed",
    };
    let direction = if arrow.reversed {
        format!("\n\nWritten right to left: `{}` reads as `{}`.", arrow.token(), def.token)
    } else {
        String::new()
    };
    format!(
        "**{}** `{}`\n\n{}{direction}\n\n- Line: {line}\n- Left end: {}\n- Right end: {}\n\n{}",
        def.name,
        arrow.token(),
        def.doc.summary,
        head_name(from),
        head_name(to),
        example(def.doc),
    )
}

fn symbol_docs(s: &Source, name: &str) -> Option<String> {
    let diagram = &s.built.diagram;
    if let Some(node) = diagram.node(name) {
        let kind = node.kind.keyword();
        let modifiers: String = node.modifiers.iter().map(|m| format!("{m} ")).collect();
        let mut out = format!("**{name}**: {modifiers}{kind}");
        if let Some(label) = &node.label {
            out.push_str(&format!("\n\nTitle: {label}"));
        }
        let members: Vec<&str> = node.body.iter().map(String::as_str).collect();
        if !members.is_empty() {
            out.push_str(&format!("\n\nMembers:\n\n```\n{}\n```", members.join("\n")));
        }
        if node.implicit {
            out.push_str("\n\nImplicit: not declared, so it is drawn as a plain box. Declare it to choose its kind.");
        }
        return Some(out);
    }
    let group = diagram.group_by_key(name)?;
    let nodes = group.children_nodes.iter().map(|n| diagram.nodes[n.0].id.as_str());
    let groups = group.children_groups.iter().filter_map(|g| diagram.groups[g.0].name.as_deref());
    let members: Vec<String> = nodes.chain(groups).map(|m| format!("`{m}`")).collect();
    let contents = if members.is_empty() { "Empty.".to_string() } else { format!("Contains {}.", members.join(", ")) };
    Some(format!("**{name}**: group\n\n{contents}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(src: &str, line: u32, character: u32) -> Option<Hover> {
        hover(src, Position { line, character })
    }

    #[test]
    fn keywords_modifiers_and_the_group_keyword_have_docs() {
        let src = "abstract class A\ngroup G {\n}\n";
        assert!(at(src, 0, 2).unwrap().contents.contains("Abstract class"));
        assert!(at(src, 0, 10).unwrap().contents.contains("UML class"));
        assert!(at(src, 1, 2).unwrap().contents.contains("A group boxes"));
    }

    #[test]
    fn arrows_say_which_end_gets_which_head() {
        let src = "A --> B\nA o-- B\nA <|-- B\n";
        let plain = at(src, 0, 3).unwrap().contents;
        assert!(plain.contains("**association**") && plain.contains("Right end: an open arrowhead"), "{plain}");
        let aggregation = at(src, 1, 3).unwrap().contents;
        assert!(aggregation.contains("Left end: a hollow diamond") && aggregation.contains("Right end: no head"), "{aggregation}");
        let reversed = at(src, 2, 3).unwrap().contents;
        assert!(reversed.contains("Left end: a hollow triangle") && reversed.contains("reads as `--|>`"), "{reversed}");
    }

    #[test]
    fn directives_and_layout_names_have_docs() {
        let src = "@layout: grid\nclass A {\n    @pos: (1, 2)\n}\n";
        assert!(at(src, 0, 2).unwrap().contents.contains("layout algorithm"));
        assert!(at(src, 0, 10).unwrap().contents.contains("Rows and columns"));
        assert!(at(src, 2, 6).unwrap().contents.contains("Pins the item"));
    }

    #[test]
    fn names_show_their_kind_title_and_members() {
        let src = "class Order \"An order\" {\n    + id: string\n}\nOrder --> Ghost\ngroup G {\n    class X\n}\n";
        let order = at(src, 3, 1).unwrap();
        assert!(order.contents.contains("class") && order.contents.contains("An order") && order.contents.contains("+ id: string"));
        assert_eq!(order.range.start, Position { line: 3, character: 0 });
        let ghost = at(src, 3, 12).unwrap().contents;
        assert!(ghost.contains("Declare it to choose its kind"), "{ghost}");
        assert!(at(src, 4, 7).unwrap().contents.contains("`X`"));
    }

    #[test]
    fn whitespace_and_comments_have_no_hover() {
        assert_eq!(at("class A   %% note\n", 0, 9), None);
        assert_eq!(at("class A   %% note\n", 0, 12), None);
    }
}
