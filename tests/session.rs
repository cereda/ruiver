// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests of the state of the interactive session.
//!
//! The session holds the program, the strategy and the flags of a session, and
//! it answers the commands with the lines they print. The expectations are the
//! ones of the reference implementation, whose session was read from its own
//! source and whose transcript was read from the reference binary.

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
    session.load(&path.to_string_lossy());
    session
}

#[test]
fn the_strategy_is_named_the_way_the_reference_implementation_names_it() {
    let mut session = loaded();
    assert_eq!(
        text_of(&session.set_strategy("first")),
        "strategy set to FIRST (maxIterations=100)"
    );
    assert_eq!(
        text_of(&session.set_strategy("all")),
        "strategy set to ALL (maxIterations=100)"
    );
    assert_eq!(
        text_of(&session.set_strategy("repeat max 5")),
        "strategy set to REPEAT (maxIterations=5)"
    );
}

#[test]
fn an_unknown_strategy_kind_is_reported() {
    let mut session = loaded();
    assert_eq!(
        text_of(&session.set_strategy("bogus")),
        "unknown strategy kind 'bogus' (use first/all/repeat)"
    );
}

#[test]
fn a_strategy_without_a_kind_is_reported() {
    let mut session = loaded();
    assert_eq!(
        text_of(&session.set_strategy("")),
        "usage: :strategy <first|all|repeat [max N]>"
    );
}

#[test]
fn the_index_of_the_rules_follows_the_strategy() {
    let mut session = loaded();
    assert!(session.rule_index.is_some());
    let before = session.rule_index.as_ref().unwrap().len();
    session.set_strategy("first");
    let after = session.rule_index.as_ref().unwrap().len();
    assert_eq!(before, after);
    // The index holds one bucket per kind of subject.
    assert!(session.rule_index.as_ref().unwrap().contains_key("Pair"));
    assert!(session.rule_index.as_ref().unwrap().contains_key("Symbol"));
}

#[test]
fn a_load_clears_the_strategy_the_user_had_chosen() {
    let mut session = loaded();
    session.set_strategy("all");
    let path = program("simple");
    session.load(&path.to_string_lossy());
    let summary = session.summary().expect("the session holds a program");
    assert_eq!(
        summary.active_strategy.kind,
        quiver_rs::model::StrategyKind::First
    );
}

#[test]
fn a_recognition_without_a_program_is_reported() {
    let mut session = QuiverSession::new();
    assert_eq!(
        text_of(&session.recognize(Some("a"))),
        "no automaton/strategy loaded; use :load <file.quiver> first"
    );
}

#[test]
fn a_recognition_without_an_input_is_reported() {
    let mut session = loaded();
    assert_eq!(
        text_of(&session.recognize(None)),
        "the program declares no input; give one on the command line"
    );
}

#[test]
fn a_recognition_reports_its_verdict() {
    let mut session = loaded();
    assert_eq!(text_of(&session.recognize(Some("a a b b"))), "true");
    assert_eq!(text_of(&session.recognize(Some("a b"))), "false");
}

#[test]
fn the_reset_clears_the_state_of_the_session() {
    let mut session = loaded();
    assert_eq!(text_of(&session.reset()), "reset");
    assert!(session.program.is_none());
    assert!(session.rule_index.is_none());
    assert!(!session.trace);
    assert!(!session.nondet);
}

#[test]
fn the_second_recognition_sees_the_automaton_the_first_one_left_behind() {
    // The rules of `abn.quiver` rewrite the automaton as the run goes, and the
    // session keeps the result: the second input is recognized against the
    // automaton the first input left behind, and not against the automaton the
    // program declares.
    let mut session = loaded();
    assert_eq!(text_of(&session.recognize(Some("a a b b"))), "true");
    assert_eq!(text_of(&session.recognize(Some("a a b b"))), "false");
}

#[test]
fn a_load_restores_the_automaton_the_program_declares() {
    let mut session = loaded();
    assert_eq!(text_of(&session.recognize(Some("a a b b"))), "true");
    let path = program("abn");
    session.load(&path.to_string_lossy());
    assert_eq!(text_of(&session.recognize(Some("a a b b"))), "true");
}

#[test]
fn the_non_deterministic_recognition_leaves_the_automaton_untouched() {
    // Every path of the non-deterministic recognition works on a copy of the
    // automaton, so the automaton of the program is the same before and after
    // the run.
    let mut session = loaded();
    session.set_nondet(true);
    assert_eq!(text_of(&session.recognize(Some("a a b b"))), "true");
    assert_eq!(text_of(&session.recognize(Some("a a b b"))), "true");
}

#[test]
fn the_debug_session_leaves_the_automaton_it_rewrote() {
    // The debug session works on the automaton of the program itself, and the
    // program keeps the result when the debug session ends.
    let mut session = loaded();
    session.start_debug("a");
    session.debug_step();
    session.debug_continue();
    assert_eq!(text_of(&session.recognize(Some("a a b b"))), "false");
}

#[test]
fn leaving_the_debug_mode_keeps_the_automaton_it_rewrote() {
    let mut session = loaded();
    session.start_debug("a");
    session.debug_step();
    session.leave_debug();
    assert_eq!(text_of(&session.recognize(Some("a a b b"))), "false");
}

#[test]
fn the_summary_reports_the_automaton_the_debug_session_holds() {
    let mut session = loaded();
    let before = session.summary().expect("the session holds a program");
    session.start_debug("a");
    session.debug_step();
    let during = session.summary().expect("the session holds a program");
    assert_ne!(
        before.automaton.transitions, during.automaton.transitions,
        "the debug session rewrites the automaton of the program"
    );
}
