// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests of the reports of the tool.
//!
//! The reports are the facts the tool shows about a program: the report of a
//! load, the report of the rules and the report of the `inspect` command. The
//! expectations are the ones of the reference implementation, whose reports were
//! read from its own source.

mod common;

use common::{example, program};
use quiver_rs::program::{inspect_report, load_program, load_report, rules_report, symbols_of};

/// The lines of a report, as a single string.
fn text_of(lines: &[quiver_rs::colour::ReportLine]) -> String {
    lines
        .iter()
        .map(|line| line.text.as_str())
        .collect::<Vec<&str>>()
        .join("\n")
}

/// Loads a program of the test suite and fails the test when it cannot.
fn loaded(name: &str) -> quiver_rs::program::ProgramSummary {
    let path = program(name);
    load_program(&path.to_string_lossy())
        .unwrap_or_else(|e| panic!("{name} could not be loaded: {}", e.detail))
}

#[test]
fn the_report_of_a_load_names_the_program_and_its_facts() {
    let path = example("abn");
    let summary = load_program(&path.to_string_lossy())
        .unwrap_or_else(|e| panic!("the example could not be loaded: {}", e.detail));
    let report = text_of(&load_report(&summary));
    assert!(
        report.starts_with(&format!("Loaded {}:", path.to_string_lossy())),
        "the report must name the program: {report}"
    );
    assert!(
        report.contains("rule(s)"),
        "the report must count the rules"
    );
    assert!(
        report.contains("strategy(ies)"),
        "the report must count the strategies"
    );
    assert!(
        report.contains("FSM: start=q0"),
        "the report must name the start state: {report}"
    );
    assert!(
        report.contains("mapping:"),
        "the report must count the transitions: {report}"
    );
    assert!(
        report.contains("input:"),
        "the report must report the input: {report}"
    );
}

#[test]
fn the_report_of_a_program_with_no_header_says_so() {
    let summary = loaded("no-fsm");
    let report = text_of(&load_report(&summary));
    assert!(
        report.contains("(no FSM header; recognition requires :load a file with @fsm)"),
        "the report must say that the program has no header: {report}"
    );
}

#[test]
fn the_report_of_the_rules_lists_the_active_strategy_and_the_shadowed_rules() {
    let summary = loaded("index-strategy");
    let report = text_of(&rules_report(&summary));
    assert!(
        report.contains("Loaded rules ("),
        "the report must count the rules of the active strategy: {report}"
    );
    assert!(
        report.contains("Active strategy: "),
        "the report must name the active strategy: {report}"
    );
    assert!(
        report.contains("Top-level rules ("),
        "the report must list the rules the strategy does not consult: {report}"
    );
}

#[test]
fn the_report_of_the_rules_of_a_program_with_no_rules_is_a_single_line() {
    let summary = loaded("no-fsm");
    let mut empty = summary.clone();
    empty.rules.clear();
    empty.active_strategy.rules.clear();
    let report = text_of(&rules_report(&empty));
    assert_eq!(report, "(no rules loaded)");
}

#[test]
fn the_report_of_the_inspection_holds_the_facts_of_the_header() {
    let path = example("abn");
    let summary = load_program(&path.to_string_lossy())
        .unwrap_or_else(|e| panic!("the example could not be loaded: {}", e.detail));
    let report = text_of(&inspect_report(&summary));
    let expected = format!(
        "Program: {}\n  \
         top-level rules: 5\n  \
         strategies: 0\n  \
         FSM: start=q0, accepting=q2\n    \
         states: q0, q1, q2\n    \
         alphabet: a, b\n    \
         transitions: 3\n  \
         input: (none declared; give one on the command line)\n  \
         active strategy: default (FIRST, 5 rules)\n  \
         rules:\n    \
         [0] (q0,a) -> ($x,$n) => {{ 3 clause(s) }}\n    \
         [1] (q0,b) -> ($x,1) => {{ 1 clause(s) }}\n    \
         [2] (q0,b) -> ($x,$n) => {{ 2 clause(s) }}\n    \
         [3] (q1,b) -> ($x,1) => {{ 1 clause(s) }}\n    \
         [4] (q1,b) -> ($x,$n) => {{ 1 clause(s) }}",
        path.to_string_lossy(),
    );
    assert_eq!(report, expected);
}

#[test]
fn the_report_of_the_inspection_lists_the_strategies_the_program_declares() {
    let summary = loaded("strategy");
    let report = text_of(&inspect_report(&summary));
    assert!(
        report.contains("  strategies:"),
        "the report must list the strategies: {report}"
    );
    assert!(
        report.contains("repeatTest (REPEAT, 1 rules)"),
        "the report must name the strategies: {report}"
    );
}

#[test]
fn the_report_of_the_inspection_names_the_rules_the_strategy_does_not_consult() {
    let summary = loaded("index-strategy");
    let report = text_of(&inspect_report(&summary));
    assert!(
        report.contains("  top-level rules (1), not consulted by the active strategy:"),
        "the report must list the shadowed rules: {report}"
    );
    assert!(
        report.contains("[0] (q9,z9) => { 1 clause(s) }"),
        "the report must show the shadowed rules: {report}"
    );
}

#[test]
fn the_symbols_of_an_automaton_are_the_alphabet_without_the_internal_marker() {
    let summary = loaded("epsilon-closure");
    let symbols = symbols_of(&summary.automaton);
    assert!(
        !symbols.iter().any(|s| s == "epsilon"),
        "the internal marker is not a symbol of the alphabet: {symbols:?}"
    );
    assert!(symbols.contains(&"a".to_string()));
}

#[test]
fn the_facts_of_the_header_of_a_program_with_no_header_are_empty() {
    let summary = loaded("no-fsm");
    assert!(!summary.header.present);
    assert!(summary.header.start.is_none());
    assert!(summary.header.accepting.is_empty());
    assert!(summary.header.states.is_empty());
    assert!(summary.header.alphabet.is_empty());
    assert_eq!(summary.header.transitions, 0);
    assert!(summary.header.input.is_none());
}

#[test]
fn the_facts_of_the_header_of_a_program_hold_its_automaton() {
    let summary = loaded("abn");
    assert!(summary.header.present);
    assert_eq!(summary.header.start.as_deref(), Some("q0"));
    assert_eq!(summary.header.accepting, vec!["q2".to_string()]);
    assert_eq!(
        summary.header.states,
        vec!["q0".to_string(), "q1".to_string(), "q2".to_string()]
    );
    assert_eq!(
        summary.header.alphabet,
        vec!["a".to_string(), "b".to_string()]
    );
    assert_eq!(summary.header.transitions, 3);
}
