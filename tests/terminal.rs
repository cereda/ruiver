// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests of the terminal layer of the interactive session.
//!
//! The terminal layer owns the line editing, the completion, the highlighting
//! and the history. The tests exercise the pieces that do not need a terminal:
//! the path of the history file, the policy of the history, the adapters of the
//! completion and of the highlighting, and the prompt.

use std::path::PathBuf;

use quiver_rs::completion::CompletionLane;
use quiver_rs::history::{HISTORY_FILE_SIZE, HISTORY_SIZE, QuiverHistory, parse_entry};
use quiver_rs::terminal::{QuiverCompleter, QuiverHighlighter, QuiverPrompt, history_file_path};
use reedline::{Completer, Highlighter, Prompt};

/// The lines of the history file.
fn lines_of(path: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .expect("the history file is there")
        .lines()
        .map(|line| line.to_string())
        .collect()
}

/// The directory of a test of the history.
///
/// Every test has its own directory, so that the tests do not fight over the
/// same file when they run at the same time.
fn history_dir(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("quiver-history-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("the directory is there");
    directory
}

#[test]
fn the_state_root_of_the_environment_names_the_history_file() {
    let root = std::env::temp_dir();
    let root = root.to_str().expect("the root is text");
    let path = history_file_path(Some(root), None).expect("there is a state root");
    assert_eq!(
        path,
        PathBuf::from(root).join("quiver").join("repl-history")
    );
}

#[test]
fn the_home_names_the_history_file_when_there_is_no_state_root() {
    let home = "home-of-the-user";
    let path = history_file_path(None, Some(home)).expect("there is a home");
    assert_eq!(
        path,
        PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("quiver")
            .join("repl-history")
    );
}

#[test]
fn a_state_root_that_is_not_absolute_is_ignored() {
    let home = "home-of-the-user";
    let path = history_file_path(Some("state"), Some(home)).expect("there is a home");
    assert_eq!(
        path,
        PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("quiver")
            .join("repl-history")
    );
}

#[test]
fn a_blank_state_root_is_ignored() {
    let home = "home-of-the-user";
    let path = history_file_path(Some("  "), Some(home)).expect("there is a home");
    assert_eq!(
        path,
        PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("quiver")
            .join("repl-history")
    );
}

#[test]
fn there_is_no_history_file_without_a_home() {
    assert_eq!(history_file_path(None, None), None);
    assert_eq!(history_file_path(Some("state"), None), None);
}

#[test]
fn the_history_keeps_the_lines_that_the_policy_accepts() {
    let history = QuiverHistory::new(10);
    assert!(history.accepts(":rules"));
    assert!(!history.accepts(""));
    assert!(!history.accepts("   "));
    assert!(!history.accepts(" :rules"));
}

#[test]
fn the_history_refuses_a_line_that_repeats_the_last_one() {
    let mut history = QuiverHistory::new(10);
    assert!(history.save_line(":rules"));
    assert!(!history.accepts(":rules"));
    assert!(history.save_line(":quit"));
    assert!(history.accepts(":rules"));
}

#[test]
fn the_history_forgets_the_oldest_line_when_it_is_full() {
    let mut history = QuiverHistory::new(2);
    for line in ["one", "two", "three"] {
        history.save_line(line);
    }
    assert_eq!(
        history.lines(),
        vec!["two".to_string(), "three".to_string()]
    );
}

#[test]
fn the_history_file_holds_the_time_of_every_line() {
    let directory = history_dir("time");
    let path = directory.join("repl-history");
    let _ = std::fs::remove_file(&path);
    {
        let mut history = QuiverHistory::with_file(10, path.clone()).expect("the history is there");
        history.save_line(":rules");
        history.write_to_disk().expect("the file is written");
    }
    let lines = lines_of(&path);
    assert_eq!(lines.len(), 1);
    let (timestamp, line) = parse_entry(&lines[0]);
    assert!(timestamp > 0, "the line carries the time it was entered");
    assert_eq!(line, ":rules");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_history_file_is_read_when_the_history_is_built() {
    let directory = history_dir("read");
    let path = directory.join("repl-history");
    std::fs::write(&path, "1700000000000::rules\n1700000000001:a b\n").expect("the file is there");
    let history = QuiverHistory::with_file(10, path.clone()).expect("the history is there");
    assert_eq!(
        history.lines(),
        vec![":rules".to_string(), "a b".to_string()]
    );
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_history_file_of_the_reference_implementation_is_read() {
    let directory = history_dir("reference");
    let path = directory.join("repl-history");
    std::fs::write(&path, "1700000000000::rules\n").expect("the file is there");
    let history = QuiverHistory::with_file(10, path.clone()).expect("the history is there");
    assert_eq!(history.lines(), vec![":rules".to_string()]);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_history_keeps_five_thousand_lines_and_the_file_keeps_ten_thousand() {
    assert_eq!(HISTORY_SIZE, 5_000);
    assert_eq!(HISTORY_FILE_SIZE, 10_000);
}

#[test]
fn the_prompt_shows_the_text_it_was_given() {
    let prompt = QuiverPrompt::new("quiver> ");
    assert_eq!(prompt.render_prompt_left(), "quiver> ");
}

#[test]
fn the_highlighter_leaves_the_line_alone_when_it_does_not_paint() {
    let highlighter = QuiverHighlighter::new(false);
    let text = highlighter.highlight(":rules", 6);
    assert_eq!(text.buffer.len(), 1);
    assert_eq!(text.buffer[0].1, ":rules");
}

#[test]
fn the_highlighter_paints_the_command_of_the_line() {
    let highlighter = QuiverHighlighter::new(true);
    let text = highlighter.highlight(":rules", 6);
    assert_eq!(text.buffer.len(), 1);
    assert_eq!(text.buffer[0].1, ":rules");
    assert_ne!(text.buffer[0].0, nu_ansi_term::Style::new());
}

#[test]
fn the_completer_answers_with_the_candidates_of_the_policy() {
    let mut completer = QuiverCompleter::new();
    let result = completer.complete(":ru", 3);
    let suggestions = result.suggestions();
    assert_eq!(suggestions.len(), 1);
    assert_eq!(suggestions[0].value, ":rules");
}

#[test]
fn the_completer_holds_the_symbols_of_the_program() {
    let mut completer = QuiverCompleter::new();
    let symbols = completer.symbols();
    symbols
        .lock()
        .expect("the lock is free")
        .extend(["ab".to_string(), "b".to_string()]);
    let result = completer.complete("a", 1);
    let suggestions = result.suggestions();
    assert_eq!(suggestions.len(), 1);
    assert_eq!(suggestions[0].value, "ab");
}

#[test]
fn the_completer_of_a_file_offers_the_files_of_the_directory() {
    let mut completer = QuiverCompleter::new();
    let result = completer.complete(":load tests/programs/si", 24);
    let suggestions = result.suggestions();
    assert!(
        suggestions
            .iter()
            .any(|suggestion| suggestion.value.ends_with("simple.quiver")),
        "the file is a candidate"
    );
}

#[test]
fn the_lane_of_a_completion_is_the_one_of_the_policy() {
    let mut completer = QuiverCompleter::new();
    let result = completer.complete(":load tests/", 11);
    assert!(!result.suggestions().is_empty());
    assert_eq!(
        quiver_rs::completion::completion_at(":load tests/", 11, &[]).lane,
        CompletionLane::File
    );
}
