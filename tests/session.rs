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

#[test]
fn the_symbols_of_the_program_are_the_ones_of_its_alphabet() {
    let mut session = loaded();
    assert_eq!(session.symbols(), ["a", "b"]);
    let path = program("symbols");
    session.load(&path.to_string_lossy());
    // The symbol named `golf` is plain, the symbol named `epsilon` is written
    // the way a program writes it, that is, quoted, and the internal marker is
    // not one of the symbols of the alphabet.
    assert_eq!(session.symbols(), ["\"epsilon\"", "golf"]);
}

#[test]
fn a_load_during_a_debug_session_leaves_the_debug_session_alone() {
    // The debug session works on the automaton of the program it started on,
    // and a load replaces the program: the debug session keeps the automaton
    // it holds, and the program that is loaded keeps its own.
    let mut session = loaded();
    session.start_debug("a");
    session.debug_step();
    let path = program("simple");
    session.load(&path.to_string_lossy());
    assert!(session.debugging(), "the debug session goes on");
    let during = session.summary().expect("the session holds a program");
    assert_eq!(
        during.automaton.transitions.len(),
        3,
        "the debug session keeps the automaton it rewrote"
    );
}

#[test]
fn a_load_during_a_debug_session_keeps_the_new_program_intact() {
    // The automaton of the debug session does not go back to the program when
    // the program was replaced in the meantime: the load gave the program an
    // automaton of its own.
    let mut session = loaded();
    session.start_debug("a");
    session.debug_step();
    let path = program("simple");
    session.load(&path.to_string_lossy());
    session.debug_continue();
    let after = session.summary().expect("the session holds a program");
    assert_eq!(
        after.automaton.transitions.len(),
        2,
        "the program keeps the automaton it was loaded with"
    );
}

#[test]
fn an_input_line_is_tokenized_by_the_lexer_of_the_language() {
    use quiver_rs::session::tokenize_input;

    assert_eq!(
        tokenize_input("a, b").unwrap(),
        vec!["a".to_string(), "b".to_string()]
    );
    assert_eq!(
        tokenize_input("a b").unwrap(),
        vec!["a".to_string(), "b".to_string()]
    );
    assert_eq!(tokenize_input("\"a b\"").unwrap(), vec!["a b".to_string()]);
    assert_eq!(tokenize_input("42").unwrap(), vec!["42".to_string()]);
    assert_eq!(
        tokenize_input("a # a comment").unwrap(),
        vec!["a".to_string()]
    );
    assert!(tokenize_input("").unwrap().is_empty());
}

#[test]
fn the_reserved_word_epsilon_is_refused_in_an_input_line() {
    use quiver_rs::session::tokenize_input;

    let failure = tokenize_input("epsilon").unwrap_err();
    assert_eq!(
        failure.to_string(),
        "line 1:col 1: epsilon is reserved: it denotes the internal transition; write \"epsilon\" for the symbol"
    );
}

#[test]
fn a_token_that_is_not_a_symbol_is_refused_in_an_input_line() {
    use quiver_rs::session::tokenize_input;

    let failure = tokenize_input("+").unwrap_err();
    assert_eq!(
        failure.to_string(),
        "line 0:col 0: Unexpected token in the input: Plus"
    );
}

#[test]
fn a_line_that_cannot_be_read_is_refused() {
    use quiver_rs::session::tokenize_input;

    let failure = tokenize_input("!").unwrap_err();
    assert_eq!(
        failure.to_string(),
        "line 1:col 1: Unexpected character '!'"
    );
}

#[test]
fn the_session_reports_a_line_that_is_not_a_symbol() {
    let mut session = loaded();
    assert_eq!(
        text_of(&session.recognize(Some("+"))),
        "error: line 0:col 0: Unexpected token in the input: Plus"
    );
}

#[test]
fn the_debug_commands_are_answered_while_a_debug_session_runs() {
    let mut session = loaded();
    let started = session.execute(":debug a b");
    assert_eq!(
        text_of(&started.lines),
        "debug mode started for 2 symbol(s)\nstate=q0 position=0"
    );
    assert!(session.debugging());

    let stepped = session.execute(":step");
    assert_eq!(
        text_of(&stepped.lines),
        "step position=1: state=q0\n  transition fired: q0"
    );

    let continued = session.execute(":continue");
    assert_eq!(text_of(&continued.lines), "run to completion: result=true");
    assert!(!session.debugging());
}

#[test]
fn an_unknown_debug_command_is_reported() {
    let mut session = loaded();
    session.execute(":debug a");
    let outcome = session.execute(":nope");
    assert_eq!(
        text_of(&outcome.lines),
        "unknown debug command; type :help for debug commands"
    );
}

#[test]
fn the_debug_help_names_the_commands_of_the_debug_mode() {
    let mut session = loaded();
    session.execute(":debug a");
    let outcome = session.execute(":help");
    let text = text_of(&outcome.lines);
    assert!(text.starts_with("Debug commands:\n"), "the help: {text}");
    assert!(
        text.contains("  :step            step one input symbol\n"),
        "the help: {text}"
    );
    assert!(
        text.contains("  :continue / :c   run to completion\n"),
        "the help: {text}"
    );
}

#[test]
fn the_step_command_turns_the_trace_on_for_the_run_alone() {
    let mut session = loaded();
    assert!(!session.trace);
    session.step("a");
    assert!(!session.trace, "the flag of the session is left as it was");
}
