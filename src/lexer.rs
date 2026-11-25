// SPDX-License-Identifier: GPL-3.0-or-later

//! The Quiver lexer: turns a source string into a token list, tracking line
//! and column so parse errors can point at their source location.

use crate::QuiverError;
use crate::model::Label;

const IDENTIFIER_START_CHARS: &str = "$@./%";
const IDENTIFIER_CONTINUATION_CHARS: &str = "$._/";

const TRANSITIONS_FROM_KEYWORD: &str = "transitions-from";
const TARGETS_FROM_KEYWORD: &str = "targets-from";
const SYMBOLS_FROM_KEYWORD: &str = "symbols-from";
const IS_EMPTY_KEYWORD: &str = "is-empty";
const CLONE_AUTOMATON_KEYWORD: &str = "clone-automaton";
const FRESH_STATE_KEYWORD: &str = "fresh-state";

const HYPHENATED_KEYWORDS: &[&str] = &[
    TRANSITIONS_FROM_KEYWORD,
    TARGETS_FROM_KEYWORD,
    SYMBOLS_FROM_KEYWORD,
    IS_EMPTY_KEYWORD,
    CLONE_AUTOMATON_KEYWORD,
    FRESH_STATE_KEYWORD,
];

/// A single token produced by the Quiver lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Lparen {
        line: usize,
        column: usize,
    },
    Rparen {
        line: usize,
        column: usize,
    },
    LCurly {
        line: usize,
        column: usize,
    },
    RCurly {
        line: usize,
        column: usize,
    },
    LBracket {
        line: usize,
        column: usize,
    },
    RBracket {
        line: usize,
        column: usize,
    },
    Comma {
        line: usize,
        column: usize,
    },
    Arrow {
        line: usize,
        column: usize,
    },
    DoubleArrow {
        line: usize,
        column: usize,
    },
    Underscore {
        line: usize,
        column: usize,
    },
    DollarSeq {
        line: usize,
        column: usize,
    },
    Pipe {
        line: usize,
        column: usize,
    },
    Plus {
        line: usize,
        column: usize,
    },
    Minus {
        line: usize,
        column: usize,
    },
    Assign {
        line: usize,
        column: usize,
    },
    Semicolon {
        line: usize,
        column: usize,
    },
    Fn {
        line: usize,
        column: usize,
    },
    When {
        line: usize,
        column: usize,
    },
    BoolTrue {
        line: usize,
        column: usize,
    },
    BoolFalse {
        line: usize,
        column: usize,
    },
    Emit {
        line: usize,
        column: usize,
    },
    Include {
        line: usize,
        column: usize,
    },
    Each {
        line: usize,
        column: usize,
    },
    Size {
        line: usize,
        column: usize,
    },
    Set {
        line: usize,
        column: usize,
    },
    Union {
        line: usize,
        column: usize,
    },
    Intersection {
        line: usize,
        column: usize,
    },
    Difference {
        line: usize,
        column: usize,
    },
    Contains {
        line: usize,
        column: usize,
    },
    StateRef {
        line: usize,
        column: usize,
    },
    TransitionsFrom {
        line: usize,
        column: usize,
    },
    TargetsFrom {
        line: usize,
        column: usize,
    },
    SymbolsFrom {
        line: usize,
        column: usize,
    },
    IsEmpty {
        line: usize,
        column: usize,
    },
    CloneAutomaton {
        line: usize,
        column: usize,
    },
    FreshState {
        line: usize,
        column: usize,
    },
    Epsilon {
        line: usize,
        column: usize,
    },
    StringLit {
        text: String,
        line: usize,
        column: usize,
    },
    Ident {
        name: String,
        line: usize,
        column: usize,
    },
    IntLit {
        num: String,
        line: usize,
        column: usize,
    },
    Comment {
        text: String,
        line: usize,
        column: usize,
    },
}

/// Lexes a Quiver source string into a list of tokens.
pub fn lex(source: &str) -> Result<Vec<Token>, QuiverError> {
    Lexer::new(source).lex()
}

