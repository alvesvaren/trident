//! Grid layout: left to right, top to bottom, ignoring edges. Nodes come first, then child
//! groups on rows of their own; rows are as tall as their tallest box.

use super::{Ctx, GAP, GROUP_PADDING, IPt, IRect, Item, Local, layout_nested_local};
use crate::diagrams::class::model::GroupId;

/// Rows wrap before they get wider than this.
const MAX_ROW_WIDTH: i32 = 1000;

pub(super) fn layout(ctx: &Ctx) -> Local {
    layout_nested_local(ctx, |gid, local| place_children(ctx, gid, local))
}

fn place_children(ctx: &Ctx, gid: GroupId, local: &mut Local) {
    let mut auto = Vec::new();
    for item in ctx.children(gid) {
        match ctx.locked(item) {
            Some(pos) => local.set_pos(item, pos),
            None => auto.push(item),
        }
    }
    let (nodes, groups): (Vec<Item>, Vec<Item>) = auto
        .into_iter()
        .partition(|item| matches!(item, Item::Node(_)));

    let mut flow = RowFlow::new();
    for item in nodes {
        let pos = flow.place(ctx.footprint(local, item));
        local.set_pos(item, pos);
    }
    flow.next_row();
    for item in groups {
        let pos = flow.place(ctx.footprint(local, item));
        local.set_pos(item, pos);
    }
}

/// Hands out positions along rows, starting inside the group's padding.
struct RowFlow {
    x: i32,
    y: i32,
    row_height: i32,
}

impl RowFlow {
    fn new() -> Self {
        Self {
            x: GROUP_PADDING,
            y: GROUP_PADDING,
            row_height: 0,
        }
    }

    /// The position that puts `footprint`'s box at the next free spot.
    fn place(&mut self, footprint: IRect) -> IPt {
        if !self.row_is_empty() && self.x + footprint.w > MAX_ROW_WIDTH {
            self.next_row();
        }
        let pos = IPt {
            x: self.x - footprint.x,
            y: self.y - footprint.y,
        };
        self.x += footprint.w + GAP;
        self.row_height = self.row_height.max(footprint.h);
        pos
    }

    fn next_row(&mut self) {
        if self.row_is_empty() {
            return;
        }
        self.x = GROUP_PADDING;
        self.y += self.row_height + GAP;
        self.row_height = 0;
    }

    fn row_is_empty(&self) -> bool {
        self.x == GROUP_PADDING
    }
}
