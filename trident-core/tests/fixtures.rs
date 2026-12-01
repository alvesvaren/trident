//! Pins this implementation against the shared corpus in `next/fixtures`.
//!
//! The expectations are implementation-neutral facts (see `next/fixtures/README.md`), so the
//! rewrite checks the same files through its own adapter. Run with `UPDATE_FIXTURES=1` to
//! regenerate the generated parts of `*.expect.json` and `baselines.json`.

use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const IMPL: &str = "old";
/// Layout metrics must reproduce exactly; this only absorbs float formatting.
const METRIC_TOLERANCE: f64 = 0.5;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../next/fixtures")
}

fn updating() -> bool {
    std::env::var_os("UPDATE_FIXTURES").is_some()
}

fn trd_files(dir: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(fixtures_dir().join(dir))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "trd"))
        .collect();
    files.sort();
    files
}

fn read_json(path: &Path) -> Option<Value> {
    fs::read_to_string(path).ok().map(|s| serde_json::from_str(&s).unwrap())
}

fn write_json(path: &Path, value: &Value) {
    fs::write(path, serde_json::to_string_pretty(value).unwrap() + "\n").unwrap();
}

fn compile(src: &str) -> Value {
    serde_json::from_str(&trident_core::compile_diagram(src)).unwrap()
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

// ---------------------------------------------------------------------------
// Old output -> neutral facts

fn arrow_heads() -> HashMap<String, (String, String, String)> {
    let registry: Value = serde_json::from_str(&trident_core::get_arrows()).unwrap();
    arr(&registry)
        .iter()
        .map(|a| {
            let head = a["head_style"].as_str().unwrap().to_string();
            let line = a["line_style"].as_str().unwrap().to_string();
            let is_left = a["is_left"].as_bool().unwrap();
            let none = "none".to_string();
            let (start, end) = if a["direction"] == "none" {
                (none.clone(), none)
            } else if head.starts_with("diamond") != is_left {
                (head, none)
            } else {
                (none, head)
            };
            (a["canonical_name"].as_str().unwrap().to_string(), (line, start, end))
        })
        .collect()
}

/// Styled text as neutral facts. Adjacent spans with the same style merge, so the facts do not
/// depend on how an implementation splits text.
fn spans(v: &Value) -> Value {
    let mut out: Vec<Map<String, Value>> = Vec::new();
    for s in arr(v) {
        let mut style = Map::new();
        if s["italic"] == true {
            style.insert("italic".into(), json!(true));
        }
        if s["dashed_underline"] == true {
            style.insert("underline".into(), json!("dashed"));
        } else if s["underline"] == true {
            style.insert("underline".into(), json!("solid"));
        }
        let text = s["text"].as_str().unwrap();
        match out.last_mut() {
            Some(last) if last.iter().filter(|(k, _)| *k != "text").eq(style.iter()) => {
                let merged = last["text"].as_str().unwrap().to_owned() + text;
                last.insert("text".into(), json!(merged));
            }
            _ => {
                let mut o = Map::new();
                o.insert("text".into(), json!(text));
                o.extend(style);
                out.push(o);
            }
        }
    }
    Value::Array(out.into_iter().map(Value::Object).collect())
}

fn node_facts(n: &Value) -> Value {
    let mods: Vec<&str> = arr(&n["modifiers"]).iter().filter_map(Value::as_str).collect();
    let has = |m: &str| mods.contains(&m);
    let shape = if n["kind"] == "class" {
        "class"
    } else if has("circle") {
        "ellipse"
    } else if has("diamond") {
        "diamond"
    } else if has("triangle") {
        "triangle"
    } else {
        "rect"
    };
    let border = if has("weak") || has("identifying") { "double" } else { "single" };

    let mut stereotypes = Vec::new();
    let mut title = Value::Null;
    let mut body = Vec::new();
    let mut title_rule_seen = false;
    for el in arr(&n["text_elements"]) {
        let data = &el["data"];
        match el["type"].as_str().unwrap() {
            "Stereotype" => stereotypes.extend(
                data["text"]
                    .as_str()
                    .unwrap()
                    .split(['«', '»', ' '])
                    .filter(|s| !s.is_empty())
                    .map(|s| json!(s)),
            ),
            "Title" => title = spans(&data["spans"]),
            "Separator" if !title_rule_seen => title_rule_seen = true,
            "Separator" => body.push(json!("---")),
            "BodyText" => body.push(spans(&data["spans"])),
            other => panic!("unknown text element {other}"),
        }
    }

    let b = &n["bounds"];
    let mut o = Map::new();
    o.insert("id".into(), n["id"].clone());
    o.insert("shape".into(), json!(shape));
    o.insert("border".into(), json!(border));
    if shape == "class" && !stereotypes.is_empty() {
        o.insert("stereotypes".into(), Value::Array(stereotypes));
    }
    o.insert("title".into(), title);
    if !body.is_empty() {
        o.insert("body".into(), Value::Array(body));
    }
    o.insert("implicit".into(), json!(n["explicit"] == false));
    o.insert("locked".into(), n["has_pos"].clone());
    if n["has_pos"] == true {
        let p = &n["parent_offset"];
        let x = b["x"].as_i64().unwrap() - p["x"].as_i64().unwrap();
        let y = b["y"].as_i64().unwrap() - p["y"].as_i64().unwrap();
        o.insert("pos".into(), json!({ "x": x, "y": y }));
    }
    o.insert("size".into(), json!({ "w": b["w"], "h": b["h"] }));
    Value::Object(o)
}

fn contains(outer: &Value, inner: &Value) -> bool {
    let v = |r: &Value, k: &str| r[k].as_i64().unwrap();
    v(inner, "x") >= v(outer, "x")
        && v(inner, "y") >= v(outer, "y")
        && v(inner, "x") + v(inner, "w") <= v(outer, "x") + v(outer, "w")
        && v(inner, "y") + v(inner, "h") <= v(outer, "y") + v(outer, "h")
}

fn facts(src: &str) -> Value {
    let out = compile(src);
    let heads = arrow_heads();

    let mut nodes: Vec<Value> = arr(&out["nodes"]).iter().map(node_facts).collect();
    nodes.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));

    let edges: Vec<Value> = arr(&out["edges"])
        .iter()
        .map(|e| {
            let (line, start, end) = &heads[e["arrow"].as_str().unwrap()];
            let mut o = json!({ "from": e["from"], "to": e["to"], "line": line, "start": start, "end": end });
            if let Some(label) = e["label"].as_str() {
                o["label"] = json!(label);
            }
            o
        })
        .collect();

    let groups: Vec<Value> = arr(&out["groups"])
        .iter()
        .map(|g| {
            let mut members: Vec<&str> = arr(&out["nodes"])
                .iter()
                .filter(|n| contains(&g["bounds"], &n["bounds"]))
                .map(|n| n["id"].as_str().unwrap())
                .collect();
            members.sort();
            json!({ "id": g["id"], "members": members })
        })
        .collect();

    let errors: Vec<Value> = out
        .get("error")
        .map(|e| vec![json!({ "line": e["line"] })])
        .unwrap_or_default();

    json!({ "nodes": nodes, "edges": edges, "groups": groups, "errors": errors })
}

