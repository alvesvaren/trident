# Fixtures

The acceptance corpus for Trident. `crates/core/tests/fixtures.rs` turns the scene and diagnostics for each file into the facts below and compares them. `crates/core/tests/layout_quality.rs` and `examples/layout_preview.rs` measure layouts on the same files.

## Layout

| Path | Contents |
|---|---|
| `diagrams/*.trd` | Valid diagrams. Each has a `.expect.json` with the full facts. |
| `errors/*.trd` | Diagrams with mistakes. Their expectations give the error lines and what still renders after recovery. |
| `edits/*.json` | One canvas or editor edit applied to a fixture, with the facts expected afterwards. |
| `layout/*.trd` | Diagrams that once laid out badly. `layout_quality.rs` holds each to the crossings, edges through boxes and fill it reached when it was fixed. |
| `scale/*.trd` | Generated diagrams with 20, 60 and 150 nodes, used for layout metrics and timing. |
| `baselines.json` | Layout metrics of the previous implementation. Its `fill` is the floor `layout_quality.rs` holds the layout to. |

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
- Node and group lists must match exactly by id. Each stated field must match, and unstated fields are not checked. Edges must match as a multiset. A field the file leaves out is not checked.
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

Operations: `SetRect { key, x, y, w?, h? }`, `SetGroupPos { key, x, y }`, `Unpin { key }`, `UnpinAll`, `Rename { from, to }` and `Declare { id, x, y }`. Coordinates are relative to the parent group. A rename that the server refuses, such as one onto an existing name, counts as leaving the source unchanged.
