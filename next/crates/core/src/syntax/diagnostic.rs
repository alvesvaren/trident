use serde::Serialize;

use super::text::{LineIndex, Range, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// A problem found in the source. Codes are stable, so quick fixes and tests can match on them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
}

impl Diagnostic {
    pub fn error(span: Span, code: &'static str, message: impl Into<String>) -> Self {
        Self { span, severity: Severity::Error, code, message: message.into() }
    }

    pub fn warning(span: Span, code: &'static str, message: impl Into<String>) -> Self {
        Self { span, severity: Severity::Warning, code, message: message.into() }
    }

    pub fn info(span: Span, code: &'static str, message: impl Into<String>) -> Self {
        Self { span, severity: Severity::Info, code, message: message.into() }
    }

    pub fn located(&self, index: &LineIndex) -> LocatedDiagnostic {
        LocatedDiagnostic { range: index.range(self.span), severity: self.severity, code: self.code, message: self.message.clone() }
    }
}

/// A diagnostic with an editor range, as the core hands it out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct LocatedDiagnostic {
    pub range: Range,
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
}
