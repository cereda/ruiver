// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests of the failures of the budget of a run.
//!
//! A run has a budget of steps, and the exhaustion of the budget is a failure
//! of the run. The exhaustion inside the closure of the internal transitions
//! is a failure of the closure, and it names the internal steps the closure
//! took. The wording of the failures is the one of the reference
//! implementation.

mod common;

use common::{program, source_of, symbols};
use quiver_rs::error::RuntimeError;
use quiver_rs::program::run_quiver;

/// Runs a program over an input and returns the failure of the run.
fn failure_of(name: &str, input: &str, max_steps: u64, nondet: bool) -> RuntimeError {
    let path = program(name);
    let (source, base) = source_of(&path);
    let symbols = symbols(input);
    let input = if symbols.is_empty() {
        None
    } else {
        Some(symbols.as_slice())
    };
    run_quiver(
        &source,
        input,
        false,
        max_steps,
        &base,
        Some(&path.to_string_lossy()),
        nondet,
    )
    .expect_err("the run must fail")
}

#[test]
fn the_closure_that_does_not_terminate_names_its_internal_steps() {
    let error = failure_of("epsilon-loop", "a", 5, false);
    match error {
        RuntimeError::EpsilonClosure(message) => {
            assert_eq!(
                message,
                "Epsilon closure did not terminate: the budget was exhausted \
                 after 5 internal steps"
            );
        }
        other => panic!("the closure must fail with its own failure: {other}"),
    }
}

#[test]
fn the_closure_that_does_not_terminate_fails_the_same_way_without_determinism() {
    let error = failure_of("epsilon-loop", "a", 5, true);
    match error {
        RuntimeError::EpsilonClosure(message) => {
            assert_eq!(
                message,
                "Epsilon closure did not terminate: the budget was exhausted \
                 after 5 internal steps"
            );
        }
        other => panic!("the closure must fail with its own failure: {other}"),
    }
}

#[test]
fn the_exhaustion_of_the_budget_names_the_steps_and_the_option() {
    // (the program counts the symbols it reads, and it never ends)
    let path = program("counter-machine");
    let (source, base) = source_of(&path);
    let input = symbols("a a a a a a a a a a");
    let error = run_quiver(
        &source,
        Some(&input),
        false,
        3,
        &base,
        Some(&path.to_string_lossy()),
        false,
    )
    .expect_err("the run must fail");
    match error {
        RuntimeError::FuelExhausted(message) => {
            assert_eq!(
                message,
                "Step budget exhausted after 3 steps; possible non-termination. \
                 Increase --max-steps or check for infinite loops."
            );
        }
        other => panic!("the budget must fail with its own failure: {other}"),
    }
}

#[test]
fn the_failure_of_the_budget_is_reported_as_it_is() {
    // (the failure carries no prefix of its own)
    let error = failure_of("epsilon-loop", "a", 5, false);
    assert_eq!(
        error.to_string(),
        "Epsilon closure did not terminate: the budget was exhausted after 5 internal steps"
    );
}
