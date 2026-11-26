# The architecture of the library

This document describes how `quiver-rs` is put together: which module owns which part of
the pipeline, how the parts talk to each other, and where each module of the Kotlin
reference implementation was ported to.

## The pipeline of a run

A program goes through four stages before it answers a question.

```text
source text
    │
    ▼
lexer::lex ─────────────► Vec<Token>          (tokens with line and column)
    │
    ▼
parser::parse_source ───► Vec<Decl>           (header, rules, strategies, includes)
    │
    ▼
program::load_body ─────► LoadedProgram       (header facts, rules, strategies, automaton)
    │
    ▼
interpreter::recognize ─► bool                (the verdict of a run)
```

The four stages are independent: the lexer knows nothing of the parser, the parser
produces data and does not run anything, and the interpreter consumes the data of the
loader. A program is therefore parsed once and can be inspected, run and stepped over
without being parsed again.

## The modules

### `model`: the data of the language

The module owns the types the rest of the library passes around.

| Type | Role |
|---|---|
| `Label` | The label of a transition: a symbol of the alphabet, or the internal marker. |
| `Value` | A value of the interpreter: a symbol, a pair, a sequence, an integer, a boolean, a closure, an automaton or a set. |
| `ValueType` | The static type of a value, used to decide whether a rule may fire. |
| `Env` | The environment of an evaluation: the bindings of the variables in scope. |
| `Expr` | An expression: the patterns of the rules, the guards, and the right-hand sides of the clauses. |
| `Rule`, `Clause`, `ClauseRight` | A rewrite rule and the clauses of its right-hand side. |
| `Strategy`, `StrategyKind` | A rewriting strategy: `first`, `all` or `repeat`. |
| `Automaton`, `Transition` | The automaton being adapted, and one of its transitions. |

Two decisions are worth spelling out, because the Kotlin implementation makes them
differently and the port had to choose:

- **A set is a `Vec<Value>`, not a `HashSet`.** The reference implementation uses a
  `LinkedHashSet`, which keeps the insertion order and removes the duplicates. A `Vec`
  with an explicit deduplication does the same, and it keeps the type hashable.
- **An integer is a `BigInt`.** The reference implementation uses a `BigInteger`, so the
  arithmetic of a program is exact and unbounded. The `num-bigint` crate provides the
  same semantics.

### `lexer`: the source into tokens

`lexer::lex` turns a source into a list of tokens, and every token carries the line and
the column it starts at, so that the errors of the parser can point at their place in the
source. The lexer skips the whitespace and the comments (`#` to the end of the line), and
it knows the reserved words of the language, including the hyphenated primitives
(`transitions-from`, `targets-from`, `symbols-from`, `is-empty`, `clone-automaton` and
`fresh-state`), which are matched before the generic identifier scan because the hyphen
is not a character an identifier may contain.

### `parser`: the tokens into declarations

`parser::parse_source` turns a source into a list of `Decl`s: the `@fsm` header, the
top-level rules, the named strategies and the `include` directives. The parser is a
recursive-descent one, and it ends with `check_program`, which walks the declarations and
refuses the terms that are not allowed where they appear:

- `epsilon` is reserved for the internal transition, and it may not appear in a symbol
  position;
- `fresh-state()` is a generator, and it may not be used as a pattern.

### `program`: the declarations into a program

`program::load_body` parses a source, resolves the `include` directives against the
directory of the source file, builds the automaton of the header and checks the internal
transitions for a cycle that the rules cannot break. The result is a `LoadedProgram`,
which holds the header, the rules, the strategies and the automaton.

`program::run_quiver` is the entry point of the library: it loads a program, decides the
input (the symbols of the caller, or the input the header declares) and recognizes it,
deterministically or not.

### `interpreter`: the program into a verdict

The module owns the semantics of the language.

| Function | Role |
|---|---|
| `match_term` | Matches a pattern against a subject, producing the bindings of the variables. |
| `eval_expr` | Evaluates an expression in an environment. |
| `step` | Takes one transition, fires the rules that match it and returns the next state. |
| `recognize` | Recognizes an input deterministically. |
| `recognize_nondet` | Recognizes an input along every accepting path. |
| `build_rule_index` | Indexes the rules by the head of their pattern, so that a step only considers the rules that may fire. |
| `apply_sweep` | Runs a sweep: matches a pattern against every transition of the automaton. |
| `check_epsilon_cycles` | Refuses a program whose internal transitions cycle and cannot be broken. |
| `expr_to_string` | Renders an expression, as the reports and the trace show it. |

The subject of a rule is the transition being taken, written as a pair of pairs:

```text
((from, symbol), (to, value))
```

The left half is the key of the transition, and the right half is its target. A clause
whose right-hand side is a pair of that shape replaces a transition, and a clause whose
right-hand side is the key alone removes one.

### `session` and `repl`: the interactive surface

`session::QuiverSession` holds the state of an interactive session: the program that was
loaded, the strategy the user chose, the flags of the trace and of the non-determinism,
and the debug session when one is running. It knows nothing of the terminal, and it
answers the commands with the lines they print.

