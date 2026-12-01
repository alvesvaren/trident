//! Resolves the syntax tree into a [`Diagram`]: ids, groups, implicit nodes and directives,
//! plus the symbol table that rename, definition and references use.

use std::collections::HashMap;

use crate::geometry::Pt;
use crate::syntax::diagnostic::Diagnostic;
use crate::syntax::markup::parse_name;
use crate::syntax::text::{LineIndex, Span};

use super::cst::{BodyLine, Directive, File, GroupDecl, Item, NodeDecl, Relation};
use super::model::{Diagram, Edge, Group, GroupId, Node, NodeId};
use super::vocab::{Algorithm, NodeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Node,
    Group,
}

/// One name in the file. Node and group names share a single namespace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    /// The name in its declaration, or `None` for implicit nodes.
    pub definition: Option<Span>,
    pub references: Vec<Span>,
}

pub struct Built {
    pub diagram: Diagram,
    pub symbols: Vec<Symbol>,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn build(src: &str, file: &File) -> Built {
    let mut b = Builder {
        index: LineIndex::new(src),
        groups: Vec::new(),
        nodes: Vec::new(),
        symbols: Vec::new(),
        by_name: HashMap::new(),
        relations: Vec::new(),
        algorithm: Algorithm::Organic,
        order: 0,
        anonymous: 0,
        diagnostics: Vec::new(),
    };
    let root = b.new_group(None, None, None);
    b.items(&file.items, root);
    let edges = b.resolve_relations(root);
    Built {
        diagram: Diagram { root, groups: b.groups, nodes: b.nodes, edges, algorithm: b.algorithm },
        symbols: b.symbols,
        diagnostics: b.diagnostics,
    }
}

struct Builder<'a> {
    index: LineIndex<'a>,
    groups: Vec<Group>,
    nodes: Vec<Node>,
    symbols: Vec<Symbol>,
    by_name: HashMap<String, usize>,
    relations: Vec<(&'a Relation, usize)>,
    algorithm: Algorithm,
    order: usize,
    anonymous: usize,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Builder<'a> {
    fn next_order(&mut self) -> usize {
        self.order += 1;
        self.order
    }

    fn new_group(&mut self, name: Option<String>, parent: Option<GroupId>, pos: Option<Pt>) -> GroupId {
        let gid = GroupId(self.groups.len());
        let key = match (&name, parent) {
            (Some(n), _) => n.clone(),
            (None, None) => String::new(),
            (None, Some(_)) => {
                self.anonymous += 1;
                format!("group#{}", self.anonymous)
            }
        };
        let order = self.next_order();
        self.groups.push(Group {
            gid,
            name,
            key,
            parent,
            pos,
            children_groups: Vec::new(),
            children_nodes: Vec::new(),
            order,
        });
        if let Some(p) = parent {
            self.groups[p.0].children_groups.push(gid);
        }
        gid
    }

    /// Claims a name for a declaration, or reports the clash and returns false.
    fn declare(&mut self, name: &str, span: Span, kind: SymbolKind) -> bool {
        if let Some(&i) = self.by_name.get(name) {
            let existing = &self.symbols[i];
            let where_ = existing
                .definition
                .map(|d| format!(" on line {}", self.index.line_number(d.start)))
                .unwrap_or_default();
            self.diagnostics.push(Diagnostic::error(span, "duplicate-name", format!("`{name}` is already declared{where_}.")));
            return false;
        }
        self.by_name.insert(name.to_string(), self.symbols.len());
        self.symbols.push(Symbol { name: name.to_string(), kind, definition: Some(span), references: Vec::new() });
        true
    }

    fn items(&mut self, items: &'a [Item], gid: GroupId) {
        for item in items {
            match item {
                Item::Node(n) => self.node(n, gid),
                Item::Group(g) => self.group(g, gid),
                Item::Relation(r) => self.relations.push((r, gid.0)),
                Item::Directive(d) if gid.0 == 0 => self.top_directive(d),
                Item::Directive(_) => {}
                Item::Comment(_) | Item::Blank(_) | Item::Header(_) | Item::Error(_) => {}
            }
        }
    }

    fn top_directive(&mut self, d: &Directive) {
        match d.name.text.as_str() {
            "layout" => self.layout(d),
            "pos" | "width" | "height" => self.diagnostics.push(Diagnostic::warning(
                d.name.span,
                "misplaced-directive",
                format!("`@{}` belongs inside a node or group block.", d.name.text),
            )),
            _ => self.unknown_directive(d, "At the top level, only `@layout` is allowed."),
        }
    }

    fn layout(&mut self, d: &Directive) {
        match Algorithm::from_name(&d.value.text) {
            Some(a) => self.algorithm = a,
            None if d.value.text == "hierarchical" => self.diagnostics.push(Diagnostic::warning(
                d.value.span,
                "removed-layout",
                "The hierarchical layout was removed, so the organic layout is used. Change this to `organic` or `grid`.",
            )),
            None => self.diagnostics.push(Diagnostic::warning(
                d.value.span,
                "unknown-layout",
                format!("Unknown layout `{}`, so the organic layout is used. Use `organic` or `grid`.", d.value.text),
            )),
        }
    }

    fn unknown_directive(&mut self, d: &Directive, hint: &str) {
        self.diagnostics.push(Diagnostic::warning(d.name.span, "unknown-directive", format!("Unknown directive `@{}`. {hint}", d.name.text)));
    }

    fn group(&mut self, g: &'a GroupDecl, parent: GroupId) {
        let name = g.name.as_ref().map(|n| n.text.clone());
        if let Some(n) = &g.name
            && !self.declare(&n.text, n.span, SymbolKind::Group)
        {
            return;
        }
        let mut pos = None;
        for d in g.directives() {
            match d.name.text.as_str() {
                "pos" => pos = self.point(d),
                "layout" => self.diagnostics.push(Diagnostic::warning(
                    d.name.span,
                    "misplaced-directive",
                    "`@layout` applies to the whole file, so put it at the top level.",
                )),
                _ => self.unknown_directive(d, "Groups accept `@pos`."),
            }
        }
        let gid = self.new_group(name, Some(parent), pos);
        self.items(&g.items, gid);
    }

    fn node(&mut self, n: &NodeDecl, gid: GroupId) {
        if !self.declare(&n.id.text, n.id.span, SymbolKind::Node) {
            return;
        }
        let (mut pos, mut width, mut height) = (None, None, None);
        let mut body = Vec::new();
        for line in n.block.iter().flat_map(|b| &b.lines) {
            match line {
                BodyLine::Member(m) => body.push(m.text.clone()),
                BodyLine::Directive(d) => match d.name.text.as_str() {
                    "pos" => pos = self.point(d),
                    "width" => width = self.length(d),
                    "height" => height = self.length(d),
                    _ => self.unknown_directive(d, "Node blocks accept `@pos`, `@width` and `@height`."),
                },
                BodyLine::Comment(_) | BodyLine::Blank(_) | BodyLine::Error(_) => {}
            }
        }
        let name_style = parse_name(&n.name.text).map(|(_, m)| m.style).unwrap_or_default();
        let nid = NodeId(self.nodes.len());
        let order = self.next_order();
        self.nodes.push(Node {
            nid,
            id: n.id.text.clone(),
            kind: n.kind,
            modifiers: n.modifiers.iter().map(|m| m.text.clone()).collect(),
            name_style,
            label: n.label.as_ref().map(|l| l.text.clone()),
            body,
            group: gid,
            pos,
            width,
            height,
            implicit: false,
            order,
        });
        self.groups[gid.0].children_nodes.push(nid);
    }

    /// `(x, y)`
    fn point(&mut self, d: &Directive) -> Option<Pt> {
        let parsed = d
            .value
            .text
            .strip_prefix('(')
            .and_then(|v| v.strip_suffix(')'))
            .and_then(|v| v.split_once(','))
            .and_then(|(x, y)| Some(Pt::new(x.trim().parse().ok()?, y.trim().parse().ok()?)));
        if parsed.is_none() {
            self.diagnostics.push(Diagnostic::error(d.value.span, "invalid-value", "`@pos` takes a point such as `(10, 20)`."));
        }
        parsed
    }

    fn length(&mut self, d: &Directive) -> Option<f64> {
        let parsed = d.value.text.parse::<f64>().ok().filter(|v| *v > 0.0);
        if parsed.is_none() {
            self.diagnostics.push(Diagnostic::error(
                d.value.span,
                "invalid-value",
                format!("`@{}` takes a positive number of pixels, such as `120`.", d.name.text),
            ));
        }
        parsed
    }

    /// Edges for every relation. A name nobody declared becomes an implicit node in the root group.
    fn resolve_relations(&mut self, root: GroupId) -> Vec<Edge> {
        let relations = std::mem::take(&mut self.relations);
        let mut edges = Vec::new();
        for (r, _) in relations {
            let from = self.endpoint(&r.from.text, r.from.span, root);
            let to = self.endpoint(&r.to.text, r.to.span, root);
            let (Some(from), Some(to)) = (from, to) else { continue };
            let order = self.next_order();
            edges.push(Edge { from, to, arrow: r.arrow, label: r.label.as_ref().map(|l| l.text.clone()), order });
        }
        edges
    }

    fn endpoint(&mut self, name: &str, span: Span, root: GroupId) -> Option<NodeId> {
        if let Some(&i) = self.by_name.get(name) {
            self.symbols[i].references.push(span);
            if self.symbols[i].kind == SymbolKind::Group {
                self.diagnostics.push(Diagnostic::error(span, "group-endpoint", format!("`{name}` is a group. Relations connect nodes.")));
                return None;
            }
            return self.nodes.iter().find(|n| n.id == name).map(|n| n.nid);
        }
        self.diagnostics.push(Diagnostic::info(
            span,
            "implicit-node",
            format!("`{name}` is not declared, so it is drawn as a plain box. Declare it to choose its kind."),
        ));
        self.by_name.insert(name.to_string(), self.symbols.len());
        self.symbols.push(Symbol { name: name.to_string(), kind: SymbolKind::Node, definition: None, references: vec![span] });
        let nid = NodeId(self.nodes.len());
        let order = self.next_order();
        self.nodes.push(Node {
            nid,
            id: name.to_string(),
            kind: NodeKind::Node,
            modifiers: Vec::new(),
            name_style: Default::default(),
            label: None,
            body: Vec::new(),
            group: root,
            pos: None,
            width: None,
            height: None,
            implicit: true,
            order,
        });
        self.groups[root.0].children_nodes.push(nid);
        Some(nid)
    }
}
