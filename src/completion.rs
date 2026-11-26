// SPDX-License-Identifier: GPL-3.0-or-later

//! The completion of the interactive session.
//!
//! The completion of a line depends on where the cursor stands, and not only on the
//! text of the line: the session completes the commands, the arguments they take,
//! the files they load and the symbols of the loaded automaton.
//!
//! The module holds the policy of the completion: [`completion_at`] takes the text
//! of the line, the position of the cursor and the symbols of the loaded program,
//! and answers with the lane of the completion and the candidates it offers. The
//! terminal layer turns the answer into the menu it shows.
//!
//! The policy knows four lanes:
//!
//! - the name of a command, when the line starts with a colon and names no
//!   argument yet;
//! - the argument of a command, whose words depend on the command;
//! - the name of a file, for the command that loads a program;
//! - the symbols of an input, for the commands that recognize one and for the
//!   plain lines that are inputs themselves.

use crate::repl::{
    REPL_COMMANDS, ReplArgument, command_argument_of, command_name_of, find_command,
};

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

impl CompletionCandidate {
    /// Builds a candidate without a description.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::completion::CompletionCandidate;
    ///
    /// let candidate = CompletionCandidate::new(":rules".to_string());
    /// assert_eq!(candidate.value, ":rules");
    /// assert!(candidate.description.is_none());
    /// ```
    pub fn new(value: String) -> Self {
        CompletionCandidate {
            value,
            description: None,
        }
    }

    /// Builds a candidate with a description.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::completion::CompletionCandidate;
    ///
    /// let candidate = CompletionCandidate::described(":rules".to_string(), "list the rules".to_string());
    /// assert_eq!(candidate.description.as_deref(), Some("list the rules"));
    /// ```
    pub fn described(value: String, description: String) -> Self {
        CompletionCandidate {
            value,
            description: Some(description),
        }
    }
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
/// The symbols are the ones of the loaded program, and they are the symbols the
/// completion offers when the line is an input.
///
/// # Examples
///
/// ```
/// use quiver_rs::completion::CompletionLane;
///
/// let completion = quiver_rs::completion::completion_at(":ru", 3, &[]);
/// assert_eq!(completion.lane, CompletionLane::Command);
/// ```
pub fn completion_at(buffer: &str, cursor: usize, symbols: &[String]) -> Completion {
    let word = word_at(buffer, cursor);
    let head = head_at(buffer, cursor);
    if head.starts_with(':') {
        command_completion(&head, &word, symbols)
    } else {
        input_completion(&word, symbols)
    }
}

/// The completion of a command line.
///
/// The head is the text before the cursor, without its leading blanks, and the word
/// is the word at the cursor.
fn command_completion(head: &str, word: &str, symbols: &[String]) -> Completion {
    let name = command_name_of(head);
    if name.len() == head.len() {
        // The name of the command is the word being typed.
        let prefix = word.strip_prefix(':').unwrap_or(word);
        let mut candidates = Vec::new();
        for command in REPL_COMMANDS {
            for candidate in command.names() {
                if candidate.starts_with(prefix) && candidate != prefix {
                    candidates.push(CompletionCandidate::described(
                        format!(":{}", candidate),
                        command.description.to_string(),
                    ));
                }
            }
        }
        return Completion::new(CompletionLane::Command, word.to_string(), candidates);
    }
    let command = find_command(REPL_COMMANDS, &name);
    let argument = command.map(|command| command.argument);
    let text = command_argument_of(head);
    match argument {
        None | Some(ReplArgument::None) => {
            Completion::new(CompletionLane::Argument, word.to_string(), Vec::new())
        }
        Some(ReplArgument::File) => {
            Completion::new(CompletionLane::File, word.to_string(), Vec::new())
        }
        Some(ReplArgument::Words(words)) => words_completion(&text, word, words),
        Some(ReplArgument::Input) => input_completion(word, symbols),
    }
}

/// The completion of the words of an argument.
///
/// The argument of the command is a single word, so the completion stays silent
/// once the word is given.
fn words_completion(text: &str, word: &str, words: &[&str]) -> Completion {
    // The text before the word at the cursor holds the argument when the user has
    // already given it.
    let given = text.len().saturating_sub(word.len());
    if !text[..given].trim().is_empty() {
        return Completion::new(CompletionLane::Argument, word.to_string(), Vec::new());
    }
    let candidates = words
        .iter()
        .filter(|candidate| candidate.starts_with(word) && **candidate != word)
        .map(|candidate| CompletionCandidate::new(candidate.to_string()))
        .collect();
    Completion::new(CompletionLane::Argument, word.to_string(), candidates)
}

/// The completion of an input.
///
/// The commas separate the symbols of an input, so the text up to the last comma is
/// fixed, and the symbol after it is the one being completed.
fn input_completion(word: &str, symbols: &[String]) -> Completion {
    let fixed = match word.rfind(',') {
        Some(comma) => &word[..comma + 1],
        None => "",
    };
    let prefix = &word[fixed.len()..];
    let candidates = symbols
        .iter()
        .filter(|symbol| symbol.starts_with(prefix) && *symbol != prefix)
        .map(|symbol| CompletionCandidate::new(format!("{}{}", fixed, symbol)))
        .collect();
    Completion::new(CompletionLane::Input, word.to_string(), candidates)
}

/// The word at the cursor: the run of non-blank characters that ends at the cursor.
///
/// # Examples
///
/// ```
/// use quiver_rs::completion::word_at;
///
/// assert_eq!(word_at(":load file.quiver", 5), ":load");
/// assert_eq!(word_at("a, b", 4), "b");
/// ```
pub fn word_at(buffer: &str, cursor: usize) -> String {
    let end = cursor.min(buffer.len());
    let end = floor_boundary(buffer, end);
    let mut start = end;
    for (index, c) in buffer[..end].char_indices().rev() {
        if c.is_whitespace() {
            break;
        }
        start = index;
    }
    buffer[start..end].to_string()
}

/// The text before the cursor, without its leading blanks.
///
/// # Examples
///
/// ```
/// use quiver_rs::completion::head_at;
///
/// assert_eq!(head_at("  :load file", 5), ":lo");
/// ```
pub fn head_at(buffer: &str, cursor: usize) -> String {
    let end = cursor.min(buffer.len());
    let end = floor_boundary(buffer, end);
    buffer[..end].trim_start().to_string()
}

/// The offset of the last character that starts at or before the given one.
///
/// The cursor of the terminal stands at a boundary of the text, but the policy is
/// asked about arbitrary offsets, and a text that is cut in the middle of a
/// character is cut at the character before it.
fn floor_boundary(buffer: &str, offset: usize) -> usize {
    let mut end = offset.min(buffer.len());
    while end > 0 && !buffer.is_char_boundary(end) {
        end -= 1;
    }
    end
}
