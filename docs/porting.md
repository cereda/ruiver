# The porting notes

This document records how this implementation differs from the Kotlin/JVM reference
implementation it mirrors. It has two parts: the differences that are deliberate, and
the differences that are still to be closed.

## The deliberate differences

### The tool is named `ruiver`

The reference implementation is named `quiver`, and this implementation is named
`ruiver`: the name is a small joke, and the Rust quiver of the original. The name of the
language is the same in the two, and so is everything the language touches: the programs
are still `.quiver` files, the prompt of the session still says `quiver> `, and the
history of the session is still kept in `$XDG_STATE_HOME/quiver/repl-history`, so that the
two tools share it.

The crate is not published on crates.io: the project lives in its own repository,
<https://github.com/cereda/ruiver>.

### The sets are vectors

The reference implementation holds a set in a `LinkedHashSet`, which keeps the insertion
order and removes the duplicates. This implementation holds it in a `Vec<Value>` and
removes the duplicates explicitly. The observable behaviour is the same: the elements
keep the order they were added in, and a set never holds the same element twice.

### The integers are `BigInt`s

The reference implementation uses a `BigInteger`, and this implementation uses the
`BigInt` of the `num-bigint` crate. Both are arbitrary-precision, and the arithmetic of
a program is exact and unbounded in either of them.

### The environment is an ordered map

The environment of an evaluation is a `BTreeMap` here and a `Map` there. The bindings
are looked up by name, so the order of the map is not observable.

### The line editor is a different library

The reference implementation uses JLine for the line editing, the completion, the
highlighting and the history of the interactive session. This implementation uses
`reedline`, which offers the same features under a different API. The policy of the
completion, of the highlighting and of the history is the same; the library that
implements the terminal is not.

### The summaries of the surface are the ones of `clap`

The reference implementation builds its usage summaries with Clikt, and this
implementation builds them with `clap`. The two libraries lay the summaries out in
different ways, and the wording of the failures of the command line is the wording of
each of them:

```text
# The reference implementation:
Usage: quiver repl [<options>]

Error: --color and --no-color cannot be used together

# This implementation:
error: --color and --no-color cannot be used together

Usage: ruiver repl [OPTIONS]

For more information, try '--help'.
```

The status the process ends with is the same: a malformed command line ends with the
status `1`, and the failure goes to the standard error stream.

The reference implementation has no `help` subcommand, and this implementation has none
either: the summaries are printed by the `--help` option.

### The completion of the command line is the one of `clap`

The reference implementation generates the completion of its command line with Clikt,
and this implementation generates it with `clap_complete`. The two generators write
different scripts, and the scripts are the ones of their own libraries.

The shells are the ones of the library of the command line: `bash`, `elvish`, `fish`,
`powershell` and `zsh`. The reference implementation offers `bash`, `zsh` and `fish`,
and it falls back to the completion of `bash` when the user names a shell it does not
know; this implementation refuses a shell it does not know, and reports it as a
malformed command line.

### The reports of the strategies spell the kinds differently

The reference implementation prints the kind of a strategy with the name of the enum
(`FIRST`, `ALL`, `REPEAT`), and this implementation prints it in lower case
(`first`, `all`, `repeat`). The wording is aligned with the reference implementation
where the reports are ported.

### The unexpected tokens are named by their class

The reference implementation prints the unexpected token of an input line as the object
it is, and the object is printed with the identity of the instance:

```text
error: line 0:col 0: Unexpected token in the input: br.usp.poli.lta.cereda.quiver.Token$Plus@1bd4fdd
```

The identity changes from one run to the next, and it cannot be reproduced by another
implementation. This implementation prints the name of the class of the token:

```text
error: line 0:col 0: Unexpected token in the input: Plus
```

The position is the one of the reference implementation: the structural tokens are
shared values there, and they carry no position of their own, so a failure that points
at one of them is reported at the origin.

## The parity of the interactive session

The interactive session is at the parity of the reference one.

| Feature | Reference implementation | Here |
|---|---|---|
| Commands | `:load`, `:rules`, `:strategy`, `:trace`, `:nondet`, `:step`, `:recognize`, `:debug`, `:reset`, `:quit`, `:exit`, `:help` | the same, in the registry of the commands |
| Debug mode | `:debug` starts a step-by-step session with `:step`, `:inspect`, `:continue` and `:quit` | the same |
| Prompt | `quiver> ` and `quiver-debug> ` | the same |
| Banner | three lines, suppressible with `--no-banner` | the same |
| Completion | four lanes: commands, arguments, files and symbols | the same four lanes |
| Highlighting | five kinds of span: command, comment, string, keyword and number | the same five kinds |
| History | a file at `$XDG_STATE_HOME/quiver/repl-history`, with `--history` and `--no-history` | the same file, with the same options |
| Options | `--load`, `--no-history`, `--history`, `--no-banner`, `--color`, `--no-color` | the same six options |

