// SPDX-License-Identifier: GPL-3.0-or-later

//! Tab-completion for the interactive REPL.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionLane {
    Command,
    Argument,
    File,
    Input,
}

#[derive(Debug, Clone)]
pub struct CompletionCandidate {
    pub value: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Completion {
    pub lane: CompletionLane,
    pub word: String,
    pub candidates: Vec<CompletionCandidate>,
}

impl Completion {
    pub fn new(lane: CompletionLane, word: String, candidates: Vec<CompletionCandidate>) -> Self {
        Completion {
            lane,
            word,
            candidates,
        }
    }
}

pub fn completion_at(_buffer: &str, _cursor: usize) -> Completion {
    Completion::new(CompletionLane::Command, String::new(), Vec::new())
}
