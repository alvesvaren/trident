use super::test_support::Builder;
use super::*;
use crate::diagrams::class::vocab::Algorithm;

fn no_overlaps(rects: &[Rect]) {
    for (i, a) in rects.iter().enumerate() {
        for b in &rects[i + 1..] {
            assert!(!a.overlaps(b), "{a:?} overlaps {b:?}");
        }
    }
}

fn contains_with_padding(outer: &Rect, inner: &Rect) {
    let pad = GROUP_PADDING as f64;
    assert!(
        outer.x <= inner.x - pad
            && outer.y <= inner.y - pad
            && outer.right() >= inner.right() + pad
            && outer.bottom() >= inner.bottom() + pad,
        "{outer:?} does not hold {inner:?} with padding"
    );
}

#[test]
fn grid_with_different_heights_has_no_overlaps() {
    let mut b = Builder::new(Algorithm::Grid);
    let root = b.root();
    let a = b.node(root, "A", 220.0, 120.0);
    let tall = b.node(root, "B", 220.0, 400.0);
    let c = b.node(root, "C", 180.0, 90.0);
    b.edge(a, tall, "-->");
    b.edge(tall, c, "-->");
    let (diagram, sizes) = b.build();
    let placed = layout(&diagram, &sizes);
    no_overlaps(&placed.node_world);
    assert_eq!(placed.node_world[tall.0].size(), Size::new(220.0, 400.0));
}

#[test]
fn grid_wraps_rows_and_keeps_groups_clear_of_nodes() {
    let mut b = Builder::new(Algorithm::Grid);
    let root = b.root();
    for i in 0..8 {
        b.node(root, &format!("N{i}"), 220.0, 100.0 + 30.0 * i as f64);
    }
    let group = b.group(root);
    b.node(group, "Inner", 150.0, 80.0);
    let (diagram, sizes) = b.build();
    let placed = layout(&diagram, &sizes);
    let mut boxes = placed.node_world[..8].to_vec();
    assert!(boxes.iter().any(|r| r.y > boxes[0].y), "rows wrap");
    boxes.push(placed.group_world[group.0]);
    no_overlaps(&boxes);
}

#[test]
fn group_bounds_hold_children_with_padding() {
    for algorithm in Algorithm::ALL {
        let mut b = Builder::new(algorithm);
        let root = b.root();
        let group = b.group(root);
        let x = b.node(group, "X", 120.0, 60.0);
        let y = b.node(group, "Y", 100.0, 150.0);
        b.edge(x, y, "-->");
        let (diagram, sizes) = b.build();
        let placed = layout(&diagram, &sizes);
        for n in [x, y] {
            contains_with_padding(&placed.group_world[group.0], &placed.node_world[n.0]);
        }
        contains_with_padding(
            &placed.group_world[root.0],
            &placed.group_world[group.0].inflate(-(GROUP_PADDING as f64)),
        );
    }
}

#[test]
fn locked_node_lands_at_group_origin_plus_pos() {
    for algorithm in Algorithm::ALL {
        let mut b = Builder::new(algorithm);
        let root = b.root();
        let group = b.group(root);
        b.lock_group(group, 300.0, 200.0);
        let fixed = b.node(group, "Fixed", 120.0, 60.0);
        b.lock_node(fixed, 40.0, 30.0);
        b.node(root, "Other", 100.0, 50.0);
        let (diagram, sizes) = b.build();
        let placed = layout(&diagram, &sizes);
        assert_eq!(
            placed.node_world[fixed.0],
            Rect::new(340.0, 230.0, 120.0, 60.0)
        );
    }
}

#[test]
fn nested_groups_contain_each_other() {
    for algorithm in Algorithm::ALL {
        let mut b = Builder::new(algorithm);
        let root = b.root();
        let outer = b.group(root);
        let inner = b.group(outer);
        let deep = b.node(inner, "Deep", 120.0, 60.0);
        let beside = b.node(outer, "Beside", 100.0, 100.0);
        let empty = b.group(root);
        let (diagram, sizes) = b.build();
        let placed = layout(&diagram, &sizes);
        contains_with_padding(&placed.group_world[inner.0], &placed.node_world[deep.0]);
        contains_with_padding(
            &placed.group_world[outer.0],
            &placed.group_world[inner.0].inflate(-(GROUP_PADDING as f64)),
        );
        contains_with_padding(&placed.group_world[outer.0], &placed.node_world[beside.0]);
        assert_eq!(placed.group_world[empty.0].size(), Size::new(200.0, 120.0));
        no_overlaps(&[placed.group_world[outer.0], placed.group_world[empty.0]]);
        no_overlaps(&[placed.group_world[inner.0], placed.node_world[beside.0]]);
    }
}
