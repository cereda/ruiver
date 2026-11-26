# The reference of the command line

The tool is `ruiver`. It has three subcommands, and a bare invocation prints the
summary of the surface and ends successfully.

```text
Quiver: a term rewriting language for adaptive automata

Usage: ruiver [OPTIONS] [COMMAND]

Commands:
  run      Run a Quiver program over an input
  inspect  Summarize a Quiver program
  repl     Start the interactive session

Options:
      --generate-completion <SHELL>  Generate the completion of the command line for a shell [possible values: bash, elvish, fish, powershell, zsh]
  -h, --help                         Print help
  -V, --version                      Print version
```

A command line that is malformed is a mistake of the user: the summary of the surface
goes with the failure, the failure is reported on the standard error stream, and the
command ends with the status `1`.

### The completion of the command line

The `--generate-completion` option writes the completion of the command line for a shell
on the standard output stream:

```console
$ ruiver --generate-completion zsh > ~/.zfunc/_ruiver
```

The shells are the ones the tool knows: `bash`, `elvish`, `fish`, `powershell` and
`zsh`. The completion is the one of the library of the command line, and it is not the
one of the reference implementation: the two tools use different libraries, and the
completion of each of them is the one its own library writes.

## `run`

Runs a program over an input and reports the verdict of the run.

```text
Run a Quiver program over an input

Usage: ruiver run [OPTIONS] --input <FILE> [SYMBOL]...

Arguments:
  [SYMBOL]...  One symbol of the input per argument

Options:
  -i, --input <FILE>   The Quiver source file to run
      --trace          Print the rule-firing trace to stderr
      --nondet         Non-deterministic recognition (NFA-style, any path accepts)
      --max-steps <N>  The maximum number of steps before the run aborts [default: 10000]
  -h, --help           Print help
```

The command prints `true` on the standard output when the input is recognized and
`false` otherwise.

The verdict is painted when the process has a console: `true` is printed in green and
`false` in red. The failure of a run is printed in bold red on the standard error
stream. The output of a command that is piped is never painted, so a transcript of a
run is a transcript of the run, byte for byte.

Every argument that is not an option is one symbol of the input. The symbols of the
command line override the input the program declares in its header, and the run fails
when neither gives one:

```console
$ ruiver run -i program.quiver
error: the program declares no input; give one on the command line
```

The empty argument denotes the empty input, and it cannot be combined with other
symbols:

```console
$ ruiver run -i program.quiver "" a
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
Usage: ruiver inspect --input <FILE>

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
Usage: ruiver repl [OPTIONS]

Options:
      --no-history      Keep no history of the session on disk
      --history <PATH>  The file the history of the session is kept in
      --load <FILE>     The Quiver source file to load before the session starts
      --no-banner       Open the session with no banner
      --color           Paint the output, even when it does not go to a terminal
      --no-color        Never paint the output
  -h, --help            Print help
```

The two choices of the colours contradict each other, and a command line that takes both
is a mistake of the user:

```console
$ ruiver repl --color --no-color
error: --color and --no-color cannot be used together

Usage: ruiver repl [OPTIONS]

For more information, try '--help'.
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
$ ruiver repl --load abn.quiver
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

The `--history` option names the file the history is kept in, and `--no-history` keeps
the history of the session in memory alone, so that nothing is written on the disk.

A session that is piped is not a terminal: the lines are read as they are, and the prompt
is printed before every one of them, so that a transcript of a session that is piped is a
transcript of the session, byte for byte.

## The colours

The output of the tool is painted when it goes to a terminal, and it is left alone when
it is piped, so a transcript of a session that is piped is a transcript of the session,
byte for byte. The environment variable `NO_COLOR` forbids the colours whenever it is
present and not empty, and the terminal kind `dumb` forbids them as well.

The `--color` and `--no-color` options of the interactive session are the choice of the
user, and the choice wins: `--color` paints the output even when `NO_COLOR` is set and
even when the output is piped, and `--no-color` leaves it plain even when the output
goes to a terminal.

