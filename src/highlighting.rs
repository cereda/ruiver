// SPDX-License-Identifier: GPL-3.0-or-later

//! The highlighting of the line being edited in the interactive session.
//!
//! The highlighting is a policy as well: [`highlight_spans`] takes the text of the
//! line and answers with the spans to paint, and the terminal layer paints them.

/// The kind of a span of the line being edited, and the colour it is painted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighlightKind {
    /// The name of a command of the session.
    Command,

    /// A comment, which runs to the end of the line.
    Comment,

    /// A string literal.
    String,

    /// A keyword of the language or of the session.
    Keyword,

    /// A number.
    Number,
}

/// A span of the line being edited.
///
/// The span is a range of bytes of the buffer, and the ranges of two spans never
/// overlap.
#[derive(Debug, Clone)]
pub struct HighlightSpan {
    /// The offset of the first byte of the span.
    pub start: usize,

    /// The offset of the byte after the last byte of the span.
    pub end: usize,

    /// The kind of the span, and the colour it is painted with.
    pub kind: HighlightKind,
}

/// The spans of the line being edited that are painted.
///
/// The buffer is the whole text of the line, and the spans are given as byte
/// offsets into it.
///
/// # Examples
///
/// ```
/// let spans = quiver_rs::highlighting::highlight_spans(":help");
/// assert!(spans.is_empty());
/// ```
pub fn highlight_spans(_buffer: &str) -> Vec<HighlightSpan> {
    Vec::new()
}
