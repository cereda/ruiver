// SPDX-License-Identifier: GPL-3.0-or-later

//! `ruiver`: the Rust port of Quiver, a term-rewriting language for adaptive automata.
//!
//! Quiver describes an automaton whose transitions rewrite themselves while the
//! automaton runs. A program declares the automaton in a header and the rewriting
//! rules of its transitions in a set of rules; the interpreter matches the rules
//! against the transition being taken, applies the clauses that fire, and lets
//! the automaton adapt to the input it reads.
//!
//! This crate is a Rust rewrite of the Kotlin/JVM implementation of Quiver, which
//! lives beside this repository and is not part of it.
//!
//! # The pipeline
//!
//! A program goes through four stages before it answers a question:
//!
//! ```text
//! source text
//!     │
//! ▼
//! lexer::lex ─────────────► Vec<Token>          (tokens with line and column)
//!     │
//! ▼
//! parser::parse_source ───► Vec<Decl>           (header, rules, strategies, includes)
//!     │
//! ▼
//! program::load_body ─────► LoadedProgram       (header facts, rules, strategies, automaton)
//!     │
//! ▼
//! interpreter::recognize ─► bool                (the verdict of a run)
//! ```
//!
//! The stages are independent: the lexer knows nothing of the parser, the parser
//! produces data and runs nothing, and the interpreter consumes the data of the
//! loader. A program is therefore parsed once and may be inspected, run and
//! stepped over without being parsed again.
//!
//! # Running a program
//!
//! The shortest way to run a program is [`program::run_quiver`], which takes the
//! source of the program and the symbols of the input:
//!
//! ```
//! use ruiver::program::run_quiver;
//!
//! let source = r#"
//! @fsm => {
//!   start => q0
//!   accepting => $seq [ q1 ]
//!   mapping => { (q0, a) -> (q1, 0) }
//! }
//! "#;
//!
//! let input = vec!["a".to_string()];
//! let recognized = run_quiver(source, Some(&input), false, 10_000, ".", None, false).unwrap();
//! assert!(recognized);
//! ```
//!
//! # The modules
//!
//! | Module | Contents |
//! |---|---|
//! | [`model`] | The data model: labels, values, expressions, rules, clauses, strategies and the automaton. |
//! | [`lexer`] | The lexer, which turns a source into tokens with their source locations. |
//! | [`parser`] | The parser, which turns a source into declarations. |
//! | [`interpreter`] | The matcher, the evaluator, the recognizer, the fuel and the rule index. |
//! | [`program`] | The loader, the reports and the top-level `run_quiver` entry point. |
//! | [`session`] | The state of an interactive session, without a terminal. |
//! | [`repl`] | The commands of the interactive session and the facade that dispatches them. |
//! | [`terminal`] | The line editor of the interactive session, with the adapters of the completion and of the highlighting. |
//! | [`history`] | The history of the interactive session and the file it is kept in. |
//! | [`colour`] | The colours of the output and the policy that decides whether they are painted. |
//! | [`completion`] | The completion lanes of the interactive session. |
//! | [`highlighting`] | The kinds of span the interactive session paints in the line being edited. |
//! | [`error`] | The errors of the parser, of the loader and of the interpreter. |
//! | [`cli`] | The command line of the tool. |
//!
//! # The licence
//!
//! The crate is released under the GNU General Public License, version 3 or
//! later, like the project it rewrites.

pub mod cli;
pub mod colour;
pub mod completion;
pub mod error;
pub mod highlighting;
pub mod history;
pub mod interpreter;
pub mod lexer;
pub mod model;
pub mod parser;
pub mod program;
pub mod repl;
pub mod session;
pub mod terminal;

pub use error::*;
pub use model::*;
