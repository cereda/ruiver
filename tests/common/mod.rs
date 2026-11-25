// SPDX-License-Identifier: GPL-3.0-or-later

//! The helpers shared by the integration tests.
//!
//! The tests of this suite run the programs of `tests/programs` and
//! `tests/examples`, which are copies of the programs of the reference
//! implementation. The helpers locate those files and run them through the
//! library, so that the tests exercise the same code the command line does.

// The module is shared by several test binaries, and each of them uses a
// different subset of its helpers.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// The directory that holds the programs of the test suite.
pub fn programs_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("programs")
}

/// The directory that holds the example programs of the documentation.
pub fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("examples")
}

/// The path of a program of the test suite.
pub fn program(name: &str) -> PathBuf {
    programs_dir().join(format!("{name}.quiver"))
}

/// The path of an example program of the documentation.
pub fn example(name: &str) -> PathBuf {
    examples_dir().join(format!("{name}.quiver"))
}

/// The symbols of an input, as the interpreter takes them.
///
/// The symbols are separated by blanks, and an empty input is the empty list
/// of symbols.
pub fn symbols(input: &str) -> Vec<String> {
    input.split_whitespace().map(|s| s.to_string()).collect()
}

/// The source of a program, and the directory its includes are resolved
/// against.
pub fn source_of(path: &Path) -> (String, String) {
    let source = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let base = path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| ".".to_string());
    (source, base)
}

/// Runs a program over an input and returns the verdict of the run.
///
/// The run is deterministic. An empty input means the input the program
/// declares in its header.
pub fn run(path: &Path, input: &str) -> Result<bool, String> {
    run_with(path, input, false)
}

/// Runs a program over an input, deterministically or not, and returns the
/// verdict of the run.
pub fn run_with(path: &Path, input: &str, nondet: bool) -> Result<bool, String> {
    let (source, base) = source_of(path);
    let symbols = symbols(input);
    let input = if symbols.is_empty() {
        None
    } else {
        Some(symbols.as_slice())
    };
    quiver_rs::program::run_quiver(
        &source,
        input,
        false,
        quiver_rs::model::DEFAULT_MAX_STEPS,
        &base,
        Some(&path.to_string_lossy()),
        nondet,
    )
    .map_err(|e| e.to_string())
}