impl Token {
    pub fn line(&self) -> usize {
        match self {
            Token::Lparen { line, .. } => *line,
            Token::Rparen { line, .. } => *line,
            Token::LCurly { line, .. } => *line,
            Token::RCurly { line, .. } => *line,
            Token::LBracket { line, .. } => *line,
            Token::RBracket { line, .. } => *line,
            Token::Comma { line, .. } => *line,
            Token::Arrow { line, .. } => *line,
            Token::DoubleArrow { line, .. } => *line,
            Token::Underscore { line, .. } => *line,
            Token::DollarSeq { line, .. } => *line,
            Token::Pipe { line, .. } => *line,
            Token::Plus { line, .. } => *line,
            Token::Minus { line, .. } => *line,
            Token::Assign { line, .. } => *line,
            Token::Semicolon { line, .. } => *line,
            Token::Fn { line, .. } => *line,
            Token::When { line, .. } => *line,
            Token::BoolTrue { line, .. } => *line,
            Token::BoolFalse { line, .. } => *line,
            Token::Emit { line, .. } => *line,
            Token::Include { line, .. } => *line,
            Token::Each { line, .. } => *line,
            Token::Size { line, .. } => *line,
            Token::Set { line, .. } => *line,
            Token::Union { line, .. } => *line,
            Token::Intersection { line, .. } => *line,
            Token::Difference { line, .. } => *line,
            Token::Contains { line, .. } => *line,
            Token::StateRef { line, .. } => *line,
            Token::TransitionsFrom { line, .. } => *line,
            Token::TargetsFrom { line, .. } => *line,
            Token::SymbolsFrom { line, .. } => *line,
            Token::IsEmpty { line, .. } => *line,
            Token::CloneAutomaton { line, .. } => *line,
            Token::FreshState { line, .. } => *line,
            Token::Epsilon { line, .. } => *line,
            Token::StringLit { line, .. } => *line,
            Token::Ident { line, .. } => *line,
            Token::IntLit { line, .. } => *line,
            Token::Comment { line, .. } => *line,
        }
    }

    pub fn column(&self) -> usize {
        match self {
            Token::Lparen { column, .. } => *column,
            Token::Rparen { column, .. } => *column,
            Token::LCurly { column, .. } => *column,
            Token::RCurly { column, .. } => *column,
            Token::LBracket { column, .. } => *column,
            Token::RBracket { column, .. } => *column,
            Token::Comma { column, .. } => *column,
            Token::Arrow { column, .. } => *column,
            Token::DoubleArrow { column, .. } => *column,
            Token::Underscore { column, .. } => *column,
            Token::DollarSeq { column, .. } => *column,
            Token::Pipe { column, .. } => *column,
            Token::Plus { column, .. } => *column,
            Token::Minus { column, .. } => *column,
            Token::Assign { column, .. } => *column,
            Token::Semicolon { column, .. } => *column,
            Token::Fn { column, .. } => *column,
            Token::When { column, .. } => *column,
            Token::BoolTrue { column, .. } => *column,
            Token::BoolFalse { column, .. } => *column,
            Token::Emit { column, .. } => *column,
            Token::Include { column, .. } => *column,
            Token::Each { column, .. } => *column,
            Token::Size { column, .. } => *column,
            Token::Set { column, .. } => *column,
            Token::Union { column, .. } => *column,
            Token::Intersection { column, .. } => *column,
            Token::Difference { column, .. } => *column,
            Token::Contains { column, .. } => *column,
            Token::StateRef { column, .. } => *column,
            Token::TransitionsFrom { column, .. } => *column,
            Token::TargetsFrom { column, .. } => *column,
            Token::SymbolsFrom { column, .. } => *column,
            Token::IsEmpty { column, .. } => *column,
            Token::CloneAutomaton { column, .. } => *column,
            Token::FreshState { column, .. } => *column,
            Token::Epsilon { column, .. } => *column,
            Token::StringLit { column, .. } => *column,
            Token::Ident { column, .. } => *column,
            Token::IntLit { column, .. } => *column,
            Token::Comment { column, .. } => *column,
        }
    }

    /// Returns true when this token is of the same class as `other`.
    pub fn class_matches(&self, other: &Token) -> bool {
        use std::mem::discriminant;
        discriminant(self) == discriminant(other)
    }

