# Fixtures

The shared acceptance corpus for Trident. The current crate (`trident-core/tests/fixtures.rs`) and the rewrite both check these files through their own adapter. An adapter turns its implementation's output into the neutral facts below and compares them.

To regenerate the generated parts of the expectations from the current crate:

```sh
cd trident-core && UPDATE_FIXTURES=1 cargo test --release --test fixtures
```

Regeneration keeps everything written by hand: `skip` blocks, fields skipped for that implementation, fields the file leaves out, and node `size`.

## Layout

| Path | Contents |
|---|---|
| `diagrams/*.trd` | Valid diagrams. Each has a `.expect.json` with the full facts. |
| `errors/*.trd` | Diagrams with mistakes. Their expectations describe the target behaviour: the error line, plus what still renders after recovery. |
| `edits/*.json` | One canvas or editor edit applied to a fixture, with the facts expected afterwards. |
| `scale/*.trd` | Generated diagrams with 20, 60 and 150 nodes, used only for layout metrics. |
| `baselines.json` | Layout metrics of the current implementation with every `@pos` removed. |

## Facts

```jsonc
{
  "nodes": [{
    "id": "Shape",
    "shape": "class",              // class | rect | ellipse | diamond | triangle
    "border": "single",            // single | double
    "stereotypes": ["abstract"],   // class shapes only, omitted when empty
    "title": [{ "text": "Shape", "italic": true }],
    "body": [[{ "text": "+ area(): number" }], "---"],  // "---" is a separator line
    "implicit": false,             // created by a relation, never declared
    "locked": true,                // has @pos
    "pos": { "x": 20, "y": 30 },   // locked nodes only, relative to the parent group
    "size": { "w": 300, "h": 120 } // only for nodes with @width/@height
  }],
  "edges": [{ "from": "A", "to": "B", "line": "solid", "start": "none", "end": "arrow", "label": "uses" }],
  "groups": [{ "id": "Model", "members": ["Account", "User"] }],  // named groups, all nodes inside
  "errors": [{ "line": 2 }]
}
```

- Text spans carry `italic: true` and `underline: "solid" | "dashed"` only when set. Adjacent spans with the same style merge.
- Heads are `none`, `arrow`, `rounded_arrow`, `triangle`, `diamond_filled` and `diamond_empty`. `start` is the `from` end.
- Node and group lists must match exactly by id. Each stated field must match, and unstated fields are not checked. Edges must match as a multiset.
- Only errors are facts. Warnings, such as an unknown `@layout`, are not.

## Edits

```jsonc
{
  "source": "diagrams/comments.trd",
  "op": { "type": "SetRect", "key": "B", "x": 300, "y": 40 },
  "expect": {
    "nodes": [{ "id": "B", "locked": true, "pos": { "x": 300, "y": 40 } }],  // partial
    "edges": [],            // must be present, others may exist
    "absentNodes": [],
    "sourceContains": ["%% trailing comment"],
    "sourceLacks": [],
    "sourceUnchanged": false
  }
}
```

Operations: `SetRect { key, x, y, w?, h? }`, `SetGroupPos { key, x, y }`, `Unpin { key }`, `UnpinAll`, `Rename { from, to }` and `Declare { id, x, y }`. Coordinates are relative to the parent group.

## Known breaks

A `skip` block names behaviour an implementation is known to get wrong, with the reason:

- In a diagram expectation, `"skip": { "old": { "fields": ["nodes"], "reason": "…" } }` skips those fields for that implementation.
- In an edit, `"skip": { "old": "…" }` skips the whole case.

The rewrite must pass every case with no `skip` entry of its own.

## Layout metrics

`baselines.json` records, per fixture, the node and edge counts and the overlapping node pairs. It also records the visible edge gap (shortest, 10th percentile, median, longest), measured between box borders along the line between centres. `fill` is the node area divided by the bounding box area. The current crate must reproduce these numbers exactly. The rewrite is held to thresholds instead:

- no overlaps
- a shortest gap at least the edge clearance
- a fill at least the baseline
