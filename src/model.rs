// SPDX-License-Identifier: GPL-3.0-or-later

//! The core data model of Quiver: labels, values, expressions, rules,
//! clauses, strategies and the automaton.

use num_bigint::BigInt;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// The default fuel budget: the maximum number of steps a run may take before
/// a [FuelExhausted] aborts it.
pub const DEFAULT_MAX_STEPS: u64 = 10_000;

/// The default iteration cap of a [StrategyKind::REPEAT] strategy.
pub const DEFAULT_MAX_ITERATIONS: usize = 100;

/// The label of a transition: the symbol it reacts to, or the internal marker.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Label {
    /// A transition that reacts to a symbol of the alphabet.
    Symbol { name: String },

    /// The internal marker: the transition taken without consuming a symbol.
    Internal,
}

impl Label {
    /// The name the internal marker is written with.
    pub const INTERNAL_NAME: &'static str = "epsilon";

    /// The text of the label: the name of the symbol, or the internal marker name.
    pub fn text(&self) -> String {
        match self {
            Label::Symbol { name } => name.clone(),
            Label::Internal => Self::INTERNAL_NAME.to_string(),
        }
    }

    /// The rendering of the label, as the trace and the output of `emit` show it.
    pub fn render(&self) -> String {
        match self {
            Label::Internal => Self::INTERNAL_NAME.to_string(),
            Label::Symbol { name } => {
                if is_plain_symbol_name(name) {
                    name.clone()
                } else {
                    quote_symbol_name(name)
                }
            }
        }
    }
}

/// True when the name of a symbol is written bare in a program.
pub fn is_plain_symbol_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && name != Label::INTERNAL_NAME
}

/// Quotes the name of a symbol, escaping the characters that need it.
pub fn quote_symbol_name(name: &str) -> String {
    let escaped: String = name
        .chars()
        .map(|c| match c {
            '"' => "\\\"".to_string(),
            '\\' => "\\\\".to_string(),
            '\n' => "\\n".to_string(),
            '\t' => "\\t".to_string(),
            other => other.to_string(),
        })
        .collect();
    format!("\"{}\"", escaped)
}

/// A value manipulated by the Quiver term-rewriting interpreter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Value {
    /// An atomic symbol such as `a`, `b`, `q0` or a state name.
    Symbol { label: Label },

    /// A binary tuple `(left, right)`.
    Pair { left: Box<Value>, right: Box<Value> },

    /// A sequence of values, produced by the `$seq [ ... ]` construct.
    Seq { items: Vec<Value> },

    /// An integer value, produced by integer literals and arithmetic.
    IntVal { n: BigInt },

    /// A boolean value (`true` or `false`).
    BoolVal { b: bool },

    /// A closure: parameters, body, and the environment captured at definition.
    Func {
        params: Vec<String>,
        body: Expr,
        env: Env,
    },

    /// A clone of the current automaton, produced by `clone-automaton()`.
    Automaton { automaton: Automaton },

    /// A set of values, produced by the set primitives.
    ///
    /// Elements keep insertion order and are deduplicated by equality.
    Set { items: Vec<Value> },
}

impl Value {
    /// The static type of this value, used for type-safe rule application.
    pub fn r#type(&self) -> ValueType {
        match self {
            Value::Symbol { .. } => ValueType::Symbol,
            Value::IntVal { .. } => ValueType::Int,
            Value::BoolVal { .. } => ValueType::Bool,
            Value::Pair { .. } => ValueType::Pair,
            Value::Seq { .. } => ValueType::Seq,
            Value::Func { .. } => ValueType::Func,
            Value::Automaton { .. } => ValueType::Automaton,
            Value::Set { .. } => ValueType::Set,
        }
    }

    /// Builds the value of a literal symbol.
    pub fn symbol(name: &str) -> Value {
        Value::Symbol {
            label: Label::Symbol {
                name: name.to_string(),
            },
        }
    }

    /// Returns this value as a symbol's label.
    pub fn as_symbol(&self) -> Option<&Label> {
        match self {
            Value::Symbol { label } => Some(label),
            _ => None,
        }
    }

    /// Returns this value as a pair.
    pub fn as_pair(&self) -> Option<(&Value, &Value)> {
        match self {
            Value::Pair { left, right } => Some((left, right)),
            _ => None,
        }
    }

    /// Returns this value's items as a sequence.
    pub fn as_seq(&self) -> Option<&[Value]> {
        match self {
            Value::Seq { items } => Some(items),
            _ => None,
        }
    }

    /// Returns this value as an integer.
    pub fn as_int(&self) -> Option<&BigInt> {
        match self {
            Value::IntVal { n } => Some(n),
            _ => None,
        }
    }

    /// Returns this value as a boolean.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::BoolVal { b } => Some(*b),
            _ => None,
        }
    }

    /// Returns this value's elements as a set (a Vec of unique values).
    pub fn as_set(&self) -> Option<&[Value]> {
        match self {
            Value::Set { items } => Some(items),
            _ => None,
        }
    }
}

