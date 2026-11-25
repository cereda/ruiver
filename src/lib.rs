// SPDX-License-Identifier: GPL-3.0-or-later

//! `quiver-rs`: a term-rewriting language for adaptive automata.
//!
//! A Rust rewrite of the Quiver interpreter. See the `quiver/` subdirectory
//! for the original Kotlin/JVM implementation.

pub mod cli;
pub mod colour;
pub mod completion;
pub mod error;
pub mod highlighting;
pub mod interpreter;
pub mod lexer;
pub mod model;
pub mod parser;
pub mod program;
pub mod repl;
pub mod session;

pub use error::*;
pub use model::*;
