// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests of the step-by-step recognizer and of the debug session.
//!
//! The expectations are the ones of the reference implementation: the transcript
//! of a debug session over the program `abn.quiver` was read from the reference
//! binary, command by command.

mod common;

use common::program;
use quiver_rs::session::QuiverSession;

/// The lines of a report, as a single string.
fn text_of(lines: &[quiver_rs::colour::ReportLine]) -> String {
    lines
        .iter()
        .map(|line| line.text.as_str())
        .collect::<Vec<&str>>()
        .join("\n")
}

/// A session that holds the program `abn.quiver`.
fn loaded() -> QuiverSession {
    let mut session = QuiverSession::new();
    let path = program("abn");
    let lines = session.load(&path.to_string_lossy());
    assert!(
        !text_of(&lines).contains("error"),
        "the program must load: {}",
        text_of(&lines)
    );
    session
}

#[test]
fn the_debug_mode_names_the_size_of_the_input_and_the_place_it_starts_at() {
    let mut session = loaded();
    let lines = session.start_debug("a a b");
    assert_eq!(
        text_of(&lines),
        "debug mode started for 3 symbol(s)\nstate=q0 position=0"
    );
    assert!(session.debugging());
}

#[test]
fn the_debug_mode_needs_a_program() {
    let mut session = QuiverSession::new();
    let lines = session.start_debug("a");
    assert_eq!(
        text_of(&lines),
        "no automaton/strategy loaded; use :load <file.quiver> first"
    );
    assert!(!session.debugging());
}

#[test]
fn one_step_consumes_one_symbol_and_reports_the_state_it_reaches() {
    let mut session = loaded();
    session.start_debug("a a b");
    let lines = session.debug_step();
    assert_eq!(
        text_of(&lines),
        "step position=1: state=q0\n  transition fired: q0"
    );
}

#[test]
fn the_steps_of_the_debug_mode_follow_the_reference_implementation() {
    let mut session = loaded();
    session.start_debug("a a b");
    session.debug_step();
    session.debug_step();
    let lines = session.debug_inspect();
    let text = text_of(&lines);
    assert!(text.starts_with("input: a, a, b\n"), "the report: {text}");
    assert!(
        text.contains("position: 2 / 3\nstate: q0\nfinished: false\nresult: null\n"),
        "the report: {text}"
    );
    assert!(
        text.contains("automaton states: q0,q1,q2\naccepting: q2\n"),
        "the report: {text}"
    );
    assert!(text.contains("transitions (3):\n"), "the report: {text}");
    assert!(
        text.contains("  (q0, a) -> (q0, 2)\n"),
        "the report: {text}"
    );
}

#[test]
fn a_rejected_symbol_reports_the_rejection() {
    let mut session = loaded();
    session.start_debug("z");
    let lines = session.debug_step();
    assert_eq!(
        text_of(&lines),
        "step position=0: state=q0\n  \
         transition fired: none (rejected)\n  \
         result: false (no transition for current symbol)"
    );
    assert!(session.debugging());
}

#[test]
fn the_debug_mode_runs_to_completion_and_leaves_the_mode() {
    let mut session = loaded();
    session.start_debug("a a b");
    let lines = session.debug_continue();
    assert_eq!(text_of(&lines), "run to completion: result=false");
    assert!(!session.debugging());
}

#[test]
fn the_debug_mode_may_be_left_before_it_finishes() {
    let mut session = loaded();
    session.start_debug("a a b");
    let lines = session.leave_debug();
    assert_eq!(text_of(&lines), "leaving debug mode");
    assert!(!session.debugging());
    assert!(session.debug_step().is_empty());
    assert!(session.debug_inspect().is_empty());
    assert!(session.debug_continue().is_empty());
}

#[test]
fn the_recognizer_walks_the_input_one_symbol_at_a_time() {
    use num_bigint::BigInt;
    use quiver_rs::interpreter::Recognizer;
    use quiver_rs::model::{Automaton, Value};

    let mut automaton = Automaton::new("q0");
    automaton.add_transition_symbol("q0", "a", "q1", Value::IntVal { n: BigInt::from(0) });
    let mut recognizer = Recognizer::new(automaton, None, false, 100, None);
    recognizer.input = vec!["a".to_string()];
    assert_eq!(recognizer.position, 0);
    let outcome = recognizer.step().unwrap().expect("the step must happen");
    assert_eq!(outcome.next_state.as_deref(), Some("q1"));
    assert_eq!(recognizer.position, 1);
    assert_eq!(recognizer.state, "q1");
    assert!(!recognizer.finished);
    // The input is over: the recognizer does not step any more.
    assert!(recognizer.step().unwrap().is_none());
}

#[test]
fn the_recognizer_finishes_when_a_symbol_has_no_transition() {
    use quiver_rs::interpreter::Recognizer;
    use quiver_rs::model::Automaton;

    let mut recognizer = Recognizer::new(Automaton::new("q0"), None, false, 100, None);
    recognizer.input = vec!["a".to_string()];
    let outcome = recognizer.step().unwrap().expect("the step must happen");
    assert_eq!(outcome.next_state, None);
    assert!(recognizer.finished);
    assert_eq!(recognizer.result, Some(false));
}

#[test]
fn a_rule_that_fails_reaches_the_command_line() {
    let path = program("error-bad-arithmetic");
    let outcome = common::run(&path, "a");
    let failure = outcome.expect_err("the run must fail");
    assert_eq!(
        failure,
        "line 0:col 0: Expected a integer value, got symbol"
    );
}
