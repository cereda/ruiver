# The reference of the command line

The tool is `quiver-rs`. It has three subcommands, and a bare invocation prints the
summary of the surface and ends successfully.

```text
Usage: quiver-rs [COMMAND]
Commands:
  run      Run a Quiver program over an input
  inspect  Summarize a Quiver program
  repl     Start the interactive session
  help     Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
```

## `run`

Runs a program over an input and reports the verdict of the run.

```text
Usage: quiver-rs run --input <FILE> [SYMBOL]... [OPTIONS]

Options:
  -i, --input <FILE>     The Quiver source file to run
      --trace            Print the rule-firing trace to stderr
      --nondet           Non-deterministic recognition (NFA-style, any path accepts)
      --max-steps <N>    The maximum number of steps before the run aborts [default: 10000]
  -h, --help             Print help
```

The command prints `true` on the standard output when the input is recognized and
`false` otherwise.

Every argument that is not an option is one symbol of the input. The symbols of the
command line override the input the program declares in its header, and the run fails
when neither gives one:

```console
$ quiver-rs run -i program.quiver
error: the program declares no input; give one on the command line
```

The empty argument denotes the empty input, and it cannot be combined with other
symbols:

```console
$ quiver-rs run -i program.quiver "" a
error: the empty argument denotes the empty input and cannot be combined with other symbols
```

`--` ends the option parsing, so a symbol that starts with a hyphen is read as a symbol
and not as an option.

### The trace

The `--trace` option prints the trace of the interpreter on the standard error stream,
one line per event. The verdict still goes to the standard output, so the two streams can
be separated:

```text
trace step state=q0 symbol=a transition=(q0,a)->(q0,0)
trace   rule fired: (q0,a) -> ($x,$n)
trace   remove transition (q0,a)->*
trace   insert transition (q0,a)->(q1,0)
trace   sweep: (q0,$x) on (q0,a)->(q1,0)
```

### The exit status

| Status | Meaning |
|---|---|
| `0` | The run finished, and the verdict was printed. |
| `1` | The run failed: the file could not be read, the program is malformed, the input is missing, or the fuel budget was exhausted. |

A failure is a failure of the run and not a mistake of the command line, so the usage
summary is not printed: the failure is reported on the standard error stream, prefixed
with `error: `, and the command ends with the status `1`.

## `inspect`

Summarizes a program without running it.

```text
Usage: quiver-rs inspect --input <FILE>

Options:
  -i, --input <FILE>  The Quiver source file to summarize
  -h, --help          Print help
```

The report holds the facts of the header of the automaton, the strategies the program
declares, the strategy the run consults and the rules of that strategy. The summary is
built by the same loader the `run` command and the interactive session use, so the three
surfaces cannot disagree about the program they read.

## `repl`

Starts the interactive session.

```text
Usage: quiver-rs repl [OPTIONS]

Options:
      --load <FILE>  The Quiver source file to load before the session starts
  -h, --help         Print help
```

The session reads the commands it recognizes, one per line, and prints the prompt
`quiver> ` before every line it reads. The commands are:

| Command | Effect |
|---|---|
| `:load <file.quiver>` | Load a Quiver source file (rules and FSM header). |
| `:rules` | List the currently loaded rules. |
| `:strategy <kind>` | Set the rewriting strategy (`first`, `all` or `repeat [max N]`). |
| `:trace on\|off` | Enable or disable the step tracing. |
| `:nondet on\|off` | Enable or disable the non-deterministic recognition. |
| `:step <input>` | Recognize an input and print the trace. |
| `:recognize [<input>]` | Recognize an input and print `true` or `false`. |
| `:debug <input>` | Start the step-by-step walk over an input. |
| `:reset` | Clear all rules and the automaton. |
| `:quit`, `:exit` | Exit the session. |
| `:help` | Show the help of the session. |

Any other line is treated as an input to recognize against the loaded automaton. An input
is a list of symbols: a bare token is one symbol, a quoted string is one symbol, and the
commas separate them.

While the debug mode runs, the prompt is `quiver-debug> ` and the session answers the
commands of the debug mode alone:

| Command | Effect |
|---|---|
| `:step` | Step one symbol of the input. |
| `:inspect` | Report the state of the automaton, the position in the input and the result. |
| `:continue`, `:c` | Run the rest of the input in one go. |
| `:quit`, `:exit` | Leave the debug mode and go back to the session. |
| `:help` | Show the help of the debug mode. |

```console
$ quiver-rs repl --load abn.quiver
Quiver REPL: a term rewriting language for adaptive automata
Type :help for commands, :quit to exit.

Loaded abn.quiver: 5 rule(s), 0 strategy(ies)
  FSM: start=q0, accepting=q2
  mapping: 3 transition(s)
  input: (none declared; give one on the command line)
quiver> :rules
Loaded rules (5):
  [0] (q0,a) -> ($x,$n) => { 3 clause(s) }
  [1] (q0,b) -> ($x,1) => { 1 clause(s) }
  [2] (q0,b) -> ($x,$n) => { 2 clause(s) }
  [3] (q1,b) -> ($x,1) => { 1 clause(s) }
  [4] (q1,b) -> ($x,$n) => { 1 clause(s) }
Active strategy: FIRST (5 rules)
quiver> a, b
true
quiver> :quit
goodbye
```

A command that names no known command is reported as unknown, and the session goes on:

```text
unknown command: :nonsense
```

### The terminal

When the session runs on a terminal, the lines are edited with a line editor, and the
session offers the completion, the highlighting and the history of the reference
implementation:

| Feature | Effect |
|---|---|
| Line editing | The arrows move through the line and through the history, and the usual keys edit it. |
| Completion | The tab key completes the line: the name of a command, the argument of a command, the name of a file or the symbols of the input. |
| Highlighting | The line being edited is painted: the command, the comments, the strings, the keywords of the language and the numbers. |
| History | The lines of the session are kept in a file, and the arrows walk through them. |

The completion knows four lanes, and the line and the place of the cursor decide the
lane: the name of a command when the line names no argument yet, the argument of a
command when it takes one, the name of a file for `:load`, and the symbols of the input
for the commands that recognize one and for the plain lines that are inputs themselves.

The history is kept in a file, whose path follows the state directory of the XDG
specification:

```text
$XDG_STATE_HOME/quiver/repl-history
```

With no state directory in the environment, the file is
`$HOME/.local/state/quiver/repl-history`. The file holds one line per entry, and every
entry is the time the line was entered, in milliseconds since the epoch, a colon and the
line itself:

```text
1795699200105::help
1795699200118::rules
```

The history refuses a line that repeats the last line it holds, a blank line and a line
that begins with a space, and it keeps five thousand lines in memory and ten thousand in
the file.

A session that is piped is not a terminal: the lines are read as they are, and the prompt
is printed before every one of them, so that a transcript of a session that is piped is a
transcript of the session, byte for byte.

## The colours

The output of the tool is painted when it goes to a terminal, and it is left alone when
it is piped, so a transcript of a session that is piped is a transcript of the session,
byte for byte. The environment variable `NO_COLOR` forbids the colours whenever it is
present and not empty, and the terminal kind `dumb` forbids them as well.
