//! Builds diagrams by hand for the layout tests.

use crate::geometry::{Pt, Size};

use super::super::model::{Diagram, Edge, Group, GroupId, Node, NodeId};
use super::super::vocab::{Algorithm, NodeKind, arrow_from_token};
use crate::syntax::markup::TextStyle;

pub struct Builder {
    diagram: Diagram,
    sizes: Vec<Size>,
    next_order: usize,
}

impl Builder {
    pub fn new(algorithm: Algorithm) -> Self {
        let root = Group {
            gid: GroupId(0),
            name: None,
            key: "root".into(),
            parent: None,
            pos: None,
            children_groups: vec![],
            children_nodes: vec![],
            order: 0,
        };
        let diagram = Diagram {
            root: GroupId(0),
            groups: vec![root],
            nodes: vec![],
            edges: vec![],
            algorithm,
        };
        Self {
            diagram,
            sizes: vec![],
            next_order: 0,
        }
    }

    pub fn root(&self) -> GroupId {
        self.diagram.root
    }

    pub fn group(&mut self, parent: GroupId) -> GroupId {
        let gid = GroupId(self.diagram.groups.len());
        let order = self.take_order();
        self.diagram.groups.push(Group {
            gid,
            name: None,
            key: format!("group#{}", gid.0),
            parent: Some(parent),
            pos: None,
            children_groups: vec![],
            children_nodes: vec![],
            order,
        });
        self.diagram.groups[parent.0].children_groups.push(gid);
        gid
    }

    pub fn node(&mut self, group: GroupId, id: &str, w: f64, h: f64) -> NodeId {
        let nid = NodeId(self.diagram.nodes.len());
        let order = self.take_order();
        self.diagram.nodes.push(Node {
            nid,
            id: id.into(),
            kind: NodeKind::Class,
            modifiers: vec![],
            name_style: TextStyle::default(),
            label: None,
            body: vec![],
            group,
            pos: None,
            width: None,
            height: None,
            implicit: false,
            order,
        });
        self.diagram.groups[group.0].children_nodes.push(nid);
        self.sizes.push(Size::new(w, h));
        nid
    }

    pub fn edge(&mut self, from: NodeId, to: NodeId, token: &str) {
        let arrow = arrow_from_token(token).expect("known arrow token");
        let order = self.take_order();
        self.diagram.edges.push(Edge {
            from,
            to,
            arrow,
            label: None,
            order,
        });
    }

    pub fn lock_node(&mut self, node: NodeId, x: f64, y: f64) {
        self.diagram.nodes[node.0].pos = Some(Pt::new(x, y));
    }

    pub fn lock_group(&mut self, group: GroupId, x: f64, y: f64) {
        self.diagram.groups[group.0].pos = Some(Pt::new(x, y));
    }

    pub fn build(self) -> (Diagram, Vec<Size>) {
        (self.diagram, self.sizes)
    }

    fn take_order(&mut self) -> usize {
        self.next_order += 1;
        self.next_order
    }
}
