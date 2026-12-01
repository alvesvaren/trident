//! The resolved class diagram: every node, group and edge with ids, ready for measuring and
//! layout. Built from the syntax tree by [`super::build`].

use crate::geometry::Pt;
use crate::syntax::markup::TextStyle;

use super::vocab::{Algorithm, Arrow, NodeKind};

#[derive(Debug, Clone)]
pub struct Diagram {
    pub root: GroupId,
    pub groups: Vec<Group>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub algorithm: Algorithm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GroupId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub usize);

#[derive(Debug, Clone)]
pub struct Group {
    pub gid: GroupId,
    /// `None` for anonymous groups and the root.
    pub name: Option<String>,
    /// The scene key: the name, or `group#<n>` for anonymous groups.
    pub key: String,
    pub parent: Option<GroupId>,
    /// Relative to the parent group.
    pub pos: Option<Pt>,
    pub children_groups: Vec<GroupId>,
    pub children_nodes: Vec<NodeId>,
    /// Declaration order across nodes and groups, for deterministic layouts.
    pub order: usize,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub nid: NodeId,
    pub id: String,
    pub kind: NodeKind,
    /// Words before the kind, such as `abstract` or `weak`.
    pub modifiers: Vec<String>,
    /// Markup around the name in its declaration, such as `*Shape*`.
    pub name_style: TextStyle,
    /// The display label, as markup.
    pub label: Option<String>,
    /// Member lines as written, markup included. A line of dashes is a separator.
    pub body: Vec<String>,
    pub group: GroupId,
    /// Relative to the parent group.
    pub pos: Option<Pt>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub implicit: bool,
    pub order: usize,
}

#[derive(Debug, Clone)]
pub struct Edge {
    pub from: NodeId,
    pub to: NodeId,
    pub arrow: Arrow,
    pub label: Option<String>,
    pub order: usize,
}

impl Diagram {
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn group_by_key(&self, key: &str) -> Option<&Group> {
        self.groups.iter().find(|g| g.gid != self.root && g.key == key)
    }
}