The line editing, the completion, the highlighting and the history are the ones of the
reference implementation, and the history file has the same shape (the time the line
was entered, a colon and the line itself), so that the two implementations share it.
The options of the session are the ones of the reference implementation, and the two
choices of the colours contradict each other in the same way:

```text
--color and --no-color cannot be used together
```

## The differences that are still to be closed

The following gaps are known, and they are the work that remains for the port to be
complete.

### The parser does not check the restricted terms

The reference implementation refuses two constructs where they may not appear, and
`parser::check_program` is a stub here:

- the reserved word `epsilon` in a position other than the symbol position of a
  transition, which must be reported as

  ```text
  epsilon is reserved: it denotes the internal transition; write "epsilon" for the symbol
  ```

- the generator `fresh-state()` in a pattern, which must be reported as

  ```text
  fresh-state() is a generator: it mints a new state, so it may not be used as a pattern
  ```

**Closed.** The parser walks over the declarations of the program after it has parsed
them, and it checks the terms whose meaning is restricted. The walk knows the role
every term plays, and the role decides what the reserved word may denote there: the
marker in the symbol slot of a transition, a state named `epsilon` in the state slot,
and an error everywhere else. The generator is refused everywhere in a pattern, and
accepted everywhere else.


### The report of `inspect` is a reduced one

The reference implementation reports the facts of the header (the states, the alphabet
and the number of the transitions), the strategies one by one, and the rules of the
active strategy and the top-level rules it does not consult. This implementation reports
the path, the number of the top-level rules, the number of the strategies and the active
strategy alone.

**Closed.** The report of the inspection is the one of the reference implementation:
the facts of the header, the strategies one by one, the strategy the run consults and
the rules of that strategy. The report is the same for every program of the suite of
the reference implementation, line for line.

### The verdict of `run` is never painted

The reference implementation paints the verdict of a run with the palette of the tool
when the standard output is a terminal. This implementation always prints it plain.

**Closed.** The verdict of a run is painted with the palette of the tool when the
process has a console, and the failure of a run is painted in bold red. The commands
that print their own output write their lines through the library of the command line,
and that library rewrites the escape sequences it writes: the attributes of a style are
written in its own order, and the end of a style names the defaults it turns off.

```text
# The reference implementation:
^[[32mtrue^[[39m
# This implementation:
^[[32mtrue^[[39m
```

The session writes its lines through the line editor, and it keeps the sequences of the
palette as they are, the way the reference implementation does.

### The empty argument is not the empty input

The reference implementation reads the empty argument as the empty input, and refuses to
combine it with other symbols:

```text
the empty argument denotes the empty input and cannot be combined with other symbols
```

This implementation passes the arguments of the command line to the interpreter as they
are, so the empty argument is an empty symbol.

**Closed.** The arguments of the command line are read the way the reference reads them:
the empty argument alone is the empty input, and the empty argument combined with the
other symbols is a mistake of the user, which is reported as a failure of the command
line.

### The failures of the interpreter carry no position

The failures of the parser and of the loader carry the line and the column of the place
that failed, and they agree with the reference implementation. The failures of the
interpreter carry the position `0:0` here, while the reference implementation points at
the construct that failed.

Moreover, the position is lost on the way: `program::run_quiver` replaces the failure of
the loader with a fresh failure at `0:0`, so a malformed program is reported without the
place of the malformation.

```text
# The reference implementation:
error: line 4:col 12: Unknown FSM key 'xyzzy'
# This implementation:
error: line 0:col 0: Unknown FSM key 'xyzzy'
```

**Closed.** The failure of the loader keeps its line and its column on the way from the
loader to the command line, and the failure of the source is reported at the place that
failed:

```text
error: line 4:col 12: Unknown FSM key 'xyzzy'
```

The positions follow the convention of the reference implementation: the structural
tokens are shared values there, and they carry no position of their own, so a failure
that points at one of them is reported at the origin.

### The absence of an input carries a position

The absence of an input is a failure of the run, and not a failure of the source: it
carries no position, and the reference implementation reports it as it is.

