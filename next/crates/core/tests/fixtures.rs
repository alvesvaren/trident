//! Checks the shared corpus in `next/fixtures` through the public API. Expectations are
//! implementation-neutral facts; see `next/fixtures/README.md`.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use trident_core::scene::{Head, Item, Line, Outline, Role, Run, Scene, TextRole, Tone, Underline};
use trident_core::syntax::diagnostic::Severity;
use trident_core::{EditOp, LineIndex, SceneOpts, TextEdit, analyze, edit, rename_symbol, scene};

const IMPL: &str = "new";

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn files(dir: &str, ext: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(fixtures_dir().join(dir))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == ext))
        .collect();
    out.sort();
    out
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

// ---------------------------------------------------------------------------
// Scene -> facts

fn spans(runs: &[Run]) -> Value {
    let mut out: Vec<Map<String, Value>> = Vec::new();
    for r in runs {
        let mut style = Map::new();
        if r.italic {
            style.insert("italic".into(), json!(true));
        }
        match r.underline {
            Underline::None => {}
            Underline::Solid => {
                style.insert("underline".into(), json!("solid"));
            }
            Underline::Dashed => {
                style.insert("underline".into(), json!("dashed"));
            }
        }
        match out.last_mut() {
            Some(last) if last.iter().filter(|(k, _)| *k != "text").eq(style.iter()) => {
                let merged = last["text"].as_str().unwrap().to_owned() + &r.text;
                last.insert("text".into(), json!(merged));
            }
            _ => {
                let mut o = Map::new();
                o.insert("text".into(), json!(r.text));
                o.extend(style);
                out.push(o);
            }
        }
    }
    Value::Array(out.into_iter().map(Value::Object).collect())
}

fn shape(item: &Item) -> &'static str {
    match (item.tone, item.outline) {
        (Tone::Shape, Outline::Ellipse) => "ellipse",
        (Tone::Shape, Outline::Diamond) => "diamond",
        (Tone::Shape, Outline::Triangle) => "triangle",
        (Tone::Shape, Outline::Rect { .. }) => "rect",
        _ => "class",
    }
}

fn node_facts(item: &Item) -> Value {
    let mut o = Map::new();
    o.insert("id".into(), json!(item.key));
    o.insert("shape".into(), json!(shape(item)));
    o.insert("border".into(), json!(format!("{:?}", item.border).to_lowercase()));
    let stereotypes: Vec<Value> = item
        .lines
        .iter()
        .filter(|l| l.role == TextRole::Stereotype)
        .flat_map(|l| l.runs.iter().flat_map(|r| r.text.split(['«', '»', ' ']).filter(|s| !s.is_empty()).map(|s| json!(s))))
        .collect();
    if shape(item) == "class" && !stereotypes.is_empty() {
        o.insert("stereotypes".into(), Value::Array(stereotypes));
    }
    let title = item.lines.iter().find(|l| l.role == TextRole::Title).expect("every node has a title");
    o.insert("title".into(), spans(&title.runs));

    // Body lines and separators in drawing order; the first rule sits under the title.
    let mut body: Vec<(f64, Value)> =
        item.lines.iter().filter(|l| l.role == TextRole::Body).map(|l| (l.y, spans(&l.runs))).collect();
    body.extend(item.rules.iter().skip(1).map(|&y| (y, json!("---"))));
    body.sort_by(|a, b| a.0.total_cmp(&b.0));
    if !body.is_empty() {
        o.insert("body".into(), Value::Array(body.into_iter().map(|(_, v)| v).collect()));
    }
    o.insert("implicit".into(), json!(item.implicit));
    o.insert("locked".into(), json!(item.locked));
    if item.locked {
        o.insert("pos".into(), json!({ "x": item.local.x.round() as i64, "y": item.local.y.round() as i64 }));
    }
    o.insert("size".into(), json!({ "w": item.rect.w.round() as i64, "h": item.rect.h.round() as i64 }));
    Value::Object(o)
}

fn head(h: Head) -> &'static str {
    match h {
        Head::None => "none",
        Head::Arrow => "arrow",
        Head::RoundedArrow => "rounded_arrow",
        Head::Triangle => "triangle",
        Head::DiamondFilled => "diamond_filled",
        Head::DiamondEmpty => "diamond_empty",
    }
}

