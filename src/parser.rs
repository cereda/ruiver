// SPDX-License-Identifier: GPL-3.0-or-later

//! The parser of the language.
//!
//! The parser is a recursive-descent one over the tokens of the lexer. It turns a
//! source into a list of [`Decl`], and it ends with a check of the terms that the
//! language reserves.

use crate::error::QuiverError;
use crate::lexer::{Token, lex};
use crate::model::*;
use num_bigint::BigInt;

/// Top-level declarations of a Quiver program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decl {
    /// The `@fsm => { ... }` header.
    Fsm {
        /// The name of the initial state.
        start: String,

        /// The names of the accepting states.
        accepting: Vec<String>,

        /// The arrows of the mapping, one per transition of the automaton.
        mapping: Vec<Expr>,

        /// The name of the strategy the run consults, when the header names one.
        strategy_label: Option<String>,

        /// The input the run recognizes, when the header declares one.
        input: Option<Vec<String>>,
    },

    /// A top-level rewrite rule declaration.
    RuleDecl {
        /// The rule the declaration holds.
        rule: Rule,
    },

    /// A `strategy` declaration.
    StrategyDecl {
        /// The strategy the declaration holds.
        strategy: Strategy,
    },

    /// An `include "file.quiver"` directive.
    IncludeDecl {
        /// The path of the included file, as it is written in the source.
        path: String,
    },
}

/// Lexes and parses a source into a list of [`Decl`], checking the restricted terms.
///
/// The function is the entry point of the parser: it lexes the source, parses the
/// declarations and then checks the terms that the language reserves.
///
/// # Errors
///
/// The function fails when the source holds an unexpected token, or a term that
/// may not appear where it appears.
///
/// # Examples
///
/// ```
/// use quiver_rs::parser::{Decl, parse_source};
///
/// let decls = parse_source("@fsm => { start => q0 }").unwrap();
/// assert!(matches!(decls[0], Decl::Fsm { .. }));
/// ```
pub fn parse_source(source: &str) -> Result<Vec<Decl>, QuiverError> {
    let tokens = lex(source)?;
    let mut parser = Parser::new(tokens);
    let decls = parser.parse_decls()?;
    check_program(decls)
}

/// Token type probes used by `expect`/`is_token` (match by class).
struct Probe {
    ident: Token,
    int_lit: Token,
}

impl Probe {
    fn new() -> Self {
        Probe {
            ident: Token::Ident {
                name: String::new(),
                line: 0,
                column: 0,
            },
            int_lit: Token::IntLit {
                num: String::new(),
                line: 0,
                column: 0,
            },
        }
    }
}

