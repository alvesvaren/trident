//! Positions in source text. The syntax tree uses byte spans; everything that leaves the core
//! uses LSP positions (0-based line, UTF-16 column), because that is what editors use.

use serde::{Deserialize, Serialize};

/// A byte range in the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub const fn empty(at: usize) -> Self {
        Self { start: at, end: at }
    }

    pub fn text<'a>(&self, src: &'a str) -> &'a str {
        &src[self.start..self.end]
    }

    pub fn contains(&self, offset: usize) -> bool {
        self.start <= offset && offset <= self.end
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Position {
    pub line: u32,
    /// UTF-16 code units from the start of the line.
    pub character: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Range {
    pub start: Position,
    pub end: Position,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct TextEdit {
    pub range: Range,
    pub new_text: String,
}

/// Converts between byte offsets and LSP positions.
#[derive(Debug, Clone)]
pub struct LineIndex<'a> {
    src: &'a str,
    line_starts: Vec<usize>,
}

impl<'a> LineIndex<'a> {
    pub fn new(src: &'a str) -> Self {
        let line_starts = std::iter::once(0).chain(src.match_indices('\n').map(|(i, _)| i + 1)).collect();
        Self { src, line_starts }
    }

    pub fn position(&self, offset: usize) -> Position {
        let line = self.line_starts.partition_point(|&s| s <= offset) - 1;
        let start = self.line_starts[line];
        let character = self.src[start..offset].encode_utf16().count();
        Position { line: line as u32, character: character as u32 }
    }

    pub fn range(&self, span: Span) -> Range {
        Range { start: self.position(span.start), end: self.position(span.end) }
    }

    /// The byte offset of a position, clamped to the end of its line.
    pub fn offset(&self, pos: Position) -> usize {
        let Some(&start) = self.line_starts.get(pos.line as usize) else {
            return self.src.len();
        };
        let line = &self.src[start..self.line_end(start)];
        let mut units = 0;
        for (i, ch) in line.char_indices() {
            if units >= pos.character as usize {
                return start + i;
            }
            units += ch.len_utf16();
        }
        start + line.len()
    }

    /// 1-based line number of an offset, for messages.
    pub fn line_number(&self, offset: usize) -> usize {
        self.position(offset).line as usize + 1
    }

    /// The byte offset where a line starts, or the end of the source past the last line.
    pub fn line_start(&self, line: usize) -> usize {
        self.line_starts.get(line).copied().unwrap_or(self.src.len())
    }

    fn line_end(&self, start: usize) -> usize {
        self.src[start..].find('\n').map_or(self.src.len(), |i| start + i)
    }

    pub fn edit(&self, span: Span, new_text: impl Into<String>) -> TextEdit {
        TextEdit { range: self.range(span), new_text: new_text.into() }
    }
}

/// Applies edits that do not overlap and returns the new text.
pub fn apply_edits(src: &str, edits: &[TextEdit]) -> String {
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

/// Whole lines of the old text, by index, and the text that replaces them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineHunk {
    pub lines: std::ops::Range<usize>,
    pub text: String,
}

/// The smallest set of whole-line replacements that turns `old` into `new`. Lines keep their
/// line break, so a missing final newline counts as a difference.
pub fn line_diff(old: &str, new: &str) -> Vec<LineHunk> {
    let a: Vec<&str> = old.split_inclusive('\n').collect();
    let b: Vec<&str> = new.split_inclusive('\n').collect();
    let prefix = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suffix = a[prefix..].iter().rev().zip(b[prefix..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[prefix..a.len() - suffix], &b[prefix..b.len() - suffix]);
    if a.is_empty() && b.is_empty() {
        return Vec::new();
    }
    let hunk = |ai: std::ops::Range<usize>, bi: std::ops::Range<usize>| LineHunk {
        lines: prefix + ai.start..prefix + ai.end,
        text: b[bi].concat(),
    };
    // Past this size the table is not worth building: replace the whole middle.
    if a.len().saturating_mul(b.len()) > 4_000_000 {
        return vec![hunk(0..a.len(), 0..b.len())];
    }
    // lcs[i][j] is the length of the longest common subsequence of a[i..] and b[j..].
    let w = b.len() + 1;
    let mut lcs = vec![0u32; (a.len() + 1) * w];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i * w + j] = if a[i] == b[j] { lcs[(i + 1) * w + j + 1] + 1 } else { lcs[(i + 1) * w + j].max(lcs[i * w + j + 1]) };
        }
    }
    let mut hunks = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            i += 1;
            j += 1;
            continue;
        }
        let (si, sj) = (i, j);
        while (i < a.len() || j < b.len()) && !(i < a.len() && j < b.len() && a[i] == b[j]) {
            if j == b.len() || (i < a.len() && lcs[(i + 1) * w + j] >= lcs[i * w + j + 1]) {
                i += 1;
            } else {
                j += 1;
            }
        }
        if i - si == j - sj {
            // Lines that change in place stay separate edits, so a caller can keep some of them.
            hunks.extend((0..i - si).map(|k| hunk(si + k..si + k + 1, sj + k..sj + k + 1)));
        } else {
            hunks.push(hunk(si..i, sj..j));
        }
    }
    hunks
}

/// `line_diff` as edits on `old`.
pub fn diff_edits(old: &str, new: &str) -> Vec<TextEdit> {
    let index = LineIndex::new(old);
    line_diff(old, new)
        .into_iter()
        .map(|h| index.edit(Span::new(index.line_start(h.lines.start), index.line_start(h.lines.end)), h.text))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_utf16_units() {
        let src = "a\nåé𝄞x\n";
        let idx = LineIndex::new(src);
        let x = src.find('x').unwrap();
        assert_eq!(idx.position(x), Position { line: 1, character: 4 });
        assert_eq!(idx.offset(Position { line: 1, character: 4 }), x);
        assert_eq!(idx.offset(Position { line: 1, character: 99 }), src.len() - 1);
    }

    #[test]
    fn line_diff_returns_only_the_changed_lines() {
        let old = "a\nb\nc\nd\ne\n";
        let new = "a\nB\nc\nd\n";
        let edits = diff_edits(old, new);
        assert_eq!(edits.len(), 2);
        assert_eq!(apply_edits(old, &edits), new);
        assert_eq!(edits[0].range.start, Position { line: 1, character: 0 });
        assert!(diff_edits(old, old).is_empty());
    }

    #[test]
    fn line_diff_handles_a_missing_final_newline() {
        let edits = diff_edits("a\nb", "a\nb\n");
        assert_eq!(apply_edits("a\nb", &edits), "a\nb\n");
    }
}