    pub fn class_name(&self) -> &'static str {
        match self {
            Token::Lparen { .. } => "Lparen",
            Token::Rparen { .. } => "Rparen",
            Token::LCurly { .. } => "LCurly",
            Token::RCurly { .. } => "RCurly",
            Token::LBracket { .. } => "LBracket",
            Token::RBracket { .. } => "RBracket",
            Token::Comma { .. } => "Comma",
            Token::Arrow { .. } => "Arrow",
            Token::DoubleArrow { .. } => "DoubleArrow",
            Token::Underscore { .. } => "Underscore",
            Token::DollarSeq { .. } => "DollarSeq",
            Token::Pipe { .. } => "Pipe",
            Token::Plus { .. } => "Plus",
            Token::Minus { .. } => "Minus",
            Token::Assign { .. } => "Assign",
            Token::Semicolon { .. } => "Semicolon",
            Token::Fn { .. } => "Fn",
            Token::When { .. } => "When",
            Token::BoolTrue { .. } => "BoolTrue",
            Token::BoolFalse { .. } => "BoolFalse",
            Token::Emit { .. } => "Emit",
            Token::Include { .. } => "Include",
            Token::Each { .. } => "Each",
            Token::Size { .. } => "Size",
            Token::Set { .. } => "Set",
            Token::Union { .. } => "Union",
            Token::Intersection { .. } => "Intersection",
            Token::Difference { .. } => "Difference",
            Token::Contains { .. } => "Contains",
            Token::StateRef { .. } => "StateRef",
            Token::TransitionsFrom { .. } => "TransitionsFrom",
            Token::TargetsFrom { .. } => "TargetsFrom",
            Token::SymbolsFrom { .. } => "SymbolsFrom",
            Token::IsEmpty { .. } => "IsEmpty",
            Token::CloneAutomaton { .. } => "CloneAutomaton",
            Token::FreshState { .. } => "FreshState",
            Token::Epsilon { .. } => "Epsilon",
            Token::StringLit { .. } => "StringLit",
            Token::Ident { .. } => "Ident",
            Token::IntLit { .. } => "IntLit",
            Token::Comment { .. } => "Comment",
        }
    }
}

struct Lexer<'a> {
    source: &'a str,
    chars: Vec<char>,
    i: usize,
    line: usize,
    col: usize,
    tokens: Vec<Token>,
}

impl<'a> Lexer<'a> {
    fn new(source: &'a str) -> Self {
        Lexer {
            source,
            chars: source.chars().collect(),
            i: 0,
            line: 1,
            col: 1,
            tokens: Vec::new(),
        }
    }

    fn lex(mut self) -> Result<Vec<Token>, QuiverError> {
        while self.i < self.chars.len() {
            let token_line = self.line;
            let token_col = self.col;
            let c = self.chars[self.i];
            if c.is_whitespace() {
                self.advance();
            } else if c == '#' {
                self.lex_comment()?;
            } else if let Some(tok) = single_char_token(c) {
                self.tokens.push(tok.with_pos(token_line, token_col));
                self.advance_count(1);
            } else if c == '<' {
                self.lex_assign(token_line, token_col)?;
            } else if c == '-' {
                self.lex_minus(token_line, token_col)?;
            } else if c == '=' {
                self.lex_double_arrow(token_line, token_col)?;
            } else if c == '>' {
                return Err(QuiverError::syntax(
                    token_line,
                    token_col,
                    "Unexpected character '>'",
                ));
            } else if c == '"' {
                self.lex_string(token_line, token_col)?;
            } else {
                self.lex_atom(token_line, token_col)?;
            }
        }
        Ok(self.tokens)
    }

    fn advance(&mut self) {
        if self.i < self.chars.len() && self.chars[self.i] == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        self.i += 1;
    }