/// Recursive-descent parser over a token list produced by [lex].
struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    current_line: usize,
    current_column: usize,
    probe: Probe,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Parser {
            tokens,
            pos: 0,
            current_line: 1,
            current_column: 1,
            probe: Probe::new(),
        }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    /// The line of the next token, as the reference implementation reports it.
    ///
    /// The structural tokens are shared values in the reference implementation,
    /// and they carry no position of their own: a failure that points at one
    /// of them is reported at the origin.
    fn peek_line(&self) -> usize {
        match self.peek() {
            Some(t) => t.reported_position().0,
            None => self.current_line,
        }
    }

    /// The column of the next token, as the reference implementation reports it.
    fn peek_column(&self) -> usize {
        match self.peek() {
            Some(t) => t.reported_position().1,
            None => self.current_column,
        }
    }

    fn advance(&mut self) -> Token {
        let t = self.tokens[self.pos].clone();
        let (line, column) = t.reported_position();
        self.current_line = line;
        self.current_column = column;
        self.pos += 1;
        if self.pos > self.tokens.len() {
            self.pos = self.tokens.len();
        }
        t
    }

    fn expect_class(&mut self, probe: &Token) -> Result<Token, QuiverError> {
        let t = self.peek().ok_or_else(|| {
            QuiverError::syntax(
                self.current_line,
                self.current_column,
                "Unexpected end of input",
            )
        })?;
        if t.class_matches(probe) {
            Ok(self.advance())
        } else {
            let (line, column) = t.reported_position();
            Err(QuiverError::syntax(
                line,
                column,
                format!(
                    "Expected {} but found {:?} at position {}",
                    probe.class_name(),
                    t,
                    self.pos
                ),
            ))
        }
    }

    fn is_class(&self, probe: &Token) -> bool {
        self.peek().is_some_and(|t| t.class_matches(probe))
    }

    fn unexpected_end(&self) -> QuiverError {
        QuiverError::syntax(
            self.current_line,
            self.current_column,
            "Unexpected end of input",
        )
    }

    /// Parses a full list of top-level declarations until end of input.
    fn parse_decls(&mut self) -> Result<Vec<Decl>, QuiverError> {
        let mut decls = Vec::new();
        while self.pos < self.tokens.len() {
            match self.peek() {
                Some(t)
                    if t.class_matches(&Token::Ident {
                        name: String::new(),
                        line: 0,
                        column: 0,
                    }) =>
                {
                    let name = if let Token::Ident { name, .. } = t {
                        name.clone()
                    } else {
                        String::new()
                    };
                    if name == "@fsm" {
                        self.advance();
                        self.expect_class(&Token::DoubleArrow { line: 0, column: 0 })?;
                        self.expect_class(&Token::LCurly { line: 0, column: 0 })?;
                        let fsm = self.parse_fsm()?;
                        decls.push(fsm);
                        self.expect_class(&Token::RCurly { line: 0, column: 0 })?;
                    } else if name == "strategy" {
                        self.advance();
                        decls.push(self.parse_strategy()?);
                    } else {
                        decls.push(self.parse_rule()?);
                    }
                }
                Some(t)
                    if t.class_matches(&Token::Comment {
                        text: String::new(),
                        line: 0,
                        column: 0,
                    }) =>
                {
                    self.advance();
                }
                Some(t) if t.class_matches(&Token::Include { line: 0, column: 0 }) => {
                    self.advance();
                    let path_tok = self.expect_class(&Token::StringLit {
                        text: String::new(),
                        line: 0,
                        column: 0,
                    })?;
                    let path = if let Token::StringLit { text, .. } = path_tok {
                        text
                    } else {
                        String::new()
                    };
                    decls.push(Decl::IncludeDecl { path });
                }
                _ => {
                    decls.push(self.parse_rule()?);
                }
            }
        }
        Ok(decls)
    }

    /// Parses `strategy <label> <kind> [max N] => { rules }`.
    fn parse_strategy(&mut self) -> Result<Decl, QuiverError> {
        let ident_probe = self.probe.ident.clone();
        let int_probe = self.probe.int_lit.clone();
        let label_tok = self.expect_class(&ident_probe)?;
        let label = if let Token::Ident { name, .. } = label_tok {
            name
        } else {
            String::new()
        };
        let kind_tok = self.expect_class(&ident_probe)?;
        let kind_str = if let Token::Ident { name, .. } = kind_tok {
            name
        } else {
            String::new()
        };
        let kind = match kind_str.as_str() {
            "first" => StrategyKind::First,
            "all" => StrategyKind::All,
            "repeat" => StrategyKind::Repeat,
            other => {
                return Err(QuiverError::syntax(
                    self.peek_line(),
                    self.peek_column(),
                    format!("Unknown strategy kind '{}'", other),
                ));
            }
        };
        let mut max_iterations = DEFAULT_MAX_ITERATIONS;
        if self.is_class(&ident_probe)
            && let Some(Token::Ident { name, .. }) = self.peek()
            && name == "max"
        {
            self.advance();
            let n_tok = self.expect_class(&int_probe)?;
            let n = if let Token::IntLit { num, .. } = n_tok {
                num.parse::<i64>().unwrap_or(0)
            } else {
                0
            };
            if n < 0 || n > i64::from(i32::MAX) {
                return Err(QuiverError::syntax(
                    self.peek_line(),
                    self.peek_column(),
                    "The iteration cap must fit in a machine integer",
                ));
            }
            max_iterations = n as usize;
        }
        self.expect_class(&Token::DoubleArrow { line: 0, column: 0 })?;
        self.expect_class(&Token::LCurly { line: 0, column: 0 })?;
        let mut rules = Vec::new();
        while !self.is_class(&Token::RCurly { line: 0, column: 0 }) {
            rules.push(self.parse_rule()?.rule());
            if self.is_class(&Token::Semicolon { line: 0, column: 0 })
                || self.is_class(&Token::Comma { line: 0, column: 0 })
            {
                self.advance();
            }
        }
        self.expect_class(&Token::RCurly { line: 0, column: 0 })?;
        Ok(Decl::StrategyDecl {
            strategy: Strategy {
                label,
                kind,
                max_iterations,
                rules,
            },
        })
    }

    /// Parses the FSM body keys: start, accepting, mapping, strategy, input.
    fn parse_fsm(&mut self) -> Result<Decl, QuiverError> {
        let mut start: Option<String> = None;
        let mut accepting: Vec<String> = Vec::new();
        let mut mapping: Vec<Expr> = Vec::new();
        let mut strategy_label: Option<String> = None;
        let mut input: Option<Vec<String>> = None;
        let ident_probe = self.probe.ident.clone();

        while !self.is_class(&Token::RCurly { line: 0, column: 0 }) {
            let key_tok = self.expect_class(&ident_probe)?;
            let key = if let Token::Ident { name, .. } = key_tok {
                name
            } else {
                String::new()
            };
            self.expect_class(&Token::DoubleArrow { line: 0, column: 0 })?;
            match key.as_str() {
                "start" => {
                    let atom = self.expect_atom()?;
                    start = Some(atom);
                }
                "accepting" => accepting = self.parse_accepting()?,
                "mapping" => mapping.extend(self.parse_mapping()?),
                "strategy" => {
                    let atom = self.expect_atom()?;
                    strategy_label = Some(atom);
                }
                "input" => input = Some(self.parse_input()?),
                other => {
                    return Err(QuiverError::syntax(
                        self.peek_line(),
                        self.peek_column(),
                        format!("Unknown FSM key '{}'", other),
                    ));
                }
            }
            if self.is_class(&Token::Semicolon { line: 0, column: 0 })
                || self.is_class(&Token::Comma { line: 0, column: 0 })
            {
                self.advance();
            }
        }
        let start = start.ok_or_else(|| QuiverError::syntax(0, 0, "FSM missing 'start'"))?;
        Ok(Decl::Fsm {
            start,
            accepting,
            mapping,
            strategy_label,
            input,
        })
    }

    /// Parses the `input` key: the default input of the run.
    fn parse_input(&mut self) -> Result<Vec<String>, QuiverError> {
        if self.is_class(&Token::DollarSeq { line: 0, column: 0 }) {
            self.advance();
        }
        self.expect_class(&Token::LBracket { line: 0, column: 0 })?;
        let mut result = Vec::new();
        while !self.is_class(&Token::RBracket { line: 0, column: 0 }) {
            result.push(self.parse_input_symbol()?);
            if self.is_class(&Token::Comma { line: 0, column: 0 }) {
                self.advance();
            }
        }
        self.expect_class(&Token::RBracket { line: 0, column: 0 })?;
        Ok(result)
    }

    /// Parses one symbol of the `input` key.
    fn parse_input_symbol(&mut self) -> Result<String, QuiverError> {
        let t = self.peek().ok_or_else(|| self.unexpected_end())?;
        match t {
            Token::Ident { name, .. } => {
                let n = name.clone();
                self.advance();
                Ok(n)
            }
            Token::StringLit { text, .. } => {
                let s = text.clone();
                self.advance();
                Ok(s)
            }
            _ => Err(QuiverError::syntax(
                self.peek_line(),
                self.peek_column(),
                "The input must be a list of symbols",
            )),
        }
    }

    /// Parses the accepting-state list.
    fn parse_accepting(&mut self) -> Result<Vec<String>, QuiverError> {
        if self.is_class(&Token::DollarSeq { line: 0, column: 0 }) {
            self.parse_accepting_seq()
        } else {
            self.parse_accepting_paren_list()
        }
    }

    fn parse_accepting_seq(&mut self) -> Result<Vec<String>, QuiverError> {
        self.advance();
        self.expect_class(&Token::LBracket { line: 0, column: 0 })?;
        let mut result = Vec::new();
        while !self.is_class(&Token::RBracket { line: 0, column: 0 }) {
            result.push(self.expect_atom()?);
            if self.is_class(&Token::Comma { line: 0, column: 0 }) {
                self.advance();
            }
        }
        self.expect_class(&Token::RBracket { line: 0, column: 0 })?;
        Ok(result)
    }

    fn parse_accepting_paren_list(&mut self) -> Result<Vec<String>, QuiverError> {
        self.expect_class(&Token::Lparen { line: 0, column: 0 })?;
        let mut result = Vec::new();
        if !self.is_class(&Token::Rparen { line: 0, column: 0 }) {
            loop {
                result.push(self.expect_atom()?);
                if self.is_class(&Token::Comma { line: 0, column: 0 }) {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        self.expect_class(&Token::Rparen { line: 0, column: 0 })?;
        Ok(result)
    }

    /// Parses the `mapping => { ... }` transition arrows.
    fn parse_mapping(&mut self) -> Result<Vec<Expr>, QuiverError> {
        self.expect_class(&Token::LCurly { line: 0, column: 0 })?;
        let mut mapping = Vec::new();
        while !self.is_class(&Token::RCurly { line: 0, column: 0 }) {
            let entry = self.parse_arrow()?;
            if !matches!(entry, Expr::Arrow { .. }) {
                return Err(QuiverError::syntax(
                    self.peek_line(),
                    self.peek_column(),
                    "Invalid FSM mapping: expected (state, symbol) -> (state, value)",
                ));
            }
            mapping.push(entry);
        }
        self.expect_class(&Token::RCurly { line: 0, column: 0 })?;
        Ok(mapping)
    }

    /// Parses a single rule: `pattern [when guard] => { clauses }`.
    fn parse_rule(&mut self) -> Result<Decl, QuiverError> {
        let pattern = self.parse_expr()?;
        let guard = if self.is_class(&Token::When { line: 0, column: 0 }) {
            self.advance();
            Some(self.parse_expr()?)
        } else {
            None
        };
        self.expect_class(&Token::DoubleArrow { line: 0, column: 0 })?;
        self.expect_class(&Token::LCurly { line: 0, column: 0 })?;
        let clauses = self.parse_clauses_until_rcurly()?;
        Ok(Decl::RuleDecl {
            rule: Rule {
                pattern,
                guard,
                clauses,
            },
        })
    }

    /// Parses the right-hand side of a clause.
    fn parse_clause_right(&mut self) -> Result<ClauseRight, QuiverError> {
        if self.is_class(&Token::Underscore { line: 0, column: 0 }) {
            self.advance();
            Ok(ClauseRight::Wildcard)
        } else if self.is_class(&Token::LCurly { line: 0, column: 0 }) {
            self.advance();
            Ok(ClauseRight::Block {
                clauses: self.parse_clauses_until_rcurly()?,
            })
        } else {
            Ok(ClauseRight::Rhs {
                expr: self.parse_expr()?,
            })
        }
    }

    /// Parses clauses until the closing `}`.
    fn parse_clauses_until_rcurly(&mut self) -> Result<Vec<Clause>, QuiverError> {
        let mut clauses = Vec::new();
        let mut last_pos = self.pos;
        while !self.is_class(&Token::RCurly { line: 0, column: 0 }) {
            if self.is_class(&Token::Comment {
                text: String::new(),
                line: 0,
                column: 0,
            }) {
                self.advance();
            } else if self.is_class(&Token::Each { line: 0, column: 0 }) {
                self.advance();
                let pattern = self.parse_expr()?;
                self.expect_class(&Token::DoubleArrow { line: 0, column: 0 })?;
                self.expect_class(&Token::LCurly { line: 0, column: 0 })?;
                clauses.push(Clause {
                    left: pattern,
                    right: ClauseRight::Sweep {
                        clauses: self.parse_clauses_until_rcurly()?,
                    },
                });
            } else {
                let left = self.try_parse_expr();
                if let Some(left) = left
                    && self.is_class(&Token::DoubleArrow { line: 0, column: 0 })
                {
                    self.advance();
                    clauses.push(Clause {
                        left,
                        right: self.parse_clause_right()?,
                    });
                }
            }
            if self.pos == last_pos {
                self.advance();
            }
            last_pos = self.pos;
            if self.is_class(&Token::Semicolon { line: 0, column: 0 })
                || self.is_class(&Token::Comma { line: 0, column: 0 })
            {
                self.advance();
            }
        }
        self.expect_class(&Token::RCurly { line: 0, column: 0 })?;
        Ok(clauses)
    }

    /// Tries to parse an expression, returning None on failure (used for lookahead).
    fn try_parse_expr(&mut self) -> Option<Expr> {
        let saved_pos = self.pos;
        let saved_line = self.current_line;
        let saved_col = self.current_column;
        let result = self.parse_expr();
        if result.is_err() {
            self.pos = saved_pos;
            self.current_line = saved_line;
            self.current_column = saved_col;
            None
        } else {
            result.ok()
        }
    }

    /// Parses a full expression, starting at the arrow level.
    fn parse_expr(&mut self) -> Result<Expr, QuiverError> {
        self.parse_arrow()
    }

    /// Parses `pair (-> pair)?`, producing an [Expr::Arrow] when `->` is present.
    fn parse_arrow(&mut self) -> Result<Expr, QuiverError> {
        let left = self.parse_pair()?;
        if self.is_class(&Token::Arrow { line: 0, column: 0 }) {
            self.advance();
            let right = self.parse_pair()?;
            return Ok(Expr::Arrow {
                left: Box::new(left),
                right: Box::new(right),
            });
        }
        Ok(left)
    }

    /// Parses a term: an operand, arithmetic operators, and pairs via comma.
    fn parse_pair(&mut self) -> Result<Expr, QuiverError> {
        let term = self.parse_arithmetic()?;
        if self.is_class(&Token::Comma { line: 0, column: 0 }) {
            self.advance();
            Ok(Expr::Pair {
                left: Box::new(term),
                right: Box::new(self.parse_pair()?),
            })
        } else {
            Ok(term)
        }
    }

    /// Parses an arithmetic expression (left-associative).
    fn parse_arithmetic(&mut self) -> Result<Expr, QuiverError> {
        let mut term = self.parse_operand()?;
        loop {
            if self.is_class(&Token::Plus { line: 0, column: 0 }) {
                self.advance();
                term = Expr::Plus {
                    left: Box::new(term),
                    right: Box::new(self.parse_operand()?),
                };
            } else if self.is_class(&Token::Minus { line: 0, column: 0 }) {
                self.advance();
                term = Expr::Minus {
                    left: Box::new(term),
                    right: Box::new(self.parse_operand()?),
                };
            } else {
                break;
            }
        }
        Ok(term)
    }

    /// Parses an operand: a primary, or function application f(arg).
    fn parse_operand(&mut self) -> Result<Expr, QuiverError> {
        let primary = self.parse_primary()?;
        if self.is_class(&Token::Lparen { line: 0, column: 0 })
            && matches!(primary, Expr::Sym { .. })
        {
            self.advance();
            let arg = self.parse_expr()?;
            self.expect_class(&Token::Rparen { line: 0, column: 0 })?;
            Ok(Expr::App {
                fn_: Box::new(primary),
                arg: Box::new(arg),
            })
        } else {
            Ok(primary)
        }
    }

    /// Parses an atomic expression.
    fn parse_primary(&mut self) -> Result<Expr, QuiverError> {
        let t = self.peek().ok_or_else(|| self.unexpected_end())?;
        match t {
            Token::Fn { .. } => self.parse_fn_literal(),
            Token::StateRef { .. } => {
                self.advance();
                Ok(Expr::StateRef)
            }
            Token::TransitionsFrom { .. } => self.parse_transitions_from(),
            Token::TargetsFrom { .. } => self.parse_targets_from(),
            Token::SymbolsFrom { .. } => self.parse_symbols_from(),
            Token::IsEmpty { .. } => self.parse_is_empty(),
            Token::Size { .. } => self.parse_size(),
            Token::Set { .. } => self.parse_set(),
            Token::Union { .. } => self.parse_union(),
            Token::Intersection { .. } => self.parse_intersection(),
            Token::Difference { .. } => self.parse_difference(),
            Token::Contains { .. } => self.parse_contains(),
            Token::CloneAutomaton { .. } => self.parse_clone_automaton(),
            Token::FreshState { .. } => self.parse_fresh_state(),
            Token::Epsilon { .. } => {
                self.advance();
                Ok(Expr::Epsilon)
            }
            Token::StringLit { text, .. } => {
                let s = text.clone();
                self.advance();
                Ok(Expr::Sym { name: s })
            }
            Token::Emit { .. } => self.parse_emit(),
            Token::Lparen { .. } => self.parse_group(),
            Token::LBracket { .. } => self.parse_bracket_seq(),
            Token::Underscore { .. } => {
                self.advance();
                Ok(Expr::Wildcard)
            }
            Token::DollarSeq { .. } => self.parse_dollar_seq(),
            Token::Plus { .. } => {
                self.advance();
                Ok(Expr::Plus {
                    left: Box::new(Expr::int(0)),
                    right: Box::new(self.parse_operand()?),
                })
            }
            Token::Minus { .. } => {
                self.advance();
                Ok(Expr::Minus {
                    left: Box::new(Expr::int(0)),
                    right: Box::new(self.parse_operand()?),
                })
            }
            Token::IntLit { num, .. } => {
                let n: BigInt = num.parse().unwrap_or_default();
                self.advance();
                Ok(Expr::IntLit { n })
            }
            Token::BoolTrue { .. } => {
                self.advance();
                Ok(Expr::BoolLit { b: true })
            }
            Token::BoolFalse { .. } => {
                self.advance();
                Ok(Expr::BoolLit { b: false })
            }
            Token::Ident { .. } => {
                let name = self.advance().unwrap_ident();
                self.parse_ident(name)
            }
            _ => {
                let (line, column) = t.reported_position();
                Err(QuiverError::syntax(
                    line,
                    column,
                    format!("Unexpected token {:?}", t),
                ))
            }
        }
    }
}

// Helpers used by Parser methods (defined below to keep each block small).
impl Token {
    fn unwrap_ident(self) -> String {
        match self {
            Token::Ident { name, .. } => name,
            _ => String::new(),
        }
    }
}

impl Decl {
    fn rule(self) -> Rule {
        match self {
            Decl::RuleDecl { rule } => rule,
            _ => panic!("expected a rule declaration"),
        }
    }
}
// SPDX-License-Identifier: GPL-3.0-or-later

impl Parser {
    /// Parses `fn p1, p2 => body`.
    fn parse_fn_literal(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        let mut params = Vec::new();
        while !self.is_class(&Token::DoubleArrow { line: 0, column: 0 }) {
            let p = self.peek().ok_or_else(|| self.unexpected_end())?;
            if let Token::Ident { name, .. } = p {
                params.push(name.clone());
                self.advance();
            } else {
                return Err(QuiverError::syntax(
                    self.peek_line(),
                    self.peek_column(),
                    "Expected parameter name in 'fn'",
                ));
            }
            if self.is_class(&Token::Comma { line: 0, column: 0 }) {
                self.advance();
            }
        }
        self.expect_class(&Token::DoubleArrow { line: 0, column: 0 })?;
        let body = self.parse_expr()?;
        Ok(Expr::Fun {
            params,
            body: Box::new(body),
        })
    }

    fn parse_transitions_from(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        self.expect_class(&Token::Lparen { line: 0, column: 0 })?;
        let inner = self.parse_expr()?;
        self.expect_class(&Token::Rparen { line: 0, column: 0 })?;
        Ok(Expr::TransitionsFrom {
            state: Box::new(inner),
        })
    }

    fn parse_targets_from(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        self.expect_class(&Token::Lparen { line: 0, column: 0 })?;
        let inner = self.parse_expr()?;
        self.expect_class(&Token::Rparen { line: 0, column: 0 })?;
        Ok(Expr::TargetsFrom {
            state: Box::new(inner),
        })
    }

    fn parse_symbols_from(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        self.expect_class(&Token::Lparen { line: 0, column: 0 })?;
        let inner = self.parse_expr()?;
        self.expect_class(&Token::Rparen { line: 0, column: 0 })?;
        Ok(Expr::SymbolsFrom {
            state: Box::new(inner),
        })
    }

    fn parse_is_empty(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        self.expect_class(&Token::Lparen { line: 0, column: 0 })?;
        let inner = self.parse_expr()?;
        self.expect_class(&Token::Rparen { line: 0, column: 0 })?;
        Ok(Expr::IsEmpty {
            expr: Box::new(inner),
        })
    }

    fn parse_size(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        self.expect_class(&Token::Lparen { line: 0, column: 0 })?;
        let inner = self.parse_expr()?;
        self.expect_class(&Token::Rparen { line: 0, column: 0 })?;
        Ok(Expr::Size {
            expr: Box::new(inner),
        })
    }

    fn parse_set(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        self.expect_class(&Token::Lparen { line: 0, column: 0 })?;
        let inner = self.parse_expr()?;
        self.expect_class(&Token::Rparen { line: 0, column: 0 })?;
        Ok(Expr::Set {
            expr: Box::new(inner),
        })
    }

    fn parse_union(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        let (left, right) = self.parse_set_arguments()?;
        Ok(Expr::Union {
            left: Box::new(left),
            right: Box::new(right),
        })
    }

    fn parse_intersection(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        let (left, right) = self.parse_set_arguments()?;
        Ok(Expr::Intersection {
            left: Box::new(left),
            right: Box::new(right),
        })
    }

    fn parse_difference(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        let (left, right) = self.parse_set_arguments()?;
        Ok(Expr::Difference {
            left: Box::new(left),
            right: Box::new(right),
        })
    }

    fn parse_contains(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        let (set, element) = self.parse_set_arguments()?;
        Ok(Expr::Contains {
            set: Box::new(set),
            element: Box::new(element),
        })
    }

    fn parse_set_arguments(&mut self) -> Result<(Expr, Expr), QuiverError> {
        self.expect_class(&Token::Lparen { line: 0, column: 0 })?;
        let left = self.parse_arithmetic()?;
        self.expect_class(&Token::Comma { line: 0, column: 0 })?;
        let right = self.parse_arithmetic()?;
        self.expect_class(&Token::Rparen { line: 0, column: 0 })?;
        Ok((left, right))
    }

    fn parse_clone_automaton(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        self.expect_class(&Token::Lparen { line: 0, column: 0 })?;
        self.expect_class(&Token::Rparen { line: 0, column: 0 })?;
        Ok(Expr::CloneAutomaton)
    }

    fn parse_fresh_state(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        self.expect_class(&Token::Lparen { line: 0, column: 0 })?;
        self.expect_class(&Token::Rparen { line: 0, column: 0 })?;
        Ok(Expr::FreshState)
    }

    fn parse_emit(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        self.expect_class(&Token::Lparen { line: 0, column: 0 })?;
        let inner = self.parse_expr()?;
        self.expect_class(&Token::Rparen { line: 0, column: 0 })?;
        Ok(Expr::Emit {
            expr: Box::new(inner),
        })
    }

    fn parse_group(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        let e = self.parse_expr()?;
        self.expect_class(&Token::Rparen { line: 0, column: 0 })?;
        Ok(e)
    }

    fn parse_bracket_seq(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        let items = self.parse_seq_items()?;
        self.expect_class(&Token::RBracket { line: 0, column: 0 })?;
        Ok(Expr::Seq { items })
    }

    /// Parses the items of a bracketed sequence.
    fn parse_seq_items(&mut self) -> Result<Vec<Expr>, QuiverError> {
        let mut items = Vec::new();
        if !self.is_class(&Token::RBracket { line: 0, column: 0 }) {
            loop {
                items.push(self.parse_primary()?);
                if self.is_class(&Token::Comma { line: 0, column: 0 }) {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        Ok(items)
    }

    /// Parses `$seq [ ... ]`, including the `|$seq|` special form.
    fn parse_dollar_seq(&mut self) -> Result<Expr, QuiverError> {
        self.advance();
        self.expect_class(&Token::LBracket { line: 0, column: 0 })?;
        if self.is_class(&Token::Pipe { line: 0, column: 0 }) {
            self.advance();
            self.expect_class(&Token::DollarSeq { line: 0, column: 0 })?;
            self.expect_class(&Token::Pipe { line: 0, column: 0 })?;
            self.expect_class(&Token::RBracket { line: 0, column: 0 })?;
            return Ok(Expr::Sym {
                name: "|$seq|".to_string(),
            });
        }
        let items = self.parse_seq_items()?;
        self.expect_class(&Token::RBracket { line: 0, column: 0 })?;
        Ok(Expr::Seq { items })
    }

    /// Parses an identifier, optionally as a binding `name <- rhs`.
    fn parse_ident(&mut self, name: String) -> Result<Expr, QuiverError> {
        if self.is_class(&Token::Assign { line: 0, column: 0 }) {
            self.advance();
            let rhs = self.parse_expr()?;
            Ok(Expr::Bind {
                var_name: name,
                expr: Box::new(rhs),
            })
        } else {
            Ok(Expr::Sym { name })
        }
    }

    /// Consumes an identifier token and returns its symbol name.
    fn expect_atom(&mut self) -> Result<String, QuiverError> {
        let t = self.peek().ok_or_else(|| self.unexpected_end())?;
        if let Token::Epsilon { .. } = t {
            self.advance();
            return Ok(Label::INTERNAL_NAME.to_string());
        }
        let ident_probe = self.probe.ident.clone();
        let token = self.expect_class(&ident_probe)?;
        if let Token::Ident { name, .. } = token {
            Ok(name)
        } else {
            Err(QuiverError::syntax(
                self.peek_line(),
                self.peek_column(),
                "Expected an atom",
            ))
        }
    }
}

/// Walks over the declarations of a program, checking restricted terms.
///
/// The walk checks the two terms whose meaning is restricted: the reserved word
/// `epsilon`, which denotes the internal marker or a state, and the generator
/// `fresh-state()`, which mints a new state and is therefore no pattern. The
/// walk also normalizes the places where the reserved word denotes a state, so
/// that the loader reads them as the names of the states they are.
fn check_program(decls: Vec<Decl>) -> Result<Vec<Decl>, QuiverError> {
    let mut walked = Vec::with_capacity(decls.len());
    for decl in decls {
        walked.push(match decl {
            Decl::Fsm {
                start,
                accepting,
                mapping,
                strategy_label,
                input,
            } => {
                let mut entries = Vec::with_capacity(mapping.len());
                for entry in mapping {
                    let entry = walk_terms(entry, Role::Term, false)?;
                    if !matches!(entry, Expr::Arrow { .. }) {
                        return Err(QuiverError::syntax(
                            0,
                            0,
                            "Invalid FSM mapping: expected (state, symbol) -> (state, value)",
                        ));
                    }
                    entries.push(entry);
                }
                Decl::Fsm {
                    start,
                    accepting,
                    mapping: entries,
                    strategy_label,
                    input,
                }
            }
            Decl::RuleDecl { rule } => Decl::RuleDecl {
                rule: walk_rule_terms(rule)?,
            },
            Decl::StrategyDecl { strategy } => Decl::StrategyDecl {
                strategy: Strategy {
                    rules: walk_rule_terms_list(strategy.rules)?,
                    ..strategy
                },
            },
            Decl::IncludeDecl { path } => Decl::IncludeDecl { path },
        });
    }
    Ok(walked)
}

/// The role a term plays in a program.
///
/// The role decides what the reserved word `epsilon` may denote there. The
/// marker is legal in the symbol slot of a transition, and nowhere else; a state
/// may be named `epsilon`, since a state name is never a symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// The state name of a transition.
    State,

    /// The symbol of a transition: the slot where the internal marker lives.
    Symbol,

    /// The value of a transition.
    Value,

    /// The key of a transition: the pair `(state, symbol)`.
    Key,

    /// The target of a transition: the pair `(state, value)`.
    Target,

    /// A pattern: the shape of a rule or of a clause.
    Pattern,

    /// Any other term.
    Term,
}

/// The role the children of a term inherit from the role of the term itself.
fn child_role(role: Role) -> Role {
    if role == Role::Value {
        Role::Value
    } else {
        Role::Term
    }
}

/// Walks over the rules of a strategy, checking the restricted terms.
fn walk_rule_terms_list(rules: Vec<Rule>) -> Result<Vec<Rule>, QuiverError> {
    let mut walked = Vec::with_capacity(rules.len());
    for rule in rules {
        walked.push(walk_rule_terms(rule)?);
    }
    Ok(walked)
}

/// Walks over the terms of a rule, checking the restricted terms.
fn walk_rule_terms(rule: Rule) -> Result<Rule, QuiverError> {
    Ok(Rule {
        pattern: walk_terms(rule.pattern, Role::Pattern, true)?,
        guard: match rule.guard {
            Some(guard) => Some(walk_terms(guard, Role::Term, false)?),
            None => None,
        },
        clauses: walk_clause_terms(rule.clauses)?,
    })
}

/// Walks over the terms of the clauses, checking the restricted terms.
fn walk_clause_terms(clauses: Vec<Clause>) -> Result<Vec<Clause>, QuiverError> {
    let mut walked = Vec::with_capacity(clauses.len());
    for clause in clauses {
        walked.push(Clause {
            left: walk_terms(clause.left, Role::Pattern, true)?,
            right: walk_clause_right_terms(clause.right)?,
        });
    }
    Ok(walked)
}

/// Walks over the right-hand side of a clause, checking the restricted terms.
fn walk_clause_right_terms(right: ClauseRight) -> Result<ClauseRight, QuiverError> {
    Ok(match right {
        ClauseRight::Rhs { expr } => ClauseRight::Rhs {
            expr: walk_terms(expr, Role::Term, false)?,
        },
        ClauseRight::Block { clauses } => ClauseRight::Block {
            clauses: walk_clause_terms(clauses)?,
        },
        ClauseRight::Sweep { clauses } => ClauseRight::Sweep {
            clauses: walk_clause_terms(clauses)?,
        },
        ClauseRight::Wildcard => ClauseRight::Wildcard,
    })
}

/// Walks over a term, checking the terms whose meaning is restricted.
///
/// An arrow is a transition, and its sides are the key and the target of that
/// transition: the key is the pair `(state, symbol)`, and the target is the
/// pair `(state, value)`. The reserved word denotes the internal marker in the
/// symbol slot, a state named `epsilon` in the state slot, and it is an error
/// everywhere else. The generator mints a new state, so it is an error anywhere
/// in a pattern: the flag keeps the context of the pattern alive through the
/// shapes a pattern may take, and the shapes that are evaluated rather than
/// matched, such as an arithmetic term or the body of a function, drop it.
fn walk_terms(expr: Expr, role: Role, in_pattern: bool) -> Result<Expr, QuiverError> {
    match expr {
        Expr::Epsilon => match role {
            // (a state may be named `epsilon`: the name is the plain name of
            //  the state, and not the internal marker)
            Role::State => Ok(Expr::sym(Label::INTERNAL_NAME)),
            Role::Symbol => Ok(Expr::Epsilon),
            _ => Err(QuiverError::syntax(0, 0, RESERVED_EPSILON)),
        },
        Expr::FreshState => {
            if role == Role::Pattern || in_pattern {
                Err(QuiverError::syntax(0, 0, RESERVED_FRESH_STATE))
            } else {
                Ok(Expr::FreshState)
            }
        }
        Expr::Pair { left, right } => walk_pair_terms(*left, *right, role, in_pattern),
        Expr::Arrow { left, right } => Ok(Expr::Arrow {
            left: Box::new(walk_terms(*left, Role::Key, in_pattern)?),
            right: Box::new(walk_terms(*right, Role::Target, in_pattern)?),
        }),
        Expr::Bind { var_name, expr } => Ok(Expr::Bind {
            var_name,
            expr: Box::new(walk_terms(*expr, role, in_pattern)?),
        }),
        Expr::Seq { items } => {
            let mut walked = Vec::with_capacity(items.len());
            for item in items {
                walked.push(walk_terms(item, child_role(role), in_pattern)?);
            }
            Ok(Expr::Seq { items: walked })
        }
        Expr::Plus { left, right } => Ok(Expr::Plus {
            left: Box::new(walk_terms(*left, child_role(role), false)?),
            right: Box::new(walk_terms(*right, child_role(role), false)?),
        }),
        Expr::Minus { left, right } => Ok(Expr::Minus {
            left: Box::new(walk_terms(*left, child_role(role), false)?),
            right: Box::new(walk_terms(*right, child_role(role), false)?),
        }),
        Expr::App { fn_, arg } => Ok(Expr::App {
            fn_: Box::new(walk_terms(*fn_, child_role(role), false)?),
            arg: Box::new(walk_terms(*arg, child_role(role), false)?),
        }),
        Expr::Emit { expr } => Ok(Expr::Emit {
            expr: Box::new(walk_terms(*expr, child_role(role), false)?),
        }),
        Expr::Fun { params, body } => Ok(Expr::Fun {
            params,
            body: Box::new(walk_terms(*body, Role::Value, false)?),
        }),
        other => Ok(other),
    }
}

/// Walks over a pair, checking the terms whose meaning is restricted.
///
/// The pair of pairs is the shape of a transition, and a pair in a pattern is
/// the key of a transition: the walk reads the shape the term has in the place
/// it occupies.
fn walk_pair_terms(
    left: Expr,
    right: Expr,
    role: Role,
    in_pattern: bool,
) -> Result<Expr, QuiverError> {
    let pair_of_pairs = matches!(left, Expr::Pair { .. }) && matches!(right, Expr::Pair { .. });
    match role {
        Role::Key => Ok(Expr::Pair {
            left: Box::new(walk_terms(left, Role::State, in_pattern)?),
            right: Box::new(walk_terms(right, Role::Symbol, in_pattern)?),
        }),
        Role::Target => Ok(Expr::Pair {
            left: Box::new(walk_terms(left, Role::State, in_pattern)?),
            right: Box::new(walk_terms(right, Role::Value, in_pattern)?),
        }),
        Role::Value => Ok(Expr::Pair {
            left: Box::new(walk_terms(left, Role::Value, false)?),
            right: Box::new(walk_terms(right, Role::Value, false)?),
        }),
        Role::Pattern => {
            if pair_of_pairs {
                // (the pair of pairs is the shape of a transition)
                Ok(Expr::Pair {
                    left: Box::new(walk_terms(left, Role::Key, true)?),
                    right: Box::new(walk_terms(right, Role::Target, true)?),
                })
            } else {
                // (a key of a transition: `(state, symbol)`)
                Ok(Expr::Pair {
                    left: Box::new(walk_terms(left, Role::State, true)?),
                    right: Box::new(walk_terms(right, Role::Symbol, true)?),
                })
            }
        }
        _ => {
            if pair_of_pairs {
                // (the pair of pairs is the shape of a transition)
                Ok(Expr::Pair {
                    left: Box::new(walk_terms(left, Role::Key, in_pattern)?),
                    right: Box::new(walk_terms(right, Role::Target, in_pattern)?),
                })
            } else {
                Ok(Expr::Pair {
                    left: Box::new(walk_terms(left, child_role(role), in_pattern)?),
                    right: Box::new(walk_terms(right, child_role(role), in_pattern)?),
                })
            }
        }
    }
}

/// The message reported when the reserved word `epsilon` appears where it may
/// not.
const RESERVED_EPSILON: &str =
    "epsilon is reserved: it denotes the internal transition; write \"epsilon\" for the symbol";

/// The message reported when the generator `fresh-state()` appears where it may
/// not.
const RESERVED_FRESH_STATE: &str =
    "fresh-state() is a generator: it mints a new state, so it may not be used as a pattern";
