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

#[test]
fn the_repl_command_opens_with_no_banner() {
    use std::io::Write;
    use std::process::Stdio;

    let path = example("abn");
    let mut child = quiver()
        .arg("repl")
        .arg("--load")
        .arg(&*path.to_string_lossy())
        .arg("--no-banner")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the session must start");
    child
        .stdin
        .as_mut()
        .expect("the input of the session must be writable")
        .write_all(b":quit\n")
        .expect("the commands must be written");
    let output = child.wait_with_output().expect("the session must end");
    assert!(output.status.success(), "the session must succeed");
    let stdout = stdout_of(&output);
    assert!(
        !stdout.contains("Quiver REPL"),
        "the session must open with no banner: {stdout}"
    );
}

#[test]
fn the_repl_command_keeps_the_history_in_the_file_it_is_given() {
    use std::io::Write;
    use std::process::Stdio;

    let directory =
        std::env::temp_dir().join(format!("quiver-cli-history-{}-named", std::process::id()));
    std::fs::create_dir_all(&directory).expect("the directory must be there");
    let file = directory.join("history");

    let path = example("abn");
    let mut child = quiver()
        .arg("repl")
        .arg("--load")
        .arg(&*path.to_string_lossy())
        .arg("--history")
        .arg(&*file.to_string_lossy())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the session must start");
    child
        .stdin
        .as_mut()
        .expect("the input of the session must be writable")
        .write_all(b":rules\n:quit\n")
        .expect("the commands must be written");
    let output = child.wait_with_output().expect("the session must end");
    assert!(output.status.success(), "the session must succeed");

    let history = std::fs::read_to_string(&file).expect("the history must be there");
    assert!(
        history.contains(":rules"),
        "the history must hold the lines of the session: {history}"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_repl_command_keeps_no_history_when_it_is_told_not_to() {
    use std::io::Write;
    use std::process::Stdio;

    let directory =
        std::env::temp_dir().join(format!("quiver-cli-history-{}-none", std::process::id()));
    std::fs::create_dir_all(&directory).expect("the directory must be there");
    let file = directory.join("history");

    let path = example("abn");
    let mut child = quiver()
        .arg("repl")
        .arg("--load")
        .arg(&*path.to_string_lossy())
        .arg("--history")
        .arg(&*file.to_string_lossy())
        .arg("--no-history")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the session must start");
    child
        .stdin
        .as_mut()
        .expect("the input of the session must be writable")
        .write_all(b":rules\n:quit\n")
        .expect("the commands must be written");
    let output = child.wait_with_output().expect("the session must end");
    assert!(output.status.success(), "the session must succeed");
    assert!(!file.exists(), "the session must keep no history on disk");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_repl_command_paints_the_output_when_it_is_told_to() {
    use std::io::Write;
    use std::process::Stdio;

    let path = example("abn");
    let mut child = quiver()
        .arg("repl")
        .arg("--load")
        .arg(&*path.to_string_lossy())
        .arg("--color")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the session must start");
    child
        .stdin
        .as_mut()
        .expect("the input of the session must be writable")
        .write_all(b":quit\n")
        .expect("the commands must be written");
    let output = child.wait_with_output().expect("the session must end");
    assert!(output.status.success(), "the session must succeed");
    assert!(
        stdout_of(&output).contains('\u{1b}'),
        "the session must paint the output: {}",
        stdout_of(&output).escape_debug()
    );
}

#[test]
fn the_repl_command_leaves_the_output_alone_when_it_is_told_not_to_paint_it() {
    use std::io::Write;
    use std::process::Stdio;

    let path = example("abn");
    let mut child = quiver()
        .arg("repl")
        .arg("--load")
        .arg(&*path.to_string_lossy())
        .arg("--no-color")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the session must start");
    child
        .stdin
        .as_mut()
        .expect("the input of the session must be writable")
        .write_all(b":quit\n")
        .expect("the commands must be written");
    let output = child.wait_with_output().expect("the session must end");
    assert!(output.status.success(), "the session must succeed");
    assert!(
        !stdout_of(&output).contains('\u{1b}'),
        "the session must leave the output alone: {}",
        stdout_of(&output).escape_debug()
    );
}

#[test]
fn the_repl_command_refuses_the_two_choices_of_the_colours() {
    let output = run_cli(&["repl", "--color", "--no-color"]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = stderr_of(&output);
    assert!(
        stderr.contains("--color and --no-color cannot be used together"),
        "the failure must be reported: {stderr}"
    );
}

#[test]
fn a_usage_failure_ends_with_the_status_one() {
    let output = run_cli(&["repl", "--nonsense"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr_of(&output).contains("error:"),
        "the failure must be reported: {}",
        stderr_of(&output)
    );
}

#[test]
fn the_completion_of_the_command_line_is_generated_for_a_shell() {
    for shell in ["bash", "zsh", "fish", "powershell", "elvish"] {
        let output = run_cli(&["--generate-completion", shell]);
        assert!(
            output.status.success(),
            "the completion of {shell} must be generated"
        );
        assert!(
            !stdout_of(&output).is_empty(),
            "the completion of {shell} must not be empty"
        );
    }
}

#[test]
fn the_completion_of_the_command_line_is_not_generated_for_an_unknown_shell() {
    let output = run_cli(&["--generate-completion", "nonesuch"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr_of(&output).contains("invalid value"),
        "the failure must be reported: {}",
        stderr_of(&output)
    );
}

/// The path of a program that accepts the empty word.
///
/// The program is written in a directory of its own, so that the test does not
/// depend on the machine it runs on.
fn accepts_the_empty_word() -> std::path::PathBuf {
    let directory =
        std::env::temp_dir().join(format!("quiver-empty-argument-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("the directory is there");
    let path = directory.join("empty.quiver");
    std::fs::write(
        &path,
        "@fsm => {\n  start => q0\n  accepting => $seq [ q0 ]\n  mapping => {\n    (q0, a) -> (q1, 0)\n  }\n}\n",
    )
    .expect("the program is written");
    path
}

#[test]
fn the_empty_argument_denotes_the_empty_input() {
    let path = accepts_the_empty_word();
    let output = run_cli(&["run", "-i", &*path.to_string_lossy(), ""]);
    assert!(
        output.status.success(),
        "the run must succeed: {}",
        stderr_of(&output)
    );
    assert_eq!(stdout_of(&output), "true\n");
    let _ = std::fs::remove_dir_all(path.parent().expect("the path has a parent"));
}

#[test]
fn the_empty_argument_cannot_be_combined_with_the_other_symbols() {
    let path = example("simple");
    let output = run_cli(&["run", "-i", &*path.to_string_lossy(), "", "a"]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = stderr_of(&output);
    assert!(
        stderr.contains(
            "the empty argument denotes the empty input and cannot be combined with other symbols"
        ),
        "the failure must be reported: {stderr}"
    );
}

#[test]
fn the_symbols_of_the_command_line_are_read_the_way_the_reference_reads_them() {
    assert_eq!(quiver_rs::cli::input_of(&[]), Ok(None));
    let symbols = vec!["a".to_string(), "b".to_string()];
    assert_eq!(
        quiver_rs::cli::input_of(&symbols).unwrap().unwrap(),
        symbols.as_slice()
    );
    assert_eq!(
        quiver_rs::cli::input_of(&["".to_string()])
            .unwrap()
            .unwrap()
            .len(),
        0
    );
    assert!(quiver_rs::cli::input_of(&["".to_string(), "a".to_string()]).is_err());
}
