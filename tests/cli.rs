// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests of the command line.
//!
//! The tests run the binary the crate builds, so they cover the parsing of
//! the command line, the exit statuses and the streams the tool writes to.

mod common;

use std::process::{Command, Output};

use common::example;

/// The binary under test.
fn quiver() -> Command {
    Command::new(env!("CARGO_BIN_EXE_quiver-rs"))
}

/// Runs the tool with the given arguments.
fn run_cli(args: &[&str]) -> Output {
    quiver().args(args).output().expect("the tool must run")
}

/// The standard output of a run, as a string.
fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

/// The standard error of a run, as a string.
fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

#[test]
fn the_run_command_reports_an_accepted_input() {
    let path = example("abn");
    let output = run_cli(&["run", "-i", &*path.to_string_lossy(), "a", "a", "b", "b"]);
    assert!(output.status.success(), "the run must succeed");
    assert_eq!(stdout_of(&output), "true\n");
}

#[test]
fn the_run_command_reports_a_rejected_input() {
    let path = example("abn");
    let output = run_cli(&["run", "-i", &*path.to_string_lossy(), "b"]);
    assert!(output.status.success(), "the run must succeed");
    assert_eq!(stdout_of(&output), "false\n");
}

#[test]
fn the_run_command_fails_when_the_file_is_missing() {
    let output = run_cli(&["run", "-i", "does-not-exist.quiver", "a"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr_of(&output).contains("error:"),
        "the failure must be reported: {}",
        stderr_of(&output)
    );
}

#[test]
fn the_run_command_fails_when_there_is_no_input() {
    let path = example("simple");
    let output = run_cli(&["run", "-i", &*path.to_string_lossy()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr_of(&output).contains("the program declares no input"),
        "the failure must be reported: {}",
        stderr_of(&output)
    );
}

#[test]
fn the_run_command_writes_the_trace_to_the_standard_error() {
    let path = example("abn");
    let output = run_cli(&[
        "run",
        "-i",
        &*path.to_string_lossy(),
        "--trace",
        "a",
        "a",
        "b",
        "b",
    ]);
    assert!(output.status.success(), "the run must succeed");
    assert_eq!(stdout_of(&output), "true\n");
    assert!(
        stderr_of(&output).contains("trace step"),
        "the trace must be written to the standard error: {}",
        stderr_of(&output)
    );
}

#[test]
fn the_inspect_command_summarizes_the_program() {
    let path = example("abn");
    let output = run_cli(&["inspect", "-i", &*path.to_string_lossy()]);
    assert!(output.status.success(), "the inspection must succeed");
    let stdout = stdout_of(&output);
    assert!(
        stdout.contains("Program:"),
        "the report must name the program: {stdout}"
    );
    assert!(
        stdout.contains("top-level rules:"),
        "the report must count the rules: {stdout}"
    );
}

#[test]
fn the_inspect_command_fails_when_the_file_is_missing() {
    let output = run_cli(&["inspect", "-i", "does-not-exist.quiver"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr_of(&output).contains("error:"),
        "the failure must be reported: {}",
        stderr_of(&output)
    );
}

#[test]
fn the_version_option_reports_the_version() {
    let output = run_cli(&["--version"]);
    assert!(output.status.success(), "the version must be reported");
    assert_eq!(
        stdout_of(&output).trim(),
        format!("quiver-rs {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn a_bare_invocation_prints_the_summary_of_the_surface() {
    let output = run_cli(&[]);
    assert!(output.status.success(), "a bare invocation must succeed");
    assert!(
        stdout_of(&output).contains("Quiver"),
        "the summary must be printed: {}",
        stdout_of(&output)
    );
}

#[test]
fn the_repl_command_reads_its_commands_from_the_standard_input() {
    use std::io::Write;
    use std::process::Stdio;

    let path = example("abn");
    let mut child = quiver()
        .arg("repl")
        .arg("--load")
        .arg(&*path.to_string_lossy())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the session must start");
    child
        .stdin
        .as_mut()
        .expect("the input of the session must be writable")
        .write_all(b":recognize a, a, b, b\n:quit\n")
        .expect("the commands must be written");
    let output = child.wait_with_output().expect("the session must end");
    assert!(output.status.success(), "the session must succeed");
    let stdout = stdout_of(&output);
    assert!(
        stdout.contains("true"),
        "the session must report the verdict: {stdout}"
    );
    assert!(
        stdout.contains("goodbye"),
        "the session must say goodbye: {stdout}"
    );
}
