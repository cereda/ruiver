// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests of the facade of the interactive session.
//!
//! The facade owns the session and the registry of the commands, and it
//! answers every line with the lines to print. The expectations are the ones of
//! the reference implementation, whose facade was read from its own source and
//! whose transcript was read from the reference binary.

mod common;

use common::program;
use quiver_rs::repl::{
    DEBUG_COMMANDS, QuiverRepl, REPL_COMMANDS, ReplResult, command_argument_of, command_name_of,
    debug_help, find_command, repl_help,
};
use quiver_rs::session::QuiverSession;

/// The lines of a report, as a single string.
fn text_of(lines: &[quiver_rs::colour::ReportLine]) -> String {
    lines
        .iter()
        .map(|line| line.text.as_str())
        .collect::<Vec<&str>>()
        .join("\n")
}

/// A REPL that holds the program `abn.quiver`.
fn loaded() -> QuiverRepl {
    let mut session = QuiverSession::new();
    let path = program("abn");
    session.load(&path.to_string_lossy());
    QuiverRepl::new(session)
}

#[test]
fn the_banner_is_the_one_of_the_reference_implementation() {
    let repl = QuiverRepl::new(QuiverSession::new());
    let banner = repl.banner();
    assert_eq!(
        text_of(&banner),
        "Quiver REPL: a term rewriting language for adaptive automata\n\
         Type :help for commands, :quit to exit.\n"
    );
}

#[test]
fn the_prompt_is_the_one_of_the_main_mode() {
    let repl = QuiverRepl::new(QuiverSession::new());
    assert_eq!(repl.prompt(), "quiver> ");
}

#[test]
fn the_prompt_is_the_one_of_the_debug_mode_while_a_debug_session_runs() {
    let mut repl = loaded();
    assert_eq!(repl.prompt(), "quiver> ");
    repl.execute(":debug a");
    assert!(repl.in_debug_mode());
    assert_eq!(repl.prompt(), "quiver-debug> ");
}

#[test]
fn the_quit_command_ends_the_session() {
    let mut repl = QuiverRepl::new(QuiverSession::new());
    let outcome = repl.execute(":quit");
    assert!(outcome.finished());
    assert_eq!(text_of(outcome.lines()), "goodbye");
}

#[test]
fn the_exit_alias_ends_the_session() {
    let mut repl = QuiverRepl::new(QuiverSession::new());
    let outcome = repl.execute(":exit");
    assert!(outcome.finished());
    assert_eq!(text_of(outcome.lines()), "goodbye");
}

#[test]
fn an_empty_line_prints_nothing() {
    let mut repl = QuiverRepl::new(QuiverSession::new());
    let outcome = repl.execute("   ");
    assert!(!outcome.finished());
    assert!(outcome.lines().is_empty());
}

#[test]
fn an_unknown_command_is_reported() {
    let mut repl = QuiverRepl::new(QuiverSession::new());
    let outcome = repl.execute(":nope");
    assert_eq!(text_of(outcome.lines()), "unknown command: :nope");
}

#[test]
fn a_line_that_is_not_a_command_is_an_input_to_recognize() {
    let mut repl = loaded();
    let outcome = repl.execute("a a b b");
    assert_eq!(text_of(outcome.lines()), "true");
}

#[test]
fn the_commands_of_the_session_are_the_ones_of_the_reference_implementation() {
    let names: Vec<&str> = REPL_COMMANDS.iter().map(|command| command.name).collect();
    assert_eq!(
        names,
        vec![
            "load",
            "rules",
            "strategy",
            "trace",
            "nondet",
            "step",
            "recognize",
            "debug",
            "reset",
            "quit",
            "help",
        ]
    );
}

#[test]
fn the_commands_of_the_debug_mode_are_the_ones_of_the_reference_implementation() {
    let names: Vec<&str> = DEBUG_COMMANDS.iter().map(|command| command.name).collect();
    assert_eq!(names, vec!["step", "inspect", "continue", "quit", "help"]);
}

