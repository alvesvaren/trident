/**
 * Tree-sitter grammar for Trident, for editors that highlight with Tree-sitter (Zed).
 *
 * It only has to be good enough for highlighting, brackets, indentation and the outline. The
 * language server (`trd lsp`) owns diagnostics and everything semantic, so the grammar accepts
 * a little more than Trident does rather than reporting errors of its own.
 */

/// <reference types="tree-sitter-cli/dsl" />
// @ts-check

// These lists come from crates/core/src/diagrams/class/vocab.rs. `cargo test` rewrites them, so
// change vocab.rs rather than editing them here. Arrows are longest first.
const KINDS = ["class", "interface", "enum", "struct", "record", "trait", "object", "node", "rectangle", "circle", "diamond", "triangle"];
const MODIFIERS = ["abstract", "static", "sealed", "final", "weak", "identifying"];
const ARROWS = ["--|>", "<|--", "..|>", "<|..", "-->", "<--", "--)", "(--", "..>", "<..", "*--", "--*", "o--", "--o", "---", ".."];

module.exports = grammar({
  name: "trident",

  extras: ($) => [/\s/, $.comment],

  word: ($) => $.identifier,

  rules: {
    source_file: ($) => repeat($._statement),

    _statement: ($) => choice($.header, $.directive, $.node_declaration, $.group, $.relation),

    header: (_) => "classDiagram",

    comment: (_) => token(seq("%%", /[^\n]*/)),

    node_declaration: ($) =>
      seq(
        repeat($.modifier),
        field("kind", $.kind),
        field("name", $.name),
        optional(field("label", $.string)),
        optional(field("body", $.node_body)),
      ),

    modifier: (_) => choice(...MODIFIERS),
    kind: (_) => choice(...KINDS),

    node_body: ($) => seq("{", repeat(choice($.directive, $.separator, $.member)), "}"),

    // `---` between members; the lexer prefers it to a `-` visibility marker as the longer match.
    separator: (_) => token(prec(2, /---+/)),

    member: ($) => seq(optional($.visibility), $.member_text),
    visibility: (_) => choice("+", "-", "#"),
    member_text: (_) => token(prec(-1, /[^\s%@{}+\-#][^\n%{}]*/)),

    group: ($) =>
      seq("group", optional(field("name", $.name)), optional(field("label", $.string)), field("body", $.group_body)),

    group_body: ($) => seq("{", repeat($._statement), "}"),

    relation: ($) =>
      seq(field("from", $.name), field("arrow", $.arrow), field("to", $.name), optional(seq(":", field("label", $.relation_label)))),

    arrow: (_) => choice(...ARROWS),
    relation_label: (_) => token(prec(-1, /[^\s%][^\n%]*/)),

    directive: ($) => seq(field("name", $.directive_name), optional(seq(":", field("value", $._directive_value)))),
    directive_name: (_) => /@[A-Za-z_]\w*/,
    _directive_value: ($) => choice($.point, $.number, $.identifier),
    point: ($) => seq("(", $.number, ",", $.number, ")"),
    number: (_) => /-?\d+(\.\d+)?/,

    // A name may carry markup (`*Shape*`, `__Config__`, `~~key~~`) around or inside it.
    name: (_) => /[*_~\\]*[A-Za-z0-9_][A-Za-z0-9_*~\\]*/,
    identifier: (_) => /[A-Za-z_][A-Za-z0-9_]*/,

    string: (_) => token(seq('"', /[^"\n]*/, '"')),
  },
});
