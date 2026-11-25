// SPDX-License-Identifier: GPL-3.0-or-later

//! A simple terminal-independent REPL reading lines from standard input.

use crate::colour::{LineKind, Palette, ReportLine};
use crate::session::QuiverSession;
use std::io::BufRead;

const BANNER: &[&str] = &[
    "Quiver REPL: a term rewriting language for adaptive automata",
    "Type :help for commands, :quit to exit.",
    "",
];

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
