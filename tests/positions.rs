// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests of the positions the failures carry.
//!
//! A failure of the source points at the place that failed, and the position
//! is the one of the reference implementation: the structural tokens are
//! shared values there, and they carry no position of their own, so a failure
//! that points at one of them is reported at the origin. The absence of an
//! input is a failure of the run, and not a failure of the source: it carries
//! no position at all.

mod common;

use common::{program, source_of, symbols};
use quiver_rs::error::RuntimeError;
use quiver_rs::parser::parse_source;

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

/// Parses a program and returns the failure of the parse.
fn failure_of(source: &str) -> quiver_rs::error::QuiverError {
    parse_source(source).expect_err("the program must be refused")
}

#[test]
fn the_failure_of_the_lexer_carries_the_place_of_the_character() {
    let source = format!("{HEADER}\n# a comment\n  !\n");
    let error = failure_of(&source);
    assert_eq!(error.message, "Unexpected character '!'");
    assert_eq!(error.line, 10);
    assert_eq!(error.column, 3);
}

#[test]
fn the_failure_of_the_parser_carries_the_place_of_the_key() {
    let source = format!("{HEADER}\n@fsm => {{\n  xyzzy => q0\n}}\n");
    let error = failure_of(&source);
    assert_eq!(error.message, "Unknown FSM key 'xyzzy'");
    assert_eq!(error.line, 10);
    assert_eq!(error.column, 12);
}

#[test]
fn a_failure_that_points_at_a_structural_token_is_reported_at_the_origin() {
    // (the closing brace of the mapping is a structural token, and it carries
    //  no position of its own)
    let source = "\
@fsm => {
  start => q0
  accepting => $seq [ q1 ]
  mapping => {
    (q0, a)
  }
}
";
    let error = failure_of(source);
    assert_eq!(
        error.message,
        "Invalid FSM mapping: expected (state, symbol) -> (state, value)"
    );
    assert_eq!(error.line, 0);
    assert_eq!(error.column, 0);
}

#[test]
fn a_run_keeps_the_position_of_the_failure_of_the_source() {
    let path = program("error-bad-key");
    let (source, base) = source_of(&path);
    let error = quiver_rs::program::run_quiver(
        &source,
        None,
        false,
        quiver_rs::model::DEFAULT_MAX_STEPS,
        &base,
        Some(&path.to_string_lossy()),
        false,
    )
    .expect_err("the run must fail");
    match error {
        RuntimeError::Quiver {
            line,
            column,
            message,
        } => {
            assert_eq!(line, 4);
            assert_eq!(column, 12);
            assert_eq!(message, "Unknown FSM key 'xyzzy'");
        }
        other => panic!("the failure must carry the position of the source: {other}"),
    }
}

#[test]
fn the_absence_of_an_input_carries_no_position() {
    let path = program("error-bad-arithmetic");
    let (source, base) = source_of(&path);
    let error = quiver_rs::program::run_quiver(
        &source,
        None,
        false,
        quiver_rs::model::DEFAULT_MAX_STEPS,
        &base,
        Some(&path.to_string_lossy()),
        false,
    )
    .expect_err("the run must fail");
    assert!(
        matches!(error, RuntimeError::NoInput),
        "the absence of an input is a failure of its own: {error}"
    );
    assert_eq!(
        error.to_string(),
        "the program declares no input; give one on the command line"
    );
}

#[test]
fn a_run_over_an_input_recognizes_the_program() {
    // (the run that follows the failures above still works: the position of a
    //  failure never reaches the automaton)
    let path = program("simple");
    let (source, base) = source_of(&path);
    let input = symbols("a b");
    let verdict = quiver_rs::program::run_quiver(
        &source,
        Some(&input),
        false,
        quiver_rs::model::DEFAULT_MAX_STEPS,
        &base,
        Some(&path.to_string_lossy()),
        false,
    )
    .expect("the run must succeed");
    assert!(verdict, "the program must recognize the input");
}
