// SPDX-License-Identifier: GPL-3.0-or-later

//! The loader of the programs and the reports of the tool.
//!
//! The module turns the declarations of the parser into a program: it resolves
//! the includes, builds the automaton of the header and decides the strategy the
//! run consults. It also owns [`run_quiver`], the entry point of the library.

use crate::error::{QuiverError, RuntimeError};
use crate::interpreter::{check_epsilon_cycles, recognize, recognize_nondet};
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
    let body = load_body(source, base_dir, source_path)
        .map_err(|e| RuntimeError::quiver(0, 0, e.message))?;
    let symbols: Vec<String> = match input {
        Some(s) => s.to_vec(),
        None => match body.fsm.as_ref().and_then(|f| match f {
            Decl::Fsm { input, .. } => input.clone(),
            _ => None,
        }) {
            Some(s) => s,
            None => {
                return Err(RuntimeError::quiver(
                    0,
                    0,
                    "the program declares no input; give one on the command line",
                ));
            }
        },
    };
    let strategy = Some(&body.active_strategy);
    if nondet {
        recognize_nondet(&symbols, &body.automaton, strategy, trace, max_steps)
    } else {
        recognize(&symbols, &body.automaton, strategy, trace, max_steps)
    }
}
