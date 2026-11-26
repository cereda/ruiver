// SPDX-License-Identifier: GPL-3.0-or-later

//! The loader of the programs and the reports of the tool.
//!
//! The module turns the declarations of the parser into a program: it resolves
//! the includes, builds the automaton of the header and decides the strategy the
//! run consults. It also owns [`run_quiver`], the entry point of the library.
//!
//! The reports live here as well, and not in the interactive session, so that the
//! session and the `inspect` command report the same facts about the same
//! program: [`ProgramSummary`] is the summary of a loaded program, and
//! [`load_report`], [`rules_report`] and [`inspect_report`] render it.

use crate::colour::ReportLine;
use crate::error::{QuiverError, RuntimeError};
use crate::interpreter::{
    build_rule_index, check_epsilon_cycles, expr_to_string, recognize, recognize_nondet,
};
use crate::model::*;
use crate::parser::{Decl, parse_source};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Parses a program and builds its body: the header, rules, strategies, and automaton.
pub fn load_body(
    source: &str,
    base_dir: &str,
    source_path: Option<&str>,
) -> Result<LoadedProgram, QuiverError> {
    let decls = parse_source(source)?;
    let mut included = std::collections::HashSet::new();
    let mut chain = std::collections::HashSet::new();
    if let Some(path) = source_path {
        let canonical = canonical_path(Path::new(path));
        included.insert(canonical.clone());
        chain.insert(canonical);
    }
    let resolved = resolve_includes(decls, base_dir, &mut included, &mut chain)?;
    let fsm = resolved.iter().find_map(|d| match d {
        Decl::Fsm { .. } => Some(d.clone()),
        _ => None,
    });
    let rules: Vec<Rule> = resolved
        .iter()
        .filter_map(|d| match d {
            Decl::RuleDecl { rule } => Some(rule.clone()),
            _ => None,
        })
        .collect();
    let strategies: Vec<Strategy> = resolved
        .iter()
        .filter_map(|d| match d {
            Decl::StrategyDecl { strategy } => Some(strategy.clone()),
            _ => None,
        })
        .collect();
    let active = fsm
        .as_ref()
        .and_then(|f| match f {
            Decl::Fsm { strategy_label, .. } => strategy_label.clone(),
            _ => None,
        })
        .and_then(|label| strategies.iter().rev().find(|s| s.label == label).cloned())
        .unwrap_or_else(|| Strategy {
            label: "default".to_string(),
            kind: StrategyKind::First,
            max_iterations: DEFAULT_MAX_ITERATIONS,
            rules: rules.clone(),
        });
    let automaton = build_automaton(fsm.as_ref())?;
    check_epsilon_cycles(&automaton, &active.rules)?;
    Ok(LoadedProgram {
        fsm,
        rules,
        strategies,
        active_strategy: active,
        automaton,
    })
}

/// The outcome of loading a Quiver program.
#[derive(Debug, Clone)]
pub struct LoadedProgram {
    /// The header of the program, when it declares one.
    pub fsm: Option<Decl>,

    /// The top-level rules of the program, in source order.
    pub rules: Vec<Rule>,

    /// The strategies the program declares, in source order.
    pub strategies: Vec<Strategy>,

    /// The strategy the run consults: the one the header names, or the top-level
    /// rules with the `first` kind.
    pub active_strategy: Strategy,

    /// The automaton the header declares.
    pub automaton: Automaton,
}

/// The facts of the header of a program.
///
/// The facts are what the header says about the automaton and about the input of
/// the run; a program with no header has no facts but the absence of the header
/// itself.
///
/// # Examples
///
/// ```
/// use quiver_rs::program::HeaderFacts;
///
/// let facts = HeaderFacts::none();
/// assert!(!facts.present);
/// assert!(facts.states.is_empty());
/// ```
#[derive(Debug, Clone)]
pub struct HeaderFacts {
    /// Whether the program declares an FSM header.
    pub present: bool,

    /// The initial state of the automaton.
    pub start: Option<String>,

    /// The accepting states of the automaton.
    pub accepting: Vec<String>,

