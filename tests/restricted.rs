// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests of the terms whose meaning the language reserves.
//!
//! Two terms have a restricted meaning: the reserved word `epsilon`, which
//! denotes the internal marker or a state, and the generator `fresh-state()`,
//! which mints a new state and is therefore no pattern. The expectations are
//! the ones of the reference implementation, whose wording was read from its
//! own source.

mod common;

use common::program;
use quiver_rs::parser::parse_source;

/// The message the reference implementation reports for the reserved word.
const RESERVED_EPSILON: &str =
    "epsilon is reserved: it denotes the internal transition; write \"epsilon\" for the symbol";

/// The message the reference implementation reports for the generator.
const RESERVED_FRESH_STATE: &str =
    "fresh-state() is a generator: it mints a new state, so it may not be used as a pattern";

/// The header of a program that accepts the symbol `a`.
const HEADER: &str = "\
@fsm => {
  start => q0
  accepting => $seq [ q1 ]
  mapping => {
    (q0, a) -> (q1, 0)
  }
}
";

/// Parses a program and returns the message of its failure.
fn failure_of(source: &str) -> String {
    match parse_source(source) {
        Ok(_) => panic!("the program must be refused"),
        Err(error) => error.message,
    }
}

#[test]
fn the_reserved_word_is_refused_as_the_pattern_of_a_rule() {
    let source = format!("{HEADER}\nepsilon => {{\n  _ => (q0, a) -> (q1, 0)\n}}\n");
    assert_eq!(failure_of(&source), RESERVED_EPSILON);
}

#[test]
fn the_reserved_word_is_refused_in_the_value_of_a_transition() {
    let source = "\
@fsm => {
  start => q0
  accepting => $seq [ q1 ]
  mapping => {
    (q0, a) -> (q1, epsilon)
  }
}
";
    assert_eq!(failure_of(source), RESERVED_EPSILON);
}

#[test]
fn the_reserved_word_is_refused_in_the_guard_of_a_rule() {
    let source = format!(
        "{HEADER}\n(q0, a) -> ($x, $n) when epsilon => {{\n  _ => (q0, a) -> (q1, 0)\n}}\n"
    );
    assert_eq!(failure_of(&source), RESERVED_EPSILON);
}

#[test]
fn the_reserved_word_is_refused_in_the_pattern_of_a_clause() {
    let source =
        format!("{HEADER}\n(q0, a) -> ($x, $n) => {{\n  epsilon => (q0, a) -> (q1, 0)\n}}\n");
    assert_eq!(failure_of(&source), RESERVED_EPSILON);
}

#[test]
fn the_reserved_word_is_the_symbol_of_a_transition() {
    // (the marker is legal in the symbol slot of a transition)
    let source = "\
@fsm => {
  start => q0
  accepting => $seq [ q1 ]
  mapping => {
    (q0, epsilon) -> (q1, 0)
  }
}
";
    assert!(parse_source(source).is_ok(), "the program must be accepted");
}

#[test]
fn a_state_may_be_named_after_the_reserved_word() {
    let path = program("state-epsilon");
    let source = std::fs::read_to_string(&path).expect("the program must be there");
    assert!(
        parse_source(&source).is_ok(),
        "the program must be accepted"
    );
}

#[test]
fn the_generator_is_refused_as_the_pattern_of_a_rule() {
    let source = format!("{HEADER}\nfresh-state() => {{\n  _ => (q0, a) -> (q1, 0)\n}}\n");
    assert_eq!(failure_of(&source), RESERVED_FRESH_STATE);
}

#[test]
fn the_generator_is_refused_in_the_pattern_of_a_clause() {
    let source =
        format!("{HEADER}\n(q0, a) -> ($x, $n) => {{\n  fresh-state() => (q0, a) -> (q1, 0)\n}}\n");
    assert_eq!(failure_of(&source), RESERVED_FRESH_STATE);
}

#[test]
fn the_generator_is_refused_in_the_pattern_of_a_sweep() {
    let source = format!(
        "{HEADER}\n(q0, a) -> ($x, $n) => {{\n  each fresh-state() => {{\n    _ => (q0, a) -> (q1, 0)\n  }}\n}}\n"
    );
    assert_eq!(failure_of(&source), RESERVED_FRESH_STATE);
}

#[test]
fn the_generator_is_legal_in_the_body_of_a_rule() {
    let source =
        format!("{HEADER}\n(q0, a) -> ($x, $n) => {{\n  _ => (q0, a) -> (fresh-state(), $n)\n}}\n");
    assert!(
        parse_source(&source).is_ok(),
        "the program must be accepted"
    );
}

#[test]
fn the_generator_is_legal_in_the_body_of_a_clause() {
    let source = format!(
        "{HEADER}\n(q0, a) -> ($x, $n) => {{\n  _ => {{ (q0, a) -> (fresh-state(), $n) }}\n}}\n"
    );
    assert!(
        parse_source(&source).is_ok(),
        "the program must be accepted"
    );
}

#[test]
fn the_failure_of_a_restricted_term_carries_no_position() {
    let source = format!("{HEADER}\nepsilon => {{\n  _ => (q0, a) -> (q1, 0)\n}}\n");
    let error = parse_source(&source).expect_err("the program must be refused");
    assert_eq!(error.line, 0);
    assert_eq!(error.column, 0);
}
