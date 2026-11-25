// SPDX-License-Identifier: GPL-3.0-or-later

//! Error types for the Quiver interpreter.

use thiserror::Error;

/// A Quiver error, with source location information.
#[derive(Debug, Clone, Error, PartialEq, Eq)]
#[error("line {line}:col {column}: {message}")]
pub struct QuiverError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl QuiverError {
    pub fn new(line: usize, column: usize, message: impl Into<String>) -> Self {
        QuiverError {
            line,
            column,
            message: message.into(),
        }
    }

    pub fn syntax(line: usize, column: usize, message: impl Into<String>) -> Self {
        QuiverError::new(line, column, message.into())
    }
}

/// Thrown when a run has no input to recognize.
#[derive(Debug, Clone, Error)]
#[error("the program declares no input; give one on the command line")]
pub struct NoInputError;

/// Thrown when the fuel budget is exhausted.
#[derive(Debug, Clone, Error)]
#[error("{0}")]
pub struct FuelExhaustedError(pub String);

/// Thrown when the fuel budget is exhausted inside an epsilon closure.
#[derive(Debug, Clone, Error)]
#[error("{0}")]
pub struct EpsilonClosureError(pub String);

/// A runtime Quiver failure.
#[derive(Debug, Clone, Error)]
pub enum RuntimeError {
    #[error("line {line}:col {column}: {message}")]
    Quiver {
        line: usize,
        column: usize,
        message: String,
    },
    #[error("the program declares no input; give one on the command line")]
    NoInput,
    #[error("fuel exhausted: {0}")]
    FuelExhausted(String),
    #[error("epsilon closure did not terminate: {0}")]
    EpsilonClosure(String),
}

impl RuntimeError {
    pub fn quiver(line: usize, column: usize, message: impl Into<String>) -> Self {
        RuntimeError::Quiver {
            line,
            column,
            message: message.into(),
        }
    }
}