    /// The states of the automaton, in alphabetical order.
    pub states: Vec<String>,

    /// The symbols the automaton reacts to, in alphabetical order.
    pub alphabet: Vec<String>,

    /// The number of transitions of the automaton.
    pub transitions: usize,

    /// The input the program declares, or `None` when it declares none.
    pub input: Option<Vec<String>>,
}

impl HeaderFacts {
    /// The facts of a program that declares no FSM header.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::program::HeaderFacts;
    ///
    /// let facts = HeaderFacts::none();
    /// assert!(!facts.present);
    /// assert_eq!(facts.transitions, 0);
    /// ```
    pub fn none() -> Self {
        HeaderFacts {
            present: false,
            start: None,
            accepting: Vec::new(),
            states: Vec::new(),
            alphabet: Vec::new(),
            transitions: 0,
            input: None,
        }
    }
}

/// The summary of a loaded Quiver program.
///
/// The summary is what the surfaces of the tool render: the interactive session
/// reports it when a program is loaded, and the `inspect` command reports it as
/// well. The summary knows nothing of the terminal, so the two surfaces agree on
/// the facts and differ only on the way they show them.
///
/// # Examples
///
/// ```
/// use quiver_rs::program::load_program;
///
/// let outcome = load_program("does-not-exist.quiver");
/// assert!(outcome.is_err());
/// ```
#[derive(Debug, Clone)]
pub struct ProgramSummary {
    /// The path of the file the program was loaded from.
    pub path: String,

    /// The top-level rules of the program, in source order.
    pub rules: Vec<Rule>,

    /// The named strategies of the program, in source order.
    pub strategies: Vec<Strategy>,

    /// The strategy the run consults.
    pub active_strategy: Strategy,

    /// The automaton of the program: the one the header builds, and the default
    /// one when the program declares no header.
    pub automaton: Automaton,

    /// The facts of the header of the program.
    pub header: HeaderFacts,
}

/// The outcome of a load that failed.
///
/// The failure carries the path of the file that failed and the reason of the
/// failure; a failed load never leaves a half-built program behind, since the
/// summary is built before it is returned.
///
/// # Examples
///
/// ```
/// use quiver_rs::program::{load_program, LoadFailure};
///
/// let failure = load_program("does-not-exist.quiver").unwrap_err();
/// assert_eq!(failure.path, "does-not-exist.quiver");
/// assert!(!failure.detail.is_empty());
/// ```
#[derive(Debug, Clone)]
pub struct LoadFailure {
    /// The path of the file that failed.
    pub path: String,

    /// The reason of the failure.
    pub detail: String,
}

impl std::fmt::Display for LoadFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.detail)
    }
}

impl std::error::Error for LoadFailure {}

/// Loads a Quiver program and summarizes it.
///
/// The load either succeeds and yields the summary of the program, or it fails
/// and yields the reason.
///
/// # Errors
///
/// The function fails when the file cannot be read, or when the program it holds
/// is malformed.
///
/// # Examples
///
/// ```
/// use quiver_rs::program::load_program;
///
/// let outcome = load_program("does-not-exist.quiver");
/// assert!(outcome.is_err());
/// ```
pub fn load_program(path: &str) -> Result<ProgramSummary, LoadFailure> {
    // The load must survive any bad input, be it a parse error, an unreadable
    // file or a malformed mapping, and a failure reports the reason and loads
    // nothing.
    let file = Path::new(path);
    let source = match fs::read_to_string(file) {
        Ok(source) => source,
        Err(e) => {
            return Err(LoadFailure {
                path: path.to_string(),
                detail: e.to_string(),
            });
        }
    };
    // The `include` directives are resolved relative to the directory of the
    // loaded file, not to the working directory.
    let base_dir = file
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| ".".to_string());
    let absolute = fs::canonicalize(file)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| file.to_string_lossy().to_string());
    match load_body(&source, &base_dir, Some(&absolute)) {
        Ok(body) => Ok(ProgramSummary {
            path: path.to_string(),
            rules: body.rules,
            strategies: body.strategies,
            active_strategy: body.active_strategy,
            automaton: body.automaton.clone(),
            header: header_facts(body.fsm.as_ref(), &body.automaton),
        }),
        Err(e) => Err(LoadFailure {
            path: path.to_string(),
            detail: e.to_string(),
        }),
    }
}

