// SPDX-License-Identifier: GPL-3.0-or-later

//! The interpreter of the language.
//!
//! The module owns the semantics of Quiver:
//!
//! - [`match_term`] matches a pattern against a subject and produces the bindings
//!   of the variables;
//! - [`eval_expr`] evaluates an expression in an environment;
//! - [`step`] takes one transition, fires the rules that match it and returns the
//!   next state;
//! - [`recognize`] and [`recognize_nondet`] recognize an input, deterministically
//!   or not;
//! - [`build_rule_index`] indexes the rules by the head of their pattern, so that a
//!   step only consults the rules that may fire;
//! - [`apply_sweep`] runs a sweep over the transitions of the automaton.
//!
//! The subject of a rule is the transition being taken, written as a pair of pairs:
//! `((from, symbol), (to, value))`. A clause whose right-hand side is a pair of
//! that shape replaces a transition, and a clause whose right-hand side is the key
//! alone removes one.

use crate::error::{QuiverError, RuntimeError};
use crate::model::*;
use num_bigint::BigInt;
use std::collections::BTreeMap;

/// The failure reported when a value has an unexpected type.
///
/// The wording is the one of the reference implementation: the name of the type
/// that was expected, and the name of the type that was found.
///
/// # Examples
///
/// ```
/// use quiver_rs::interpreter::type_error;
/// use quiver_rs::model::Value;
///
/// let error = type_error("integer", &Value::symbol("q0"));
/// assert_eq!(error.to_string(), "line 0:col 0: Expected a integer value, got symbol");
/// ```
pub fn type_error(expected: &str, value: &Value) -> RuntimeError {
    RuntimeError::quiver(
        0,
        0,
        format!(
            "Expected a {} value, got {}",
            expected,
            value.r#type().name()
        ),
    )
}

/// Matches a pattern against a subject, producing the bindings of the variables.///
/// The result is `None` when the pattern does not match the subject, and the
/// environment of the bindings otherwise. The bindings of the environment that
/// the caller holds are carried over, so that a match extends an environment
/// instead of replacing it.
///
/// # Examples
///
/// ```
/// use quiver_rs::interpreter::match_term;
/// use quiver_rs::model::{Expr, Value};
///
/// let pattern = Expr::sym("a");
/// let subject = Value::symbol("a");
/// assert!(match_term(&pattern, &subject, &Default::default()).is_some());
/// ```
pub fn match_term(expr: &Expr, subject: &Value, env: &Env) -> Option<Env> {
    match expr {
        Expr::Sym { name } => match_sym(name, subject, env),
        Expr::Epsilon => {
            if let Value::Symbol { label } = subject {
                if *label == Label::Internal {
                    Some(env.clone())
                } else {
                    None
                }
            } else {
                None
            }
        }
        Expr::Pair { left, right } => match_pair(left, right, subject, env),
        Expr::Seq { items } => {
            if let Value::Seq { items: subjects } = subject {
                match_list(items, subjects, env)
            } else {
                None
            }
        }
        Expr::Arrow { left, right } => match_pair(left, right, subject, env),
        Expr::Plus { .. } => None,
        Expr::Minus { .. } => None,
        Expr::Bind {
            var_name,
            expr: inner,
        } => {
            match_term(inner, subject, env)?
                .into_iter()
                .collect::<Env>()
                .get(var_name);
            let mut env2 = match_term(inner, subject, env)?;
            env2.insert(var_name.clone(), subject.clone());
            Some(env2)
        }
        Expr::IntLit { n } => {
            if let Value::IntVal { n: sn } = subject {
                if sn == n { Some(env.clone()) } else { None }
            } else {
                None
            }
        }
        Expr::BoolLit { b } => {
            if let Value::BoolVal { b: sb } = subject {
                if *sb == *b { Some(env.clone()) } else { None }
            } else {
                None
            }
        }
        Expr::Fun { .. } => None,
        Expr::App { .. } => None,
        Expr::Emit { .. } => None,
        Expr::StateRef => None,
        Expr::TransitionsFrom { .. } => None,
        Expr::TargetsFrom { .. } => None,
        Expr::SymbolsFrom { .. } => None,
        Expr::IsEmpty { .. } => None,
        Expr::Size { .. } => None,
        Expr::Set { .. } => None,
        Expr::Union { .. } => None,
        Expr::Intersection { .. } => None,
        Expr::Difference { .. } => None,
        Expr::Contains { .. } => None,
        Expr::CloneAutomaton => None,
        Expr::FreshState => None,
        Expr::Wildcard => Some(env.clone()),
    }
}

/// Matches a pair-like pattern against a subject.
fn match_pair(left: &Expr, right: &Expr, subject: &Value, env: &Env) -> Option<Env> {
    let (l, r) = subject.as_pair()?;
    match_term(left, l, env).and_then(|env2| match_term(right, r, &env2))
}

/// Matches a symbol-name pattern against a subject.
fn match_sym(name: &str, subject: &Value, env: &Env) -> Option<Env> {
    if name == "_" {
        return Some(env.clone());
    }
    if name.starts_with('$') {
        let bound = env.get(name);
        match bound {
            None => {
                let mut env2 = env.clone();
                env2.insert(name.to_string(), subject.clone());
                Some(env2)
            }
            Some(bound) if bound == subject => Some(env.clone()),
            _ => None,
        }
    } else if name.starts_with('%') {
        match_set_variable(name, subject, env)
    } else {
        if let Value::Symbol { label } = subject {
            if label.text() == name {
                Some(env.clone())
            } else {
                None
            }
        } else {
            None
        }
    }
}

/// Matches a set variable against a subject.
fn match_set_variable(name: &str, subject: &Value, env: &Env) -> Option<Env> {
    match env.get(name) {
        None => {
            if let Value::Set { .. } = subject {
                let mut env2 = env.clone();
                env2.insert(name.to_string(), subject.clone());
                Some(env2)
            } else {
                None
            }
        }
        Some(bound) => {
            if let Value::Set { items } = bound {
                if items.contains(subject) {
                    Some(env.clone())
                } else {
                    None
                }
            } else {
                None
            }
        }
    }
}

/// Matches [patterns] elementwise against [subjects].
fn match_list(patterns: &[Expr], subjects: &[Value], env: &Env) -> Option<Env> {
    if patterns.len() != subjects.len() {
        return None;
    }
    let mut acc = env.clone();
    for (p, s) in patterns.iter().zip(subjects.iter()) {
        acc = match_term(p, s, &acc)?;
    }
    Some(acc)
}

/// Evaluates an expression in an environment to a [Value].
pub fn eval_expr(
    expr: &Expr,
    env: &Env,
    current_state: &str,
    automaton: &mut Automaton,
) -> Result<Value, RuntimeError> {
    match expr {
        Expr::Sym { name } => Ok(env
            .get(name)
            .cloned()
            .unwrap_or_else(|| Value::symbol(name))),
        Expr::Epsilon => Ok(Value::Symbol {
            label: Label::Internal,
        }),
        Expr::Pair { left, right } => Ok(Value::Pair {
            left: Box::new(eval_expr(left, env, current_state, automaton)?),
            right: Box::new(eval_expr(right, env, current_state, automaton)?),
        }),
        Expr::Seq { items } => {
            let items: Result<Vec<Value>, _> = items
                .iter()
                .map(|e| eval_expr(e, env, current_state, automaton))
                .collect();
            Ok(Value::Seq { items: items? })
        }
        Expr::Arrow { left, right } => Ok(Value::Pair {
            left: Box::new(eval_expr(left, env, current_state, automaton)?),
            right: Box::new(eval_expr(right, env, current_state, automaton)?),
        }),
        Expr::IntLit { n } => Ok(Value::IntVal { n: n.clone() }),
        Expr::BoolLit { b } => Ok(Value::BoolVal { b: *b }),
        Expr::Plus { left, right } => {
            let lv = eval_expr(left, env, current_state, automaton)?;
            let rv = eval_expr(right, env, current_state, automaton)?;
            let l = lv.as_int().ok_or_else(|| type_error("integer", &lv))?;
            let r = rv.as_int().ok_or_else(|| type_error("integer", &rv))?;
            Ok(Value::IntVal { n: l + r })
        }
        Expr::Minus { left, right } => {
            let lv = eval_expr(left, env, current_state, automaton)?;
            let rv = eval_expr(right, env, current_state, automaton)?;
            let l = lv.as_int().ok_or_else(|| type_error("integer", &lv))?;
            let r = rv.as_int().ok_or_else(|| type_error("integer", &rv))?;
            Ok(Value::IntVal { n: l - r })
        }
        Expr::Fun { params, body } => Ok(Value::Func {
            params: params.clone(),
            body: (**body).clone(),
            env: env.clone(),
        }),
        Expr::App { fn_, arg } => {
            let f = eval_expr(fn_, env, current_state, automaton)?;
            let func = match f {
                Value::Func { .. } => f,
                _ => {
                    return Err(RuntimeError::quiver(
                        0,
                        0,
                        "Cannot apply a non-function value",
                    ));
                }
            };
            eval_application(&func, arg, env, current_state, automaton)
        }
        Expr::Emit { expr } => {
            let v = eval_expr(expr, env, current_state, automaton)?;
            println!("{}", value_to_string(&v));
            Ok(v)
        }
        Expr::Bind { .. } => Err(RuntimeError::quiver(
            0,
            0,
            "A binding is only allowed in a pattern",
        )),
        Expr::Wildcard => Ok(Value::symbol("_")),
        Expr::StateRef => Ok(Value::symbol(current_state)),
        Expr::TransitionsFrom { state } => {
            eval_transitions_from(state, env, current_state, automaton)
        }
        Expr::TargetsFrom { .. }
        | Expr::SymbolsFrom { .. }
        | Expr::IsEmpty { .. }
        | Expr::Size { .. } => eval_inspection(expr, env, current_state, automaton),
        Expr::Set { .. }
        | Expr::Union { .. }
        | Expr::Intersection { .. }
        | Expr::Difference { .. }
        | Expr::Contains { .. } => eval_set_primitive(expr, env, current_state, automaton),
        Expr::CloneAutomaton => Ok(Value::Automaton {
            automaton: automaton.clone_automaton(),
        }),
        Expr::FreshState => {
            let mut automaton = automaton.clone_automaton();
            let name = automaton.fresh_state();
            Ok(Value::symbol(&name))
        }
    }
}