// ---------------------------------------------------------------------------
// Comparison

fn by_id<'a>(list: &'a Value, id: &Value) -> Option<&'a Value> {
    arr(list).iter().find(|n| &n["id"] == id)
}

/// Every key the expectation states must match. Keys it leaves out are not checked.
fn check_partial(what: &str, expected: &Value, actual: &Value, problems: &mut Vec<String>) {
    for (k, v) in expected.as_object().unwrap() {
        if &actual[k] != v {
            problems.push(format!("{what}.{k}: expected {v}, got {}", actual[k]));
        }
    }
}

fn check_items(kind: &str, expected: &Value, actual: &Value, exact: bool, problems: &mut Vec<String>) {
    for e in arr(expected) {
        match by_id(actual, &e["id"]) {
            Some(a) => check_partial(&format!("{kind} {}", e["id"]), e, a, problems),
            None => problems.push(format!("missing {kind} {}", e["id"])),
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

fn skipped_fields(expect: &Value) -> Vec<String> {
    arr(&expect["skip"][IMPL]["fields"]).iter().filter_map(|f| f.as_str().map(String::from)).collect()
}

// ---------------------------------------------------------------------------
// Diagram fixtures

const FACT_FIELDS: [&str; 4] = ["nodes", "edges", "groups", "errors"];

/// Regenerates the generated fields of an existing expectation and keeps the hand-written
/// parts: `skip`, fields skipped for this implementation, fields the file leaves out, and node
/// `size` (stated only for nodes with `@width`/`@height`).
fn regenerate(previous: Option<Value>, mut generated: Value) -> Value {
    let prev = previous.unwrap_or_else(|| generated.clone());
    for n in generated["nodes"].as_array_mut().unwrap() {
        let keep_size = by_id(&prev["nodes"], &n["id"]).is_some_and(|p| p.get("size").is_some());
        if !keep_size {
            n.as_object_mut().unwrap().remove("size");
        }
    }
    let skipped = skipped_fields(&prev);
    let mut result = prev.clone();
    for f in FACT_FIELDS {
        if prev.get(f).is_some() && !skipped.iter().any(|s| s == f) {
            result[f] = generated[f].clone();
        }
    }
    result
}

fn check_diagram_dir(dir: &str) {
    let mut failures = Vec::new();
    for path in trd_files(dir) {
        let src = fs::read_to_string(&path).unwrap();
        let expect_path = path.with_extension("expect.json");
        let actual = facts(&src);
        let previous = read_json(&expect_path);

        if updating() {
            write_json(&expect_path, &regenerate(previous, actual));
            continue;
        }
        let Some(expect) = previous else {
            failures.push(format!("{}: no expectation, run with UPDATE_FIXTURES=1", path.display()));
            continue;
        };
        let skipped = skipped_fields(&expect);
        let checks = |f: &str| expect.get(f).is_some() && !skipped.iter().any(|s| s == f);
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
// Edit fixtures

fn apply(src: &str, op: &Value) -> String {
    let s = |k: &str| op[k].as_str().unwrap();
    let i = |k: &str| op[k].as_i64().map(|v| v as i32);
    match s("type") {
        "SetRect" => trident_core::update_class_geometry(
            src,
            s("key"),
            i("x").unwrap(),
            i("y").unwrap(),
            i("w").unwrap_or(-1),
            i("h").unwrap_or(-1),
        ),
        "SetGroupPos" => trident_core::update_group_pos(src, s("key"), 0, i("x").unwrap(), i("y").unwrap()),
        "Unpin" => trident_core::remove_class_pos(src, s("key")),
        "UnpinAll" => trident_core::remove_all_pos(src),
        "Rename" => trident_core::rename_symbol(src, s("from"), s("to")),
        "Declare" => trident_core::insert_implicit_node(src, s("id"), i("x").unwrap(), i("y").unwrap()),
        other => panic!("unknown op {other}"),
    }
}

#[test]
fn edits_produce_their_facts() {
    let dir = fixtures_dir().join("edits");
    let mut paths: Vec<PathBuf> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    paths.sort();
    let mut failures = Vec::new();
    for path in paths.into_iter().filter(|p| p.extension().is_some_and(|e| e == "json")) {
        let case = read_json(&path).unwrap();
        if case["skip"][IMPL].is_string() {
            continue;
        }
        let src = fs::read_to_string(fixtures_dir().join(case["source"].as_str().unwrap())).unwrap();
        let edited = apply(&src, &case["op"]);
        let actual = facts(&edited);
        let expect = &case["expect"];
        let mut problems = Vec::new();

        check_items("node", &expect["nodes"], &actual["nodes"], false, &mut problems);
        check_items("group", &expect["groups"], &actual["groups"], false, &mut problems);
        check_edges(&expect["edges"], &actual["edges"], false, &mut problems);
        for id in arr(&expect["absentNodes"]) {
            if by_id(&actual["nodes"], id).is_some() {
                problems.push(format!("node {id} should be gone"));
            }
        }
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
// Layout metrics

/// Length of the edge segment between the two box borders, along the line between centers.
fn visible_gap(a: &Value, b: &Value) -> f64 {
    let f = |r: &Value, k: &str| r[k].as_f64().unwrap();
    let (cax, cay) = (f(a, "x") + f(a, "w") / 2.0, f(a, "y") + f(a, "h") / 2.0);
    let (cbx, cby) = (f(b, "x") + f(b, "w") / 2.0, f(b, "y") + f(b, "h") / 2.0);
    let (dx, dy) = (cbx - cax, cby - cay);
    let len = dx.hypot(dy).max(1e-9);
    let (ux, uy) = (dx.abs() / len, dy.abs() / len);
    let exit = |r: &Value| {
        let tx = if ux > 1e-9 { f(r, "w") / 2.0 / ux } else { f64::INFINITY };
        let ty = if uy > 1e-9 { f(r, "h") / 2.0 / uy } else { f64::INFINITY };
        tx.min(ty)
    };
    len - exit(a) - exit(b)
}

fn overlaps(a: &Value, b: &Value) -> bool {
    let f = |r: &Value, k: &str| r[k].as_i64().unwrap();
    f(a, "x") < f(b, "x") + f(b, "w")
        && f(b, "x") < f(a, "x") + f(a, "w")
        && f(a, "y") < f(b, "y") + f(b, "h")
        && f(b, "y") < f(a, "y") + f(a, "h")
}

fn metrics(src: &str) -> Value {
    let out = compile(&trident_core::remove_all_pos(src));
    let nodes = arr(&out["nodes"]);
    let rect: HashMap<&str, &Value> = nodes.iter().map(|n| (n["id"].as_str().unwrap(), &n["bounds"])).collect();

    let mut gaps: Vec<f64> = arr(&out["edges"])
        .iter()
        .filter(|e| e["from"] != e["to"])
        .map(|e| visible_gap(rect[e["from"].as_str().unwrap()], rect[e["to"].as_str().unwrap()]))
        .collect();
    gaps.sort_by(f64::total_cmp);
    let pick = |q: f64| gaps.get(((gaps.len() as f64 - 1.0) * q).round() as usize).copied().unwrap_or(0.0);

    let mut overlap_count = 0;
    for (i, a) in nodes.iter().enumerate() {
        for b in &nodes[i + 1..] {
            overlap_count += usize::from(overlaps(&a["bounds"], &b["bounds"]));
        }
    }

    let f = |r: &Value, k: &str| r[k].as_f64().unwrap();
    let min_x = nodes.iter().map(|n| f(&n["bounds"], "x")).fold(f64::INFINITY, f64::min);
    let min_y = nodes.iter().map(|n| f(&n["bounds"], "y")).fold(f64::INFINITY, f64::min);
    let max_x = nodes.iter().map(|n| f(&n["bounds"], "x") + f(&n["bounds"], "w")).fold(f64::NEG_INFINITY, f64::max);
    let max_y = nodes.iter().map(|n| f(&n["bounds"], "y") + f(&n["bounds"], "h")).fold(f64::NEG_INFINITY, f64::max);
    let area: f64 = nodes.iter().map(|n| f(&n["bounds"], "w") * f(&n["bounds"], "h")).sum();
    let fill = if nodes.is_empty() { 0.0 } else { area / ((max_x - min_x) * (max_y - min_y)) };
    let round = |v: f64| (v * 100.0).round() / 100.0;

    json!({
        "nodes": nodes.len(),
        "edges": gaps.len(),
        "overlaps": overlap_count,
        "minGap": round(pick(0.0)),
        "p10Gap": round(pick(0.1)),
        "medianGap": round(pick(0.5)),
        "maxGap": round(pick(1.0)),
        "fill": round(fill),
    })
}

#[test]
fn layout_metrics_match_baselines() {
    let baseline_path = fixtures_dir().join("baselines.json");
    let mut current = Map::new();
    for dir in ["diagrams", "scale"] {
        for path in trd_files(dir) {
            let key = format!("{dir}/{}", path.file_name().unwrap().to_string_lossy());
            current.insert(key, metrics(&fs::read_to_string(&path).unwrap()));
        }
    }
    let current = Value::Object(current);
    if updating() {
        write_json(&baseline_path, &json!({ "implementation": IMPL, "unlocked": true, "metrics": current }));
        return;
    }
    let baseline = read_json(&baseline_path).expect("no baselines.json, run with UPDATE_FIXTURES=1");
    let mut problems = Vec::new();
    for (file, m) in current.as_object().unwrap() {
        let b = &baseline["metrics"][file];
        for (k, v) in m.as_object().unwrap() {
            let (v, bv) = (v.as_f64().unwrap(), b[k].as_f64().unwrap_or(f64::NAN));
            if (v - bv).abs() > METRIC_TOLERANCE || bv.is_nan() {
                problems.push(format!("{file} {k}: baseline {bv}, now {v}"));
            }
        }
    }
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}
