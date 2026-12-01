//! Class diagrams: classes, shapes, groups and relations.

pub mod build;
pub mod cst;
pub mod edit;
pub mod format;
pub mod ide;
pub mod layout;
pub mod measure;
pub mod model;
pub mod parse;
pub mod route;
pub mod vocab;

use crate::api::Pin;
use crate::geometry::Rect;
use crate::scene::{Border, Caps, Item, Outline, Role, Scene, Tone};
use crate::syntax::diagnostic::Diagnostic;

use measure::{Measured, edge_label_size, group_label, measure};
use model::Diagram;
use route::{Placement, route};

/// Every problem in the source, from parsing and from resolving names and directives.
pub fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let (file, mut diagnostics) = parse::parse(src);
    diagnostics.extend(build::build(src, &file).diagnostics);
    diagnostics.sort_by_key(|d| (d.span.start, d.severity));
    diagnostics
}

/// Lays out and routes the diagram. Each pin acts like an `@pos` (and `@width`/`@height`) on
/// the item with its key, without changing the source.
pub fn scene(src: &str, pins: &[Pin]) -> Scene {
    let (file, _) = parse::parse(src);
    let mut diagram = build::build(src, &file).diagram;
    apply_pins(&mut diagram, pins);

    let measured: Vec<Measured> = diagram.nodes.iter().map(measure).collect();
    let sizes: Vec<_> = measured.iter().map(|m| m.size).collect();
    let placed = layout::layout(&diagram, &sizes);

    let placements: Vec<Placement> =
        diagram.nodes.iter().map(|n| Placement { rect: placed.node_world[n.nid.0], outline: n.kind.outline() }).collect();
    let edges = route(&diagram, &placements, &edge_label_size);

    let parent_key = |gid: model::GroupId| (gid != diagram.root).then(|| diagram.groups[gid.0].key.clone());
    let groups = diagram.groups.iter().filter(|g| g.gid != diagram.root).map(|g| {
        let parent = g.parent.unwrap_or(diagram.root);
        Item {
            key: g.key.clone(),
            role: Role::Group,
            rect: placed.group_world[g.gid.0],
            local: placed.group_origin[g.gid.0] - placed.group_origin[parent.0],
            parent: parent_key(parent),
            outline: Outline::Rect { radius: 6.0 },
            border: Border::Single,
            tone: Tone::Group,
            lines: g.name.as_deref().map(group_label).into_iter().collect(),
            rules: Vec::new(),
            caps: Caps { movable: true, resizable: false },
            locked: g.pos.is_some(),
            implicit: false,
        }
    });
    let nodes = diagram.nodes.iter().zip(measured).map(|(n, m)| {
        let rect = placed.node_world[n.nid.0];
        Item {
            key: n.id.clone(),
            role: Role::Node,
            rect,
            local: rect.origin() - placed.group_origin[n.group.0],
            parent: parent_key(n.group),
            outline: n.kind.outline(),
            border: if vocab::has_double_border(&n.modifiers) { Border::Double } else { Border::Single },
            tone: n.kind.tone(),
            lines: m.lines,
            rules: m.rules,
            caps: Caps { movable: true, resizable: !n.implicit },
            locked: n.pos.is_some(),
            implicit: n.implicit,
        }
    });
    let items: Vec<Item> = groups.chain(nodes).collect();
    let bounds = items.iter().map(|i| i.rect).reduce(|a, b| a.union(&b)).unwrap_or(Rect::default());
    Scene { bounds, items, edges }
}

fn apply_pins(diagram: &mut Diagram, pins: &[Pin]) {
    for pin in pins {
        let at = Some(crate::geometry::Pt::new(pin.x, pin.y));
        if let Some(node) = diagram.nodes.iter_mut().find(|n| n.id == pin.key) {
            node.pos = at;
            node.width = pin.w.or(node.width);
            node.height = pin.h.or(node.height);
        } else if let Some(group) = diagram.groups.iter_mut().find(|g| g.parent.is_some() && g.key == pin.key) {
            group.pos = at;
        }
    }
}
