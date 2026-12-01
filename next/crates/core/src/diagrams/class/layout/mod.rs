//! Places nodes and groups. One nesting driver walks the groups children-first; each algorithm
//! only places the direct children of one group.

mod grid;
mod organic;

use crate::geometry::{Pt, Rect, Size};

use super::model::{Diagram, GroupId, NodeId};
use super::vocab::Algorithm;

/// Space between a group's border and what it holds.
const GROUP_PADDING: i32 = 24;
/// Space between siblings.
const GAP: i32 = 24;
/// The size of a group with nothing in it.
const MIN_GROUP_SIZE: ISize = ISize { w: 200, h: 120 };

/// Where everything ended up. Indexed by `NodeId.0` and `GroupId.0`; the root group is included.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub node_world: Vec<Rect>,
    /// A group's box, padding included.
    pub group_world: Vec<Rect>,
    /// The point a group's children and its `pos` are measured from. Not the box's corner.
    pub group_origin: Vec<Pt>,
}

/// Lays out `diagram`, given each node's size (indexed by `NodeId.0`). Nodes and groups with a
/// `pos` stay at it, relative to their parent group.
pub fn layout(diagram: &Diagram, sizes: &[Size]) -> Placed {
    let ctx = Ctx::new(diagram, sizes);
    let local = match diagram.algorithm {
        Algorithm::Organic => organic::layout(&ctx),
        Algorithm::Grid => grid::layout(&ctx),
    };
    to_world(&ctx, &local)
}

// Positions are whole pixels while laying out, so results are deterministic.

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct IPt {
    x: i32,
    y: i32,
}

impl IPt {
    fn round(p: Pt) -> Self {
        Self {
            x: p.x.round() as i32,
            y: p.y.round() as i32,
        }
    }