```text
# The reference implementation:
error: the program declares no input; give one on the command line
# This implementation:
error: line 0:col 0: the program declares no input; give one on the command line
```

**Closed.** The absence of an input is a failure of its own, `RuntimeError::NoInput`,
and it is reported without a position.

### The failures of a rule are swallowed

A rule that fails while it fires, because it computes an arithmetic operation over a
value that is not an integer, does not fail the run here: the failure is discarded and
the rule is treated as a rule that did not fire.

```text
# The reference implementation:
error: line 0:col 0: Expected a integer value, got symbol
# This implementation:
false
```

The distinction the reference implementation draws is between a rule that does not match
and a rule that fails, and this implementation has to draw it as well.

**Closed.** The matcher tells the two apart: a rule that does not match leaves the
subject alone, and a rule that fails stops the run with the failure of the reference
implementation, whose wording is the wording of the type error of the interpreter:

```text
error: line 0:col 0: Expected a integer value, got symbol
```

### The cycle of the internal transitions is reported from another state

The cycle is found and reported, but the state the report starts from depends on the
order the states are visited in, and not on the start state of the automaton.

```text
# The reference implementation:
error: Epsilon cycle detected: q0 -> q1 -> q0
# This implementation:
error: Epsilon cycle detected: q1 -> q0 -> q1
```

**Closed.** The states are now explored in the order they are discovered, the start
state first, so that the report is the same in every run and the same as the report
of the reference implementation.

### The failures of the mapping carry a position

The reference implementation reports a malformed mapping without a position, and
this implementation reports the place of the malformation.

```text
# The reference implementation:
error: line 0:col 0: Invalid FSM mapping: expected (state, symbol) -> (state, value)
# This implementation:
error: line 8:col 3: Invalid FSM mapping: expected (state, symbol) -> (state, value)
```

The position is more precise than the one of the reference implementation, and the
text of the failure is the same. The position is the one of the arrow that is
malformed, and the loader knows it.

**Closed.** The failure of the mapping is reported at the origin, like the reference
implementation reports it. The reason is the convention of the positions: the closing
brace of the mapping is a structural token, and it carries no position of its own.

### The exhaustion of the epsilon closure is not told apart

A run that exhausts its budget inside the closure of the internal transitions reports
the generic failure of the fuel, and not the failure of the closure.

```text
# The reference implementation:
error: Epsilon closure did not terminate: the budget was exhausted after 10000 internal steps
# This implementation:
error: fuel exhausted: Step budget exhausted after 10000 steps; possible non-termination. Increase --max-steps.
```

**Closed.** The closure counts its own steps, and the exhaustion of the budget inside it
is the failure of the closure, which names the internal steps it took:

```text
error: Epsilon closure did not terminate: the budget was exhausted after 10000 internal steps
```

The exhaustion of the budget outside the closure is the failure of the fuel, and it is
reported as it is, with no prefix of its own:

```text
error: Step budget exhausted after 10000 steps; possible non-termination. Increase --max-steps or check for infinite loops.
```

### A state named `epsilon` is refused

The reserved word `epsilon` is legal where a state name is expected, since a state name
is never a symbol. This implementation refuses such a program:

```text
# The reference implementation:
true
# This implementation:
error: line 0:col 0: Invalid FSM mapping: expected a state
```

**Closed.** The walk over the program knows the state slots of the transitions, and it
reads the reserved word there as the name of the state it names. The loader therefore
reads the program the way the reference implementation reads it.

### The usage errors exit with the status two

`clap` exits with the status `2` when the command line is malformed, and the reference
implementation, which uses Clikt, exits with the status `1`.

**Closed.** The command line is parsed with `try_parse`, and the failure of the parse
ends the process with the status `1`, the way the reference implementation ends it.
The help and the version are not failures, and they end the process with the status `0`.

### The rule index is rebuilt on every step

The reference implementation builds the index of the rules once, when the program is
loaded, and consults it on every step. This implementation rebuilds it on every step,
which costs one pass over the rules per step and shows up in the runs that take many
steps.

**Closed.** The index is built once, when the program is loaded, and when the strategy
of the session is changed, and every step of a run consults it. The index is an
argument of the step, so the interpreter does not build it at all: a caller that has
no index consults every rule of the strategy, the way the reference implementation
does when it is given none.

### The automaton of the session was restored before every recognition

The reference implementation keeps one automaton for the program the session holds, and
the rules that fire rewrite it in place. The second input of a session is therefore
recognized against the automaton the first input left behind, and not against the
automaton the program declares. Reloading the program with `:load` is what restores it.

