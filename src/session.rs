// SPDX-License-Identifier: GPL-3.0-or-later

//! The state of an interactive session, without a terminal.
//!
//! The session holds the program that was loaded, the strategy the user chose,
//! the flags of the trace and of the non-determinism, and it answers the commands
//! of the session with the lines they print. It knows nothing of the terminal, so
//! that it may be tested on its own.
//!
//! The session owns the automaton of the program: the rules that fire rewrite it,
//! and the next recognition sees what the previous one left behind. A load
//! restores the automaton as the program declares it.

use crate::colour::{LineKind, ReportLine};
use crate::error::RuntimeError;
use crate::interpreter::{Recognizer, RuleIndex, build_rule_index};
use crate::lexer::Token;
use crate::model::*;
use crate::program::{ProgramSummary, load_program, load_report, rules_report, symbols_of};

const NO_PROGRAM: &str = "no automaton/strategy loaded; use :load <file.quiver> first";
const NO_INPUT: &str = "the program declares no input; give one on the command line";

/// The message reported when the reserved word `epsilon` appears in an input
/// line of the session.
const RESERVED_EPSILON: &str =
    "epsilon is reserved: it denotes the internal transition; write \"epsilon\" for the symbol";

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

    /// The index of the rules of the active strategy, by the head key of their
    /// patterns.
    ///
    /// The index is built when the program is loaded, and when the strategy is
    /// changed, and it is what every step of a run consults: the rules whose
    /// pattern may not match the subject are not tried.
    pub rule_index: Option<RuleIndex>,

    /// The symbols of the loaded program.
    ///
    /// The symbols are the ones the completion offers, and they change only
    /// when the program changes, so they are computed once per load.
    pub symbols: Vec<String>,

    /// The debug session, while one is running.
    pub debug: Option<DebugSession>,

    /// The number of programs loaded in the session.
    ///
    /// The debug session holds the automaton of the program it started on, and
    /// the program takes it back when the debug session ends. A load that
    /// happens in between replaces the program, and the automaton of the debug
    /// session has then nowhere to go: the counter tells the two apart.
    loads: u64,

    /// The number of loads the session had when the debug session started.
    debug_loads: u64,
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
            rule_index: None,
            symbols: Vec::new(),
            debug: None,
            loads: 0,
            debug_loads: 0,
        }
    }

    /// Loads a Quiver file.
    ///
    /// The load either succeeds and replaces the state of the session, or it
    /// fails and leaves the previous state untouched.
    ///
    /// A load restores the automaton as the program declares it: the
    /// mutations the recognitions and the debug sessions made on it are gone
    /// with the program they belonged to.
    pub fn load(&mut self, path: &str) -> Vec<ReportLine> {
        match load_program(path) {
            Err(failure) => vec![ReportLine::with_kind(
                format!("error loading {}: {}", failure.path, failure.detail),
                LineKind::Failure,
            )],
            Ok(summary) => {
                self.program = Some(summary.clone());
                self.chosen = None;
                // A load replaces the program, and the debug session that runs
                // keeps the automaton it holds: the program that is being
                // replaced is not the one the debug session works on.
                self.loads += 1;
                // The index covers the rules of the active strategy: a program
                // that selects a named strategy runs that strategy's rules, and
                // not the top-level ones.
                self.rule_index = Some(build_rule_index(summary.active_strategy.rules.clone()));
                // The symbols are the ones the completion offers, and they
                // change only when the program changes.
                self.symbols = symbols_of(&summary.automaton);
                load_report(&summary)
            }
        }
    }

    /// The summary of the state of the session.
    ///
    /// The summary carries the automaton the session runs against: the one of
    /// the program, and the one the debug session holds while a debug session
    /// runs.
    pub fn summary(&self) -> Option<ProgramSummary> {
        self.program.as_ref().map(|p| {
            let active = self.chosen.as_ref().unwrap_or(&p.active_strategy).clone();
            let mut summary = p.clone_with_strategy(active);
            if let Some(debug) = self.debug.as_ref() {
                summary.automaton = debug.recognizer.automaton.clone();
            }
            summary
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
        // The index must follow the strategy: it covers the rules the strategy
        // fires, and not the ones of the strategy that was active before.
        self.rule_index = Some(build_rule_index(
            self.chosen
                .as_ref()
                .map(|s| s.rules.clone())
                .unwrap_or_default(),
        ));
        vec![ReportLine::new(format!(
            "strategy set to {} (maxIterations={})",
            kind.name(),
            max_iter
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
        self.rule_index = None;
        self.symbols = Vec::new();
        self.trace = false;
        self.nondet = false;
        self.debug = None;
        vec![ReportLine::new("reset")]
    }

    /// The symbols of the loaded program.
    ///
    /// The symbols are the labels of the transitions of the automaton, and the
    /// internal marker is not one of them: it is the transition taken without
    /// consuming a symbol. A symbol whose name is not a plain one is written
    /// the way a program writes it, that is, quoted.
    ///
    /// The symbols are in alphabetical order, and they are the ones the
    /// completion offers.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let session = QuiverSession::new();
    /// assert!(session.symbols().is_empty());
    /// ```
    pub fn symbols(&self) -> &[String] {
        &self.symbols
    }

    /// Whether the session is in the interactive debug mode.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let session = QuiverSession::new();
    /// assert!(!session.debugging());
    /// ```
    pub fn debugging(&self) -> bool {
        self.debug.is_some()
    }

    /// Starts an interactive debug session over an input.
    ///
    /// The debug mode steps a single path, so it always runs the deterministic
    /// recognizer.
    ///
    /// The debug session works on the automaton of the program itself: the
    /// rules that fire rewrite it, and the program keeps the result when the
    /// debug session ends.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let mut session = QuiverSession::new();
    /// // The session holds no program, and the debug mode needs one.
    /// let lines = session.start_debug("a b");
    /// assert_eq!(
    ///     lines[0].text,
    ///     "no automaton/strategy loaded; use :load <file.quiver> first"
    /// );
    /// ```
    pub fn start_debug(&mut self, input: &str) -> Vec<ReportLine> {
        if self.program.is_none() {
            return vec![ReportLine::with_kind(
                NO_PROGRAM.to_string(),
                LineKind::Failure,
            )];
        }
        let symbols = match tokenize_input(input) {
            Ok(symbols) => symbols,
            Err(e) => {
                return vec![ReportLine::with_kind(
                    format!("error: {}", e),
                    LineKind::Failure,
                )];
            }
        };
        let strategy = self.active_strategy();
        let trace = self.trace;
        let max_steps = self.max_steps;
        let rule_index = self.rule_index.clone();
        // The automaton of the program moves into the debug session: the rules
        // that fire rewrite it, and the program takes it back when the debug
        // session ends.
        let automaton = self
            .program
            .as_mut()
            .map(|p| std::mem::take(&mut p.automaton))
            .unwrap_or_default();
        let mut recognizer =
            Recognizer::new(automaton, Some(strategy), trace, max_steps, rule_index);
        recognizer.input = symbols.clone();
        let state = recognizer.state.clone();
        let position = recognizer.position;
        self.debug = Some(DebugSession::new(recognizer));
        // The debug session works on the program as it is now: a load that
        // happens in between replaces the program, and the automaton of the
        // debug session is then dropped with it.
        self.debug_loads = self.loads;
        vec![
            ReportLine::new(format!(
                "debug mode started for {} symbol(s)",
                symbols.len()
            )),
            ReportLine::new(format!("state={} position={}", state, position)),
        ]
    }

    /// Steps the debug session one symbol at a time.
    ///
    /// The method reports no line at all when no debug session is running.
    pub fn debug_step(&mut self) -> Vec<ReportLine> {
        match self.debug.as_mut() {
            None => Vec::new(),
            Some(debug) => match debug.step() {
                Ok(lines) => lines,
                Err(e) => vec![ReportLine::with_kind(
                    format!("error: {}", e),
                    LineKind::Failure,
                )],
            },
        }
    }

    /// Reports the state of the debug session and of the automaton.
    ///
    /// The method reports no line at all when no debug session is running.
    pub fn debug_inspect(&self) -> Vec<ReportLine> {
        match self.debug.as_ref() {
            None => Vec::new(),
            Some(debug) => debug.inspect(),
        }
    }

    /// Runs the debug session to completion, and leaves the debug mode.
    ///
    /// The method reports no line at all when no debug session is running.
    pub fn debug_continue(&mut self) -> Vec<ReportLine> {
        let Some(mut debug) = self.debug.take() else {
            return Vec::new();
        };
        let outcome = debug.continue_to_end();
        // The automaton goes back to the program, with the mutations the debug
        // session made on it.
        if self.loads == self.debug_loads
            && let Some(program) = self.program.as_mut()
        {
            program.automaton = debug.recognizer.automaton;
        }
        match outcome {
            Ok(lines) => lines,
            Err(e) => vec![ReportLine::with_kind(
                format!("error: {}", e),
                LineKind::Failure,
            )],
        }
    }

    /// Leaves the interactive debug session.
    ///
    /// The automaton of the program keeps the mutations the debug session made
    /// on it: only a reload of the program restores it.
    pub fn leave_debug(&mut self) -> Vec<ReportLine> {
        self.release_debug_automaton();
        vec![ReportLine::new("leaving debug mode")]
    }

    /// Recognizes an input (None means use the program's declared input).
    ///
    /// The recognition rewrites the automaton of the program: the rules that
    /// fire insert and remove transitions on it, and the session keeps the
    /// result. A program whose rules change the automaton therefore behaves
    /// differently on the second input it is given than on the first; reloading
    /// the program is what restores the automaton as the program declares it.
    ///
    /// The non-deterministic recognition is the exception: every path works on
    /// a copy of the automaton, and the automaton of the program is left
    /// untouched.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let mut session = QuiverSession::new();
    /// assert_eq!(session.recognize(Some("a"))[0].text, "no automaton/strategy loaded; use :load <file.quiver> first");
    /// ```
    pub fn recognize(&mut self, input: Option<&str>) -> Vec<ReportLine> {
        if self.program.is_none() {
            return vec![ReportLine::with_kind(
                NO_PROGRAM.to_string(),
                LineKind::Failure,
            )];
        }
        let symbols = match input {
            Some(line) => match tokenize_input(line) {
                Ok(symbols) => symbols,
                Err(e) => {
                    return vec![ReportLine::with_kind(
                        format!("error: {}", e),
                        LineKind::Failure,
                    )];
                }
            },
            None => match self.program.as_ref().and_then(|p| p.header.input.clone()) {
                Some(s) => s,
                None => {
                    return vec![ReportLine::with_kind(
                        NO_INPUT.to_string(),
                        LineKind::Failure,
                    )];
                }
            },
        };
        // The strategy is copied out of the program, so that the automaton may
        // be borrowed mutably while the strategy is consulted.
        let strategy = self.active_strategy();
        let trace = self.trace;
        let max_steps = self.max_steps;
        let nondet = self.nondet;
        let rule_index = self.rule_index.as_ref();
        // The automaton is the one of the program, and the one the debug
        // session holds while a debug session runs.
        let automaton = match self.debug.as_mut() {
            Some(debug) => Some(&mut debug.recognizer.automaton),
            None => self.program.as_mut().map(|p| &mut p.automaton),
        };
        let result = match automaton {
            None => Err(RuntimeError::quiver(0, 0, NO_PROGRAM)),
            Some(automaton) => {
                if nondet {
                    crate::interpreter::recognize_nondet(
                        &symbols,
                        automaton,
                        Some(&strategy),
                        trace,
                        max_steps,
                        rule_index,
                    )
                } else {
                    crate::interpreter::recognize(
                        &symbols,
                        automaton,
                        Some(&strategy),
                        trace,
                        max_steps,
                        rule_index,
                    )
                }
            }
        };
        match result {
            Ok(r) => vec![verdict(r)],
            Err(e) => vec![ReportLine::with_kind(
                format!("error: {}", e),
                LineKind::Failure,
            )],
        }
    }

    /// The strategy the session runs.
    ///
    /// The strategy is the one the user chose, and the one of the program when
    /// the user chose none.
    fn active_strategy(&self) -> Strategy {
        let program = self.program.as_ref().expect("the session holds a program");
        self.chosen
            .clone()
            .unwrap_or_else(|| program.active_strategy.clone())
    }

    /// Gives the automaton of the debug session back to the program.
    ///
    /// The method is how the mutations the debug session made survive the end
    /// of the debug session: the program keeps the automaton as the debug
    /// session left it.
    ///
    /// The automaton goes back to the program only when the program is still
    /// the one the debug session started on: a load that happened in between
    /// replaced it, and the automaton of the debug session is then dropped,
    /// the way the reference implementation drops it with the program it
    /// belonged to.
    fn release_debug_automaton(&mut self) {
        let Some(debug) = self.debug.take() else {
            return;
        };
        if self.loads != self.debug_loads {
            return;
        }
        if let Some(program) = self.program.as_mut() {
            program.automaton = debug.recognizer.automaton;
        }
    }

    /// Recognizes an input with the trace turned on.
    ///
    /// The trace is turned on for the run alone: the flag of the session is
    /// left as it was.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let mut session = QuiverSession::new();
    /// assert_eq!(session.step("a")[0].text, "no automaton/strategy loaded; use :load <file.quiver> first");
    /// assert!(!session.trace);
    /// ```
    pub fn step(&mut self, input: &str) -> Vec<ReportLine> {
        let saved = self.trace;
        self.trace = true;
        let lines = self.recognize(Some(input));
        self.trace = saved;
        lines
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

/// The interactive debug session: the step-by-step walk over an input.
///
/// The debug session drives a [`Recognizer`]: it steps one symbol of the input
/// at a time, it reports the state of the automaton, and it can run the rest
/// of the input in one go.
///
/// # Examples
///
/// ```
/// use quiver_rs::interpreter::Recognizer;
/// use quiver_rs::model::Automaton;
/// use quiver_rs::session::DebugSession;
///
/// let mut debug = DebugSession::new(Recognizer::new(Automaton::new("q0"), None, false, 100, None));
/// debug.recognizer.input = vec!["a".to_string()];
/// assert!(debug.step().unwrap()[0].text.starts_with("step position="));
/// ```
pub struct DebugSession {
    /// The recognizer the session drives.
    pub recognizer: Recognizer,
}

impl DebugSession {
    /// Builds a debug session over a recognizer.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::interpreter::Recognizer;
    /// use quiver_rs::model::Automaton;
    /// use quiver_rs::session::DebugSession;
    ///
    /// let debug = DebugSession::new(Recognizer::new(Automaton::new("q0"), None, false, 100, None));
    /// assert_eq!(debug.recognizer.state, "q0");
    /// ```
    pub fn new(recognizer: Recognizer) -> Self {
        DebugSession { recognizer }
    }

    /// Steps one symbol of the input.
    ///
    /// The lines report the position and the state the recognizer rests in, the
    /// state the transition leads to, and the rejection when there is no
    /// transition for the symbol.
    ///
    /// # Errors
    ///
    /// The method fails when the fuel is exhausted, or when a rule that fires
    /// fails while it computes a value.
    pub fn step(&mut self) -> Result<Vec<ReportLine>, RuntimeError> {
        if self.recognizer.finished {
            return Ok(vec![result_line(
                format!("debug finished; result={}", show(self.recognizer.result)),
                self.recognizer.result == Some(true),
            )]);
        }
        let outcome = self.recognizer.step()?;
        match outcome {
            None => Ok(vec![result_line(
                format!("no more input; result={}", show(self.recognizer.result)),
                self.recognizer.result == Some(true),
            )]),
            Some(r) => {
                let mut lines = vec![ReportLine::new(format!(
                    "step position={}: state={}",
                    self.recognizer.position, self.recognizer.state
                ))];
                lines.push(ReportLine::new(format!(
                    "  transition fired: {}",
                    r.next_state
                        .clone()
                        .unwrap_or_else(|| "none (rejected)".to_string())
                )));
                if r.next_state.is_none() {
                    lines.push(ReportLine::with_kind(
                        "  result: false (no transition for current symbol)".to_string(),
                        LineKind::Rejected,
                    ));
                }
                Ok(lines)
            }
        }
    }

    /// Reports the state of the recognizer and of the automaton.
    ///
    /// The report names the input, the position in it, the state the recognizer
    /// rests in, whether the recognition is finished, its result, and the
    /// transitions of the automaton as they are at that moment.
    pub fn inspect(&self) -> Vec<ReportLine> {
        let rec = &self.recognizer;
        let mut lines = vec![ReportLine::new(format!("input: {}", rec.input.join(", ")))];
        lines.push(ReportLine::new(format!(
            "position: {} / {}",
            rec.position,
            rec.input.len()
        )));
        lines.push(ReportLine::new(format!("state: {}", rec.state)));
        lines.push(ReportLine::new(format!("finished: {}", rec.finished)));
        lines.push(ReportLine::new(format!("result: {}", show(rec.result))));
        let mut states: Vec<&String> = rec.automaton.states.iter().collect();
        states.sort();
        lines.push(ReportLine::new(format!(
            "automaton states: {}",
            states
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<&str>>()
                .join(",")
        )));
        let mut accepting: Vec<&String> = rec.automaton.accepting.iter().collect();
        accepting.sort();
        lines.push(ReportLine::new(format!(
            "accepting: {}",
            accepting
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<&str>>()
                .join(",")
        )));
        lines.push(ReportLine::new(format!(
            "transitions ({}):",
            rec.automaton.transitions.len()
        )));
        for t in &rec.automaton.transitions {
            lines.push(ReportLine::new(format!(
                "  ({}, {}) -> ({}, {})",
                t.from,
                t.label.render(),
                t.to,
                crate::model::value_to_string(&t.value)
            )));
        }
        lines
    }

    /// Runs the recognition to completion.
    ///
    /// # Errors
    ///
    /// The method fails when the fuel is exhausted, or when a rule that fires
    /// fails while it computes a value.
    pub fn continue_to_end(&mut self) -> Result<Vec<ReportLine>, RuntimeError> {
        let result = self.recognizer.run_to_completion()?;
        Ok(vec![result_line(
            format!("run to completion: result={}", result),
            result,
        )])
    }
}

/// The line that reports a result the debug mode reached.
///
/// # Examples
///
/// ```
/// use quiver_rs::session::result_line;
///
/// assert_eq!(result_line("done".to_string(), true).text, "done");
/// ```
pub fn result_line(text: String, result: bool) -> ReportLine {
    ReportLine::with_kind(
        text,
        if result {
            LineKind::Recognized
        } else {
            LineKind::Rejected
        },
    )
}

/// The rendering of a result that may not be known yet.
///
/// The result of a recognition is `None` while the recognition runs, and the
/// report of the debug mode shows it as `null`, the way the reference
/// implementation does.
fn show(result: Option<bool>) -> String {
    match result {
        None => "null".to_string(),
        Some(r) => r.to_string(),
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
///
/// The line is read with the lexer of the language: a bare token is one symbol,
/// and its name is the text of the token; a quoted string is one symbol, and its
/// name is the text of the string; an integer is one symbol, and its name is
/// the text of the number; the commas separate the symbols, and they may be
/// left out; a comment is ignored.
///
/// The reserved word `epsilon` is an error: it denotes the internal transition,
/// and the symbol named `epsilon` is written as a quoted string.
///
/// # Errors
///
/// The function fails when the line holds a token that is not a symbol, and when
/// the line cannot be read at all.
///
/// # Examples
///
/// ```
/// use quiver_rs::session::tokenize_input;
///
/// assert_eq!(tokenize_input("a, b").unwrap(), vec!["a".to_string(), "b".to_string()]);
/// assert_eq!(tokenize_input("\"a b\"").unwrap(), vec!["a b".to_string()]);
/// ```
pub fn tokenize_input(line: &str) -> Result<Vec<String>, RuntimeError> {
    let tokens =
        crate::lexer::lex(line).map_err(|e| RuntimeError::quiver(e.line, e.column, e.message))?;
    let mut symbols = Vec::new();
    for token in tokens {
        match token {
            Token::Ident { name, .. } => symbols.push(name),
            Token::StringLit { text, .. } => symbols.push(text),
            Token::IntLit { num, .. } => symbols.push(num),
            Token::Comma { .. } => {}
            Token::Comment { .. } => {}
            Token::Epsilon { line, column } => {
                return Err(RuntimeError::quiver(line, column, RESERVED_EPSILON));
            }
            other => {
                let (line, column) = other.reported_position();
                return Err(RuntimeError::quiver(
                    line,
                    column,
                    format!("Unexpected token in the input: {}", other.class_name()),
                ));
            }
        }
    }
    Ok(symbols)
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
    ///
    /// The line is a command when it starts with a colon, and an input to
    /// recognize otherwise. While a debug session runs, the line is a command
    /// of the debug mode.
    pub fn execute(&mut self, line: &str) -> ReplResult {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return ReplResult {
                lines: Vec::new(),
                finished: false,
            };
        }
        if self.debugging() {
            return self.execute_debug(trimmed);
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
                lines: self.step(arg.as_str()),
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
            "debug" => ReplResult {
                lines: self.start_debug(arg.as_str()),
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

    /// Executes one line typed in the debug mode.
    ///
    /// The commands of the debug mode are the ones that drive the step-by-step
    /// walk over the input: `:step`, `:inspect`, `:continue` and `:quit`.
    fn execute_debug(&mut self, trimmed: &str) -> ReplResult {
        let name = command_name_of(trimmed);
        match name.as_str() {
            "step" => ReplResult {
                lines: self.debug_step(),
                finished: false,
            },
            "inspect" => ReplResult {
                lines: self.debug_inspect(),
                finished: false,
            },
            "continue" | "c" => ReplResult {
                lines: self.debug_continue(),
                finished: false,
            },
            "quit" | "exit" => ReplResult {
                lines: self.leave_debug(),
                finished: false,
            },
            "help" => ReplResult {
                lines: debug_help(),
                finished: false,
            },
            _ => ReplResult {
                lines: vec![ReportLine::with_kind(
                    "unknown debug command; type :help for debug commands".to_string(),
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

/// The help of the interactive debug mode.
///
/// The help names the commands of the debug mode, one per line, and the width
/// of the column of the usages is the width of the longest one.
///
/// # Examples
///
/// ```
/// use quiver_rs::session::debug_help;
///
/// assert_eq!(debug_help()[0].text, "Debug commands:");
/// ```
pub fn debug_help() -> Vec<ReportLine> {
    let commands = &[
        (":step", "step one input symbol"),
        (":inspect", "show current state, position, and automaton"),
        (":continue / :c", "run to completion"),
        (":quit / :exit", "exit debug mode (return to REPL)"),
        (":help", "show this help"),
    ];
    let width = commands.iter().map(|(u, _)| u.len()).max().unwrap_or(0);
    let mut lines = vec![ReportLine::new("Debug commands:")];
    for (usage, desc) in commands {
        lines.push(ReportLine::new(format!(
            "  {:width$}   {}",
            usage,
            desc,
            width = width
        )));
    }
    lines
}