/// The facts of the header of a program.
///
/// The facts of a program with no header are the facts of an absent header.
fn header_facts(fsm: Option<&Decl>, automaton: &Automaton) -> HeaderFacts {
    match fsm {
        None => HeaderFacts::none(),
        Some(Decl::Fsm {
            start,
            accepting,
            input,
            ..
        }) => {
            let mut states: Vec<String> = automaton.states.iter().cloned().collect();
            states.sort();
            HeaderFacts {
                present: true,
                start: Some(start.clone()),
                accepting: accepting.clone(),
                states,
                alphabet: symbols_of(automaton),
                transitions: automaton.transitions.len(),
                input: input.clone(),
            }
        }
        Some(_) => HeaderFacts::none(),
    }
}

/// The symbols an automaton reacts to.
///
/// The symbols are the labels of the transitions of the automaton, and the
/// internal marker is not one of them: it is the transition taken without
/// consuming a symbol. A symbol whose name is not a plain one is written the way
/// a program writes it, that is, quoted.
///
/// # Examples
///
/// ```
/// use quiver_rs::model::Automaton;
/// use quiver_rs::program::symbols_of;
///
/// let mut automaton = Automaton::new("q0");
/// automaton.add_transition_symbol("q0", "b", "q1", quiver_rs::model::Value::symbol("b"));
/// assert_eq!(symbols_of(&automaton), vec!["b".to_string()]);
/// ```
pub fn symbols_of(automaton: &Automaton) -> Vec<String> {
    let mut names: Vec<String> = automaton
        .transitions
        .iter()
        .filter_map(|t| match &t.label {
            Label::Symbol { name } => Some(name.clone()),
            Label::Internal => None,
        })
        .map(|name| {
            if is_plain_symbol_name(&name) {
                name
            } else {
                quote_symbol_name(&name)
            }
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

/// The line that reports one rule.
///
/// # Examples
///
/// ```
/// use quiver_rs::model::Rule;
/// use quiver_rs::program::rule_line;
///
/// let rule = Rule {
///     pattern: quiver_rs::model::Expr::sym("a"),
///     guard: None,
///     clauses: Vec::new(),
/// };
/// assert_eq!(rule_line(0, &rule), "[0] a => { 0 clause(s) }");
/// ```
pub fn rule_line(index: usize, rule: &Rule) -> String {
    format!(
        "[{}] {} => {{ {} clause(s) }}",
        index,
        expr_to_string(&rule.pattern),
        rule.clauses.len()
    )
}

/// The report of a successful load.
///
/// # Examples
///
/// ```
/// use quiver_rs::program::load_report;
/// ```
pub fn load_report(summary: &ProgramSummary) -> Vec<ReportLine> {
    let mut lines = vec![ReportLine::new(format!(
        "Loaded {}: {} rule(s), {} strategy(ies)",
        summary.path,
        summary.rules.len(),
        summary.strategies.len()
    ))];
    let header = &summary.header;
    if !header.present {
        lines.push(ReportLine::new(
            "  (no FSM header; recognition requires :load a file with @fsm)",
        ));
        return lines;
    }
    lines.push(ReportLine::new(format!(
        "  FSM: start={}, accepting={}",
        header.start.as_deref().unwrap_or(""),
        header.accepting.join(",")
    )));
    lines.push(ReportLine::new(format!(
        "  mapping: {} transition(s)",
        header.transitions
    )));
    lines.push(ReportLine::new(format!(
        "  input: {}",
        input_fact(header.input.as_deref())
    )));
    lines
}

/// The fact about the input of a program.
///
/// # Examples
///
/// ```
/// use quiver_rs::program::input_fact;
///
/// assert_eq!(
///     input_fact(None),
///     "(none declared; give one on the command line)"
/// );
/// assert_eq!(input_fact(Some(&["a".to_string()])), "1 symbol(s): a");
/// ```
pub fn input_fact(input: Option<&[String]>) -> String {
    match input {
        None => "(none declared; give one on the command line)".to_string(),
        Some(symbols) => format!("{} symbol(s): {}", symbols.len(), symbols.join(", ")),
    }
}

/// The report of the rules of a program.
///
/// The report names the rules the active strategy fires, the rules the strategy
/// does not consult, and the strategy itself.
///
/// # Examples
///
/// ```
/// use quiver_rs::program::{load_program, rules_report};
///
/// let outcome = load_program("does-not-exist.quiver");
/// assert!(outcome.is_err());
/// ```
pub fn rules_report(summary: &ProgramSummary) -> Vec<ReportLine> {
    let active = &summary.active_strategy.rules;
    if summary.rules.is_empty() && active.is_empty() {
        return vec![ReportLine::new("(no rules loaded)")];
    }
    let mut lines = vec![ReportLine::new(format!("Loaded rules ({}):", active.len()))];
    for (i, rule) in active.iter().enumerate() {
        lines.push(ReportLine::new(format!("  {}", rule_line(i, rule))));
    }
    // The selection of a strategy is exclusive: a program that names a strategy
    // in its header runs that strategy's rules and not the top-level ones. The
    // top-level rules that the strategy does not consult are listed separately,
    // so that the session shows what the program declares as well as what it
    // runs.
    let shadowed: Vec<&Rule> = summary
        .rules
        .iter()
        .filter(|rule| !active.contains(rule))
        .collect();
    if !shadowed.is_empty() {
        lines.push(ReportLine::new(format!(
            "Top-level rules ({}), not consulted by the active strategy:",
            shadowed.len()
        )));
        for (i, rule) in shadowed.iter().enumerate() {
            lines.push(ReportLine::new(format!("  {}", rule_line(i, rule))));
        }
    }
    lines.push(ReportLine::new(format!(
        "Active strategy: {} ({} rules)",
        summary.active_strategy.kind.name(),
        active.len()
    )));
    lines
}

/// The report of a program, for the `inspect` command.
///
/// The report is the summary of the program in one block: the facts of the
/// header, the strategies, and the rules the run consults.
///
/// # Examples
///
/// ```
/// use quiver_rs::program::{inspect_report, load_program};
///
/// let outcome = load_program("does-not-exist.quiver");
/// assert!(outcome.is_err());
/// ```
pub fn inspect_report(summary: &ProgramSummary) -> Vec<ReportLine> {
    let mut lines = vec![ReportLine::new(format!("Program: {}", summary.path))];
    lines.push(ReportLine::new(format!(
        "  top-level rules: {}",
        summary.rules.len()
    )));
    lines.push(ReportLine::new(format!(
        "  strategies: {}",
        summary.strategies.len()
    )));
    lines.extend(header_lines(&summary.header));
    let active = &summary.active_strategy;
    lines.push(ReportLine::new(format!(
        "  active strategy: {} ({}, {} rules)",
        active.label,
        active.kind.name(),
        active.rules.len()
    )));
    if !summary.strategies.is_empty() {
        lines.push(ReportLine::new("  strategies:"));
        for strategy in &summary.strategies {
            lines.push(ReportLine::new(format!(
                "    {} ({}, {} rules)",
                strategy.label,
                strategy.kind.name(),
                strategy.rules.len()
            )));
        }
    }
    lines.extend(rule_lines(summary));
    lines
}

/// The lines that report the facts of the header of a program.
fn header_lines(header: &HeaderFacts) -> Vec<ReportLine> {
    if !header.present {
        return vec![ReportLine::new(
            "  (no FSM header; recognition requires a file with @fsm)",
        )];
    }
    vec![
        ReportLine::new(format!(
            "  FSM: start={}, accepting={}",
            header.start.as_deref().unwrap_or(""),
            header.accepting.join(",")
        )),
        ReportLine::new(format!("    states: {}", header.states.join(", "))),
        ReportLine::new(format!("    alphabet: {}", header.alphabet.join(", "))),
        ReportLine::new(format!("    transitions: {}", header.transitions)),
        ReportLine::new(format!("  input: {}", input_fact(header.input.as_deref()))),
    ]
}

/// The lines that report the rules of a program.
fn rule_lines(summary: &ProgramSummary) -> Vec<ReportLine> {
    let active = &summary.active_strategy.rules;
    let mut lines = Vec::new();
    if !active.is_empty() {
        lines.push(ReportLine::new("  rules:"));
        for (i, rule) in active.iter().enumerate() {
            lines.push(ReportLine::new(format!("    {}", rule_line(i, rule))));
        }
    }
    let shadowed: Vec<&Rule> = summary
        .rules
        .iter()
        .filter(|rule| !active.contains(rule))
        .collect();
    if !shadowed.is_empty() {
        lines.push(ReportLine::new(format!(
            "  top-level rules ({}), not consulted by the active strategy:",
            shadowed.len()
        )));
        for (i, rule) in shadowed.iter().enumerate() {
            lines.push(ReportLine::new(format!("    {}", rule_line(i, rule))));
        }
    }
    lines
}

/// Recursively resolves `include` directives, merging declarations from included files.
pub fn resolve_includes(
    decls: Vec<Decl>,
    base_dir: &str,
    included: &mut std::collections::HashSet<String>,
    chain: &mut std::collections::HashSet<String>,
) -> Result<Vec<Decl>, QuiverError> {
    let mut result = Vec::new();
    for decl in decls {
        match decl {
            Decl::IncludeDecl { path } => {
                let resolved_file = if Path::new(&path).is_absolute() {
                    PathBuf::from(&path)
                } else {
                    Path::new(base_dir).join(&path)
                };
                let resolved_path = canonical_path(resolved_file.as_path());
                if chain.contains(&resolved_path) {
                    return Err(QuiverError::syntax(
                        0,
                        0,
                        format!("Circular include detected: {}", resolved_path),
                    ));
                }
                if !included.insert(resolved_path.clone()) {
                    continue; // already merged
                }
                let included_source = fs::read_to_string(&resolved_file)
                    .map_err(|e| QuiverError::syntax(0, 0, format!("Cannot read file: {}", e)))?;
                let included_decls = parse_source(&included_source)?;
                chain.insert(resolved_path.clone());
                let sub_base = resolved_file
                    .parent()
                    .unwrap_or(Path::new("."))
                    .to_string_lossy()
                    .to_string();
                let mut sub = resolve_includes(included_decls, &sub_base, included, chain)?;
                chain.remove(&resolved_path);
                result.append(&mut sub);
            }
            other => result.push(other),
        }
    }
    Ok(result)
}

/// The canonical path of a file.
fn canonical_path(path: &Path) -> String {
    path.canonicalize()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| path.to_string_lossy().to_string())
}

/// Builds the automaton declared by an FSM header.
pub fn build_automaton(fsm: Option<&Decl>) -> Result<Automaton, QuiverError> {
    let start = match fsm {
        Some(Decl::Fsm { start, .. }) => start.clone(),
        _ => "q0".to_string(),
    };
    let mut automaton = Automaton {
        start: start.clone(),
        states: std::collections::HashSet::from([start.clone()]),
        accepting: std::collections::HashSet::new(),
        transitions: Vec::new(),
        fresh_counter: 0,
    };
    if let Some(Decl::Fsm {
        accepting, mapping, ..
    }) = fsm
    {
        for a in accepting {
            automaton.accepting.insert(a.clone());
            automaton.states.insert(a.clone());
        }
        for arrow in mapping {
            let entry = mapping_entry(arrow)?;
            let value = crate::interpreter::eval_expr(
                &entry.value,
                &BTreeMap::new(),
                &start,
                &mut automaton,
            )
            .map_err(|e| QuiverError::syntax(0, 0, format!("{}", e)))?;
            automaton.add_transition(&entry.from, entry.label, &entry.to, value);
        }
    }
    Ok(automaton)
}

/// A transition declared in the `mapping` block.
#[derive(Debug, Clone)]
pub struct MappingEntry {
    /// The name of the state the transition leaves.
    pub from: String,

    /// The label of the transition: the symbol it reacts to, or the internal
    /// marker.
    pub label: Label,

    /// The name of the state the transition reaches.
    pub to: String,

    /// The expression that holds the value of the transition.
    pub value: Expr,
}

/// Validates a mapping entry.
pub fn mapping_entry(arrow: &Expr) -> Result<MappingEntry, QuiverError> {
    match arrow {
        Expr::Arrow { left, right } => {
            let from_pair = match left.as_ref() {
                Expr::Pair { left, right } => Some((left, right)),
                _ => None,
            }
            .ok_or_else(|| {
                QuiverError::syntax(
                    0,
                    0,
                    "Invalid FSM mapping: expected (state, symbol) -> (state, value)",
                )
            })?;
            let to_pair = match right.as_ref() {
                Expr::Pair { left, right } => Some((left, right)),
                _ => None,
            }
            .ok_or_else(|| {
                QuiverError::syntax(
                    0,
                    0,
                    "Invalid FSM mapping: expected (state, symbol) -> (state, value)",
                )
            })?;
            let from = match from_pair.0.as_ref() {
                Expr::Sym { name } => name.clone(),
                _ => {
                    return Err(QuiverError::syntax(
                        0,
                        0,
                        "Invalid FSM mapping: expected a state",
                    ));
                }
            };
            let label = match from_pair.1.as_ref() {
                Expr::Epsilon => Label::Internal,
                Expr::Sym { name } => Label::Symbol { name: name.clone() },
                _ => {
                    return Err(QuiverError::syntax(
                        0,
                        0,
                        "Invalid FSM mapping: expected a symbol",
                    ));
                }
            };
            let to = match to_pair.0.as_ref() {
                Expr::Sym { name } => name.clone(),
                _ => {
                    return Err(QuiverError::syntax(
                        0,
                        0,
                        "Invalid FSM mapping: expected a state",
                    ));
                }
            };
            Ok(MappingEntry {
                from,
                label,
                to,
                value: (**to_pair.1).clone(),
            })
        }
        _ => Err(QuiverError::syntax(
            0,
            0,
            "Invalid FSM mapping: expected an arrow",
        )),
    }
}

/// The top-level entry point: parses a Quiver source and recognizes the given input.
pub fn run_quiver(
    source: &str,
    input: Option<&[String]>,
    trace: bool,
    max_steps: u64,
    base_dir: &str,
    source_path: Option<&str>,
    nondet: bool,
) -> Result<bool, RuntimeError> {
    // The failure of the loader keeps the position of the place that failed:
    // the reference implementation reports the failure of the source as it
    // is, and the position is part of the failure.
    let mut body = load_body(source, base_dir, source_path)
        .map_err(|e| RuntimeError::quiver(e.line, e.column, e.message))?;
    let symbols: Vec<String> = match input {
        Some(s) => s.to_vec(),
        None => match body.fsm.as_ref().and_then(|f| match f {
            Decl::Fsm { input, .. } => input.clone(),
            _ => None,
        }) {
            Some(s) => s,
            None => {
                // (the absence of an input is a failure of the run, and not a
                //  failure of the source: it carries no position)
                return Err(RuntimeError::NoInput);
            }
        },
    };
    let strategy = Some(&body.active_strategy);
    // The index of the rules is built once, and every step of the run consults
    // it: the rules whose pattern may not match the subject are not tried.
    let index = build_rule_index(body.active_strategy.rules.clone());
    if nondet {
        recognize_nondet(
            &symbols,
            &body.automaton,
            strategy,
            trace,
            max_steps,
            Some(&index),
        )
    } else {
        // The run rewrites the automaton of the program: the body is thrown
        // away when the run ends, and the mutations are of no consequence.
        recognize(
            &symbols,
            &mut body.automaton,
            strategy,
            trace,
            max_steps,
            Some(&index),
        )
    }
}
