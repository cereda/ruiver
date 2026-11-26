// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests of the completion of the interactive session.
//!
//! The completion is a policy: the line and the place of the cursor decide
//! the lane of the completion and the candidates it offers. The expectations
//! are the ones of the reference implementation, whose policy was read from its
//! own source.

use quiver_rs::completion::{CompletionLane, completion_at, head_at, word_at};

/// The values of the candidates of a completion.
fn values_of(candidates: &[quiver_rs::completion::CompletionCandidate]) -> Vec<String> {
    candidates
        .iter()
        .map(|candidate| candidate.value.clone())
        .collect()
}

#[test]
fn the_word_at_the_cursor_is_the_run_of_non_blanks_that_ends_at_it() {
    assert_eq!(word_at(":load file.quiver", 5), ":load");
    assert_eq!(word_at(":load file.quiver", 17), "file.quiver");
    assert_eq!(word_at("a, b", 4), "b");
    assert_eq!(word_at("a, b", 0), "");
}

#[test]
fn the_head_is_the_text_before_the_cursor_without_its_leading_blanks() {
    assert_eq!(head_at("  :load file", 5), ":lo");
    assert_eq!(head_at("a b", 3), "a b");
    assert_eq!(head_at("", 0), "");
}

#[test]
fn a_line_that_names_a_command_completes_the_commands() {
    let completion = completion_at(":ru", 3, &[]);
    assert_eq!(completion.lane, CompletionLane::Command);
    assert_eq!(completion.word, ":ru");
    assert_eq!(values_of(&completion.candidates), vec![":rules"]);
}

#[test]
fn the_candidates_of_a_command_carry_the_help_of_the_command() {
    let completion = completion_at(":re", 3, &[]);
    assert_eq!(
        values_of(&completion.candidates),
        vec![":recognize", ":reset"]
    );
    assert_eq!(
        completion.candidates[0].description.as_deref(),
        Some("recognize input (print true/false)")
    );
    assert_eq!(
        completion.candidates[1].description.as_deref(),
        Some("clear all rules and the automaton")
    );
}

#[test]
fn the_aliases_of_a_command_are_candidates_as_well() {
    let completion = completion_at(":ex", 3, &[]);
    assert_eq!(values_of(&completion.candidates), vec![":exit"]);
}

#[test]
fn a_command_that_is_already_whole_offers_no_candidate() {
    let completion = completion_at(":rules", 6, &[]);
    assert_eq!(completion.lane, CompletionLane::Command);
    assert!(completion.candidates.is_empty());
}

#[test]
fn the_argument_of_the_strategy_command_completes_the_kinds_of_strategy() {
    let completion = completion_at(":strategy a", 11, &[]);
    assert_eq!(completion.lane, CompletionLane::Argument);
    assert_eq!(values_of(&completion.candidates), vec!["all"]);
}

#[test]
fn the_argument_of_the_trace_command_completes_the_flags() {
    let completion = completion_at(":trace o", 8, &[]);
    assert_eq!(completion.lane, CompletionLane::Argument);
    assert_eq!(values_of(&completion.candidates), vec!["on", "off"]);
}

#[test]
fn an_argument_that_is_already_given_is_not_completed() {
    let completion = completion_at(":strategy all o", 14, &[]);
    assert_eq!(completion.lane, CompletionLane::Argument);
    assert!(completion.candidates.is_empty());
}

#[test]
fn the_argument_of_the_load_command_is_a_file() {
    let completion = completion_at(":load pro", 9, &[]);
    assert_eq!(completion.lane, CompletionLane::File);
    assert!(completion.candidates.is_empty());
}

#[test]
fn the_argument_of_the_recognize_command_is_an_input() {
    let completion = completion_at(":recognize a", 12, &["ab".to_string(), "b".to_string()]);
    assert_eq!(completion.lane, CompletionLane::Input);
    assert_eq!(values_of(&completion.candidates), vec!["ab"]);
}

#[test]
fn a_line_that_names_no_command_completes_the_symbols_of_the_input() {
    let completion = completion_at("a", 1, &["ab".to_string(), "b".to_string()]);
    assert_eq!(completion.lane, CompletionLane::Input);
    assert_eq!(values_of(&completion.candidates), vec!["ab"]);
}

#[test]
fn the_commas_of_an_input_separate_the_symbols() {
    let completion = completion_at("a,b", 3, &["ba".to_string(), "b".to_string()]);
    assert_eq!(completion.lane, CompletionLane::Input);
    assert_eq!(values_of(&completion.candidates), vec!["a,ba"]);
}

#[test]
fn a_blank_separates_the_symbols_of_an_input() {
    let completion = completion_at("a, b", 4, &["ba".to_string(), "b".to_string()]);
    assert_eq!(completion.lane, CompletionLane::Input);
    assert_eq!(values_of(&completion.candidates), vec!["ba"]);
}

#[test]
fn a_line_without_a_candidate_offers_none() {
    let completion = completion_at(":zzz", 4, &[]);
    assert_eq!(completion.lane, CompletionLane::Command);
    assert!(completion.candidates.is_empty());
}