    fn advance_count(&mut self, n: usize) {
        for _ in 0..n {
            self.advance();
        }
    }

    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.i + offset).copied()
    }

    fn lex_comment(&mut self) -> Result<(), QuiverError> {
        let start = self.i;
        while self.i < self.chars.len() && self.chars[self.i] != '\n' {
            self.advance();
        }
        let text: String = self.chars[start..self.i].iter().collect();
        self.tokens.push(Token::Comment {
            text,
            line: self.line,
            column: self.col,
        });
        if self.i < self.chars.len() {
            self.advance(); // consume the '\n'
        }
        Ok(())
    }

    fn lex_assign(&mut self, line: usize, col: usize) -> Result<(), QuiverError> {
        if self.peek(1) == Some('-') {
            self.tokens.push(Token::Assign { line, column: col });
            self.advance_count(2);
        } else {
            return Err(QuiverError::syntax(line, col, "Unexpected character '<'"));
        }
        Ok(())
    }

    fn lex_minus(&mut self, line: usize, col: usize) -> Result<(), QuiverError> {
        match self.peek(1) {
            Some('>') => {
                self.tokens.push(Token::Arrow { line, column: col });
                self.advance_count(2);
            }
            Some('<') => {
                return Err(QuiverError::syntax(
                    line,
                    col,
                    "Unexpected character '-': the assignment is '<-'",
                ));
            }
            _ => {
                self.tokens.push(Token::Minus { line, column: col });
                self.advance_count(1);
            }
        }
        Ok(())
    }

    fn lex_double_arrow(&mut self, line: usize, col: usize) -> Result<(), QuiverError> {
        if self.peek(1) == Some('>') {
            self.tokens.push(Token::DoubleArrow { line, column: col });
            self.advance_count(2);
        } else {
            return Err(QuiverError::syntax(line, col, "Unexpected character '='"));
        }
        Ok(())
    }

    fn lex_string(&mut self, line: usize, col: usize) -> Result<(), QuiverError> {
        self.advance_count(1); // consume opening "
        let mut sb = String::new();
        while self.i < self.chars.len() && self.chars[self.i] != '"' {
            if self.chars[self.i] == '\\' && self.i + 1 < self.chars.len() {
                self.i += 1;
                sb.push(match self.chars[self.i] {
                    'n' => '\n',
                    't' => '\t',
                    '"' => '"',
                    '\\' => '\\',
                    other => other,
                });
            } else {
                sb.push(self.chars[self.i]);
            }
            self.i += 1;
        }
        if self.i >= self.chars.len() {
            return Err(QuiverError::syntax(
                line,
                col,
                "Unterminated string literal",
            ));
        }
        self.advance_count(1); // consume closing "
        self.tokens.push(Token::StringLit {
            text: sb,
            line,
            column: col,
        });
        Ok(())
    }

    fn lex_atom(&mut self, line: usize, col: usize) -> Result<(), QuiverError> {
        let c = self.chars[self.i];
        if c.is_ascii_digit() {
            self.lex_number(line, col);
        } else if c.is_ascii_alphabetic() || IDENTIFIER_START_CHARS.contains(c) {
            self.lex_identifier(line, col)?;
        } else {
            return Err(QuiverError::syntax(
                line,
                col,
                format!("Unexpected character '{}'", c),
            ));
        }
        Ok(())
    }

    fn lex_number(&mut self, line: usize, col: usize) {
        let start = self.i;
        self.advance_count(1); // consume first char
        while self.i < self.chars.len() && self.chars[self.i].is_ascii_digit() {
            self.advance_count(1);
        }
        let num: String = self.chars[start..self.i].iter().collect();
        self.tokens.push(Token::IntLit {
            num,
            line,
            column: col,
        });
    }

    fn lex_identifier(&mut self, line: usize, col: usize) -> Result<(), QuiverError> {
        for keyword in HYPHENATED_KEYWORDS {
            if self.source[self.i..].starts_with(*keyword) {
                let tok = keyword_primitive(keyword);
                self.tokens.push(tok.with_pos(line, col));
                self.advance_count(keyword.len());
                return Ok(());
            }
        }
        let start = self.i;
        self.advance_count(1); // consume first char
        while self.i < self.chars.len() {
            let c = self.chars[self.i];
            if c.is_ascii_alphanumeric() || IDENTIFIER_CONTINUATION_CHARS.contains(c) {
                self.advance_count(1);
            } else {
                break;
            }
        }
        let text: String = self.chars[start..self.i].iter().collect();
        if text == "$state" {
            self.tokens.push(Token::StateRef { line, column: col });
        } else if text == Label::INTERNAL_NAME {
            self.tokens.push(Token::Epsilon { line, column: col });
        } else if let Some(variant) = keyword_variant(text.as_str()) {
            self.tokens.push(variant.with_pos(line, col));
        } else {
            self.tokens.push(Token::Ident {
                name: text,
                line,
                column: col,
            });
        }
        Ok(())
    }
}

