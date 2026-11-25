// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests of the example programs of the documentation.
//!
//! The expectations are the verdicts of the reference implementation: the
//! programs are the copies of its own examples, and the two implementations
//! agree on every one of them.

mod common;

use common::{example, run, run_with};

/// The examples that recognize an input, and the inputs they recognize.
const DETERMINISTIC: &[(&str, &str, bool)] = &[
    ("rec", "a a b b c c", true),
    ("rec", "a", false),
    ("simple", "a b", true),
    ("simple", "abc", false),
    ("abn", "a a b b", true),
    ("abn", "abb", false),
    ("guard", "a b", true),
    ("guard", "b", false),
    ("guard-literal", "a", true),
    ("adaptive-insert", "a b", true),
    ("adaptive-insert", "b", false),
    ("adaptive-threshold", "a a a a", true),
    ("adaptive-threshold", "a a a", false),
    ("adaptive-remove", "a a", true),
    ("adaptive-remove", "a a a", false),
    ("include-main", "b", true),
    ("include-main", "a a", false),
    ("nondet", "a", false),
    ("input", "", true),
    ("input", "a b", true),
    ("input", "x y", false),
    ("fresh", "a b", true),
    ("fresh", "b a", false),
    ("closure", "a b c", true),
    ("closure", "a b", false),
    ("strategy", "a", true),
    ("strategy", "b", false),
    ("seq", "a b", true),
    ("seq", "a", false),
    ("binding", "a b", true),
    ("binding", "a a", false),
    ("symbols", "golf epsilon", true),
    ("symbols", "golf", false),
    ("sweep", "b z", true),
    ("sweep", "b", false),
    ("inspect", "a b", true),
    ("inspect", "b", true),
    ("emit", "a a b", true),
    ("counter-machine", "z", true),
    ("counter-machine", "a z", false),
    ("counter-machine", "a a z", true),
    ("counter-machine", "a a a z", false),
    ("set", "a b", true),
    ("set", "a c", true),
    ("set", "a d", false),
    ("primitives", "a", false),
    ("primitives", "a b", false),
];

/// The examples that recognize an input along some accepting path.
const NONDETERMINISTIC: &[(&str, &str, bool)] = &[
    ("nondet", "a", true),
    ("nondet", "ab", false),
    ("nondet-adaptive", "a b", true),
    ("nondet-adaptive", "a c", true),
    ("nondet-strategy", "a", true),
    ("nondet-repeat", "a", true),
];

#[test]
fn the_examples_behave_like_the_reference_implementation() {
    for (program, input, expected) in DETERMINISTIC {
        let path = example(program);
        assert!(path.exists(), "the example {program} is missing");
        let verdict =
            run(&path, input).unwrap_or_else(|e| panic!("{program} over [{input}] failed: {e}"));
        assert_eq!(
            verdict, *expected,
            "{program} over [{input}] should be {expected}"
        );
    }
}

#[test]
fn the_examples_behave_like_the_reference_implementation_nondeterministically() {
    for (program, input, expected) in NONDETERMINISTIC {
        let path = example(program);
        assert!(path.exists(), "the example {program} is missing");
        let verdict = run_with(&path, input, true)
            .unwrap_or_else(|e| panic!("{program} over [{input}] failed: {e}"));
        assert_eq!(
            verdict, *expected,
            "{program} over [{input}] should be {expected} in the non-deterministic mode"
        );
    }
}

#[test]
fn every_example_of_the_documentation_is_present() {
    let expected = [
        "abn",
        "adaptive-insert",
        "adaptive-remove",
        "adaptive-threshold",
        "binding",
        "closure",
        "counter-machine",
        "emit",
        "fresh",
        "guard-literal",
        "guard",
        "include-main",
        "include-sub",
        "input",
        "inspect",
        "nondet-adaptive",
        "nondet-repeat",
        "nondet-strategy",
        "nondet",
        "primitives",
        "rec",
        "seq",
        "set",
        "simple",
        "strategy",
        "sweep",
        "symbols",
    ];
    for name in expected {
        assert!(
            example(name).exists(),
            "the example {name} is missing from the repository"
        );
    }
}
