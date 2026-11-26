// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests of the highlighting of the interactive session.
//!
//! The highlighting is a policy: the scanner of the line finds the spans it
//! paints, and the terminal layer paints them. The expectations are the ones of
//! the reference implementation, whose policy was read from its own source.

use quiver_rs::highlighting::{HighlightKind, highlight_spans};

/// The kinds of the spans of a line, in order.
fn kinds_of(buffer: &str) -> Vec<HighlightKind> {
    highlight_spans(buffer)
        .into_iter()
        .map(|span| span.kind)
        .collect()
}

#[test]
fn the_name_of_a_command_is_painted() {
    let spans = highlight_spans(":rules");
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].kind, HighlightKind::Command);
    assert_eq!(spans[0].start, 0);
    assert_eq!(spans[0].end, 6);
}

#[test]
fn the_name_of_a_command_stops_at_the_first_blank() {
    let spans = highlight_spans(":rules now");
    assert_eq!(spans[0].kind, HighlightKind::Command);
    assert_eq!(spans[0].end, 6);
}

#[test]
fn a_comment_runs_to_the_end_of_the_line() {
    let spans = highlight_spans("a # a comment");
    let comment = spans
        .iter()
        .find(|span| span.kind == HighlightKind::Comment)
        .expect("the comment is painted");
    assert_eq!(comment.start, 2);
    assert_eq!(comment.end, 13);
}

#[test]
fn a_string_literal_is_painted() {
    let spans = highlight_spans("\"a symbol\"");
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].kind, HighlightKind::String);
    assert_eq!(spans[0].start, 0);
    assert_eq!(spans[0].end, 10);
}

#[test]
fn a_string_literal_that_is_not_closed_runs_to_the_end_of_the_line() {
    let spans = highlight_spans("\"a symbol");
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].kind, HighlightKind::String);
    assert_eq!(spans[0].end, 9);
}

#[test]
fn a_number_is_painted() {
    let spans = highlight_spans("a 42 b");
    let number = spans
        .iter()
        .find(|span| span.kind == HighlightKind::Number)
        .expect("the number is painted");
    assert_eq!(number.start, 2);
    assert_eq!(number.end, 4);
}

#[test]
fn the_keywords_of_the_language_are_painted() {
    let spans = highlight_spans("when true");
    assert_eq!(
        kinds_of("when true"),
        vec![HighlightKind::Keyword, HighlightKind::Keyword]
    );
    assert_eq!(spans[0].start, 0);
    assert_eq!(spans[0].end, 4);
    assert_eq!(spans[1].start, 5);
    assert_eq!(spans[1].end, 9);
}

#[test]
fn the_hyphenated_primitives_are_painted() {
    assert_eq!(kinds_of("transitions-from"), vec![HighlightKind::Keyword]);
}

#[test]
fn the_word_epsilon_is_not_painted() {
    assert!(kinds_of("epsilon").is_empty());
}

#[test]
fn a_line_that_holds_nothing_to_paint_has_no_span() {
    assert!(highlight_spans("").is_empty());
    assert!(highlight_spans("a b").is_empty());
}

#[test]
fn the_spans_of_a_line_never_overlap() {
    let line = ":recognize 42 # when \"a\"";
    let spans = highlight_spans(line);
    let mut position = 0;
    for span in &spans {
        assert!(span.start >= position, "the spans overlap");
        assert!(span.end <= line.len(), "the span is out of the line");
        position = span.end;
    }
}