fn eval_transitions_from(
    state: &Expr,
    env: &Env,
    current_state: &str,
    automaton: &mut Automaton,
) -> Result<Value, RuntimeError> {
    let state_val = eval_expr(state, env, current_state, automaton)?;
    let state_name = match &state_val {
        Value::Symbol { label } => label.text(),
        _ => {
            return Err(RuntimeError::quiver(
                0,
                0,
                "transitions-from expects a state symbol",
            ));
        }
    };
    let trans: Vec<Value> = automaton
        .transitions
        .iter()
        .filter(|t| t.from == state_name)
        .map(|t| Value::Pair {
            left: Box::new(Value::symbol(&t.label.text())),
            right: Box::new(Value::symbol(&t.to)),
        })
        .collect();
    Ok(Value::Seq { items: trans })
}

fn eval_set_primitive(
    expr: &Expr,
    env: &Env,
    current_state: &str,
    automaton: &mut Automaton,
) -> Result<Value, RuntimeError> {
    match expr {
        Expr::Set { expr: inner } => {
            let value = eval_expr(inner, env, current_state, automaton)?;
            match value {
                Value::Set { .. } => Ok(value),
                Value::Seq { items } => {
                    let mut seen: Vec<Value> = Vec::new();
                    for item in items {
                        if !seen.iter().any(|s| s == &item) {
                            seen.push(item);
                        }
                    }
                    Ok(Value::Set { items: seen })
                }
                _ => Err(RuntimeError::quiver(
                    0,
                    0,
                    "set expects a sequence or a set value",
                )),
            }
        }
        Expr::Union { left, right } => {
            let l = eval_set(left, env, current_state, automaton, "union")?;
            let r = eval_set(right, env, current_state, automaton, "union")?;
            let mut items: Vec<Value> = l;
            for item in r {
                if !items.iter().any(|s| s == &item) {
                    items.push(item);
                }
            }
            Ok(Value::Set { items })
        }
        Expr::Intersection { left, right } => {
            let l = eval_set(left, env, current_state, automaton, "intersection")?;
            let r = eval_set(right, env, current_state, automaton, "intersection")?;
            let items: Vec<Value> = l
                .into_iter()
                .filter(|item| r.iter().any(|s| s == item))
                .collect();
            Ok(Value::Set { items })
        }
        Expr::Difference { left, right } => {
            let l = eval_set(left, env, current_state, automaton, "difference")?;
            let r = eval_set(right, env, current_state, automaton, "difference")?;
            let items: Vec<Value> = l
                .into_iter()
                .filter(|item| !r.iter().any(|s| s == item))
                .collect();
            Ok(Value::Set { items })
        }
        Expr::Contains { set, element } => {
            let members = eval_set(set, env, current_state, automaton, "contains")?;
            let element = eval_expr(element, env, current_state, automaton)?;
            Ok(Value::BoolVal {
                b: members.iter().any(|s| s == &element),
            })
        }
        _ => Err(RuntimeError::quiver(0, 0, "Not a set primitive")),
    }
}

fn eval_set(
    expr: &Expr,
    env: &Env,
    current_state: &str,
    automaton: &mut Automaton,
    primitive: &str,
) -> Result<Vec<Value>, RuntimeError> {
    let value = eval_expr(expr, env, current_state, automaton)?;
    match value {
        Value::Set { items } => Ok(items),
        _ => Err(RuntimeError::quiver(
            0,
            0,
            format!("{} expects a set value", primitive),
        )),
    }
}

fn eval_inspection(
    expr: &Expr,
    env: &Env,
    current_state: &str,
    automaton: &mut Automaton,
) -> Result<Value, RuntimeError> {
    match expr {
        Expr::TargetsFrom { state } => {
            let state_name = state_name_of(state, env, current_state, automaton, "targets-from")?;
            let targets: Vec<Value> = automaton
                .transitions
                .iter()
                .filter(|t| t.from == state_name)
                .map(|t| Value::symbol(&t.to))
                .collect::<Vec<_>>()
                .into_iter()
                .fold(Vec::new(), |mut acc, v| {
                    if !acc.iter().any(|s| s == &v) {
                        acc.push(v);
                    }
                    acc
                });
            Ok(Value::Seq { items: targets })
        }
        Expr::SymbolsFrom { state } => {
            let state_name = state_name_of(state, env, current_state, automaton, "symbols-from")?;
            let symbols: Vec<Value> = automaton
                .transitions
                .iter()
                .filter(|t| t.from == state_name)
                .map(|t| Value::symbol(&t.label.text()))
                .collect::<Vec<_>>()
                .into_iter()
                .fold(Vec::new(), |mut acc, v| {
                    if !acc.iter().any(|s| s == &v) {
                        acc.push(v);
                    }
                    acc
                });
            Ok(Value::Seq { items: symbols })
        }
        Expr::IsEmpty { expr } => {
            let value = eval_expr(expr, env, current_state, automaton)?;
            let empty = match value {
                Value::Seq { items } => items.is_empty(),
                Value::Set { items } => items.is_empty(),
                _ => {
                    return Err(RuntimeError::quiver(
                        0,
                        0,
                        "is-empty expects a sequence or a set value",
                    ));
                }
            };
            Ok(Value::BoolVal { b: empty })
        }
        Expr::Size { expr } => {
            let value = eval_expr(expr, env, current_state, automaton)?;
            let count = match value {
                Value::Seq { items } => items.len(),
                Value::Set { items } => items.len(),
                _ => {
                    return Err(RuntimeError::quiver(
                        0,
                        0,
                        "size expects a sequence or a set value",
                    ));
                }
            };
            Ok(Value::IntVal {
                n: BigInt::from(count),
            })
        }
        _ => Err(RuntimeError::quiver(0, 0, "Not an inspection primitive")),
    }
}

fn state_name_of(
    expr: &Expr,
    env: &Env,
    current_state: &str,
    automaton: &mut Automaton,
    primitive: &str,
) -> Result<String, RuntimeError> {
    let value = eval_expr(expr, env, current_state, automaton)?;
    match &value {
        Value::Symbol { label } => Ok(label.text()),
        _ => Err(RuntimeError::quiver(
            0,
            0,
            format!("{} expects a state symbol", primitive),
        )),
    }
}

/// Applies a [Value::Func] to one argument.
fn eval_application(
    f: &Value,
    arg_expr: &Expr,
    env: &Env,
    current_state: &str,
    automaton: &mut Automaton,
) -> Result<Value, RuntimeError> {
    let func = match f {
        Value::Func {
            params,
            body,
            env: fenv,
        } => (params, body, fenv),
        _ => {
            return Err(RuntimeError::quiver(
                0,
                0,
                "Cannot apply a non-function value",
            ));
        }
    };
    let arg = eval_expr(arg_expr, env, current_state, automaton)?;
    let mut call_env = func.2.clone();
    for (p, a) in func.0.iter().zip(std::iter::once(&arg)) {
        call_env.insert(p.clone(), a.clone());
    }
    eval_expr(func.1, &call_env, current_state, automaton)
}

