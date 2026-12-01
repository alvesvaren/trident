//! Splits source into lines and each line into code and an optional trailing comment.
//! Every grammar in Trident is line-oriented, so recovery is a matter of moving to the next line.

use super::text::Span;

pub const COMMENT: &str = "%%";

#[derive(Debug, Clone, Copy)]
pub struct SourceLine<'a> {
    /// The whole line, without its line break.
    pub span: Span,
    /// The code before any comment, with surrounding whitespace trimmed.
    pub code: &'a str,
    pub code_span: Span,
    /// The `%%` comment, if the line has one.
    pub comment: Option<Span>,
    /// Leading whitespace of the line.
    pub indent: &'a str,
}

impl SourceLine<'_> {
    pub fn is_blank(&self) -> bool {
        self.code.is_empty() && self.comment.is_none()
    }

    pub fn is_comment_only(&self) -> bool {
        self.code.is_empty() && self.comment.is_some()
    }
}

pub fn split(src: &str) -> Vec<SourceLine<'_>> {
    let mut out = Vec::new();
    let mut start = 0;
    for raw in src.split_inclusive('\n') {
        let text = raw.trim_end_matches('\n').trim_end_matches('\r');
        out.push(split_line(src, start, text));
        start += raw.len();
    }
    out
}

fn split_line<'a>(src: &'a str, start: usize, text: &'a str) -> SourceLine<'a> {
    let comment_at = comment_start(text);
    let before = &text[..comment_at.unwrap_or(text.len())];
    let indent_len = before.len() - before.trim_start().len();
    let code = before.trim();
    let code_start = start + indent_len;
    let line_indent = &text[..text.len() - text.trim_start().len()];
    SourceLine {
        span: Span::new(start, start + text.len()),
        code: &src[code_start..code_start + code.len()],
        code_span: Span::new(code_start, code_start + code.len()),
        comment: comment_at.map(|c| Span::new(start + c, start + text.len())),
        indent: line_indent,
    }
}

/// Where a `%%` comment starts, ignoring `%%` inside a quoted label.
fn comment_start(text: &str) -> Option<usize> {
    let mut in_quotes = false;
    let bytes = text.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'"' => in_quotes = !in_quotes,
            b'%' if !in_quotes && bytes.get(i + 1) == Some(&b'%') => return Some(i),
            _ => {}
        }
    }
    None
}

/// A whitespace-separated token with its span.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token<'a> {
    pub text: &'a str,
    pub span: Span,
}

/// Splits code into tokens at whitespace, keeping a quoted string as one token.
pub fn tokens(code: &str, base: usize) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let mut chars = code.char_indices().peekable();
    while let Some(&(start, ch)) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        let mut end = start;
        let mut in_quotes = false;
        while let Some(&(i, c)) = chars.peek() {
            if c.is_whitespace() && !in_quotes {
                break;
            }
            if c == '"' {
                in_quotes = !in_quotes;
            }
            end = i + c.len_utf8();
            chars.next();
        }
        out.push(Token { text: &code[start..end], span: Span::new(base + start, base + end) });
    }
    out
}

pub fn is_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_') && chars.all(|c| c.is_alphanumeric() || c == '_')
}

/// Levenshtein distance, for "did you mean" suggestions.
pub fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, &cb) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(ca != cb)).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_code_from_trailing_comments() {
        let src = "  class B   %% note\r\nA --> B : \"50%% off\" %% real\n";
        let lines = split(src);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].code, "class B");
        assert_eq!(lines[0].indent, "  ");
        assert_eq!(lines[0].comment.unwrap().text(src), "%% note");
        assert_eq!(lines[1].code, "A --> B : \"50%% off\"");
        assert_eq!(lines[1].comment.unwrap().text(src), "%% real");
    }

    #[test]
    fn tokens_keep_quoted_strings_whole() {
        let toks: Vec<&str> = tokens("class Order \"Customer order\" {", 0).iter().map(|t| t.text).collect();
        assert_eq!(toks, ["class", "Order", "\"Customer order\"", "{"]);
    }

    #[test]
    fn edit_distance_counts_single_edits() {
        assert_eq!(edit_distance("clas", "class"), 1);
        assert_eq!(edit_distance("ckass", "class"), 1);
        assert_eq!(edit_distance("node", "class"), 5);
    }
}
