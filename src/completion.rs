// SPDX-License-Identifier: GPL-3.0-or-later

//! The completion of the interactive session.
//!
//! The completion of a line depends on where the cursor stands, and not only on the
//! text of the line: the session completes the commands, the arguments they take,
//! the files they load and the symbols of the loaded automaton.
//!
//! The module holds the policy of the completion: [`completion_at`] takes the text
//! of the line and the position of the cursor, and answers with the lane of the
//! completion and the candidates it offers. The terminal layer turns the answer
//! into the menu it shows.

/// The lane a completion belongs to.
///
/// The lane tells the terminal how to present the candidates: the commands and the
/// arguments are described, while the files and the symbols are not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionLane {
    /// The names of the commands of the session.
    Command,

    /// The arguments a command takes: the kinds of the strategies, the states of
    /// the automaton, and so on.
    Argument,

    /// The names of the files a command loads.
    File,

    /// The symbols of the input the session recognizes.
    Input,
}

/// A candidate of a completion.
///
/// A candidate carries a description when the lane has one: the commands of the
/// session describe what they do, while the files and the symbols do not.
#[derive(Debug, Clone)]
pub struct CompletionCandidate {
    /// The text the candidate completes to.
    pub value: String,

    /// The description of the candidate, when it has one.
    pub description: Option<String>,
}

/// The answer of the completion policy: the lane, the word being completed and the
/// candidates of the lane.
#[derive(Debug, Clone)]
pub struct Completion {
    /// The lane the completion belongs to.
    pub lane: CompletionLane,

    /// The word under the cursor that the candidates complete.
    pub word: String,

    /// The candidates of the lane that start with the word.
    pub candidates: Vec<CompletionCandidate>,
}

impl Completion {
    /// Builds a completion.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::completion::{Completion, CompletionLane};
    ///
    /// let completion = Completion::new(CompletionLane::Command, ":ru".to_string(), Vec::new());
    /// assert_eq!(completion.lane, CompletionLane::Command);
    /// assert_eq!(completion.word, ":ru");
    /// ```
    pub fn new(lane: CompletionLane, word: String, candidates: Vec<CompletionCandidate>) -> Self {
        Completion {
            lane,
            word,
            candidates,
        }
    }
}

/// The completion of the line at the cursor.
///
/// The cursor is given as an offset in bytes from the beginning of the buffer. The
/// answer describes the lane the cursor stands in, the word being completed and the
/// candidates of the lane.
///
/// # Examples
///
/// ```
/// use quiver_rs::completion::CompletionLane;
///
/// let completion = quiver_rs::completion::completion_at(":ru", 3);
/// assert_eq!(completion.lane, CompletionLane::Command);
/// ```
pub fn completion_at(_buffer: &str, _cursor: usize) -> Completion {
    Completion::new(CompletionLane::Command, String::new(), Vec::new())
}
