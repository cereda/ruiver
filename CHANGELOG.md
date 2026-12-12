# Changelog

All notable changes to this project are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the
project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Every release
is a `## [x.y.z] - yyyy-mm-dd` heading followed by one list of changes per category, and
the categories are `### Added`, `### Changed`, `### Removed` and `### Fixed`.

## [Unreleased]

## [3.0.2] - 2026-12-12

### Fixed

- The **documentation of the symbols the completion offers**: the list is the
  set of symbols of the automaton of the loaded program, and not the set of
  symbols the program mentions. The automaton of a run is mutable, so a rule
  may insert a transition with a symbol the program never names; the list the
  completion consults is nevertheless the one the automaton had when the
  program was loaded, and it is computed once per load. The documentation of
  the session, of the terminal and of the completion now says so. The
  behaviour of the port is unchanged.

### Changed

- The port mirrors the `3.0.2` release of the reference implementation.

## [3.0.1] - 2026-11-26

### Added

- The **Ruiver library**, the Rust port of the Quiver interpreter. The lexer, the parser,
  the term-rewriting interpreter, the program loader, the interactive session and the
  command-line interface are the public modules of the library, and the port mirrors the
  `3.0.1` release of the reference implementation.
- The **Ruiver command-line tool**, with the `run`, `inspect` and `repl` commands. The
  tool is a thin shell over the library.
- The **suite of the port**, which holds the programs of the reference implementation (64
  programs and 27 examples), the sixteen transcripts of the interactive session, and the
  tests of the library and of the command line.
- The **documentation of the project**: the architecture of the library, the language it
  implements, the reference of the command line, and the differences against the reference
  implementation.
