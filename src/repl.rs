// SPDX-License-Identifier: GPL-3.0-or-later

//! The loop of the interactive session.
//!
//! The module reads the lines from the standard input, hands them to the session
//! and prints the lines the session answers with. It knows nothing of the
//! terminal: the line editing, the completion and the history live in the
//! terminal layer.

use crate::colour::{LineKind, Palette, ReportLine};
use crate::session::QuiverSession;
use std::io::BufRead;

const BANNER: &[&str] = &[
    "Quiver REPL: a term rewriting language for adaptive automata",
    "Type :help for commands, :quit to exit.",
    "",
];

/// Starts the interactive session, optionally loading a program first.
///
/// The program is loaded before the session reads its first line, and the report
/// of the load is printed as the report of any other command.
///
/// # Examples
///
/// ```no_run
/// use quiver_rs::repl::run_repl_with_load;
///
/// run_repl_with_load(Some("program.quiver"));
/// ```
pub fn run_repl_with_load(load: Option<&str>) {
    let mut session = QuiverSession::new();
    let palette = Palette::new(crate::colour::standard_output_paints());
    println!(
        "{}",
        palette.paint(&ReportLine::with_kind(
            BANNER[0].to_string(),
            LineKind::Banner
        ))
    );
    println!(
        "{}",
        palette.paint(&ReportLine::with_kind(
            BANNER[1].to_string(),
            LineKind::Banner
        ))
    );

    if let Some(path) = load {
        for r in session.load(path) {
            println!("{}", palette.paint(&r));
        }
    }

    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let result = session.execute(&line);
        for r in result.lines {
            println!("{}", palette.paint(&r));
        }
        if result.finished {
            break;
        }
    }
}
