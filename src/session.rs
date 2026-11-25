// SPDX-License-Identifier: GPL-3.0-or-later

//! The state of an interactive session, without a terminal.
//!
//! The session holds the program that was loaded, the strategy the user chose,
//! the flags of the trace and of the non-determinism, and it answers the commands
//! of the session with the lines they print. It knows nothing of the terminal, so
//! that it may be tested on its own.

use crate::colour::{LineKind, ReportLine};
use crate::model::*;
use crate::program::{ProgramSummary, load_program, load_report, rules_report};

const NO_PROGRAM: &str = "no automaton/strategy loaded; use :load <file.quiver> first";
const NO_INPUT: &str = "the program declares no input; give one on the command line";

/// The session of the interactive REPL, without a terminal.
pub struct QuiverSession {
    /// The program loaded in the session, or null when it holds none.
    pub program: Option<ProgramSummary>,

    /// The strategy the user selected, or null when the strategy of the program is active.
    pub chosen: Option<Strategy>,

    /// Whether step tracing is enabled.
    pub trace: bool,

    /// Whether non-deterministic recognition is enabled.
    pub nondet: bool,

    /// Maximum number of steps.
    pub max_steps: u64,
}

impl QuiverSession {
    /// Builds an empty session: no program, no strategy, and both flags off.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let session = QuiverSession::new();
    /// assert!(session.program.is_none());
    /// ```
    pub fn new() -> Self {
        QuiverSession {
            program: None,
            chosen: None,
            trace: false,
            nondet: false,
            max_steps: crate::model::DEFAULT_MAX_STEPS,
        }
    }

    /// Loads a Quiver file.
    ///
    /// The load either succeeds and replaces the state of the session, or it
    /// fails and leaves the previous state untouched.
    pub fn load(&mut self, path: &str) -> Vec<ReportLine> {
        match load_program(path) {
            Err(failure) => vec![ReportLine::with_kind(
                format!("error loading {}: {}", failure.path, failure.detail),
                LineKind::Failure,
            )],
            Ok(summary) => {
                self.program = Some(summary.clone());
                self.chosen = None;
                load_report(&summary)
            }
        }
    }

    /// The summary of the state of the session.
    pub fn summary(&self) -> Option<ProgramSummary> {
        self.program.as_ref().map(|p| {
            let active = self.chosen.as_ref().unwrap_or(&p.active_strategy).clone();
            p.clone_with_strategy(active)
        })
    }

    /// Sets the rewriting strategy.
    pub fn set_strategy(&mut self, spec: &str) -> Vec<ReportLine> {
        let parts: Vec<&str> = spec.split_whitespace().collect();
        if parts.is_empty() {
            return vec![ReportLine::new(
                "usage: :strategy <first|all|repeat [max N]>",
            )];
        }
        let kind = match parts[0] {
            "first" => StrategyKind::First,
            "all" => StrategyKind::All,
            "repeat" => StrategyKind::Repeat,
            other => {
                return vec![ReportLine::new(format!(
                    "unknown strategy kind '{}' (use first/all/repeat)",
                    other
                ))];
            }
        };
        let mut max_iter = crate::model::DEFAULT_MAX_ITERATIONS;
        if parts.len() >= 3 && parts[1] == "max" {
            max_iter = parts[2]
                .parse()
                .unwrap_or(crate::model::DEFAULT_MAX_ITERATIONS);
        }
        let rules = self
            .program
            .as_ref()
            .map(|p| p.rules.clone())
            .unwrap_or_default();
        self.chosen = Some(Strategy {
            label: "repl".to_string(),
            kind,
            max_iterations: max_iter,
            rules,
        });
        vec![ReportLine::new(format!(
            "strategy set to {:?} (maxIterations={})",
            kind, max_iter
        ))]
    }

