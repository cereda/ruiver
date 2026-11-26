# Changelog

All notable changes to this project are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the
project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Every release
is a `## [x.y.z] - yyyy-mm-dd` heading followed by one list of changes per category, and
the categories are `### Added`, `### Changed`, `### Removed` and `### Fixed`.

## [Unreleased]

### Added

- The **`quiver-rs` library**, a Rust rewrite of the Quiver interpreter. The lexer, the
  parser, the term-rewriting interpreter, the program loader, the interactive session and
  the command-line interface are all public modules of the library, and the command-line
  tool is a thin shell over them.
- The **`run` command**, which runs a program over an input and reports `true` or `false`
  on the standard output. The symbols of the command line override the input the program
  declares in its header, and the `--trace`, `--nondet` and `--max-steps` options control
  the trace, the mode of the recognition and the step budget.
- The **`inspect` command**, which summarizes a program without running it: it reports the
  facts of the header of the automaton, the strategies the program declares, the strategy
  the run consults and the rules of that strategy.
- The **`repl` command**, which starts the interactive session. The session loads a
  program, recognizes inputs against it, chooses the rewriting strategy, turns the trace
  and the non-deterministic recognition on and off, and reports the rules it holds.
- The **arbitrary-precision integers** of the language: the values of the interpreter are
  `BigInt`s, so the arithmetic of a program is exact and unbounded.
- The **test programs** of the port, copied into `tests/programs` and `tests/examples`, so
  that the suite of the reference implementation runs against this repository alone.
- The **documentation** of the project: the architecture of the library, the language it
  implements, the differences between this implementation and the reference one, and the
  reference of the command line.
- The **report of the inspection** of a program: it holds the facts of the header (the
  states, the alphabet and the number of the transitions), the strategies one by one, the
  rules the run consults and the top-level rules it does not consult.
- The **report of the rules** of the interactive session: it names the rules the active
  strategy fires, the rules the strategy does not consult, and the strategy itself.
- The **step-by-step recognizer**, which holds the state of a run and consumes one symbol
  of the input at a time, for the interactive debug mode.
- The **debug session**, which drives the recognizer: it steps one symbol at a time, it
  reports the state of the automaton, and it runs the rest of the input in one go.
- The **debug commands** of the interactive session: `:debug` starts the step-by-step
  walk over an input, and `:step`, `:inspect`, `:continue` and `:quit` drive it while it
  runs.
- The **registry of the commands** of the interactive session: every command knows its
  name, its aliases, its usage, its one-line help and the completion its argument
  accepts, and the help is the one of the reference implementation, word for word.
- The **prompt** of the interactive session: `quiver> ` in the main mode, and
  `quiver-debug> ` while a debug session runs.
- The **banner** of the interactive session: the three lines of the reference
  implementation, and the prompt is printed before every line the session reads, so that
  the transcript of a session that is piped is the transcript of the session, byte for
  byte.
- The **terminal layer** of the interactive session: the lines are edited with a line
  editor, and the session offers the completion, the highlighting and the history of the
  reference implementation.
- The **completion** of the interactive session, which knows four lanes: the name of a
  command, the argument of a command, the name of a file and the symbols of the input.
  The line and the place of the cursor decide the lane.
- The **highlighting** of the line being edited, which paints five kinds of span: the
  command, the comment, the string, the keyword of the language and the number.
- The **history** of the interactive session: the lines of the session are kept in a file,
  whose path follows the state directory of the XDG specification
  (`$XDG_STATE_HOME/quiver/repl-history`, and `$HOME/.local/state/quiver/repl-history`
  when the environment names no state directory). The file has the shape of the file of
  the reference implementation, so that the two implementations share it.
- The **options of the interactive session**: `--no-history` keeps the history of the
  session in memory alone, `--history` names the file the history is kept in,
  `--no-banner` opens the session with no banner, and `--color` and `--no-color` are the
  choice of the user about the colours. The two choices of the colours contradict each
  other, and a command line that takes both is reported as a mistake of the user.
- The **completion of the command line**, which is generated for `bash`, `elvish`,
  `fish`, `powershell` and `zsh` by the `--generate-completion` option.
- The **check of the restricted terms**: the reserved word `epsilon` is refused where it
  may not appear, and the generator `fresh-state()` is refused in a pattern. A state may
  be named after the reserved word, and the loader reads it as the name of the state it
  names.
- The **positions of the failures**: a failure of the source is reported at the place
  that failed, and the positions follow the convention of the reference implementation:
  the structural tokens carry no position of their own, so a failure that points at one
  of them is reported at the origin. The absence of an input is a failure of the run,
  and it carries no position at all.
- The **failures of the budget of a run**: the exhaustion of the budget inside the
  closure of the internal transitions is the failure of the closure, and it names the
  internal steps the closure took. The exhaustion outside the closure is the failure of
  the fuel, and it is reported with the wording of the reference implementation.
- The **transcripts of the interactive session**: sixteen scenarios of a session are
  checked against the transcripts of the reference implementation, byte for byte. The
  transcripts are data of the test suite, and the test that regenerates them needs the
  reference implementation, which lives outside this repository.

### Changed

- The **runtime** of the port is the Rust standard library alone: no virtual machine and
  no garbage collector stand between a program and its execution.
- The **fuel budget** of a run is reported with the number of steps that were taken, and
  the message names the option that raises it.
- The **cycle of the internal transitions** is reported from the start state of the
  automaton, and the report is the same in every run.
- The **code** is documented item by item: every public type, every public function and
  every field carries a documentation comment, and the examples of the documentation
  are run as tests of the suite.
- The **build gates** of the project are strict: the code is formatted with `rustfmt`,
  and `cargo clippy --all-targets -- -D warnings` is clean.
- The **index of the rules** is built once, when the program is loaded, and every step of
  a run consults it: the rules whose pattern may not match the subject are not tried.
- The **failures of the rules** reach the command line: a rule that fails while it fires
  stops the run, and is not mistaken for a rule that does not match.
- The **wording of the type errors** is the wording of the reference implementation:
  `Expected a integer value, got symbol`.
- The **automaton of the interactive session** is the one the program declares, and the
  recognition rewrites it: the second input of a session is recognized against the
  automaton the first input left behind, and reloading the program restores it. The
  non-deterministic recognition is the exception, and it leaves the automaton untouched.
- The **input lines of the interactive session** are read with the lexer of the language:
  a bare token is one symbol, a quoted string is one symbol, an integer is one symbol,
  the commas separate the symbols, and the comments are ignored. The reserved word
  `epsilon` is refused the way the reference implementation refuses it.
- The **symbols of the program** are computed once, when the program is loaded, and they
  are the ones the completion offers.
- The **unexpected token of an input line** is named by the class of the token, and not
  by the identity of the object the reference implementation prints.
- The **usage failures of the command line** end the process with the status `1`, and not
  with the status `2` of the library of the command line. The help and the version end
  the process with the status `0`.
- The **empty argument** of the `run` command denotes the empty input, and it cannot be
  combined with the other symbols: the command line that does it is reported as a
  mistake of the user.
- The **painted output** of the commands that print their own output: the verdict of a
  run is painted in green or in red, and the failure of a run is painted in bold red,
  when the process has a console. The output that is piped is never painted.

## [3.0.1] - 2026-11-17

### Added

- The first release of the Rust port, which mirrors the `3.0.1` release of the reference
  implementation: the language, the command line and the interactive session behave the
  same way, and the outputs of the two implementations agree on every example program.

### Changed

- The **interactive session** reads its lines from the standard input, prints the prompt
  of the session before every line it reads, and keeps its state in a session object that
  knows nothing of the terminal.