`repl::QuiverRepl` is the facade of the session: it owns the session and the registry of
the commands, and it answers every line with the lines to print. The registry names each
command, its aliases, its usage, its one-line help and the completion its argument
accepts, and the facade owns the banner and the prompt of the session. The split mirrors
the reference implementation: the session is testable on its own, and the loop is a thin
layer on top of it.

### `colour`, `completion` and `highlighting`: the presentation

`colour` owns the palette of the output and the policy that decides whether the colours
are painted: the user may force them on or off, and otherwise the terminal decides. The
environment variable `NO_COLOR` forbids them whenever it is present and not empty.

`completion` and `highlighting` own the policy of the interactive session: the lanes of
the completion (the commands, the arguments they accept, the files they load and the
symbols of the loaded automaton) and the kinds of span the line being edited is painted
with (the command, the comment, the string, the keyword and the number). Both are pure
functions over the text of the line and the place of the cursor, and the terminal layer
turns their answers into the menu it shows and the colours it paints.

### `history`: the lines of the session

`history::QuiverHistory` is the history of the interactive session: the lines the
session has read, and the file they are kept in. The policy of the history is the policy
of the reference implementation: a line that repeats the last line is not added, a blank
line is not added, and a line that begins with a space is not added. The file has the
shape of the file of the reference implementation (the time the line was entered, a
colon and the line), so that the two implementations share it.

### `terminal`: the line editor

`terminal::run_repl_session` is the loop of the interactive session. It runs the facade
of `repl` over a terminal, with the line editor of `reedline`, and it adapts the policy
of `completion` and of `highlighting` to the interfaces of the editor: the prompt, the
highlighter and the completer. A session that is not a terminal (a pipe, or a file) is
read line by line, and the prompt is printed before every line, so that a transcript of
a session that is piped is a transcript of the session, byte for byte.

### `error`: the failures

`error::QuiverError` is the failure of the parser and of the loader, and it carries the
line and the column of the place that failed. `error::RuntimeError` is the failure of the
interpreter: a malformed value, an exhausted fuel budget, an epsilon closure that does
not terminate and the absence of an input.

## The correspondence with the reference implementation

| Kotlin | Rust | Notes |
|---|---|---|
| `QuiverModel.kt` | `model.rs` | The data model, with the set and the integer differences described above. |
| `QuiverParser.kt` | `lexer.rs`, `parser.rs` | The Kotlin file holds both; the Rust port splits them, as the lexer is useful on its own for the completion. |
| `QuiverInterpreter.kt` | `interpreter.rs` | The matcher, the evaluator, the recognizer, the fuel and the rule index. |
| `QuiverProgram.kt` | `program.rs` | The loader and the reports. |
| `QuiverSession.kt` | `session.rs` | The state of the session and the debug session. |
| `QuiverRepl.kt` | `repl.rs`, `terminal.rs` | The commands and the loop; the terminal layer is separate, as it is in the reference implementation too. |
| `QuiverColour.kt` | `colour.rs` | The palette and the policy. |
| `QuiverCompletion.kt` | `completion.rs` | The lanes of the completion. |
| `QuiverHighlighting.kt` | `highlighting.rs` | The spans of the line being edited. |
| `QuiverCli.kt` | `cli.rs` | The command line. |
| The history of JLine | `history.rs` | The policy of the history and the file it is kept in, in the shape of the file of the reference implementation. |

## The dependencies

The crate depends on a small number of libraries, and every one of them earns its place.

| Crate | Role |
|---|---|
| `num-bigint` | The arbitrary-precision integers of the language. The reference implementation uses a `BigInteger`, and the arithmetic of a program is exact and unbounded in either of them. |
| `num-traits` | The numeric traits the integer operations need. |
| `serde` | The serialization of the data model, so that a program may be loaded from and saved to a structured format. |
| `thiserror` | The error enums: the failures of the parser and of the loader carry their position, and the failures of the interpreter carry their cause. |
| `clap` | The command line: the subcommands, the options and the usage summaries. |
| `clap_complete` | The generation of the shell completions of the command line, which the reference implementation gets from Clikt. |
| `reedline` | The line editor of the interactive session: the counterpart of JLine in the reference implementation. It offers the completion and the highlighting adapters and the persistent, file-backed history. |
| `nu-ansi-term` | The colours of the line being edited: the styles of the spans the highlighter finds. |

Everything else is the Rust standard library.

## The conventions of the code

- Every source file starts with the SPDX header
  `// SPDX-License-Identifier: GPL-3.0-or-later`.
- Every public item carries a documentation comment, and every module a module-level
  one, so that `cargo doc` reads as a manual.
- The terminal-independent parts of the library (the parser, the loader, the session, the
  completion policy and the highlighting policy) are pure functions over their inputs:
  they take no terminal and no global state, and they are the parts the tests cover.
- The parts that touch the outside world (the file system, the terminal, the standard
  streams) live in `program`, `repl`, `terminal`, `history` and `cli`.
- The suite of the tests is in `tests`, and it holds the programs of the reference
  implementation, the scenarios of the interactive session and the transcripts of the
  reference implementation for them. The transcripts are the data of the suite, and
  the test that regenerates them is ignored by default: it needs the reference
  implementation, which lives outside this repository.