/// The fuel budget of a run: the number of steps it may still take.
///
/// The fuel bounds the work of a run, so that a program that never finishes is
/// reported instead of hanging. The budget is consumed one step at a time, and
/// the failure names the number of steps that were taken.
pub struct Fuel {
    /// The total number of steps the budget allows.
    pub budget: u64,

    /// The number of steps the budget still allows.
    pub remaining: u64,

    /// The number of steps that were taken so far.
    pub taken: u64,
}

impl Fuel {
    /// Builds a budget of a given number of steps.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::interpreter::Fuel;
    ///
    /// let mut fuel = Fuel::new(10);
    /// assert_eq!(fuel.remaining, 10);
    /// ```
    pub fn new(budget: u64) -> Self {
        Fuel {
            budget,
            remaining: budget,
            taken: 0,
        }
    }

    /// Consumes one step of the budget.
    ///
    /// # Errors
    ///
    /// The method fails when the budget is exhausted: the failure names the number
    /// of steps that were taken and the option that raises the budget.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::interpreter::Fuel;
    ///
    /// let mut fuel = Fuel::new(1);
    /// assert!(fuel.consume().is_ok());
    /// assert!(fuel.consume().is_err());
    /// ```
    pub fn consume(&mut self) -> Result<(), RuntimeError> {
        if self.remaining == 0 {
            return Err(RuntimeError::FuelExhausted(format!(
                "Step budget exhausted after {} steps; possible non-termination. \
                 Increase --max-steps or check for infinite loops.",
                self.taken
            )));
        }
        self.remaining -= 1;
        self.taken += 1;
        Ok(())
    }
}

/// The default number of steps a run may take before its fuel is exhausted.
///
/// The constant is the same one the model exposes, and it is the default of the
/// `--max-steps` option of the command line.
pub const DEFAULT_MAX_STEPS: u64 = 10_000;

/// The outcome of a single step of the adaptive automaton.
pub struct StepResult {
    /// The state the automaton rests in after the step, when the step was taken.
    pub next_state: Option<String>,

    /// Whether the automaton rests in an accepting state after the step.
    pub accepted: bool,
}

impl StepResult {
    /// Builds the outcome of a step that reached a state.
    ///
    /// The result is not accepting: a step that reaches a state says nothing about
    /// the acceptance, which the caller decides.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::interpreter::StepResult;
    ///
    /// let result = StepResult::new(Some("q1".to_string()));
    /// assert_eq!(result.next_state.as_deref(), Some("q1"));
    /// ```
    pub fn new(next_state: Option<String>) -> Self {
        StepResult {
            next_state,
            accepted: false,
        }
    }
}

/// Takes one step of the adaptive automaton, deterministically.
///
/// The step fires the rules of the strategy that match the transition being taken,
/// and the rules may rewrite the automaton. The result holds the state the
/// automaton rests in and whether that state accepts.
///
/// The rule index is optional: when it is given, the step consults only the
/// rules whose pattern may match the subject, and when it is not, the step
/// consults every rule of the strategy.
///
/// # Errors
///
/// The function fails when the fuel is exhausted, or when a rule that fires fails
/// while it computes a value.
///
/// # Examples
///
/// ```
/// use quiver_rs::interpreter::{step, Fuel};
/// use quiver_rs::model::{Automaton, Label};
///
/// let mut automaton = Automaton::new("q0");
/// let mut fuel = Fuel::new(10);
/// let label = Label::Symbol { name: "a".to_string() };
/// let result = step("q0", &label, &mut automaton, None, false, &mut fuel, None).unwrap();
/// assert_eq!(result.next_state, None);
/// ```
pub fn step(
    state: &str,
    label: &Label,
    automaton: &mut Automaton,
    strategy: Option<&Strategy>,
    trace: bool,
    fuel: &mut Fuel,
    rule_index: Option<&RuleIndex>,
) -> Result<StepResult, RuntimeError> {
    let options = RunOptions {
        strategy,
        trace,
        rule_index,
    };
    let t = automaton
        .transitions
        .iter()
        .find(|it| it.from == state && it.label == *label)
        .cloned();
    match t {
        Some(t) => step_transition(t, state, label, automaton, &options, fuel),
        None => {
            if trace {
                eprintln!(
                    "trace step state={} symbol={} transition=NULL (no transition)",
                    state,
                    label.render()
                );
            }
            Ok(StepResult::new(None))
        }
    }
}

/// The parameters that every step of a run shares.
///
/// The options gather what a step needs to know about the run it belongs to:
/// the strategy the rules come from, whether the trace is printed, and the
/// index of the rules.
///
/// # Examples
///
/// ```
/// use quiver_rs::interpreter::RunOptions;
///
/// let options = RunOptions {
///     strategy: None,
///     trace: false,
///     rule_index: None,
/// };
/// assert!(!options.trace);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct RunOptions<'a> {
    /// The active rewriting strategy, or `None` for a run without rules.
    pub strategy: Option<&'a Strategy>,

    /// Whether the step trace is printed.
    pub trace: bool,

    /// The index of the rules of the strategy, by the head key of their patterns.
    pub rule_index: Option<&'a RuleIndex>,
}

/// Processes a specific transition [t] (already located), firing rules and
/// returning the state the automaton moves to.
fn step_transition(
    t: Transition,
    state: &str,
    label: &Label,
    automaton: &mut Automaton,
    options: &RunOptions,
    fuel: &mut Fuel,
) -> Result<StepResult, RuntimeError> {
    let RunOptions {
        strategy,
        trace,
        rule_index,
    } = *options;
    let subject = Value::Pair {
        left: Box::new(Value::Pair {
            left: Box::new(Value::Symbol {
                label: Label::Symbol {
                    name: t.from.clone(),
                },
            }),
            right: Box::new(Value::Symbol {
                label: t.label.clone(),
            }),
        }),
        right: Box::new(Value::Pair {
            left: Box::new(Value::Symbol {
                label: Label::Symbol { name: t.to.clone() },
            }),
            right: Box::new(t.value.clone()),
        }),
    };

    if trace {
        eprintln!(
            "trace step state={} symbol={} transition=({},{})->({},{})",
            state,
            label.render(),
            t.from,
            label.render(),
            t.to,
            value_to_string(&t.value)
        );
    }

    let all_rules = strategy.map(|s| s.rules.as_slice()).unwrap_or(&[]);
    let subject_key = subject_head_key(&subject);
    let candidate_rules = match rule_index {
        Some(index) => index
            .get(&subject_key)
            .map(|rules| rules.as_slice())
            .unwrap_or(all_rules),
        None => all_rules,
    };
    let kind = strategy.map(|s| s.kind).unwrap_or(StrategyKind::First);

    fuel.consume()?;

    let fired_to = match kind {
        StrategyKind::First => {
            let fired = fire_first(candidate_rules, &subject, state, automaton, trace)?;
            match fired {
                Some(_) => reresolve_to(automaton, state, label, &t.to),
                None => Some(t.to.clone()),
            }
        }
        StrategyKind::All => {
            let mut fired_any = false;
            for rule in candidate_rules {
                if fire_one(rule, &subject, state, automaton, trace)?.is_some() {
                    fired_any = true;
                }
            }
            if fired_any {
                reresolve_to(automaton, state, label, &t.to)
            } else {
                Some(t.to.clone())
            }
        }
        StrategyKind::Repeat => {
            let limit = strategy
                .map(|s| s.max_iterations)
                .unwrap_or(DEFAULT_MAX_ITERATIONS);
            repeat_fire(candidate_rules, &subject, state, automaton, trace, limit)?;
            reresolve_to(automaton, state, label, &t.to)
        }
    };

    if fired_to.is_none() && trace {
        eprintln!("trace   no rule fired");
    }
    Ok(StepResult::new(fired_to))
}

/// Re-applies the first matching rule until no rule matches or the iteration limit is reached.
fn repeat_fire(
    candidate_rules: &[Rule],
    subject: &Value,
    state: &str,
    automaton: &mut Automaton,
    trace: bool,
    limit: usize,
) -> Result<(), RuntimeError> {
    let mut iterations = 0;
    while iterations < limit {
        let fired = fire_first(candidate_rules, subject, state, automaton, trace)?;
        if fired.is_none() {
            break;
        }
        iterations += 1;
    }
    Ok(())
}

/// Fires the first rule that matches the subject.
///
/// The rules are tried in order, and the first one that matches fires alone. The
/// failure of a rule that fires reaches the caller: a rule that fails is not a
/// rule that does not match.
fn fire_first(
    candidate_rules: &[Rule],
    subject: &Value,
    state: &str,
    automaton: &mut Automaton,
    trace: bool,
) -> Result<Option<Env>, RuntimeError> {
    for rule in candidate_rules {
        if let Some(env) = fire_one(rule, subject, state, automaton, trace)? {
            return Ok(Some(env));
        }
    }
    Ok(None)
}

