// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests of the transcripts of the interactive session.
//!
//! The transcripts are the ones of the reference implementation: every
//! scenario of `tests/golden` is a script the session reads, and the expected
//! transcript is the one the reference implementation prints for it. The test
//! runs the script through the tool and compares the transcript with the
//! expected one, byte for byte.
//!
//! The expected transcripts are data of the test suite, and the test that
//! regenerates them is ignored by default: it needs the reference
//! implementation, which lives outside this repository.
//!
//! ```text
//! cargo test --test golden -- --ignored
//! ```

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// The directory of the scenarios.
fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
}

/// The separator between the header of a scenario and its script.
const SEPARATOR: &str = "---";

/// A scenario of a session: the program it loads and the lines it reads.
#[derive(Debug, Clone)]
struct Scenario {
    /// The name of the scenario.
    name: String,

    /// The program the session loads, when it loads one.
    program: Option<String>,

    /// The lines the session reads.
    lines: String,
}

/// Reads a scenario from its file.
///
/// The file holds the header of the scenario, the lines that name the program,
/// and then the script of the session, after the separator.
fn read_scenario(path: &Path) -> Scenario {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let (header, body) = match text.split_once(SEPARATOR) {
        Some((header, body)) => (header, body),
        None => (text.as_str(), ""),
    };
    let mut program = None;
    for line in header.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some(value) = line.strip_prefix("program:") else {
            panic!("the header of {} names no program: {line}", path.display());
        };
        let value = value.trim();
        if value != "none" {
            program = Some(value.to_string());
        }
    }
    Scenario {
        name: path
            .file_stem()
            .expect("the scenario has a name")
            .to_string_lossy()
            .to_string(),
        program,
        lines: body.trim_start_matches('\n').to_string(),
    }
}

/// The scenarios of the suite, in the order of their names.
fn scenarios() -> Vec<Scenario> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(golden_dir())
        .expect("the directory of the scenarios must be there")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "scenario")
        })
        .collect();
    paths.sort();
    paths.iter().map(|path| read_scenario(path)).collect()
}

/// The path of the program of a scenario.
///
/// The path is the one the session is given, and it is relative to the root of
/// the repository: the transcript of a session names the program as it was
/// given to it, and a path that names the machine of the test would make the
/// transcript depend on the machine.
fn program_path(name: &str) -> String {
    format!("tests/programs/{name}.quiver")
}

/// Runs the session of a scenario and returns its transcript.
///
/// The session reads the script of the scenario from the standard input, and it
/// keeps no history on disk: the transcript is the transcript of the session,
/// and nothing else.
fn transcript_of(scenario: &Scenario) -> (String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_quiver-rs"));
    command.arg("repl").arg("--no-history");
    if let Some(program) = &scenario.program {
        command.arg("--load").arg(program_path(program));
    }
    let mut child = command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the session must start");
    {
        use std::io::Write;
        let stdin = child.stdin.as_mut().expect("the input must be writable");
        stdin
            .write_all(scenario.lines.as_bytes())
            .expect("the lines must be written");
    }
    let output: Output = child.wait_with_output().expect("the session must end");
    assert!(
        output.status.success(),
        "the session of {} must succeed",
        scenario.name
    );
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

/// The expected transcript of a scenario.
///
/// The transcript of the standard output is the one of the file of the
/// scenario. The transcript of the standard error is the one of the file of the
/// scenario, when it has one: the trace of the interpreter goes to the standard
/// error stream, and the other scenarios write nothing there.
fn expected_of(scenario: &Scenario) -> (String, String) {
    let stdout = expected_file(scenario, "expected");
    let stderr = expected_file(scenario, "stderr");
    (stdout, stderr)
}

/// The expected transcript of a scenario, in the file of the given name.
fn expected_file(scenario: &Scenario, name: &str) -> String {
    let path = golden_dir().join(format!("{}.{name}", scenario.name));
    match std::fs::read_to_string(&path) {
        Ok(text) => text,
        // (a scenario that writes nothing on the stream has no file for it)
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => panic!("cannot read {}: {error}", path.display()),
    }
}

#[test]
fn the_transcripts_of_the_sessions_are_the_ones_of_the_reference_implementation() {
    let scenarios = scenarios();
    assert!(
        !scenarios.is_empty(),
        "the suite must hold at least one scenario"
    );
    for scenario in &scenarios {
        let (stdout, stderr) = transcript_of(scenario);
        let (expected_stdout, expected_stderr) = expected_of(scenario);
        assert_eq!(
            stdout, expected_stdout,
            "the transcript of the scenario {} is not the one of the reference implementation",
            scenario.name
        );
        assert_eq!(
            stderr, expected_stderr,
            "the trace of the scenario {} is not the one of the reference implementation",
            scenario.name
        );
    }
}

/// The path of the jar of the reference implementation.
///
/// The reference implementation lives outside this repository, and its jar is
/// built by its own build system.
fn reference_jar() -> Option<PathBuf> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("quiver")
        .join("build")
        .join("libs");
    let mut jars: Vec<PathBuf> = std::fs::read_dir(directory)
        .ok()?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension().is_some_and(|extension| extension == "jar")
                && !path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().contains("sources"))
        })
        .collect();
    jars.sort();
    jars.pop()
}

/// The transcript of a scenario, as the reference implementation prints it.
///
/// The session runs over the standard input, and the transcript is what the
/// session writes on the standard output and on the standard error.
fn reference_transcript(scenario: &Scenario) -> (String, String) {
    let jar = reference_jar().expect(
        "the jar of the reference implementation must be built, \
         under quiver/build/libs",
    );
    let mut command = Command::new("java");
    command.arg("-jar").arg(&jar).arg("repl");
    if let Some(program) = &scenario.program {
        command.arg("--load").arg(program_path(program));
    }
    let mut child = command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the reference implementation must start");
    {
        use std::io::Write;
        let stdin = child.stdin.as_mut().expect("the input must be writable");
        stdin
            .write_all(scenario.lines.as_bytes())
            .expect("the lines must be written");
    }
    let output = child.wait_with_output().expect("the session must end");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

/// Regenerates the expected transcripts from the reference implementation.
///
/// The test is ignored by default: it needs the reference implementation, which
/// lives outside this repository, and it is the way the expected transcripts
/// are produced.
///
/// ```text
/// cargo test --test golden -- --ignored
/// ```
#[test]
#[ignore = "needs the reference implementation"]
fn the_expected_transcripts_are_the_ones_of_the_reference_implementation() {
    for scenario in scenarios() {
        let (stdout, stderr) = reference_transcript(&scenario);
        let path = golden_dir().join(format!("{}.expected", scenario.name));
        std::fs::write(&path, stdout)
            .unwrap_or_else(|e| panic!("cannot write {}: {e}", path.display()));
        let path = golden_dir().join(format!("{}.stderr", scenario.name));
        if stderr.is_empty() {
            let _ = std::fs::remove_file(&path);
        } else {
            std::fs::write(&path, stderr)
                .unwrap_or_else(|e| panic!("cannot write {}: {e}", path.display()));
        }
    }
}