/// The static type tags used by Quiver's type-safe rule application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ValueType {
    Symbol,
    Int,
    Bool,
    Pair,
    Seq,
    Func,
    Automaton,
    Set,
}

/// Human-readable rendering of a [Value], used for the output of `emit`.
pub fn value_to_string(v: &Value) -> String {
    match v {
        Value::Symbol { label } => label.render(),
        Value::Pair { left, right } => {
            format!("({},{})", value_to_string(left), value_to_string(right))
        }
        Value::Seq { items } => {
            if items.is_empty() {
                "[seq]".to_string()
            } else {
                let items: Vec<String> = items.iter().map(value_to_string).collect();
                format!("[seq {}]", items.join(","))
            }
        }
        Value::IntVal { n } => n.to_string(),
        Value::BoolVal { b } => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        Value::Func { params, .. } => {
            format!("<fn {} => ...>", params.join(","))
        }
        Value::Automaton { automaton } => {
            format!(
                "<automaton states={} transitions={}>",
                automaton.states.len(),
                automaton.transitions.len()
            )
        }
        Value::Set { items } => {
            if items.is_empty() {
                "{}".to_string()
            } else {
                let items: Vec<String> = items.iter().map(value_to_string).collect();
                format!("{{{}}}", items.join(","))
            }
        }
    }
}

/// The runtime environment: a mapping from variable names to values.
pub type Env = BTreeMap<String, Value>;

/// The adaptive automaton state: set of states, final states and transitions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Automaton {
    /// The initial state name.
    pub start: String,
    /// The set of all known state names.
    pub states: HashSet<String>,
    /// The set of accepting (final) state names.
    pub accepting: HashSet<String>,
    /// The current transition list, in insertion order.
    pub transitions: Vec<Transition>,
    /// The number of fresh states minted so far; it names the next one.
    pub fresh_counter: u64,
}

impl Automaton {
    /// Creates a new automaton with the given start state.
    pub fn new(start: &str) -> Self {
        let mut states = HashSet::new();
        states.insert(start.to_string());
        Automaton {
            start: start.to_string(),
            states,
            accepting: HashSet::new(),
            transitions: Vec::new(),
            fresh_counter: 0,
        }
    }

    /// Appends a transition, registering both endpoints as states.
    pub fn add_transition(&mut self, from: &str, label: Label, to: &str, value: Value) {
        self.states.insert(from.to_string());
        self.states.insert(to.to_string());
        self.transitions.push(Transition {
            from: from.to_string(),
            label,
            to: to.to_string(),
            value,
        });
    }

    /// Appends a transition that reacts to a literal symbol.
    pub fn add_transition_symbol(&mut self, from: &str, symbol: &str, to: &str, value: Value) {
        self.add_transition(
            from,
            Label::Symbol {
                name: symbol.to_string(),
            },
            to,
            value,
        );
    }

    /// Mints a fresh state: a name the automaton does not know yet.
    pub fn fresh_state(&mut self) -> String {
        let name = format!("g{}", self.fresh_counter);
        self.fresh_counter += 1;
        self.states.insert(name.clone());
        name
    }

    /// Deep-copies this automaton.
    pub fn clone_automaton(&self) -> Automaton {
        self.clone()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transition {
    /// The source state name.
    pub from: String,
    /// The label of the transition: the symbol it reacts to, or the internal marker.
    pub label: Label,
    /// The target state name.
    pub to: String,
    /// An auxiliary payload carried by the transition.
    pub value: Value,
}

/// A Quiver rule: `pattern [when guard] => { clauses }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    /// The pattern matched against the current subject term.
    pub pattern: Expr,
    /// The optional `when` guard evaluated after a successful match.
    pub guard: Option<Expr>,
    /// The clauses executed in order when the rule fires.
    pub clauses: Vec<Clause>,
}

/// A clause within a rule body: `left => right`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clause {
    /// The term matched on the left of `=>`.
    pub left: Expr,
    /// The action performed on the right of `=>`.
    pub right: ClauseRight,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClauseRight {
    /// A term to insert or match, appearing on the right of `=>`.
    Rhs { expr: Expr },
    /// The wildcard `_`, meaning "no term".
    Wildcard,
    /// A nested block of clauses, written `{ ... }`.
    Block { clauses: Vec<Clause> },
    /// A sweep, written `each <pattern> => { ... }`.
    Sweep { clauses: Vec<Clause> },
}

/// The kind of rewriting strategy used to select which rule fires on a subject.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StrategyKind {
    /// Try rules in source order; the first match fires once (default).
    First,
    /// Fire every rule whose pattern matches the subject.
    All,
    /// Keep re-applying the first matching rule until no rule matches or max_iterations is reached.
    Repeat,
}