    /// Turns the step tracing on or off.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let mut session = QuiverSession::new();
    /// session.set_trace(true);
    /// assert!(session.trace);
    /// ```
    pub fn set_trace(&mut self, enabled: bool) -> Vec<ReportLine> {
        self.trace = enabled;
        vec![ReportLine::new(if enabled {
            "trace enabled"
        } else {
            "trace disabled"
        })]
    }

    /// Turns the non-deterministic recognition on or off.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let mut session = QuiverSession::new();
    /// session.set_nondet(true);
    /// assert!(session.nondet);
    /// ```
    pub fn set_nondet(&mut self, enabled: bool) -> Vec<ReportLine> {
        self.nondet = enabled;
        vec![ReportLine::new(if enabled {
            "nondeterministic recognition enabled"
        } else {
            "nondeterministic recognition disabled"
        })]
    }

    /// Clears the program and the flags of the session.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let mut session = QuiverSession::new();
    /// session.reset();
    /// assert!(session.program.is_none());
    /// ```
    pub fn reset(&mut self) -> Vec<ReportLine> {
        self.program = None;
        self.chosen = None;
        self.trace = false;
        self.nondet = false;
        vec![ReportLine::new("reset")]
    }

    /// Recognizes an input (None means use the program's declared input).
    pub fn recognize(&self, input: Option<&str>) -> Vec<ReportLine> {
        let prog = match self.summary() {
            Some(p) => p,
            None => {
                return vec![ReportLine::with_kind(
                    NO_PROGRAM.to_string(),
                    LineKind::Failure,
                )];
            }
        };
        let symbols = match input {
            Some(line) => tokenize_input(line),
            None => match prog.header.input.clone() {
                Some(s) => s,
                None => {
                    return vec![ReportLine::with_kind(
                        NO_INPUT.to_string(),
                        LineKind::Failure,
                    )];
                }
            },
        };
        let result = if self.nondet {
            crate::interpreter::recognize_nondet(
                &symbols,
                &prog.automaton,
                Some(&prog.active_strategy),
                self.trace,
                self.max_steps,
            )
        } else {
            crate::interpreter::recognize(
                &symbols,
                &prog.automaton,
                Some(&prog.active_strategy),
                self.trace,
                self.max_steps,
            )
        };
        match result {
            Ok(r) => vec![verdict(r)],
            Err(e) => vec![ReportLine::with_kind(
                format!("error: {}", e),
                LineKind::Failure,
            )],
        }
    }

    /// The report of the rules the session holds.
    ///
    /// The report lists the rules of the active strategy, one per line, and names
    /// the strategy at the end.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let session = QuiverSession::new();
    /// assert_eq!(session.rules_report()[0].text, "(no rules loaded)");
    /// ```
    pub fn rules_report(&self) -> Vec<ReportLine> {
        match self.summary() {
            None => vec![ReportLine::new("(no rules loaded)")],
            Some(summary) => rules_report(&summary),
        }
    }
}

impl ProgramSummary {
    /// A copy of the summary with another active strategy.
    ///
    /// The method is how the session shows the strategy the user chose without
    /// touching the program it holds.
    fn clone_with_strategy(&self, active: Strategy) -> ProgramSummary {
        ProgramSummary {
            active_strategy: active,
            ..self.clone()
        }
    }
}

/// The verdict of a recognition.
///
/// The verdict is green when the input is recognized and red when it is not.
///
/// # Examples
///
/// ```
/// use quiver_rs::session::verdict;
///
/// assert_eq!(verdict(true).text, "true");
/// assert_eq!(verdict(false).text, "false");
/// ```
pub fn verdict(result: bool) -> ReportLine {
    ReportLine::with_kind(
        if result { "true" } else { "false" }.to_string(),
        if result {
            LineKind::Recognized
        } else {
            LineKind::Rejected
        },
    )
}

