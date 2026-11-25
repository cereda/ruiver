// SPDX-License-Identifier: GPL-3.0-or-later

//! The failures of the parser, of the loader and of the interpreter.
//!
//! The module has three kinds of failure:
//!
//! - [`QuiverError`], the failure of the source itself: a lexical or a syntax
//!   error, which carries the line and the column of the place that failed;
//! - [`RuntimeError`], the failure of a run: a malformed value, an exhausted fuel
//!   budget, an internal closure that does not terminate, or the absence of an
//!   input;
//! - [`NoInputError`], [`FuelExhaustedError`] and [`EpsilonClosureError`], the
//!   failures that stand on their own, for the callers that do not want to match
//!   on the variants of [`RuntimeError`].

use thiserror::Error;

/// A failure of the source, with the position of the place that failed.
///
/// The message is the one the reference implementation prints, and the position is
/// the line and the column of the offending construct.
///
/// # Examples
///
/// ```
/// use quiver_rs::error::QuiverError;
///
/// let error = QuiverError::syntax(3, 12, "Unexpected character '<'");
/// assert_eq!(error.to_string(), "line 3:col 12: Unexpected character '<'");
/// ```
#[derive(Debug, Clone, Error, PartialEq, Eq)]
#[error("line {line}:col {column}: {message}")]
pub struct QuiverError {
    /// The line of the place that failed, counted from one.
    pub line: usize,

    /// The column of the place that failed, counted from one.
    pub column: usize,

    /// The description of the failure.
    pub message: String,
}

impl QuiverError {
    /// Builds a failure at a position.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::error::QuiverError;
    ///
    /// let error = QuiverError::new(1, 1, "Unknown FSM key 'xyzzy'");
    /// assert_eq!(error.line, 1);
    /// ```
    pub fn new(line: usize, column: usize, message: impl Into<String>) -> Self {
        QuiverError {
            line,
            column,
            message: message.into(),
        }
    }

    /// Builds a failure of the syntax at a position.
    ///
    /// The method is a synonym of [`QuiverError::new`], named after the kind of
    /// failure it builds.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::error::QuiverError;
    ///
    /// let error = QuiverError::syntax(2, 5, "Expected '=>'");
    /// assert_eq!(error.column, 5);
    /// ```
    pub fn syntax(line: usize, column: usize, message: impl Into<String>) -> Self {
        QuiverError::new(line, column, message.into())
    }
}

/// The failure of a run that has no input to recognize.
///
/// # Examples
///
/// ```
/// use quiver_rs::error::NoInputError;
///
/// let error = NoInputError;
/// assert_eq!(
///     error.to_string(),
///     "the program declares no input; give one on the command line"
/// );
/// ```
#[derive(Debug, Clone, Error)]
#[error("the program declares no input; give one on the command line")]
pub struct NoInputError;

/// The failure of a run that exhausts its fuel budget.
///
/// The message carries the number of steps that were taken and the advice of the
/// option that raises the budget.
///
/// # Examples
///
/// ```
/// use quiver_rs::error::FuelExhaustedError;
///
/// let error = FuelExhaustedError("Step budget exhausted after 10 steps".to_string());
/// assert!(error.to_string().starts_with("Step budget exhausted"));
/// ```
#[derive(Debug, Clone, Error)]
#[error("{0}")]
pub struct FuelExhaustedError(pub String);

/// The failure of a run that exhausts its fuel budget inside the closure of the
/// internal transitions.
///
/// The message carries the number of internal steps the closure took.
///
/// # Examples
///
/// ```
/// use quiver_rs::error::EpsilonClosureError;
///
/// let error = EpsilonClosureError("the budget was exhausted after 10 internal steps".to_string());
/// assert!(error.to_string().contains("internal steps"));
/// ```
#[derive(Debug, Clone, Error)]
#[error("{0}")]
pub struct EpsilonClosureError(pub String);

/// A failure of a run.
///
/// The variants cover the failures the interpreter reports: a malformed value, the
/// absence of an input, an exhausted fuel budget and an internal closure that does
/// not terminate.
///
/// # Examples
///
/// ```
/// use quiver_rs::error::RuntimeError;
///
/// let error = RuntimeError::quiver(0, 0, "Expected a integer value, got symbol");
/// assert_eq!(
///     error.to_string(),
///     "line 0:col 0: Expected a integer value, got symbol"
/// );
/// ```
#[derive(Debug, Clone, Error)]
pub enum RuntimeError {
    /// A malformed value, with the position of the construct that failed.
    #[error("line {line}:col {column}: {message}")]
    Quiver {
        /// The line of the place that failed.
        line: usize,

        /// The column of the place that failed.
        column: usize,

        /// The description of the failure.
        message: String,
    },

    /// The run has no input to recognize.
    #[error("the program declares no input; give one on the command line")]
    NoInput,

    /// The run exhausted its fuel budget.
    #[error("fuel exhausted: {0}")]
    FuelExhausted(String),

    /// The closure of the internal transitions did not terminate.
    #[error("epsilon closure did not terminate: {0}")]
    EpsilonClosure(String),
}

impl RuntimeError {
    /// Builds a failure of a malformed value at a position.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::error::RuntimeError;
    ///
    /// let error = RuntimeError::quiver(0, 0, "Not a set primitive");
    /// assert!(matches!(error, RuntimeError::Quiver { .. }));
    /// ```
    pub fn quiver(line: usize, column: usize, message: impl Into<String>) -> Self {
        RuntimeError::Quiver {
            line,
            column,
            message: message.into(),
        }
    }
}
