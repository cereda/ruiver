// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests of the colours of the output.
//!
//! The session writes its lines through the line editor, and the commands that
//! print their own output write them through the library of the command line.
//! The two writers do not write the escape sequences in the same way: the
//! session keeps the sequences of the palette, and the library of the command
//! line rewrites them, writing the attributes of a style in its own order and
//! naming the defaults it turns off at the end of the style.

use quiver_rs::colour::{LineKind, Palette, ReportLine};

/// The palette that paints.
fn painting() -> Palette {
    Palette::new(true)
}

/// The palette that does not paint.
fn plain() -> Palette {
    Palette::new(false)
}

#[test]
fn the_verdict_of_a_recognition_is_green() {
    let line = ReportLine::with_kind("true", LineKind::Recognized);
    assert_eq!(painting().paint(&line), "\u{1b}[32mtrue\u{1b}[0m");
    assert_eq!(painting().paint_command(&line), "\u{1b}[32mtrue\u{1b}[39m");
}

#[test]
fn the_verdict_of_a_rejection_is_red() {
    let line = ReportLine::with_kind("false", LineKind::Rejected);
    assert_eq!(painting().paint(&line), "\u{1b}[31mfalse\u{1b}[0m");
    assert_eq!(painting().paint_command(&line), "\u{1b}[31mfalse\u{1b}[39m");
}

#[test]
fn a_failure_is_bold_red() {
    let line = ReportLine::with_kind("error: the run failed", LineKind::Failure);
    assert_eq!(
        painting().paint(&line),
        "\u{1b}[1;31merror: the run failed\u{1b}[0m"
    );
    assert_eq!(
        painting().paint_command(&line),
        "\u{1b}[31;1merror: the run failed\u{1b}[39;22m"
    );
}

#[test]
fn an_ordinary_line_is_printed_as_it_is() {
    let line = ReportLine::new("Program: program.quiver");
    assert_eq!(painting().paint(&line), "Program: program.quiver");
    assert_eq!(painting().paint_command(&line), "Program: program.quiver");
}

#[test]
fn a_palette_that_does_not_paint_leaves_the_lines_alone() {
    let line = ReportLine::with_kind("true", LineKind::Recognized);
    assert_eq!(plain().paint(&line), "true");
    assert_eq!(plain().paint_command(&line), "true");
    assert_eq!(plain().paint_prompt("quiver> "), "quiver> ");
}

#[test]
fn the_prompt_of_the_session_is_cyan() {
    assert_eq!(
        painting().paint_prompt("quiver> "),
        "\u{1b}[36mquiver> \u{1b}[0m"
    );
}