/// Attempts to fire one rule against a subject.
///
/// The result is `Ok(None)` when the rule does not match the subject, and
/// `Ok(Some(env))` when it fires. The failure of a rule that fires is reported
/// as an error, and not as a rule that did not match.
fn fire_one(
    rule: &Rule,
    subject: &Value,
    state: &str,
    automaton: &mut Automaton,
    trace: bool,
) -> Result<Option<Env>, RuntimeError> {
    if !type_compatible(&rule.pattern, subject) {
        return Ok(None);
    }
    let env = match match_term(&rule.pattern, subject, &BTreeMap::new()) {
        Some(env) => env,
        None => return Ok(None),
    };
    if !guard_passes(rule.guard.as_ref(), &env, state, automaton)? {
        return Ok(None);
    }
    apply_clauses(&rule.clauses, subject, &env, automaton, state, trace)?;
    if trace {
        eprintln!("trace   rule fired: {}", expr_to_string(&rule.pattern));
    }
    Ok(Some(env))
}

/// Re-resolves the transition leaving (state, label): the fired clauses may
/// have replaced or removed it.
fn reresolve_to(
    automaton: &Automaton,
    state: &str,
    label: &Label,
    fallback: &str,
) -> Option<String> {
    automaton
        .transitions
        .iter()
        .find(|it| it.from == state && it.label == *label)
        .map(|it| it.to.clone())
        .or_else(|| Some(fallback.to_string()))
}

/// Evaluates an optional guard expression with the given environment.
fn guard_passes(
    guard: Option<&Expr>,
    env: &BTreeMap<String, Value>,
    current_state: &str,
    automaton: &mut Automaton,
) -> Result<bool, RuntimeError> {
    match guard {
        None => Ok(true),
        Some(g) => {
            let result = eval_expr(g, env, current_state, automaton)?;
            Ok(match result {
                Value::BoolVal { b } => b,
                Value::IntVal { n } => n != BigInt::from(0),
                Value::Seq { items } => !items.is_empty(),
                Value::Set { items } => !items.is_empty(),
                _ => true,
            })
        }
    }
}

/// Executes a list of clauses against a subject.
fn apply_clauses(
    clauses: &[Clause],
    subject: &Value,
    env: &BTreeMap<String, Value>,
    automaton: &mut Automaton,
    current_state: &str,
    trace: bool,
) -> Result<BTreeMap<String, Value>, RuntimeError> {
    let mut current_env = env.clone();
    for clause in clauses {
        current_env = apply_clause(
            clause,
            subject,
            &current_env,
            automaton,
            current_state,
            trace,
        )?;
    }
    Ok(current_env)
}

/// Executes one clause.
fn apply_clause(
    clause: &Clause,
    subject: &Value,
    env: &BTreeMap<String, Value>,
    automaton: &mut Automaton,
    current_state: &str,
    trace: bool,
) -> Result<BTreeMap<String, Value>, RuntimeError> {
    match &clause.right {
        ClauseRight::Sweep { clauses } => {
            apply_sweep(&clause.left, clauses, env, automaton, current_state, trace)
        }
        _ => {
            let current_env = match_term(&clause.left, subject, env);
            match current_env {
                None => Ok(env.clone()),
                Some(current_env) => match &clause.right {
                    ClauseRight::Wildcard => {
                        let key = transition_key(&eval_expr(
                            &clause.left,
                            &current_env,
                            current_state,
                            automaton,
                        )?);
                        remove_transition(key, automaton, trace)?;
                        Ok(current_env)
                    }
                    ClauseRight::Rhs { expr } => {
                        let transitions =
                            transitions(&eval_expr(expr, &current_env, current_state, automaton)?);
                        insert_transition(&transitions, automaton, trace)?;
                        Ok(current_env)
                    }
                    ClauseRight::Block { clauses } => apply_clauses(
                        clauses,
                        subject,
                        &current_env,
                        automaton,
                        current_state,
                        trace,
                    ),
                    ClauseRight::Sweep { .. } => unreachable!(),
                },
            }
        }
    }
}

