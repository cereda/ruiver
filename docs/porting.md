# The porting notes

This document records how this implementation differs from the Kotlin/JVM reference
implementation it mirrors. The reference implementation lives at
<https://github.com/cereda/quiver>, and this port mirrors its `3.0.1` release: the lexer,
the parser, the interpreter, the command line and the interactive session behave the
same way, and the outputs of the two implementations agree on every program of the suite
of the reference implementation.

The gaps that were open while the port was written — the restricted terms, the positions
of the failures, the budget of a run, the painted output and the others — are all closed.
What is left is what still differs between the two implementations, and the summary of
the parity of the interactive session.

## The deliberate differences

### The tool is named `ruiver`

The reference implementation is named `quiver`, and this implementation is named
`ruiver`: the name is a small joke, and the Rust quiver of the original Quiver. The name
of the language is the same in the two, and so is everything the language touches: the
programs are still `.quiver` files, the prompt of the session still says `quiver> `, and
the history of the session is still kept in `$XDG_STATE_HOME/quiver/repl-history`, so
that the two tools share it.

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