    fn to_pt(self) -> Pt {
        Pt::new(self.x as f64, self.y as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ISize {
    w: i32,
    h: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct IRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl IRect {
    fn at(origin: IPt, size: ISize) -> Self {
        Self {
            x: origin.x,
            y: origin.y,
            w: size.w,
            h: size.h,
        }
    }

    fn right(&self) -> i32 {
        self.x + self.w
    }

    fn bottom(&self) -> i32 {
        self.y + self.h
    }

    fn union(&self, o: &IRect) -> IRect {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        IRect {
            x,
            y,
            w: self.right().max(o.right()) - x,
            h: self.bottom().max(o.bottom()) - y,
        }
    }

    fn inflate(&self, by: i32) -> IRect {
        IRect {
            x: self.x - by,
            y: self.y - by,
            w: self.w + 2 * by,
            h: self.h + 2 * by,
        }
    }

    fn translate(&self, by: IPt) -> IRect {
        IRect {
            x: self.x + by.x,
            y: self.y + by.y,
            ..*self
        }
    }

    fn to_rect(self) -> Rect {
        Rect::new(self.x as f64, self.y as f64, self.w as f64, self.h as f64)
    }
}

/// What a layout works on: the diagram and every node's size, rounded up to whole pixels so a
/// group always holds its nodes.
struct Ctx<'a> {
    diagram: &'a Diagram,
    sizes: &'a [Size],
    node_sizes: Vec<ISize>,
}

impl<'a> Ctx<'a> {
    fn new(diagram: &'a Diagram, sizes: &'a [Size]) -> Self {
        let node_sizes = sizes
            .iter()
            .map(|s| ISize {
                w: s.w.ceil() as i32,
                h: s.h.ceil() as i32,
            })
            .collect();
        Self {
            diagram,
            sizes,
            node_sizes,
        }
    }

    /// The direct children of `gid`: nodes first, then groups, each in declaration order.
    fn children(&self, gid: GroupId) -> Vec<Item> {
        let group = &self.diagram.groups[gid.0];
        group
            .children_nodes
            .iter()
            .map(|&n| Item::Node(n))
            .chain(group.children_groups.iter().map(|&g| Item::Group(g)))
            .collect()
    }

    /// The `pos` an item was given, relative to its parent group.
    fn locked(&self, item: Item) -> Option<IPt> {
        let pos = match item {
            Item::Node(n) => self.diagram.nodes[n.0].pos,
            Item::Group(g) => self.diagram.groups[g.0].pos,
        };
        pos.map(IPt::round)
    }

    fn order(&self, item: Item) -> usize {
        match item {
            Item::Node(n) => self.diagram.nodes[n.0].order,
            Item::Group(g) => self.diagram.groups[g.0].order,
        }
    }

    /// The box an item occupies relative to its position. A group's box already includes its
    /// padding and may start left of or above its position.
    fn footprint(&self, local: &Local, item: Item) -> IRect {
        match item {
            Item::Node(n) => IRect::at(IPt::default(), self.node_sizes[n.0]),
            Item::Group(g) => local.group_bounds[g.0],
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Item {
    Node(NodeId),
    Group(GroupId),
}

/// Positions relative to the parent group, and each group's box (padding included) relative to
/// the group's own position. Indexed by `NodeId.0` and `GroupId.0`.
#[derive(Clone)]
struct Local {
    node_pos: Vec<IPt>,
    group_pos: Vec<IPt>,
    group_bounds: Vec<IRect>,
}

impl Local {
    fn set_pos(&mut self, item: Item, pos: IPt) {
        match item {
            Item::Node(n) => self.node_pos[n.0] = pos,
            Item::Group(g) => self.group_pos[g.0] = pos,
        }
    }
}

/// Lays out the groups children-first. `place_children` positions the direct children of one
/// group; the boxes of its child groups are known by then.
fn layout_nested_local(ctx: &Ctx, mut place_children: impl FnMut(GroupId, &mut Local)) -> Local {
    let diagram = ctx.diagram;
    let empty_box = IRect::at(IPt::default(), MIN_GROUP_SIZE);
    let mut local = Local {
        node_pos: vec![IPt::default(); diagram.nodes.len()],
        group_pos: vec![IPt::default(); diagram.groups.len()],
        group_bounds: vec![empty_box; diagram.groups.len()],
    };
    for gid in post_order_groups(diagram) {
        // A group the parent doesn't place stays at its `pos`.
        if let Some(pos) = ctx.locked(Item::Group(gid)) {
            local.group_pos[gid.0] = pos;
        }
        place_children(gid, &mut local);
        local.group_bounds[gid.0] = group_local_bounds(ctx, &local, gid);
    }
    local
}

/// A group's box in its own coordinates: its children plus padding, or the minimum size when
/// it has none.
fn group_local_bounds(ctx: &Ctx, local: &Local, gid: GroupId) -> IRect {
    let boxes = ctx.children(gid).into_iter().map(|item| {
        let origin = match item {
            Item::Node(n) => local.node_pos[n.0],
            Item::Group(g) => local.group_pos[g.0],
        };
        ctx.footprint(local, item).translate(origin)
    });
    match boxes.reduce(|a, b| a.union(&b)) {
        Some(content) => content.inflate(GROUP_PADDING),
        None => IRect::at(IPt::default(), MIN_GROUP_SIZE),
    }
}

/// Accumulates local positions into world rectangles.
fn to_world(ctx: &Ctx, local: &Local) -> Placed {
    let diagram = ctx.diagram;
    let mut group_origin = vec![IPt::default(); diagram.groups.len()];
    let mut node_world = vec![Rect::default(); diagram.nodes.len()];
    let mut group_world = vec![Rect::default(); diagram.groups.len()];

    // Parents before children, so a parent's world position is known.
    for gid in pre_order_groups(diagram) {
        let origin = match diagram.groups[gid.0].parent {
            None => IPt::default(),
            Some(parent) => {
                let (p, l) = (group_origin[parent.0], local.group_pos[gid.0]);
                IPt {
                    x: p.x + l.x,
                    y: p.y + l.y,
                }
            }
        };
        group_origin[gid.0] = origin;
        group_world[gid.0] = local.group_bounds[gid.0].translate(origin).to_rect();
        for &nid in &diagram.groups[gid.0].children_nodes {
            let at = local.node_pos[nid.0];
            let top_left = IPt {
                x: origin.x + at.x,
                y: origin.y + at.y,
            };
            node_world[nid.0] = Rect::at(top_left.to_pt(), ctx.sizes[nid.0]);
        }
    }
    Placed {
        node_world,
        group_world,
        group_origin: group_origin.into_iter().map(IPt::to_pt).collect(),
    }
}

/// Children before parents, in declaration order.
fn post_order_groups(diagram: &Diagram) -> Vec<GroupId> {
    fn visit(diagram: &Diagram, gid: GroupId, out: &mut Vec<GroupId>) {
        for &child in &diagram.groups[gid.0].children_groups {
            visit(diagram, child, out);
        }
        out.push(gid);
    }
    let mut out = Vec::new();
    visit(diagram, diagram.root, &mut out);
    out
}

/// Parents before children, in declaration order.
fn pre_order_groups(diagram: &Diagram) -> Vec<GroupId> {
    fn visit(diagram: &Diagram, gid: GroupId, out: &mut Vec<GroupId>) {
        out.push(gid);
        for &child in &diagram.groups[gid.0].children_groups {
            visit(diagram, child, out);
        }
    }
    let mut out = Vec::new();
    visit(diagram, diagram.root, &mut out);
    out
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