/// True when a pattern is type-compatible with a subject at the root level.
///
/// A pattern that holds a symbol matches a symbol, a pattern that holds a pair
/// matches a pair, and a wildcard or a variable matches a value of any type.
///
/// # Examples
///
/// ```
/// use quiver_rs::interpreter::type_compatible;
/// use quiver_rs::model::{Expr, Value};
///
/// assert!(type_compatible(&Expr::sym("a"), &Value::symbol("a")));
/// assert!(!type_compatible(
///     &Expr::sym("a"),
///     &Value::IntVal { n: num_bigint::BigInt::from(1) },
/// ));
/// ```
pub fn type_compatible(pattern: &Expr, subject: &Value) -> bool {
    pattern_type(pattern).is_none_or(|t| t == subject.r#type())
}

/// Returns the top-level [Value.Type] that a pattern expects to match.
pub fn pattern_type(expr: &Expr) -> Option<ValueType> {
    match expr {
        Expr::Sym { name } => {
            if name == "_" || name.starts_with('$') {
                None
            } else if name.starts_with('%') {
                Some(ValueType::Set)
            } else {
                Some(ValueType::Symbol)
            }
        }
        Expr::Epsilon => Some(ValueType::Symbol),
        Expr::StateRef => None,
        Expr::TransitionsFrom { .. } => None,
        Expr::Pair { .. } => Some(ValueType::Pair),
        Expr::Seq { .. } => Some(ValueType::Seq),
        Expr::Arrow { .. } => Some(ValueType::Pair),
        Expr::Plus { .. } => Some(ValueType::Int),
        Expr::Minus { .. } => Some(ValueType::Int),
        Expr::IntLit { .. } => Some(ValueType::Int),
        Expr::BoolLit { .. } => Some(ValueType::Bool),
        Expr::Wildcard => None,
        Expr::Bind { expr, .. } => pattern_type(expr),
        Expr::Fun { .. } => Some(ValueType::Func),
        Expr::App { .. } => Some(ValueType::Func),
        Expr::Emit { .. } => None,
        Expr::TargetsFrom { .. } => None,
        Expr::SymbolsFrom { .. } => None,
        Expr::IsEmpty { .. } => None,
        Expr::Size { .. } => None,
        Expr::Set { .. } => None,
        Expr::Union { .. } => None,
        Expr::Intersection { .. } => None,
        Expr::Difference { .. } => None,
        Expr::Contains { .. } => None,
        Expr::CloneAutomaton => None,
        Expr::FreshState => None,
    }
}

/// The index of the rules of a strategy, by the head key of their patterns.
///
/// The index is what a run consults on every step, and it is built once when the
/// program is loaded. The keys are the categories of [`head_keys`], and the rules
/// of every bucket are in the order they were declared.
pub type RuleIndex = BTreeMap<String, Vec<Rule>>;

/// The categories of the head of a pattern.
///
/// The categories are the keys of the index of the rules: a step consults only the
/// rules whose head may match the subject.
pub mod head_keys {
    /// The head is a symbol.
    pub const SYMBOL: &str = "Symbol";

    /// The head is a pair.
    pub const PAIR: &str = "Pair";

    /// The head is a sequence.
    pub const SEQ: &str = "Seq";

    /// The head is an integer.
    pub const INT: &str = "IntVal";

    /// The head is a boolean.
    pub const BOOL: &str = "BoolVal";

    /// The head is a function.
    pub const FUNC: &str = "Func";

    /// The head is a set.
    pub const SET: &str = "Set";

    /// The head matches a value of any type.
    pub const ANY: &str = "Any";

    /// The categories of the subject of a rule, in the order the index holds them.
    pub const SUBJECT_KEYS: &[&str] = &[SYMBOL, PAIR, SEQ, INT, BOOL, FUNC, SET];
}

/// Returns the head key of a pattern expression.
pub fn pattern_head_key(pattern: &Expr) -> String {
    match pattern {
        Expr::Sym { name } => {
            if name == "_" || name.starts_with('$') {
                head_keys::ANY.to_string()
            } else if name.starts_with('%') {
                head_keys::SET.to_string()
            } else {
                head_keys::SYMBOL.to_string()
            }
        }
        Expr::Epsilon => head_keys::SYMBOL.to_string(),
        Expr::StateRef => head_keys::ANY.to_string(),
        Expr::TransitionsFrom { .. } => head_keys::ANY.to_string(),
        Expr::Pair { .. } => head_keys::PAIR.to_string(),
        Expr::Seq { .. } => head_keys::SEQ.to_string(),
        Expr::Arrow { .. } => head_keys::PAIR.to_string(),
        Expr::Plus { .. } => head_keys::INT.to_string(),
        Expr::Minus { .. } => head_keys::INT.to_string(),
        Expr::IntLit { .. } => head_keys::INT.to_string(),
        Expr::BoolLit { .. } => head_keys::BOOL.to_string(),
        Expr::Wildcard => head_keys::ANY.to_string(),
        Expr::Bind { expr, .. } => pattern_head_key(expr),
        Expr::Fun { .. } => head_keys::FUNC.to_string(),
        Expr::App { .. } => head_keys::FUNC.to_string(),
        Expr::Emit { .. } => head_keys::ANY.to_string(),
        Expr::TargetsFrom { .. } => head_keys::ANY.to_string(),
        Expr::SymbolsFrom { .. } => head_keys::ANY.to_string(),
        Expr::IsEmpty { .. } => head_keys::ANY.to_string(),
        Expr::Size { .. } => head_keys::ANY.to_string(),
        Expr::Set { .. } => head_keys::ANY.to_string(),
        Expr::Union { .. } => head_keys::ANY.to_string(),
        Expr::Intersection { .. } => head_keys::ANY.to_string(),
        Expr::Difference { .. } => head_keys::ANY.to_string(),
        Expr::Contains { .. } => head_keys::ANY.to_string(),
        Expr::CloneAutomaton => head_keys::ANY.to_string(),
        Expr::FreshState => head_keys::ANY.to_string(),
    }
}

/// Returns the head key of a subject value.
pub fn subject_head_key(subject: &Value) -> String {
    match subject {
        Value::Symbol { .. } => head_keys::SYMBOL.to_string(),
        Value::Pair { .. } => head_keys::PAIR.to_string(),
        Value::Seq { .. } => head_keys::SEQ.to_string(),
        Value::IntVal { .. } => head_keys::INT.to_string(),
        Value::BoolVal { .. } => head_keys::BOOL.to_string(),
        Value::Func { .. } => head_keys::FUNC.to_string(),
        Value::Automaton { .. } => head_keys::FUNC.to_string(),
        Value::Set { .. } => head_keys::SET.to_string(),
    }
}

/// Builds the rule index: the rules that may fire on a subject of a given head key.
///
/// The index is what a run consults on every step, and it is built once when the
/// program is loaded. A rule whose pattern matches a subject of any type — a
/// wildcard, a variable, or a binding over one — belongs to every bucket, so the
/// index holds the rules of the bucket together with those, in source order.
pub fn build_rule_index(rules: Vec<Rule>) -> RuleIndex {
    let mut by_key: BTreeMap<String, Vec<(usize, Rule)>> = BTreeMap::new();
    for (ordinal, rule) in rules.into_iter().enumerate() {
        let k = pattern_head_key(&rule.pattern);
        by_key.entry(k).or_default().push((ordinal, rule));
    }
    let universal = by_key.remove(head_keys::ANY).unwrap_or_default();
    let mut index = BTreeMap::new();
    for key in head_keys::SUBJECT_KEYS {
        let mut group = by_key.remove(*key).unwrap_or_default();
        group.extend(universal.clone());
        group.sort_by_key(|(ordinal, _)| *ordinal);
        index.insert(key.to_string(), group.into_iter().map(|(_, r)| r).collect());
    }
    index
}

/// Human-readable rendering of a pattern expression, used for trace output.
pub fn expr_to_string(expr: &Expr) -> String {
    match expr {
        Expr::Sym { name } => name.clone(),
        Expr::Epsilon => Label::INTERNAL_NAME.to_string(),
        Expr::Pair { left, right } => {
            format!("({},{})", expr_to_string(left), expr_to_string(right))
        }
        Expr::Seq { items } => {
            if items.is_empty() {
                "[seq]".to_string()
            } else {
                let items: Vec<String> = items.iter().map(expr_to_string).collect();
                format!("[seq {}]", items.join(","))
            }
        }
        Expr::Arrow { left, right } => {
            format!("{} -> {}", expr_to_string(left), expr_to_string(right))
        }
        Expr::Plus { left, right } => {
            format!("{} + {}", expr_to_string(left), expr_to_string(right))
        }
        Expr::Minus { left, right } => {
            format!("{} - {}", expr_to_string(left), expr_to_string(right))
        }
        Expr::IntLit { n } => n.to_string(),
        Expr::BoolLit { b } => b.to_string(),
        Expr::Bind { .. } => "<bind>".to_string(),
        Expr::Wildcard => "_".to_string(),
        Expr::Fun { params, body } => {
            format!("fn {} => {}", params.join(","), expr_to_string(body))
        }
        Expr::App { fn_, arg } => {
            format!("{}({})", expr_to_string(fn_), expr_to_string(arg))
        }
        Expr::Emit { expr } => format!("emit({})", expr_to_string(expr)),
        Expr::TargetsFrom { state } => format!("targets-from({})", expr_to_string(state)),
        Expr::SymbolsFrom { state } => format!("symbols-from({})", expr_to_string(state)),
        Expr::IsEmpty { expr } => format!("is-empty({})", expr_to_string(expr)),
        Expr::Size { expr } => format!("size({})", expr_to_string(expr)),
        Expr::Set { expr } => format!("set({})", expr_to_string(expr)),
        Expr::Union { left, right } => {
            format!("union({},{})", expr_to_string(left), expr_to_string(right))
        }
        Expr::Intersection { left, right } => {
            format!(
                "intersection({},{})",
                expr_to_string(left),
                expr_to_string(right)
            )
        }
        Expr::Difference { left, right } => {
            format!(
                "difference({},{})",
                expr_to_string(left),
                expr_to_string(right)
            )
        }
        Expr::Contains { set, element } => {
            format!(
                "contains({},{})",
                expr_to_string(set),
                expr_to_string(element)
            )
        }
        Expr::FreshState => "fresh-state()".to_string(),
        Expr::StateRef => "$state".to_string(),
        Expr::TransitionsFrom { state } => format!("transitions-from({})", expr_to_string(state)),
        Expr::CloneAutomaton => "clone-automaton()".to_string(),
    }
}

/// Runs a sweep: matches its pattern against every transition of the automaton.
pub fn apply_sweep(
    pattern: &Expr,
    clauses: &[Clause],
    env: &BTreeMap<String, Value>,
    automaton: &mut Automaton,
    current_state: &str,
    trace: bool,
) -> Result<BTreeMap<String, Value>, RuntimeError> {
    let mut variables: BTreeMap<String, String> = BTreeMap::new();
    let rewritten = rewrite_set_variables(pattern, env, &mut variables);
    let firings: Vec<(BTreeMap<String, Value>, Value)> = automaton
        .transitions
        .iter()
        .filter_map(|transition| {
            let term = transition_subject(transition);
            match_term(&rewritten, &term, env).map(|firing_env| (firing_env, term))
        })
        .collect();
    let mut collected: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for set_var in variables.keys() {
        collected.insert(set_var.clone(), Vec::new());
    }
    for (firing_env, term) in &firings {
        if trace {
            eprintln!(
                "trace   sweep: {} on {}",
                expr_to_string(pattern),
                subject_to_string(term)
            );
        }
        for (set_var, fresh_var) in &variables {
            if let Some(value) = firing_env.get(fresh_var) {
                // (the map holds every variable of the sweep: it was filled
                //  with them before the sweep began)
                if let Some(items) = collected.get_mut(set_var) {
                    items.push(value.clone());
                }
            }
        }
        let mut firing_scope = env.clone();
        for (set_var, items) in &collected {
            firing_scope.insert(
                set_var.clone(),
                Value::Set {
                    items: items.clone(),
                },
            );
        }
        for (k, v) in firing_env {
            firing_scope.insert(k.clone(), v.clone());
        }
        apply_clauses(
            clauses,
            term,
            &firing_scope,
            automaton,
            current_state,
            trace,
        )?;
    }
    let mut result = env.clone();
    for (set_var, items) in &collected {
        result.insert(
            set_var.clone(),
            Value::Set {
                items: items.clone(),
            },
        );
    }
    Ok(result)
}

/// Rewrites the set variables of a sweep pattern.
fn rewrite_set_variables(
    expr: &Expr,
    env: &BTreeMap<String, Value>,
    variables: &mut BTreeMap<String, String>,
) -> Expr {
    match expr {
        Expr::Sym { name } => {
            if name.starts_with('%') && !env.contains_key(name) {
                let len = variables.len();
                let fresh = variables
                    .entry(name.clone())
                    .or_insert_with(|| format!("$${}#{}", name.trim_start_matches('%'), len));
                Expr::Sym {
                    name: fresh.clone(),
                }
            } else {
                expr.clone()
            }
        }
        Expr::Bind {
            var_name,
            expr: inner,
        } => {
            let inner = rewrite_set_variables(inner, env, variables);
            if var_name.starts_with('%') && !env.contains_key(var_name) {
                let len = variables.len();
                let fresh = variables
                    .entry(var_name.clone())
                    .or_insert_with(|| format!("$${}#{}", var_name.trim_start_matches('%'), len));
                Expr::Bind {
                    var_name: fresh.clone(),
                    expr: Box::new(inner),
                }
            } else {
                Expr::Bind {
                    var_name: var_name.clone(),
                    expr: Box::new(inner),
                }
            }
        }
        Expr::Pair { left, right } => Expr::Pair {
            left: Box::new(rewrite_set_variables(left, env, variables)),
            right: Box::new(rewrite_set_variables(right, env, variables)),
        },
        Expr::Seq { items } => Expr::Seq {
            items: items
                .iter()
                .map(|i| rewrite_set_variables(i, env, variables))
                .collect(),
        },
        Expr::Arrow { left, right } => Expr::Arrow {
            left: Box::new(rewrite_set_variables(left, env, variables)),
            right: Box::new(rewrite_set_variables(right, env, variables)),
        },
        _ => expr.clone(),
    }
}

/// The subject term of a transition.
fn transition_subject(transition: &Transition) -> Value {
    Value::Pair {
        left: Box::new(Value::Pair {
            left: Box::new(Value::Symbol {
                label: Label::Symbol {
                    name: transition.from.clone(),
                },
            }),
            right: Box::new(Value::Symbol {
                label: transition.label.clone(),
            }),
        }),
        right: Box::new(Value::Pair {
            left: Box::new(Value::Symbol {
                label: Label::Symbol {
                    name: transition.to.clone(),
                },
            }),
            right: Box::new(transition.value.clone()),
        }),
    }
}

/// Renders a subject term as a transition, for the trace.
fn subject_to_string(subject: &Value) -> String {
    match subject {
        Value::Pair { left: k, right: t } => match k.as_pair() {
            Some((from_sym, sym)) => match t.as_pair() {
                Some((to_sym, val)) => {
                    let from = match from_sym {
                        Value::Symbol { label } => label.text(),
                        _ => "?".to_string(),
                    };
                    let symbol = match sym {
                        Value::Symbol { label } => label.render(),
                        _ => "?".to_string(),
                    };
                    let to = match to_sym {
                        Value::Symbol { label } => label.text(),
                        _ => "?".to_string(),
                    };
                    format!("({},{})->({},{})", from, symbol, to, value_to_string(val))
                }
                _ => value_to_string(subject),
            },
            _ => value_to_string(subject),
        },
        _ => value_to_string(subject),
    }
}

/// Removes every transition with the given key.
fn remove_transition(
    key: Option<TransitionKey>,
    automaton: &mut Automaton,
    trace: bool,
) -> Result<(), RuntimeError> {
    let key = match key {
        Some(k) => k,
        None => return Ok(()),
    };
    if trace {
        let labels_str = if key.labels.len() == 1 {
            key.labels[0].render()
        } else {
            format!(
                "{{{}}}",
                key.labels
                    .iter()
                    .map(|l| l.render())
                    .collect::<Vec<_>>()
                    .join(",")
            )
        };
        eprintln!("trace   remove transition ({},{})->*", key.from, labels_str);
    }
    automaton
        .transitions
        .retain(|it| !(it.from == key.from && key.labels.contains(&it.label)));
    Ok(())
}

/// Internal representation of the key of the transitions a removal clause denotes.
#[derive(Clone)]
struct TransitionKey {
    from: String,
    labels: Vec<Label>,
}

/// Inserts the transitions.
fn insert_transition(
    ts: &[TransKey],
    automaton: &mut Automaton,
    trace: bool,
) -> Result<(), RuntimeError> {
    if ts.is_empty() {
        return Ok(());
    }
    if trace {
        for t in ts {
            eprintln!(
                "trace   insert transition ({},{})->({},{})",
                t.from,
                t.label.render(),
                t.to,
                value_to_string(&t.value)
            );
        }
    }
    let keys: Vec<(String, Label)> = ts
        .iter()
        .map(|t| (t.from.clone(), t.label.clone()))
        .collect();
    automaton
        .transitions
        .retain(|it| !keys.contains(&(it.from.clone(), it.label.clone())));
    for t in ts {
        automaton.add_transition(&t.from, t.label.clone(), &t.to, t.value.clone());
    }
    Ok(())
}

/// Internal representation of a full transition produced by evaluating a clause's right-hand side.
#[derive(Clone)]
struct TransKey {
    from: String,
    label: Label,
    to: String,
    value: Value,
}

/// The key of the transitions a removal clause denotes.
fn transition_key(v: &Value) -> Option<TransitionKey> {
    let (key_pair, _target) = v.as_pair()?;
    let (from_sym, symbol) = key_pair.as_pair()?;
    let from = match from_sym {
        Value::Symbol { label } => label.text(),
        _ => return None,
    };
    let labels = symbol_labels(symbol)?;
    Some(TransitionKey { from, labels })
}

/// Extracts the full transitions from a value.
fn transitions(v: &Value) -> Vec<TransKey> {
    let (key, target) = match v.as_pair() {
        Some(pair) => pair,
        None => return Vec::new(),
    };
    let from = match key.as_pair() {
        Some(kp) => match kp.0.as_symbol() {
            Some(sym) => sym.text(),
            None => return Vec::new(),
        },
        None => return Vec::new(),
    };
    let labels = match key.as_pair() {
        Some(kp) => match symbol_labels(kp.1) {
            Some(l) => l,
            None => return Vec::new(),
        },
        None => return Vec::new(),
    };
    let targets = match target.as_pair() {
        Some(tp) => match symbol_names(tp.0) {
            Some(t) => t,
            None => return Vec::new(),
        },
        None => return Vec::new(),
    };
    let value = match target.as_pair() {
        Some(tp) => tp.1.clone(),
        None => return Vec::new(),
    };
    let mut result = Vec::new();
    for label in &labels {
        for state in &targets {
            result.push(TransKey {
                from: from.clone(),
                label: label.clone(),
                to: state.clone(),
                value: value.clone(),
            });
        }
    }
    result
}

/// The labels a value denotes in a symbol position.
fn symbol_labels(v: &Value) -> Option<Vec<Label>> {
    let elements: Vec<&Value> = match v {
        Value::Symbol { .. } => vec![v],
        Value::Set { items } => items.iter().collect(),
        _ => return None,
    };
    let mut labels = Vec::new();
    for element in &elements {
        if let Value::Symbol { label } = element {
            labels.push(label.clone());
        } else {
            return None;
        }
    }
    Some(labels)
}

/// The names a value denotes in a state position.
fn symbol_names(v: &Value) -> Option<Vec<String>> {
    let elements: Vec<&Value> = match v {
        Value::Symbol { .. } => vec![v],
        Value::Set { items } => items.iter().collect(),
        _ => return None,
    };
    let mut names = Vec::new();
    for element in &elements {
        if let Value::Symbol { label } = element {
            names.push(label.text());
        } else {
            return None;
        }
    }
    Some(names)
}

/// One element of a non-deterministic frontier: the current state together with
/// that path's own automaton clone.
///
/// The paths of a non-deterministic run are independent: each of them carries its
/// own copy of the automaton, so that the rules of one path do not affect the
/// others.
#[derive(Clone)]
pub struct FrontierState {
    /// The state the path rests in.
    pub state: String,

    /// The copy of the automaton the path carries.
    pub automaton: Automaton,
}

/// Recognizes an input along every accepting path.
///
/// The result is `true` when at least one path consumes the whole input and rests
/// in an accepting state.
///
/// # Errors
///
/// The function fails when the fuel is exhausted, or when a rule that fires fails
/// while it computes a value.
///
/// # Examples
///
/// ```
/// use quiver_rs::interpreter::recognize_nondet;
/// use quiver_rs::model::Automaton;
///
/// let automaton = Automaton::new("q0");
/// let input = vec!["a".to_string()];
/// assert!(!recognize_nondet(&input, &automaton, None, false, 100, None).unwrap());
/// ```
pub fn recognize_nondet(
    input: &[String],
    automaton: &Automaton,
    strategy: Option<&Strategy>,
    trace: bool,
    max_steps: u64,
    rule_index: Option<&RuleIndex>,
) -> Result<bool, RuntimeError> {
    let mut fuel = Fuel::new(max_steps);
    let mut frontier = vec![FrontierState {
        state: automaton.start.clone(),
        automaton: automaton.clone_automaton(),
    }];
    frontier = close_frontier_internally(&frontier, strategy, trace, &mut fuel, rule_index)?;

    for symbol in input {
        frontier = step_nondet(
            &frontier,
            &Label::Symbol {
                name: symbol.clone(),
            },
            strategy,
            trace,
            &mut fuel,
            rule_index,
        )?;
        if frontier.is_empty() {
            break;
        }
        frontier = close_frontier_internally(&frontier, strategy, trace, &mut fuel, rule_index)?;
    }

    Ok(frontier
        .iter()
        .any(|fs| fs.automaton.accepting.contains(&fs.state)))
}

/// Recognizes an input deterministically.
///
/// The result is `true` when the input is fully consumed and the automaton rests
/// in an accepting state.
///
/// The recognition **rewrites the automaton it is given**: the rules that fire
/// insert and remove transitions on it, and the automaton keeps the result.
/// This is what makes a program whose rules change the automaton behave
/// differently on the second input it is given than on the first; reloading the
/// program is what restores the automaton as the program declares it.
///
/// The non-deterministic recognition is the exception: every path works on a
/// copy of the automaton, and the automaton of the caller is left untouched.
///
/// # Errors
///
/// The function fails when the fuel is exhausted, or when a rule that fires fails
/// while it computes a value.
///
/// # Examples
///
/// ```
/// use quiver_rs::interpreter::recognize;
/// use quiver_rs::model::Automaton;
///
/// let mut automaton = Automaton::new("q0");
/// let input = vec!["a".to_string()];
/// assert!(!recognize(&input, &mut automaton, None, false, 100, None).unwrap());
/// ```
pub fn recognize(
    input: &[String],
    automaton: &mut Automaton,
    strategy: Option<&Strategy>,
    trace: bool,
    max_steps: u64,
    rule_index: Option<&RuleIndex>,
) -> Result<bool, RuntimeError> {
    let mut fuel = Fuel::new(max_steps);
    let mut state = automaton.start.clone();
    state = close_internally(&state, automaton, strategy, trace, &mut fuel, rule_index)?;
    for symbol in input {
        let result = step(
            &state,
            &Label::Symbol {
                name: symbol.clone(),
            },
            automaton,
            strategy,
            trace,
            &mut fuel,
            rule_index,
        )?;
        match result.next_state {
            Some(ns) => state = ns,
            None => return Ok(false),
        }
        state = close_internally(&state, automaton, strategy, trace, &mut fuel, rule_index)?;
    }
    Ok(automaton.accepting.contains(&state))
}

/// A single non-deterministic step.
pub fn step_nondet(
    frontier: &[FrontierState],
    label: &Label,
    strategy: Option<&Strategy>,
    trace: bool,
    fuel: &mut Fuel,
    rule_index: Option<&RuleIndex>,
) -> Result<Vec<FrontierState>, RuntimeError> {
    let mut next_frontier = Vec::new();
    for fs in frontier {
        let transitions: Vec<&Transition> = fs
            .automaton
            .transitions
            .iter()
            .filter(|it| it.from == fs.state && it.label == *label)
            .collect();
        if transitions.is_empty() {
            if trace {
                eprintln!(
                    "trace step state={} symbol={} transition=NULL (no transition)",
                    fs.state,
                    label.render()
                );
            }
            continue;
        }
        for t in transitions {
            fuel.consume()?;
            let mut path_automaton = fs.automaton.clone_automaton();
            let state = t.from.clone();
            let subject = Value::Pair {
                left: Box::new(Value::Pair {
                    left: Box::new(Value::Symbol {
                        label: Label::Symbol {
                            name: t.from.clone(),
                        },
                    }),
                    right: Box::new(Value::Symbol {
                        label: t.label.clone(),
                    }),
                }),
                right: Box::new(Value::Pair {
                    left: Box::new(Value::Symbol {
                        label: Label::Symbol { name: t.to.clone() },
                    }),
                    right: Box::new(t.value.clone()),
                }),
            };
            if trace {
                eprintln!(
                    "trace step state={} symbol={} transition=({},{})->({},{})",
                    state,
                    label.render(),
                    t.from,
                    label.render(),
                    t.to,
                    value_to_string(&t.value)
                );
            }
            let all_rules = strategy.map(|s| s.rules.as_slice()).unwrap_or(&[]);
            let subject_key = subject_head_key(&subject);
            let candidate_rules = match rule_index {
                Some(index) => index
                    .get(&subject_key)
                    .map(|r| r.as_slice())
                    .unwrap_or(all_rules),
                None => all_rules,
            };
            let kind = strategy.map(|s| s.kind).unwrap_or(StrategyKind::First);
            let fired_to = match kind {
                StrategyKind::First => {
                    let fired = fire_first(
                        candidate_rules,
                        &subject,
                        &state,
                        &mut path_automaton,
                        trace,
                    )?;
                    match fired {
                        Some(_) => reresolve_to(&path_automaton, &state, label, &t.to),
                        None => Some(t.to.clone()),
                    }
                }
                StrategyKind::All => {
                    let mut fired_any = false;
                    for rule in candidate_rules {
                        if fire_one(rule, &subject, &state, &mut path_automaton, trace)?.is_some() {
                            fired_any = true;
                        }
                    }
                    if fired_any {
                        reresolve_to(&path_automaton, &state, label, &t.to)
                    } else {
                        Some(t.to.clone())
                    }
                }
                StrategyKind::Repeat => {
                    let limit = strategy
                        .map(|s| s.max_iterations)
                        .unwrap_or(DEFAULT_MAX_ITERATIONS);
                    repeat_fire(
                        candidate_rules,
                        &subject,
                        &state,
                        &mut path_automaton,
                        trace,
                        limit,
                    )?;
                    reresolve_to(&path_automaton, &state, label, &t.to)
                }
            };
            if fired_to.is_none() && trace {
                eprintln!("trace   no rule fired");
            }
            next_frontier.push(FrontierState {
                state: fired_to.unwrap_or_else(|| t.to.clone()),
                automaton: path_automaton,
            });
        }
    }
    Ok(next_frontier)
}

/// A step-by-step recognizer, for the interactive debug mode.
///
/// The recognizer holds the state of a run and the position of the input it is
/// at, and it consumes one symbol of the input at a time. The rules that fire
/// rewrite the automaton as the run goes, exactly as they do in a complete run.
///
/// # Examples
///
/// ```
/// use quiver_rs::interpreter::Recognizer;
/// use quiver_rs::model::Automaton;
///
/// let mut recognizer = Recognizer::new(Automaton::new("q0"), None, false, 100, None);
/// recognizer.input = vec!["a".to_string()];
/// assert!(recognizer.step().unwrap().is_some());
/// ```
pub struct Recognizer {
    /// The automaton being stepped, which the fired rules rewrite.
    pub automaton: Automaton,

    /// The active rewriting strategy.
    pub strategy: Option<Strategy>,

    /// Whether the step trace is enabled.
    pub trace: bool,

    /// The budget of the run, in steps.
    pub max_steps: u64,

    /// The index of the rules of the strategy.
    pub rule_index: Option<RuleIndex>,

    /// The state the recognizer rests in.
    pub state: String,

    /// The index of the next symbol of the input to consume.
    pub position: usize,

    /// The input being recognized: the names of its symbols.
    pub input: Vec<String>,

    /// Whether the recognition is complete, accepted or rejected.
    pub finished: bool,

    /// The result of the recognition, once it is finished.
    pub result: Option<bool>,

    /// The fuel budget of the run, shared by every step.
    fuel: Fuel,
}

impl Recognizer {
    /// Builds a recognizer over an automaton.
    ///
    /// The recognizer starts at the start state of the automaton, with an empty
    /// input and no result.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::interpreter::Recognizer;
    /// use quiver_rs::model::Automaton;
    ///
    /// let recognizer = Recognizer::new(Automaton::new("q0"), None, false, 100, None);
    /// assert_eq!(recognizer.state, "q0");
    /// assert_eq!(recognizer.position, 0);
    /// ```
    pub fn new(
        automaton: Automaton,
        strategy: Option<Strategy>,
        trace: bool,
        max_steps: u64,
        rule_index: Option<RuleIndex>,
    ) -> Self {
        let state = automaton.start.clone();
        Recognizer {
            automaton,
            strategy,
            trace,
            max_steps,
            rule_index,
            state,
            position: 0,
            input: Vec::new(),
            finished: false,
            result: None,
            fuel: Fuel::new(max_steps),
        }
    }

    /// Consumes one symbol of the input and advances the recognizer.
    ///
    /// The result is `None` when there is no more input, or when the recognition
    /// is already finished.
    ///
    /// # Errors
    ///
    /// The method fails when the fuel is exhausted, or when a rule that fires
    /// fails while it computes a value.
    pub fn step(&mut self) -> Result<Option<StepResult>, RuntimeError> {
        if self.finished || self.position >= self.input.len() {
            return Ok(None);
        }
        let symbol = self.input[self.position].clone();
        let label = Label::Symbol { name: symbol };
        let strategy = self.strategy.clone();
        let result = step(
            &self.state,
            &label,
            &mut self.automaton,
            strategy.as_ref(),
            self.trace,
            &mut self.fuel,
            self.rule_index.as_ref(),
        )?;
        match result.next_state.clone() {
            None => {
                self.finished = true;
                self.result = Some(false);
                Ok(Some(result))
            }
            Some(next) => {
                self.state = next;
                self.position += 1;
                Ok(Some(result))
            }
        }
    }

    /// Runs the remaining input and finalizes the result.
    ///
    /// The result is `true` when the automaton rests in an accepting state after
    /// the input is consumed.
    ///
    /// # Errors
    ///
    /// The method fails when the fuel is exhausted, or when a rule that fires
    /// fails while it computes a value.
    pub fn run_to_completion(&mut self) -> Result<bool, RuntimeError> {
        while self.position < self.input.len() && !self.finished {
            self.step()?;
        }
        if !self.finished {
            self.result = Some(self.automaton.accepting.contains(&self.state));
            self.finished = true;
        }
        Ok(self.result.unwrap_or(false))
    }
}

/// Takes the internal transitions that leave a state, until none left.
///
/// The closure counts its own steps, so that the failure it reports names the
/// internal steps and not the steps of the whole run. The exhaustion of the
/// budget inside the closure is the failure of the closure: the internal
/// transitions did not come to an end.
fn close_internally(
    state: &str,
    automaton: &mut Automaton,
    strategy: Option<&Strategy>,
    trace: bool,
    fuel: &mut Fuel,
    rule_index: Option<&RuleIndex>,
) -> Result<String, RuntimeError> {
    let mut current = state.to_string();
    let start = fuel.taken;
    loop {
        let internal = automaton
            .transitions
            .iter()
            .find(|it| it.from == current && it.label == Label::Internal);
        match internal {
            None => return Ok(current),
            Some(_) => {
                let result = match step(
                    &current,
                    &Label::Internal,
                    automaton,
                    strategy,
                    trace,
                    fuel,
                    rule_index,
                ) {
                    Ok(result) => result,
                    Err(error) => return Err(closure_failure(error, fuel, start)),
                };
                match result.next_state {
                    Some(ns) => current = ns,
                    None => return Ok(current),
                }
            }
        }
    }
}

/// Turns the failure of a step of the closure into the failure of the closure.
///
/// The exhaustion of the budget is the failure of the closure, and it names the
/// internal steps the closure took. Every other failure is the failure of the
/// step itself, and it reaches the command line as it is.
fn closure_failure(error: RuntimeError, fuel: &Fuel, start: u64) -> RuntimeError {
    match error {
        RuntimeError::FuelExhausted(_) => RuntimeError::EpsilonClosure(format!(
            "Epsilon closure did not terminate: the budget was exhausted \
             after {} internal steps",
            fuel.taken - start
        )),
        other => other,
    }
}

/// Takes the internal transitions that leave the states of a frontier.
///
/// The closure counts its own steps, and the exhaustion of the budget inside it
/// is the failure of the closure, the way it is in the closure of a single
/// state.
fn close_frontier_internally(
    frontier: &[FrontierState],
    strategy: Option<&Strategy>,
    trace: bool,
    fuel: &mut Fuel,
    rule_index: Option<&RuleIndex>,
) -> Result<Vec<FrontierState>, RuntimeError> {
    let options = RunOptions {
        strategy,
        trace,
        rule_index,
    };
    let mut current = frontier.to_vec();
    let start = fuel.taken;
    loop {
        let moved = current.iter().any(|fs| {
            fs.automaton
                .transitions
                .iter()
                .any(|it| it.from == fs.state && it.label == Label::Internal)
        });
        let mut next = Vec::new();
        for fs in &current {
            let internals: Vec<Transition> = fs
                .automaton
                .transitions
                .iter()
                .filter(|it| it.from == fs.state && it.label == Label::Internal)
                .cloned()
                .collect();
            if internals.is_empty() {
                next.push(fs.clone());
            } else {
                for t in internals {
                    let mut path_automaton = fs.automaton.clone_automaton();
                    let result = match step_transition(
                        t,
                        &fs.state,
                        &Label::Internal,
                        &mut path_automaton,
                        &options,
                        fuel,
                    ) {
                        Ok(result) => result,
                        Err(error) => return Err(closure_failure(error, fuel, start)),
                    };
                    next.push(FrontierState {
                        state: result.next_state.unwrap_or_else(|| fs.state.clone()),
                        automaton: path_automaton,
                    });
                }
            }
        }
        if !moved {
            return Ok(current);
        }
        current = next;
    }
}

/// Checks the automaton for an epsilon cycle when the rules cannot break one.
pub fn check_epsilon_cycles(automaton: &Automaton, rules: &[Rule]) -> Result<(), QuiverError> {
    if may_rewrite_internal_transition(rules) {
        return Ok(());
    }
    if let Some(cycle) = find_epsilon_cycle(automaton) {
        return Err(QuiverError::syntax(
            0,
            0,
            format!("Epsilon cycle detected: {}", cycle.join(" -> ")),
        ));
    }
    Ok(())
}

/// True when the rules may insert or remove an internal transition.
pub fn may_rewrite_internal_transition(rules: &[Rule]) -> bool {
    rules
        .iter()
        .any(|rule| rule.clauses.iter().any(clause_touches_internal))
}

fn clause_touches_internal(clause: &Clause) -> bool {
    match &clause.right {
        ClauseRight::Sweep { clauses } => {
            may_denote_internal_transition(&clause.left)
                || clauses.iter().any(clause_touches_internal)
        }
        ClauseRight::Block { clauses } => clauses.iter().any(clause_touches_internal),
        ClauseRight::Rhs { expr } => {
            may_denote_internal_transition(&clause.left) || may_denote_internal_transition(expr)
        }
        ClauseRight::Wildcard => may_denote_internal_transition(&clause.left),
    }
}

fn may_denote_internal_transition(expr: &Expr) -> bool {
    matches!(expr, Expr::Arrow { left, .. } if may_be_internal_key(left))
}

fn may_be_internal_key(expr: &Expr) -> bool {
    match expr {
        Expr::Pair { right, .. } => may_be_internal_symbol(right),
        _ => false,
    }
}

fn may_be_internal_symbol(expr: &Expr) -> bool {
    match expr {
        Expr::Epsilon => true,
        Expr::Sym { name } => name.starts_with('$'),
        Expr::Wildcard => true,
        Expr::Bind { expr, .. } => may_be_internal_symbol(expr),
        _ => true,
    }
}

/// Finds a cycle among the internal transitions of the automaton.
///
/// The cycle is sought among the states that are reachable from the start state
/// through any transition, and it is returned as the list of the states that
/// form it, with the first state repeated at the end.
///
/// The states are explored in the order they are discovered, so that the report
/// of the cycle is the same in every run.
pub fn find_epsilon_cycle(automaton: &Automaton) -> Option<Vec<String>> {
    let reachable = reachable_states(automaton);
    let mut edges: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    for t in &automaton.transitions {
        if t.label == Label::Internal && reachable.contains(&t.from) && reachable.contains(&t.to) {
            edges.entry(t.from.clone()).or_default().push(t.to.clone());
        }
    }
    let mut visited = std::collections::HashSet::new();
    let mut stack = Vec::new();
    for state in &reachable {
        if !visited.contains(state)
            && let Some(cycle) = find_cycle_from(state, &edges, &mut visited, &mut stack)
        {
            return Some(cycle);
        }
    }
    None
}

/// The states that are reachable from the start state, through any transition.
///
/// The states are returned in the order they are discovered, the start state
/// first, so that the reports that depend on the order are the same in every
/// run.
fn reachable_states(automaton: &Automaton) -> Vec<String> {
    let mut reachable = Vec::new();
    let mut seen = std::collections::HashSet::new();
    seen.insert(automaton.start.clone());
    reachable.push(automaton.start.clone());
    let mut pending = vec![automaton.start.clone()];
    while let Some(state) = pending.pop() {
        for t in automaton.transitions.iter().filter(|it| it.from == state) {
            if seen.insert(t.to.clone()) {
                reachable.push(t.to.clone());
                pending.push(t.to.clone());
            }
        }
    }
    reachable
}

fn find_cycle_from(
    state: &str,
    edges: &std::collections::BTreeMap<String, Vec<String>>,
    visited: &mut std::collections::HashSet<String>,
    stack: &mut Vec<String>,
) -> Option<Vec<String>> {
    visited.insert(state.to_string());
    stack.push(state.to_string());
    let mut result: Option<Vec<String>> = None;
    if let Some(nexts) = edges.get(state) {
        for next in nexts {
            if result.is_some() {
                break;
            }
            if let Some(idx) = stack.iter().position(|s| s == next) {
                let mut cycle: Vec<String> = stack[idx..].to_vec();
                cycle.push(next.clone());
                result = Some(cycle);
            } else if !visited.contains(next) {
                result = find_cycle_from(next, edges, visited, stack);
            }
        }
    }
    stack.pop();
    result
}