trait WithPos {
    fn with_pos(self, line: usize, col: usize) -> Self;
}

impl WithPos for Token {
    fn with_pos(mut self, line: usize, col: usize) -> Self {
        match &mut self {
            Token::Lparen { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Rparen { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::LCurly { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::RCurly { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::LBracket { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::RBracket { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Comma { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Arrow { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::DoubleArrow { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Underscore { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::DollarSeq { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Pipe { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Plus { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Minus { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Assign { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Semicolon { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Fn { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::When { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::BoolTrue { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::BoolFalse { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Emit { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Include { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Each { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Size { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Set { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Union { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Intersection { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Difference { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Contains { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::StateRef { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::TransitionsFrom { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::TargetsFrom { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::SymbolsFrom { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::IsEmpty { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::CloneAutomaton { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::FreshState { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::Epsilon { line: l, column: c } => {
                *l = line;
                *c = col;
            }
            Token::StringLit {
                line: l, column: c, ..
            } => {
                *l = line;
                *c = col;
            }
            Token::Ident {
                line: l, column: c, ..
            } => {
                *l = line;
                *c = col;
            }
            Token::IntLit {
                line: l, column: c, ..
            } => {
                *l = line;
                *c = col;
            }
            Token::Comment {
                line: l, column: c, ..
            } => {
                *l = line;
                *c = col;
            }
        }
        self
    }
}

fn keyword_primitive(keyword: &str) -> Token {
    match keyword {
        TRANSITIONS_FROM_KEYWORD => Token::TransitionsFrom { line: 0, column: 0 },
        TARGETS_FROM_KEYWORD => Token::TargetsFrom { line: 0, column: 0 },
        SYMBOLS_FROM_KEYWORD => Token::SymbolsFrom { line: 0, column: 0 },
        IS_EMPTY_KEYWORD => Token::IsEmpty { line: 0, column: 0 },
        FRESH_STATE_KEYWORD => Token::FreshState { line: 0, column: 0 },
        _ => Token::CloneAutomaton { line: 0, column: 0 },
    }
}

fn keyword_variant(text: &str) -> Option<Token> {
    Some(match text {
        "$seq" => Token::DollarSeq { line: 0, column: 0 },
        "fn" => Token::Fn { line: 0, column: 0 },
        "when" => Token::When { line: 0, column: 0 },
        "true" => Token::BoolTrue { line: 0, column: 0 },
        "false" => Token::BoolFalse { line: 0, column: 0 },
        "emit" => Token::Emit { line: 0, column: 0 },
        "include" => Token::Include { line: 0, column: 0 },
        "each" => Token::Each { line: 0, column: 0 },
        "size" => Token::Size { line: 0, column: 0 },
        "set" => Token::Set { line: 0, column: 0 },
        "union" => Token::Union { line: 0, column: 0 },
        "intersection" => Token::Intersection { line: 0, column: 0 },
        "difference" => Token::Difference { line: 0, column: 0 },
        "contains" => Token::Contains { line: 0, column: 0 },
        _ => return None,
    })
}

fn single_char_token(c: char) -> Option<Token> {
    Some(match c {
        '(' => Token::Lparen { line: 0, column: 0 },
        ')' => Token::Rparen { line: 0, column: 0 },
        '{' => Token::LCurly { line: 0, column: 0 },
        '}' => Token::RCurly { line: 0, column: 0 },
        '[' => Token::LBracket { line: 0, column: 0 },
        ']' => Token::RBracket { line: 0, column: 0 },
        ',' => Token::Comma { line: 0, column: 0 },
        ';' => Token::Semicolon { line: 0, column: 0 },
        '|' => Token::Pipe { line: 0, column: 0 },
        '+' => Token::Plus { line: 0, column: 0 },
        '_' => Token::Underscore { line: 0, column: 0 },
        _ => return None,
    })
}
