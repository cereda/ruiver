// SPDX-License-Identifier: GPL-3.0-or-later

//! Syntax highlighting for the interactive REPL.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighlightKind {
    Command,
    Comment,
    String,
    Keyword,
    Number,
}

#[derive(Debug, Clone)]
pub struct HighlightSpan {
    pub start: usize,
    pub end: usize,
    pub kind: HighlightKind,
}

pub fn highlight_spans(_buffer: &str) -> Vec<HighlightSpan> {
    Vec::new()
}