#[test]
fn the_aliases_of_the_commands_are_the_ones_of_the_reference_implementation() {
    let quit = find_command(REPL_COMMANDS, ":exit").expect("the command is known");
    assert_eq!(quit.name, "quit");
    let continue_ = find_command(DEBUG_COMMANDS, ":c").expect("the command is known");
    assert_eq!(continue_.name, "continue");
}

#[test]
fn the_help_of_the_session_is_the_one_of_the_reference_implementation() {
    let expected = "Commands:
  :load <file.quiver>    load a Quiver source file (rules + FSM header)
  :rules                 list the currently loaded rules
  :strategy <kind>       set rewriting strategy (first / all / repeat [max N])
  :trace on|off          enable/disable step tracing
  :nondet on|off         enable/disable non-deterministic recognition
  :step <input>          recognize input and print trace to stderr
  :recognize [<input>]   recognize input (print true/false)
  :debug <input>         enter interactive step-by-step debug mode for input
  :reset                 clear all rules and the automaton
  :quit / :exit          exit the REPL
  :help                  show this help

Any other line (outside debug mode) is treated as input to recognize
against the loaded automaton. An input is a list of symbols: a bare
token is one symbol, a quoted string is one symbol, and commas separate
them.";
    assert_eq!(text_of(&repl_help()), expected);
}

#[test]
fn the_help_of_the_debug_mode_is_the_one_of_the_reference_implementation() {
    let expected = "Debug commands:
  :step            step one input symbol
  :inspect         show current state, position, and automaton
  :continue / :c   run to completion
  :quit / :exit    exit debug mode (return to REPL)
  :help            show this help";
    assert_eq!(text_of(&debug_help()), expected);
}

#[test]
fn the_help_command_prints_the_help_of_the_session() {
    let mut repl = QuiverRepl::new(QuiverSession::new());
    let outcome = repl.execute(":help");
    assert_eq!(text_of(outcome.lines()), text_of(&repl_help()));
}

#[test]
fn the_name_of_a_command_is_the_text_before_the_first_blank() {
    assert_eq!(command_name_of(":load file.quiver"), ":load");
    assert_eq!(command_name_of(":rules"), ":rules");
    assert_eq!(command_name_of(""), "");
}

#[test]
fn the_argument_of_a_command_is_the_text_after_its_name() {
    assert_eq!(command_argument_of(":load file.quiver"), "file.quiver");
    assert_eq!(command_argument_of(":recognize a b"), "a b");
    assert_eq!(command_argument_of(":rules"), "");
}

#[test]
fn the_debug_commands_are_answered_while_a_debug_session_runs() {
    let mut repl = loaded();
    let started = repl.execute(":debug a b");
    assert_eq!(
        text_of(started.lines()),
        "debug mode started for 2 symbol(s)\nstate=q0 position=0"
    );
    assert!(repl.in_debug_mode());

    let stepped = repl.execute(":step");
    assert_eq!(
        text_of(stepped.lines()),
        "step position=1: state=q0\n  transition fired: q0"
    );

    let continued = repl.execute(":continue");
    assert_eq!(text_of(continued.lines()), "run to completion: result=true");
    assert!(!repl.in_debug_mode());
}

#[test]
fn an_unknown_debug_command_is_reported() {
    let mut repl = loaded();
    repl.execute(":debug a");
    let outcome = repl.execute(":nope");
    assert_eq!(
        text_of(outcome.lines()),
        "unknown debug command; type :help for debug commands"
    );
}

#[test]
fn the_debug_help_names_the_commands_of_the_debug_mode() {
    let mut repl = loaded();
    repl.execute(":debug a");
    let outcome = repl.execute(":help");
    assert_eq!(text_of(outcome.lines()), text_of(&debug_help()));
}

#[test]
fn the_debug_mode_is_left_by_the_quit_command() {
    let mut repl = loaded();
    repl.execute(":debug a");
    let outcome = repl.execute(":quit");
    assert_eq!(text_of(outcome.lines()), "leaving debug mode");
    assert!(!repl.in_debug_mode());
    assert!(!outcome.finished());
}

#[test]
fn the_result_of_a_command_says_whether_the_session_goes_on() {
    let printed = ReplResult::Printed(Vec::new());
    assert!(!printed.finished());
    let finished = ReplResult::Finished(Vec::new());
    assert!(finished.finished());
}