fn facts(src: &str) -> Value {
    let s: Scene = scene(src, &SceneOpts::default());
    let nodes: Vec<&Item> = s.items.iter().filter(|i| i.role == Role::Node).collect();
    let edges: Vec<Value> = s
        .edges
        .iter()
        .map(|e| {
            let mut o = json!({
                "from": e.from, "to": e.to,
                "line": if e.line == Line::Solid { "solid" } else { "dashed" },
                "start": head(e.start), "end": head(e.end),
            });
            if let Some(label) = &e.label {
                o["label"] = json!(label.runs.iter().map(|r| r.text.as_str()).collect::<String>());
            }
            o
        })
        .collect();
    let groups: Vec<Value> = s
        .items
        .iter()
        .filter(|g| g.role == Role::Group && !g.key.starts_with("group#"))
        .map(|g| {
            let r = g.rect;
            let mut members: Vec<&str> = nodes
                .iter()
                .filter(|n| n.rect.x >= r.x && n.rect.y >= r.y && n.rect.right() <= r.right() && n.rect.bottom() <= r.bottom())
                .map(|n| n.key.as_str())
                .collect();
            members.sort();
            json!({ "id": g.key, "members": members })
        })
        .collect();
    let errors: Vec<Value> = analyze(src)
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| json!({ "line": d.range.start.line + 1 }))
        .collect();
    json!({ "nodes": nodes.into_iter().map(node_facts).collect::<Vec<_>>(), "edges": edges, "groups": groups, "errors": errors })
}

// ---------------------------------------------------------------------------
// Comparison

fn by_id<'a>(list: &'a Value, id: &Value) -> Option<&'a Value> {
    arr(list).iter().find(|n| &n["id"] == id)
}

fn check_items(kind: &str, expected: &Value, actual: &Value, exact: bool, problems: &mut Vec<String>) {
    for e in arr(expected) {
        let Some(a) = by_id(actual, &e["id"]) else {
            problems.push(format!("missing {kind} {}", e["id"]));
            continue;
        };
        for (k, v) in e.as_object().unwrap() {
            if &a[k] != v {
                problems.push(format!("{kind} {}.{k}: expected {v}, got {}", e["id"], a[k]));
            }
        }
    }
    if exact {
        for a in arr(actual) {
            if by_id(expected, &a["id"]).is_none() {
                problems.push(format!("unexpected {kind} {}", a["id"]));
            }
        }
    }
}

fn check_edges(expected: &Value, actual: &Value, exact: bool, problems: &mut Vec<String>) {
    let mut remaining: Vec<&Value> = arr(actual).iter().collect();
    for e in arr(expected) {
        match remaining.iter().position(|a| *a == e) {
            Some(i) => {
                remaining.remove(i);
            }
            None => problems.push(format!("missing edge {e}")),
        }
    }
    if exact {
        problems.extend(remaining.iter().map(|a| format!("unexpected edge {a}")));
    }
}

