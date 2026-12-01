//! Navigation and rename, through the symbol table that name resolution builds.

use crate::syntax::lines::is_identifier;
use crate::syntax::text::{Position, Range, TextEdit};

use super::super::build::Symbol;
use super::super::vocab::NodeKind;
use super::Source;
use super::tokens::{self, What};

/// Why a rename was refused. The message is meant for the person typing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameError(pub String);

impl std::fmt::Display for RenameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RenameError {}

impl Source<'_> {
    /// The symbol whose name is under the cursor, with the name's range.
    fn symbol_at(&self, pos: Position) -> Option<(&Symbol, Range)> {
        let toks = tokens::tokens(self.src, &self.file);
        let tok = tokens::at(&toks, self.offset(pos))?;
        let What::Symbol(name) = tok.what else { return None };
        let symbol = self.built.symbols.iter().find(|s| s.name == name)?;
        Some((symbol, self.range(tok.span)))
    }
}

/// Where the name under the cursor is declared. Implicit nodes have no declaration.
pub fn definition(src: &str, pos: Position) -> Option<Range> {
    let s = Source::new(src);
    let (symbol, _) = s.symbol_at(pos)?;
    symbol.definition.map(|d| s.range(d))
}

/// Every use of the name under the cursor, the declaration first when it is included.
pub fn references(src: &str, pos: Position, include_declaration: bool) -> Vec<Range> {
    let s = Source::new(src);
    let Some((symbol, _)) = s.symbol_at(pos) else { return Vec::new() };
    let declaration = symbol.definition.filter(|_| include_declaration);
    declaration.iter().chain(&symbol.references).map(|&span| s.range(span)).collect()
}

/// The range and current name to offer for renaming, when the cursor is on a name.
pub fn prepare_rename(src: &str, pos: Position) -> Option<(Range, String)> {
    let s = Source::new(src);
    let (symbol, range) = s.symbol_at(pos)?;
    Some((range, symbol.name.clone()))
}

pub fn rename(src: &str, pos: Position, new_name: &str) -> Result<Vec<TextEdit>, RenameError> {
    let s = Source::new(src);
    let (symbol, _) = s.symbol_at(pos).ok_or_else(|| RenameError("Put the cursor on a node or group name to rename it.".into()))?;
    rename_symbol(src, &symbol.name, new_name)
}

/// Renames the declaration and every relation endpoint of `old`. Markup around the name, such
/// as `*Shape*`, stays because only the identifier is replaced.
pub fn rename_symbol(src: &str, old: &str, new: &str) -> Result<Vec<TextEdit>, RenameError> {
    let s = Source::new(src);
    let symbols = &s.built.symbols;
    let symbol = symbols.iter().find(|sym| sym.name == old).ok_or_else(|| RenameError(format!("Nothing is named `{old}`.")))?;
    if new == old {
        return Ok(Vec::new());
    }
    if !is_identifier(new) {
        return Err(RenameError(format!(
            "`{new}` is not a valid name. Use letters, digits and underscores, and do not start with a digit."
        )));
    }
    if NodeKind::from_keyword(new).is_some() || ["group", "classDiagram"].contains(&new) {
        return Err(RenameError(format!("`{new}` is a keyword, so it cannot be a name.")));
    }
    if symbols.iter().any(|sym| sym.name == new) {
        return Err(RenameError(format!("`{new}` is already declared.")));
    }
    Ok(symbol.definition.iter().chain(&symbol.references).map(|&span| s.index.edit(span, new)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "class *Shape* {\n    + area(): number\n}\nclass Circle\nCircle --|> Shape\nShape ..> Ghost\ngroup G {\n}\n";

    fn pos(line: u32, character: u32) -> Position {
        Position { line, character }
    }

    fn apply(src: &str, edits: &[TextEdit]) -> String {
        let index = crate::LineIndex::new(src);
        let mut spans: Vec<_> = edits.iter().map(|e| (index.offset(e.range.start), index.offset(e.range.end), &e.new_text)).collect();
        spans.sort_by_key(|s| std::cmp::Reverse(s.0));
        let mut out = src.to_string();
        for (start, end, text) in spans {
            out.replace_range(start..end, text);
        }
        out
    }

    #[test]
    fn definition_goes_from_a_use_to_the_declaration() {
        let def = definition(SRC, pos(4, 15)).unwrap();
        assert_eq!(def.start, pos(0, 7));
        assert_eq!(def.end, pos(0, 12));
        assert_eq!(definition(SRC, pos(5, 12)), None, "implicit nodes have no declaration");
        assert_eq!(definition(SRC, pos(1, 6)), None, "members are not names");
    }

    #[test]
    fn references_list_every_endpoint_and_optionally_the_declaration() {
        let all = references(SRC, pos(3, 7), true);
        assert_eq!(all.iter().map(|r| r.start).collect::<Vec<_>>(), [pos(3, 6), pos(4, 0)]);
        let uses = references(SRC, pos(0, 8), false);
        assert_eq!(uses.iter().map(|r| r.start.line).collect::<Vec<_>>(), [4, 5]);
        assert_eq!(references(SRC, pos(5, 14), true).len(), 1);
    }

    #[test]
    fn rename_changes_the_declaration_and_endpoints_and_keeps_markup() {
        let edits = rename(SRC, pos(5, 2), "Figure").unwrap();
        let out = apply(SRC, &edits);
        assert_eq!(out, SRC.replace("*Shape*", "*Figure*").replace("--|> Shape", "--|> Figure").replace("Shape ..>", "Figure ..>"));
        assert!(out.contains("+ area(): number"));
    }

    #[test]
    fn rename_leaves_words_that_only_look_like_the_name() {
        let src = "class A\nclass AB \"A label\"\nA --> AB %% A\n";
        let out = apply(src, &rename_symbol(src, "A", "Z").unwrap());
        assert_eq!(out, "class Z\nclass AB \"A label\"\nZ --> AB %% A\n");
    }

    #[test]
    fn rename_refuses_bad_names_with_a_message() {
        let err = |new: &str| rename_symbol(SRC, "Circle", new).unwrap_err().0;
        assert!(err("Shape").contains("already declared"));
        assert!(err("Ghost").contains("already declared"));
        assert!(err("two words").contains("not a valid name"));
        assert!(err("9lives").contains("not a valid name"));
        assert!(err("").contains("not a valid name"));
        assert!(err("class").contains("keyword"));
        assert!(rename_symbol(SRC, "Nope", "X").unwrap_err().0.contains("Nothing is named"));
        assert!(rename(SRC, pos(1, 6), "X").is_err());
    }

    #[test]
    fn renaming_to_the_same_name_changes_nothing() {
        assert_eq!(rename_symbol(SRC, "Circle", "Circle").unwrap(), vec![]);
    }

    #[test]
    fn prepare_rename_offers_the_name_under_the_cursor() {
        let (range, name) = prepare_rename(SRC, pos(0, 9)).unwrap();
        assert_eq!((name.as_str(), range.start, range.end), ("Shape", pos(0, 7), pos(0, 12)));
        assert_eq!(prepare_rename(SRC, pos(1, 6)), None);
    }
}
