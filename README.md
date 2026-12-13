# Ruiver

**Ruiver** is the Rust port of [Quiver](https://github.com/cereda/quiver), the
term-rewriting language for adaptive automata, by the same author.

Quiver describes an automaton whose transitions rewrite themselves while the automaton
runs. A program declares the automaton in a header and the rewriting rules of its
transitions in a set of rules; the interpreter matches the rules against the transition
being taken, applies the clauses that fire, and lets the automaton adapt to the input it
reads.

The name is a small joke, and the joke is the point: **Ruiver** is *quiver* with the
letter of the language of the port in front of it — the Rust quiver. It is short, it
rolls off the tongue, and it leaves the name of the language itself to Quiver: the
programs are still `.quiver` files, the prompt of the session still says `quiver> `,
and the reference implementation keeps the name it was born with.

## The original Quiver

The original Quiver is the Kotlin/JVM implementation of the same language, and it lives
at <https://github.com/cereda/quiver>. This port mirrors its `3.0.2` release: the lexer,
the parser, the interpreter, the command line and the interactive session behave the
same way, and the outputs of the two implementations agree on every program of the suite
of the reference implementation.

The documentation of the original Quiver is the reference of the language:

- [The language reference](https://github.com/cereda/quiver/blob/main/docs/language-reference.md)
- [The examples](https://github.com/cereda/quiver/blob/main/docs/examples.md)

This repository is a Rust-only project: the Kotlin/JVM implementation it mirrors lives in
its own repository, and is never committed here.

## The paper, and the other parts of the project

The language is described in the paper *Quiver: a term-rewriting language for
adaptive automata*, by Paulo Roberto Massa Cereda. The paper is a preprint, and
its source is in the repository of the article:

| Part | Where it is | Licence |
|---|---|---|
| **The paper** (source) | [`cereda/quiver-article`](https://github.com/cereda/quiver-article) | GPL-3.0-or-later |
| **The formalisation** (Lean 4) | [`cereda/quiver-lean`](https://github.com/cereda/quiver-lean) | GPL-3.0-or-later |
| **The reference implementation** (Kotlin) | [`cereda/quiver`](https://github.com/cereda/quiver) | GPL-3.0-or-later |
| **This port** (Rust) | [`cereda/ruiver`](https://github.com/cereda/ruiver) | GPL-3.0-or-later |

The Lean 4 formalisation is the one that accompanies the paper: it mechanises
the semantics of the language, and the statements of the paper are consequences
of its definitions.

This port is **not** part of the paper's claims. The paper describes the
language and the reference implementation, and says nothing of this port.

### Citing this work

Every part of the project is archived on Zenodo, and every part has a DOI of
its own:

| Work | Where it is |
|---|---|
| The paper (preprint) | [10.5281/zenodo.25138881](https://doi.org/10.5281/zenodo.25138881) |
| This port | [10.5281/zenodo.25149735](https://doi.org/10.5281/zenodo.25149735), [release `v3.0.2`](https://github.com/cereda/ruiver/releases/tag/v3.0.2) |
| The reference implementation | [10.5281/zenodo.25149560](https://doi.org/10.5281/zenodo.25149560), [release `v3.0.2`](https://github.com/cereda/quiver/releases/tag/v3.0.2) |
| The formalisation | [10.5281/zenodo.25149728](https://doi.org/10.5281/zenodo.25149728), [release `v0.1.0`](https://github.com/cereda/quiver-lean/releases/tag/v0.1.0) |

The port is cited as:

```bibtex
@misc{cereda2026ruiver,
  author    = {Cereda, Paulo Roberto Massa},
  title     = {Ruiver: a Rust implementation of a term-rewriting language for adaptive automata},
  month     = dec,
  year      = 2026,
  version   = {3.0.2},
  publisher = {Zenodo},
  doi       = {10.5281/zenodo.25149735},
  url       = {https://doi.org/10.5281/zenodo.25149735},
}
```

and the paper is cited as:

```bibtex
@misc{cereda2026quiver,
  author    = {Cereda, Paulo Roberto Massa},
  title     = {Quiver: a term-rewriting language for adaptive automata},
  month     = dec,
  year      = 2026,
  version   = {v1},
  publisher = {Zenodo},
  doi       = {10.5281/zenodo.25138881},
  url       = {https://doi.org/10.5281/zenodo.25138881},
}
```

The same metadata is in [`CITATION.cff`](CITATION.cff): GitHub renders it under
"Cite this repository", and Zenodo reads it when it archives a release.

## Requirements

- A Rust toolchain (the project is built with the 2024 edition of Rust).

## Building

```bash
cargo build --release
```

The command produces a self-contained binary at `target/release/ruiver`. It needs no
runtime: there is no virtual machine and no garbage collector between a program and its
execution.

## Using the command line

The tool has three subcommands.

### `run`: run a program over an input

```bash
ruiver run -i program.quiver a a b b
```

The command prints `true` when the input is recognized and `false` otherwise. Every
argument that is not an option is one symbol of the input; the symbols of the command line
override the input the program declares in its header, and the program fails when neither
gives one.

On a terminal, the verdict is painted: `true` in green and `false` in red. The output
that is piped is never painted, so a transcript of a run is a transcript of the run, byte
for byte.

| Option | Effect |
|---|---|
| `-i`, `--input FILE` | The Quiver source file to run (required). |
| `--trace` | Print the rule-firing trace to the standard error stream. |
| `--nondet` | Non-deterministic recognition: any accepting path accepts the input. |
| `--max-steps N` | The maximum number of steps before the run aborts (default `10000`). |

`--` ends the option parsing, so a symbol that starts with a hyphen is read as a symbol:

```bash
ruiver run -i program.quiver -- -not-a-symbol
```

### `inspect`: summarize a program

```bash
ruiver inspect -i program.quiver
```

The command runs nothing. It reports the facts of the header of the automaton, the
strategies the program declares, the strategy the run consults and the rules of that
strategy.

### `repl`: start the interactive session

```bash
ruiver repl --load program.quiver
```

The session reads the commands it recognizes, one per line:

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
commands of the debug mode alone: `:step`, `:inspect`, `:continue` (`:c`), `:quit`
(`:exit`) and `:help`.

On a terminal, the session edits the lines with a line editor, and it offers the
completion of the commands, of their arguments, of the files and of the symbols of the
program, the highlighting of the line being edited, and a history that outlives the
session.

The session has a few options of its own:

| Option | Effect |
|---|---|
| `--load FILE` | The Quiver source file to load before the session starts. |
| `--no-history` | Keep the history of the session in memory alone. |
| `--history PATH` | The file the history of the session is kept in. |
| `--no-banner` | Open the session with no banner. |
| `--color` | Paint the output, even when it does not go to a terminal. |
| `--no-color` | Never paint the output. |

### The completion of the command line

The tool writes the completion of its own command line for the shells it knows:

```bash
ruiver --generate-completion zsh > ~/.zfunc/_ruiver
```

The shells are `bash`, `elvish`, `fish`, `powershell` and `zsh`.

## Using the library

The crate exposes the whole pipeline, so a program can be parsed, inspected and run
without the command line.

The crate is not published on crates.io: it lives in the repository of the project,
<https://github.com/cereda/ruiver>, and a program that depends on it names the git
repository as its source.

```toml
[dependencies]
ruiver = { git = "https://github.com/cereda/ruiver.git" }
```

```rust
use ruiver::program::{load_body, run_quiver};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = std::fs::read_to_string("program.quiver")?;

    // Parse a program and build its body: the header, the rules, the strategies
    // and the automaton.
    let body = load_body(&source, ".", None)?;
    println!("{} rule(s), {} strategy(ies)", body.rules.len(), body.strategies.len());

    // Run it over an input.
    let input = vec!["a".to_string(), "a".to_string(), "b".to_string()];
    let accepted = run_quiver(&source, Some(&input), false, 10_000, ".", None, false)?;
    println!("{accepted}");
    Ok(())
}
```

The modules of the library are:

| Module | Contents |
|---|---|
| `model` | The data model: labels, values, expressions, rules, clauses, strategies and the automaton. |
| `lexer` | The lexer, which turns a source into tokens with their source locations. |
| `parser` | The parser, which turns a source into declarations and checks the restricted terms. |
| `interpreter` | The matcher, the evaluator, the recognizer, the fuel and the rule index. |
| `program` | The loader, the reports and the top-level `run_quiver` entry point. |
| `session` | The state of an interactive session, without a terminal. |
| `repl` | The commands of the interactive session and the facade that dispatches them. |
| `terminal` | The line editor of the interactive session, with the adapters of the completion and of the highlighting. |
| `history` | The history of the interactive session and the file it is kept in. |
| `colour` | The colours of the output and the policy that decides whether they are painted. |
| `completion` | The completion lanes of the interactive session. |
| `highlighting` | The kinds of span the interactive session paints in the line being edited. |
| `error` | The errors of the parser, of the loader and of the interpreter. |
| `cli` | The command line of the tool. |

## Repository layout

```text
ruiver/
├── Cargo.toml          the manifest of the crate
├── CHANGELOG.md        the changes of every release
├── BENCHMARK.md        the measurements against the Kotlin/JVM implementation
├── LICENSE             the GNU General Public License, version 3
├── .github/            the workflows of the repository
│   └── workflows/      the gates of every push and the build of every release
├── docs/               the documentation of the project
│   ├── architecture.md how the library is put together
│   ├── cli.md          the reference of the command line
│   ├── language.md     the language the interpreter implements
│   └── porting.md      the differences against the reference implementation
├── src/                the library and the command-line tool
└── tests/
    ├── examples/       the example programs of the documentation
    ├── golden/         the scenarios of the interactive session and their transcripts
    ├── programs/       the test programs of the suite
    ├── common/         the helpers shared by the integration tests
    ├── cli.rs          the tests of the command line
    ├── colour.rs       the tests of the colours of the output
    ├── completion.rs   the tests of the completion of the session
    ├── debug.rs        the tests of the debug mode of the session
    ├── examples.rs     the tests of the example programs
    ├── fuel.rs         the tests of the failures of the budget of a run
    ├── golden.rs       the tests of the transcripts of the session
    ├── highlighting.rs the tests of the highlighting of the session
    ├── positions.rs    the tests of the positions the failures carry
    ├── repl.rs         the tests of the commands of the session
    ├── reports.rs      the tests of the reports of the program
    ├── restricted.rs   the tests of the terms whose meaning the language reserves
    ├── session.rs      the tests of the state of the session
    └── terminal.rs     the tests of the terminal layer and of the history
```

## Testing

```bash
cargo test
```

The suite runs the example programs and the test programs of the reference implementation
against this interpreter, and checks the reports and the verdicts they produce. The
examples of the documentation are run as tests as well, so that the code of the
documentation never lies about the code.

The suite also holds the transcripts of sixteen scenarios of the interactive session.
They are the transcripts of the reference implementation, byte for byte, and the test
that regenerates them needs that implementation, which lives outside this repository:

```bash
cargo test --test golden -- --ignored
```

## Documentation

The API documentation is generated by `cargo doc`:

```bash
cargo doc --open
```

The pages of the project are:

- [The architecture of the library](docs/architecture.md)
- [The reference of the command line](docs/cli.md)
- [The language](docs/language.md)
- [The differences against the reference implementation](docs/porting.md)
- [The benchmark against the Kotlin/JVM implementation](BENCHMARK.md)

## Licence

GNU General Public License, version 3 or later. See [LICENSE](LICENSE).
