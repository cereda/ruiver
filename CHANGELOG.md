# Changelog

All notable changes to this project are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the
project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Every release
is a `## [x.y.z] - yyyy-mm-dd` heading followed by one list of changes per category, and
the categories are `### Added`, `### Changed`, `### Removed` and `### Fixed`.

The versions of the headings are links, and the links that make them point are at the
bottom of this file: one for each release, and one for the unreleased section, which
compares the last release with the branch.

## [Unreleased]

## [3.0.2] - 2026-12-12

### Added

- The **citation file** of the project, `CITATION.cff`, which GitHub renders
  under "Cite this repository", and which Zenodo reads when it archives a
  release.  The readme now links the paper, the formalisation and the other
  implementations, and gives the citation of each part of the project.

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
- The archives of the release carry the citation file of the project,
  `CITATION.cff`, beside the licence, the readme and the changelog.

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

[Unreleased]: https://github.com/cereda/ruiver/compare/v3.0.2...HEAD
[3.0.2]: https://github.com/cereda/ruiver/tree/v3.0.2
[3.0.1]: https://github.com/cereda/ruiver/tree/v3.0.1