/// A named group of rewrite rules with an associated strategy kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Strategy {
    /// The strategy name, referenced by the FSM header.
    pub label: String,
    /// The rule selection strategy.
    pub kind: StrategyKind,
    /// The iteration cap used by [StrategyKind::Repeat].
    pub max_iterations: usize,
    /// The rules that this strategy may fire, in source order.
    pub rules: Vec<Rule>,
}

/// An expression in the Quiver language.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Expr {
    /// A symbol reference: a literal name, a variable (`$x`), or `_`.
    Sym { name: String },

    /// The internal marker: the reserved word `epsilon`.
    Epsilon,

    /// A binary tuple `(left, right)`.
    Pair { left: Box<Expr>, right: Box<Expr> },

    /// A sequence literal `[a, b, c]` (also written `$seq [ ... ]`).
    Seq { items: Vec<Expr> },

    /// A transition arrow `(a, b) -> (c, d)`, matched structurally as a pair of pairs.
    Arrow { left: Box<Expr>, right: Box<Expr> },

    /// Integer addition, e.g. `y + 1`; evaluated rather than matched.
    Plus { left: Box<Expr>, right: Box<Expr> },

    /// An integer literal such as `1`.
    IntLit { n: BigInt },

    /// Integer subtraction, e.g. `y - 1`; evaluated rather than matched.
    Minus { left: Box<Expr>, right: Box<Expr> },

    /// A binding `x <- y`, evaluating `y` and making it available as `x`.
    Bind { var_name: String, expr: Box<Expr> },

    /// The wildcard `_`, matching any term.
    Wildcard,

    /// Boolean literal: `true` or `false`.
    BoolLit { b: bool },

    /// Function abstraction: `fn p1, p2 => body`.
    Fun {
        params: Vec<String>,
        body: Box<Expr>,
    },

    /// Function application: `fn(arg)`.
    App { fn_: Box<Expr>, arg: Box<Expr> },

    /// Output: `emit(expr)` prints the value of expr to stdout during evaluation.
    Emit { expr: Box<Expr> },

    /// Current state symbol: `$state`.
    StateRef,

    /// All transitions from a state: `transitions-from(state)`.
    TransitionsFrom { state: Box<Expr> },

    /// The distinct targets of the transitions leaving a state: `targets-from(state)`.
    TargetsFrom { state: Box<Expr> },

    /// The distinct symbols of the transitions leaving a state: `symbols-from(state)`.
    SymbolsFrom { state: Box<Expr> },

    /// The emptiness test: `is-empty(expr)`.
    IsEmpty { expr: Box<Expr> },

    /// The size of a sequence: `size(expr)`.
    Size { expr: Box<Expr> },

    /// The set constructor: `set(seq)`.
    Set { expr: Box<Expr> },

    /// The union of two sets: `union(left, right)`.
    Union { left: Box<Expr>, right: Box<Expr> },

    /// The intersection of two sets: `intersection(left, right)`.
    Intersection { left: Box<Expr>, right: Box<Expr> },

    /// The difference of two sets: `difference(left, right)`.
    Difference { left: Box<Expr>, right: Box<Expr> },

    /// The membership test: `contains(set, element)`.
    Contains { set: Box<Expr>, element: Box<Expr> },

    /// Clone the current automaton: `clone-automaton()`.
    CloneAutomaton,

    /// A fresh state: the generator of fresh states, written `fresh-state()`.
    FreshState,
}

impl Expr {
    /// Builds an integer literal from a machine integer.
    pub fn int(n: i64) -> Expr {
        Expr::IntLit { n: BigInt::from(n) }
    }

    /// Builds a symbol from a string.
    pub fn sym(name: &str) -> Expr {
        Expr::Sym {
            name: name.to_string(),
        }
    }
}