/// Tokenizes an input line into the names of the input symbols.
fn tokenize_input(line: &str) -> Vec<String> {
    let mut symbols = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for c in line.chars() {
        if c == '"' {
            in_quotes = !in_quotes;
        } else if (c == ',' || c.is_whitespace()) && !in_quotes {
            if !cur.is_empty() {
                symbols.push(cur.clone());
                cur.clear();
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        symbols.push(cur);
    }
    symbols
}

/// The outcome of executing one line at the session.
pub struct ReplResult {
    /// The lines the command prints.
    pub lines: Vec<ReportLine>,

    /// Whether the session must end after the line.
    pub finished: bool,
}

impl QuiverSession {
    /// Executes one line typed at the session.
    pub fn execute(&mut self, line: &str) -> ReplResult {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return ReplResult {
                lines: Vec::new(),
                finished: false,
            };
        }
        if !trimmed.starts_with(':') {
            return ReplResult {
                lines: self.recognize(Some(trimmed)),
                finished: false,
            };
        }
        let name = command_name_of(trimmed);
        let arg = command_argument_of(trimmed);
        match name.as_str() {
            "load" => ReplResult {
                lines: self.load(arg.as_str()),
                finished: false,
            },
            "rules" => ReplResult {
                lines: self.rules_report(),
                finished: false,
            },
            "strategy" => ReplResult {
                lines: self.set_strategy(arg.as_str()),
                finished: false,
            },
            "trace" => ReplResult {
                lines: self.set_trace(arg == "on"),
                finished: false,
            },
            "nondet" => ReplResult {
                lines: self.set_nondet(arg == "on"),
                finished: false,
            },
            "step" => ReplResult {
                lines: self.recognize(Some(arg.as_str())),
                finished: false,
            },
            "recognize" => ReplResult {
                lines: self.recognize(if arg.is_empty() {
                    None
                } else {
                    Some(arg.as_str())
                }),
                finished: false,
            },
            "reset" => ReplResult {
                lines: self.reset(),
                finished: false,
            },
            "quit" | "exit" => ReplResult {
                lines: vec![ReportLine::new("goodbye")],
                finished: true,
            },
            "help" => ReplResult {
                lines: repl_help(),
                finished: false,
            },
            _ => ReplResult {
                lines: vec![ReportLine::with_kind(
                    format!("unknown command: {}", trimmed),
                    LineKind::Failure,
                )],
                finished: false,
            },
        }
    }
}

impl Default for QuiverSession {
    fn default() -> Self {
        Self::new()
    }
}

/// The name of a command line (text before the first whitespace).
fn command_name_of(line: &str) -> String {
    line[1..]
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string()
}

/// The argument of a command line (text after the command name).
fn command_argument_of(line: &str) -> String {
    let after = line[1..].split_whitespace().skip(1).collect::<Vec<&str>>();
    after.join(" ")
}

fn repl_help() -> Vec<ReportLine> {
    let commands = &[
        (
            ":load <file.quiver>",
            "load a Quiver source file (rules + FSM header)",
        ),
        (":rules", "list the currently loaded rules"),
        (
            ":strategy <kind>",
            "set rewriting strategy (first / all / repeat [max N])",
        ),
        (":trace on|off", "enable/disable step tracing"),
        (
            ":nondet on|off",
            "enable/disable non-deterministic recognition",
        ),
        (":step <input>", "recognize input and print trace"),
        (":recognize [<input>]", "recognize input (print true/false)"),
        (":reset", "clear all rules and the automaton"),
        (":quit / :exit", "exit the REPL"),
        (":help", "show this help"),
    ];
    let width = commands.iter().map(|(u, _)| u.len()).max().unwrap_or(0);
    let mut lines = vec![ReportLine::new("Commands:")];
    for (usage, desc) in commands {
        lines.push(ReportLine::new(format!(
            "  {:width$}   {}",
            usage,
            desc,
            width = width
        )));
    }
    lines.push(ReportLine::new(""));
    lines.push(ReportLine::new(
        "Any other line (outside debug mode) is treated as input to recognize",
    ));
    lines.push(ReportLine::new("against the loaded automaton."));
    lines
}
