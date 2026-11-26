// SPDX-License-Identifier: GPL-3.0-or-later

//! The highlighting of the line being edited in the interactive session.
//!
//! The highlighting is a policy as well: [`highlight_spans`] takes the text of the
//! line and answers with the spans to paint, and the terminal layer paints them.
//!
//! The scanner scans the lines of the session, not the programs: a line is either a
//! command or an input, and the scanner paints the pieces it recognizes in either.
//!
//! The scanner knows five kinds of span:
//!
//! - the name of a command, which is the first word of a line that starts with a
//!   colon;
//! - a comment, which runs to the end of the line;
//! - a string literal;
//! - a reserved word of the language, that is, a word the lexer reserves;
//! - a number.

use crate::lexer::RESERVED_WORDS;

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
/// use quiver_rs::highlighting::{HighlightKind, highlight_spans};
///
/// let spans = highlight_spans(":rules");
/// assert_eq!(spans.len(), 1);
/// assert_eq!(spans[0].kind, HighlightKind::Command);
/// ```
pub fn highlight_spans(buffer: &str) -> Vec<HighlightSpan> {
    let mut spans = Vec::new();
    let mut i = 0;
    if buffer.starts_with(':') {
        let end = buffer.find(char::is_whitespace).unwrap_or(buffer.len());
        spans.push(HighlightSpan {
            start: 0,
            end,
            kind: HighlightKind::Command,
        });
        i = end;
    }
    while i < buffer.len() {
        let Some(c) = buffer[i..].chars().next() else {
            break;
        };
        match c {
            '#' => {
                spans.push(HighlightSpan {
                    start: i,
                    end: buffer.len(),
                    kind: HighlightKind::Comment,
                });
                i = buffer.len();
            }
            '"' => {
                let end = end_of_string(buffer, i);
                spans.push(HighlightSpan {
                    start: i,
                    end,
                    kind: HighlightKind::String,
                });
                i = end;
            }
            c if c.is_numeric() => {
                let end = end_of_number(buffer, i);
                spans.push(HighlightSpan {
                    start: i,
                    end,
                    kind: HighlightKind::Number,
                });
                i = end;
            }
            c if c.is_alphabetic() || c == '_' || c == '$' => {
                let end = end_of_word(buffer, i);
                if RESERVED_WORDS.contains(&&buffer[i..end]) {
                    spans.push(HighlightSpan {
                        start: i,
                        end,
                        kind: HighlightKind::Keyword,
                    });
                }
                i = end;
            }
            c => i += c.len_utf8(),
        }
    }
    spans
}

/// The end of a string literal.
///
/// The offset returned is the one past the closing quote, and the end of the line
/// when the literal is not closed.
fn end_of_string(buffer: &str, start: usize) -> usize {
    let mut i = start + 1;
    let bytes = buffer.as_bytes();
    while i < buffer.len() {
        match bytes[i] {
            b'\\' if i + 1 < buffer.len() => i += 2,
            b'"' => return i + 1,
            _ => i += 1,
        }
    }
    buffer.len()
}

/// The end of a number.
///
/// The offset returned is the one past the last digit.
fn end_of_number(buffer: &str, start: usize) -> usize {
    let mut i = start;
    for c in buffer[start..].chars() {
        if !c.is_numeric() {
            break;
        }
        i += c.len_utf8();
    }
    i
}

/// The end of a word.
///
/// The offset returned is the one past the last character of the word.
fn end_of_word(buffer: &str, start: usize) -> usize {
    let mut i = start;
    for c in buffer[start..].chars() {
        if !is_word_char(c) {
            break;
        }
        i += c.len_utf8();
    }
    i
}

/// True when a character may be part of a word.
///
/// The hyphen is one of them, because the primitives of the language spell
/// themselves with hyphens (`transitions-from`, and the like).
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$' || c == '-'
}