fn check_diagram_dir(dir: &str) {
    let mut failures = Vec::new();
    for path in files(dir, "trd") {
        let src = fs::read_to_string(&path).unwrap();
        let expect = read_json(&path.with_extension("expect.json"));
        let skipped: Vec<&str> = arr(&expect["skip"][IMPL]["fields"]).iter().filter_map(Value::as_str).collect();
        let checks = |f: &str| expect.get(f).is_some() && !skipped.contains(&f);
        let actual = facts(&src);
        let mut problems = Vec::new();
        if checks("nodes") {
            check_items("node", &expect["nodes"], &actual["nodes"], true, &mut problems);
        }
        if checks("edges") {
            check_edges(&expect["edges"], &actual["edges"], true, &mut problems);
        }
        if checks("groups") {
            check_items("group", &expect["groups"], &actual["groups"], true, &mut problems);
        }
        if checks("errors") && expect["errors"] != actual["errors"] {
            problems.push(format!("errors: expected {}, got {}", expect["errors"], actual["errors"]));
        }
        if !problems.is_empty() {
            failures.push(format!("{}:\n  {}", path.display(), problems.join("\n  ")));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn diagrams_match_their_facts() {
    check_diagram_dir("diagrams");
}

#[test]
fn errors_match_their_facts() {
    check_diagram_dir("errors");
}

// ---------------------------------------------------------------------------
// Edits

fn apply(src: &str, edits: &[TextEdit]) -> String {
    let index = LineIndex::new(src);
    let mut spans: Vec<(usize, usize, &str)> =
        edits.iter().map(|e| (index.offset(e.range.start), index.offset(e.range.end), e.new_text.as_str())).collect();
    spans.sort_by_key(|s| std::cmp::Reverse(s.0));
    let mut out = src.to_string();
    for (start, end, text) in spans {
        out.replace_range(start..end, text);
    }
    out
}

/// The fixture op as this implementation's `EditOp`, or `None` while the op is not built yet.
fn op_of(op: &Value) -> Option<EditOp> {
    let f = |k: &str| op[k].as_f64();
    let key = op["key"].as_str().map(String::from);
    match op["type"].as_str().unwrap() {
        "SetRect" => Some(EditOp::SetRect { key: key?, x: f("x")?, y: f("y")?, w: f("w"), h: f("h") }),
        "SetGroupPos" => Some(EditOp::SetRect { key: key?, x: f("x")?, y: f("y")?, w: None, h: None }),
        "Unpin" => Some(EditOp::Unpin { key: key? }),
        "UnpinAll" => Some(EditOp::UnpinAll),
        "Declare" => Some(EditOp::Declare { id: op["id"].as_str()?.into(), x: f("x")?, y: f("y")? }),
        _ => None,
    }
}

#[test]
fn edits_produce_their_facts() {
    let mut failures = Vec::new();
    for path in files("edits", "json") {
        let case = read_json(&path);
        let src = fs::read_to_string(fixtures_dir().join(case["source"].as_str().unwrap())).unwrap();
        let result = if case["op"]["type"] == "Rename" {
            let name = |k: &str| case["op"][k].as_str().unwrap();
            rename_symbol(&src, name("from"), name("to")).map_err(|e| e.to_string())
        } else {
            let Some(op) = op_of(&case["op"]) else { continue };
            edit(&src, &op).map_err(|e| e.to_string())
        };
        let edited = match result {
            Ok(edits) => apply(&src, &edits),
            // A refused edit leaves the source as it was, which is what such a fixture expects.
            Err(_) if case["expect"]["sourceUnchanged"] == true => src.clone(),
            Err(e) => {
                failures.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        let actual = facts(&edited);
        let expect = &case["expect"];
        let mut problems = Vec::new();
        check_items("node", &expect["nodes"], &actual["nodes"], false, &mut problems);
        check_items("group", &expect["groups"], &actual["groups"], false, &mut problems);
        check_edges(&expect["edges"], &actual["edges"], false, &mut problems);
        for needle in arr(&expect["sourceContains"]).iter().filter_map(Value::as_str) {
            if !edited.contains(needle) {
                problems.push(format!("source lost {needle:?}"));
            }
        }
        for needle in arr(&expect["sourceLacks"]).iter().filter_map(Value::as_str) {
            if edited.contains(needle) {
                problems.push(format!("source still has {needle:?}"));
            }
        }
        if expect["sourceUnchanged"] == true && edited != src {
            problems.push("source changed".into());
        }
        if !actual["errors"].as_array().unwrap().is_empty() {
            problems.push(format!("edit produced errors {}", actual["errors"]));
        }
        if !problems.is_empty() {
            failures.push(format!("{}:\n  {}\n--- edited source ---\n{edited}", path.display(), problems.join("\n  ")));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

// ---------------------------------------------------------------------------
// Layout invariants

#[test]
fn layouts_never_overlap_nodes() {
    let mut problems = Vec::new();
    for dir in ["diagrams", "scale"] {
        for path in files(dir, "trd") {
            let s = scene(&fs::read_to_string(&path).unwrap(), &SceneOpts::default());
            let nodes: Vec<&Item> = s.items.iter().filter(|i| i.role == Role::Node && !i.locked).collect();
            for (i, a) in nodes.iter().enumerate() {
                for b in &nodes[i + 1..] {
                    if a.rect.overlaps(&b.rect) {
                        problems.push(format!("{}: {} overlaps {}", path.display(), a.key, b.key));
                    }
                }
            }
        }
    }
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}

#[test]
fn a_pin_draws_like_the_edit_it_becomes() {
    let src = fs::read_to_string(fixtures_dir().join("diagrams/positions-and-sizes.trd")).unwrap();
    let pinned = scene(&src, &SceneOpts { pins: vec![trident_core::Pin { key: "Free".into(), x: 400.0, y: 300.0, w: None, h: None }] });
    let op = EditOp::SetRect { key: "Free".into(), x: 400.0, y: 300.0, w: None, h: None };
    let edited = apply(&src, &edit(&src, &op).unwrap());
    assert_eq!(pinned, scene(&edited, &SceneOpts::default()));
}