This implementation copied the automaton of the program before every recognition, and
the session therefore started every run from the automaton as the program declares it.

**Closed.** The recognition rewrites the automaton it is given, the session keeps the
automaton of the program between the recognitions, and a load rebuilds it from the
file. The non-deterministic recognition is the exception on both sides: every path
works on a copy, and the automaton of the program is left untouched.

The interactive debug session shares the automaton with the program, the way the
reference implementation does, and the program keeps the mutations when the debug
session ends.

### The input lines were tokenized by hand

The reference implementation reads the input line of a recognition with the lexer of
the language: a bare token is one symbol, a quoted string is one symbol, an integer is
one symbol, the commas separate the symbols, and the comments are ignored.

This implementation split the line by hand, on the commas and on the blanks, and it
therefore read a quoted string with spaces as two symbols, and it accepted the
reserved word `epsilon` as the name of a symbol.

**Closed.** The line is read with the lexer of the language, and the reserved word
`epsilon` is refused the way the reference implementation refuses it:

```text
error: line 1:col 1: epsilon is reserved: it denotes the internal transition; write "epsilon" for the symbol
```

### The symbols of the program were computed on every command

The reference implementation computes the symbols of the loaded program once, when the
program is loaded, and they are the ones the completion offers. This implementation
computed them again on every command that needed them.

**Closed.** The symbols are computed when the program is loaded, and they are held by
the session, which offers them through `QuiverSession::symbols`.

## The plan to close the gaps

The work is split into the following changes, and every change is a branch of its own:

1. ~~The formatting and the lints of the code: `cargo fmt` and a clean `cargo clippy`.~~
   **Done.**
2. ~~The shared program model: the summaries and the reports move to `program.rs`, so the
   interactive session and the `inspect` command report the same facts.~~
   **Done.**
3. ~~The step-by-step recognizer and the debug session.~~
   **Done.**
4. ~~The parity of the session: the symbols of the program, the cached rule index, the
   lexer-driven tokenization of the inputs and the debug session.~~
   **Done.**
5. ~~The commands of the interactive session, with their aliases, their arguments and the
   exact wording of the help.~~
   **Done.**
6. ~~The terminal layer: the line editing, the completion, the highlighting and the
   history.~~
   **Done.**
7. ~~The options of the interactive session and the generation of the shell completions.~~
   **Done.**
8. ~~The tests of the interactive session, compared against the reference implementation.~~
   **Done.** The transcripts of sixteen scenarios of a session are the ones of the
   reference implementation, byte for byte, and the suite keeps them as data.

The differences above are closed by the following changes, one per difference:

| Difference | Change |
|---|---|
| The restricted terms are not checked | **Closed:** the `check_program` of the parser checks the reserved word `epsilon` and the generator `fresh-state()`. |
| The failures of the loader lose their position | **Closed:** the failures keep their line and column on the way from the loader to the command line. |
| The failures of a rule are swallowed | **Closed:** the matcher tells a rule that does not match from a rule that fails, and the failure reaches the command line. |
| The cycle is reported from another state | **Closed:** the states are explored in the order they are discovered. |
| The closure is not told apart from the fuel | **Closed:** the closure reports its own failure, with the number of the internal steps it took. |
| A state named `epsilon` is refused | **Closed:** the mapping of the header accepts the reserved word where a state name is expected. |
| The rule index is rebuilt on every step | **Closed:** the index is built once, when the program is loaded. |
| The automaton of the session was restored before every recognition | **Closed:** the recognition rewrites the automaton of the program, and the session keeps it between the recognitions. |
| The input lines were tokenized by hand | **Closed:** the line is read with the lexer of the language. |
| The symbols of the program were computed on every command | **Closed:** the symbols are computed when the program is loaded. |
| The usage errors exit with the status two | **Closed:** a malformed command line ends the process with the status one. |
| The report of `inspect` is a reduced one | **Closed:** the report is the one of the reference implementation, line for line. |
| The failures of the mapping carry a position | **Closed:** the failure is reported at the origin, like the reference implementation reports it. |
| The absence of an input carries a position | **Closed:** the absence of an input is a failure of its own, and it carries no position. |
| The empty argument is not the empty input | **Closed:** the empty argument alone is the empty input, and it cannot be combined with the other symbols. |
| The verdict of `run` is never painted | **Closed:** the verdict of a run is painted with the palette of the tool, and the failure of a run is painted in bold red. |
