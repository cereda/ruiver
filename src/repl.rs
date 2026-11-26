// SPDX-License-Identifier: GPL-3.0-or-later

//! The interactive session of Quiver, without a terminal.
//!
//! The module has three parts:
//!
//! - [`QuiverRepl`], the facade of the session: it owns the session and the
//!   registry of the commands, and it answers every line with the lines to
//!   print;
//! - [`ReplCommandSpec`] and the two registries, which name the commands, their
//!   aliases, their arguments and the wording of the help;
//! - the loop of the session, which reads the lines from the standard input
//!   and prints the answers.
//!
//! The facade knows nothing of the terminal: the line editing, the completion,
//! the highlighting and the history live in the terminal layer, and the facade
//! is tested on its own.

use crate::colour::{LineKind, Palette, ReportLine};
use crate::session::QuiverSession;
use std::io::{BufRead, Write};

/// The prompt of the interactive session.
const PROMPT: &str = "quiver> ";

/// The prompt of the interactive debug mode.
const DEBUG_PROMPT: &str = "quiver-debug> ";

/// The words the argument of the `:strategy` command accepts.
const STRATEGY_WORDS: &[&str] = &["first", "all", "repeat"];

/// The words the argument of the `:trace` and of the `:nondet` commands accept.
const FLAG_WORDS: &[&str] = &["on", "off"];

/// The outcome of a command of the interactive REPL.
///
/// The outcome tells the loop whether the session goes on: a command that ends
/// the session answers with [`ReplResult::Finished`], and every other command
/// answers with [`ReplResult::Printed`].
///
/// # Examples
///
/// ```
/// use quiver_rs::repl::ReplResult;
///
/// let outcome = ReplResult::Printed(Vec::new());
/// assert!(!outcome.finished());
/// ```
#[derive(Debug, Clone)]
pub enum ReplResult {
    /// The command printed the lines, and the session continues.
    Printed(Vec<ReportLine>),

    /// The command printed the lines, and the session ends.
    Finished(Vec<ReportLine>),
}

impl ReplResult {
    /// The lines the command printed.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::colour::ReportLine;
    /// use quiver_rs::repl::ReplResult;
    ///
    /// let outcome = ReplResult::Printed(vec![ReportLine::new("true")]);
    /// assert_eq!(outcome.lines()[0].text, "true");
    /// ```
    pub fn lines(&self) -> &[ReportLine] {
        match self {
            ReplResult::Printed(lines) | ReplResult::Finished(lines) => lines,
        }
    }

    /// Whether the session ends after the command.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::repl::ReplResult;
    ///
    /// assert!(ReplResult::Finished(Vec::new()).finished());
    /// ```
    pub fn finished(&self) -> bool {
        matches!(self, ReplResult::Finished(_))
    }
}

/// The completion the argument of a command accepts.
///
/// The argument of a command is what the completion offers when the command is
/// the last word of the line: the words of a fixed set, the name of a file, or
/// the symbols of the program the session holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplArgument {
    /// The command takes no argument.
    None,

    /// The command takes one of a fixed set of words.
    Words(&'static [&'static str]),

    /// The command takes the name of a file.
    File,

    /// The command takes an input, whose symbols are the ones of the program.
    Input,
}

/// The handler of a command: it takes the argument of the command and the
/// session, and it answers with the lines the command prints.
type Handler = fn(&str, &mut QuiverSession) -> ReplResult;

/// A command of the interactive REPL.
///
/// The command knows its name, the usage the help shows, the one-line help,
/// the completion its argument accepts, its aliases, and the handler that runs
/// it.
///
/// # Examples
///
/// ```
/// use quiver_rs::repl::REPL_COMMANDS;
///
/// let load = REPL_COMMANDS.first().expect("the registry is not empty");
/// assert_eq!(load.name, "load");
/// ```
#[derive(Clone, Copy)]
pub struct ReplCommandSpec {
    /// The name of the command, without the leading colon.
    pub name: &'static str,

    /// The usage of the command, as the help shows it.
    pub usage: &'static str,

    /// The one-line help of the command.
    pub description: &'static str,

    /// The completion the argument of the command accepts.
    pub argument: ReplArgument,

    /// The other names the command answers to.
    pub aliases: &'static [&'static str],

    /// The handler of the command.
    handler: Handler,
}

impl ReplCommandSpec {
    /// The names the command answers to: its own name and its aliases.
    ///
    /// The names are the ones the lookup matches and the ones the completion
    /// offers, so a command is known by a single list of names.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::repl::REPL_COMMANDS;
    ///
    /// let quit = REPL_COMMANDS
    ///     .iter()
    ///     .find(|command| command.name == "quit")
    ///     .expect("the registry holds the command");
    /// assert_eq!(quit.names().collect::<Vec<&str>>(), vec!["quit", "exit"]);
    /// ```
    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.name).chain(self.aliases.iter().copied())
    }

    /// Runs the command over the session.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::repl::REPL_COMMANDS;
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let rules = REPL_COMMANDS
    ///     .iter()
    ///     .find(|command| command.name == "rules")
    ///     .expect("the registry holds the command");
    /// let outcome = rules.handle("", &mut QuiverSession::new());
    /// assert_eq!(outcome.lines()[0].text, "(no rules loaded)");
    /// ```
    pub fn handle(&self, argument: &str, session: &mut QuiverSession) -> ReplResult {
        (self.handler)(argument, session)
    }
}

/// The commands of the interactive REPL.
///
/// The order of the list is the order the help shows them in.
pub static REPL_COMMANDS: &[ReplCommandSpec] = &[
    ReplCommandSpec {
        name: "load",
        usage: ":load <file.quiver>",
        description: "load a Quiver source file (rules + FSM header)",
        argument: ReplArgument::File,
        aliases: &[],
        handler: |argument, session| ReplResult::Printed(session.load(argument)),
    },
    ReplCommandSpec {
        name: "rules",
        usage: ":rules",
        description: "list the currently loaded rules",
        argument: ReplArgument::None,
        aliases: &[],
        handler: |_, session| ReplResult::Printed(session.rules_report()),
    },
    ReplCommandSpec {
        name: "strategy",
        usage: ":strategy <kind>",
        description: "set rewriting strategy (first / all / repeat [max N])",
        argument: ReplArgument::Words(STRATEGY_WORDS),
        aliases: &[],
        handler: |argument, session| ReplResult::Printed(session.set_strategy(argument)),
    },
    ReplCommandSpec {
        name: "trace",
        usage: ":trace on|off",
        description: "enable/disable step tracing",
        argument: ReplArgument::Words(FLAG_WORDS),
        aliases: &[],
        handler: |argument, session| ReplResult::Printed(session.set_trace(argument == "on")),
    },
    ReplCommandSpec {
        name: "nondet",
        usage: ":nondet on|off",
        description: "enable/disable non-deterministic recognition",
        argument: ReplArgument::Words(FLAG_WORDS),
        aliases: &[],
        handler: |argument, session| ReplResult::Printed(session.set_nondet(argument == "on")),
    },
    ReplCommandSpec {
        name: "step",
        usage: ":step <input>",
        description: "recognize input and print trace to stderr",
        argument: ReplArgument::Input,
        aliases: &[],
        handler: |argument, session| ReplResult::Printed(session.step(argument)),
    },
    ReplCommandSpec {
        name: "recognize",
        usage: ":recognize [<input>]",
        description: "recognize input (print true/false)",
        argument: ReplArgument::Input,
        aliases: &[],
        handler: |argument, session| {
            let argument = if argument.is_empty() {
                None
            } else {
                Some(argument)
            };
            ReplResult::Printed(session.recognize(argument))
        },
    },
    ReplCommandSpec {
        name: "debug",
        usage: ":debug <input>",
        description: "enter interactive step-by-step debug mode for input",
        argument: ReplArgument::Input,
        aliases: &[],
        handler: |argument, session| ReplResult::Printed(session.start_debug(argument)),
    },
    ReplCommandSpec {
        name: "reset",
        usage: ":reset",
        description: "clear all rules and the automaton",
        argument: ReplArgument::None,
        aliases: &[],
        handler: |_, session| ReplResult::Printed(session.reset()),
    },
    ReplCommandSpec {
        name: "quit",
        usage: ":quit / :exit",
        description: "exit the REPL",
        argument: ReplArgument::None,
        aliases: &["exit"],
        handler: |_, _| ReplResult::Finished(vec![ReportLine::new("goodbye")]),
    },
    ReplCommandSpec {
        name: "help",
        usage: ":help",
        description: "show this help",
        argument: ReplArgument::None,
        aliases: &[],
        handler: |_, _| ReplResult::Printed(repl_help()),
    },
];

/// The commands of the interactive debug mode.
///
/// The order of the list is the order the help shows them in.
pub static DEBUG_COMMANDS: &[ReplCommandSpec] = &[
    ReplCommandSpec {
        name: "step",
        usage: ":step",
        description: "step one input symbol",
        argument: ReplArgument::None,
        aliases: &[],
        handler: |_, session| ReplResult::Printed(session.debug_step()),
    },
    ReplCommandSpec {
        name: "inspect",
        usage: ":inspect",
        description: "show current state, position, and automaton",
        argument: ReplArgument::None,
        aliases: &[],
        handler: |_, session| ReplResult::Printed(session.debug_inspect()),
    },
    ReplCommandSpec {
        name: "continue",
        usage: ":continue / :c",
        description: "run to completion",
        argument: ReplArgument::None,
        aliases: &["c"],
        handler: |_, session| ReplResult::Printed(session.debug_continue()),
    },
    ReplCommandSpec {
        name: "quit",
        usage: ":quit / :exit",
        description: "exit debug mode (return to REPL)",
        argument: ReplArgument::None,
        aliases: &["exit"],
        handler: |_, session| ReplResult::Printed(session.leave_debug()),
    },
    ReplCommandSpec {
        name: "help",
        usage: ":help",
        description: "show this help",
        argument: ReplArgument::None,
        aliases: &[],
        handler: |_, _| ReplResult::Printed(debug_help()),
    },
];

/// The interactive REPL of Quiver, without a terminal.
///
/// The REPL owns the session and the registry of the commands, and it answers
/// every line with the lines to print. The terminal loop is a thin layer on top
/// of it.
///
/// # Examples
///
/// ```
/// use quiver_rs::repl::QuiverRepl;
/// use quiver_rs::session::QuiverSession;
///
/// let mut repl = QuiverRepl::new(QuiverSession::new());
/// assert_eq!(repl.prompt(), "quiver> ");
/// ```
pub struct QuiverRepl {
    /// The session the commands act on.
    session: QuiverSession,
}

impl QuiverRepl {
    /// Builds a REPL over a session.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::repl::QuiverRepl;
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let repl = QuiverRepl::new(QuiverSession::new());
    /// assert!(!repl.in_debug_mode());
    /// ```
    pub fn new(session: QuiverSession) -> Self {
        QuiverRepl { session }
    }

    /// The session the commands act on.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::repl::QuiverRepl;
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let repl = QuiverRepl::new(QuiverSession::new());
    /// assert!(repl.session().program.is_none());
    /// ```
    pub fn session(&self) -> &QuiverSession {
        &self.session
    }

    /// The session the commands act on, mutably.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::repl::QuiverRepl;
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let mut repl = QuiverRepl::new(QuiverSession::new());
    /// assert_eq!(repl.session_mut().reset()[0].text, "reset");
    /// ```
    pub fn session_mut(&mut self) -> &mut QuiverSession {
        &mut self.session
    }

    /// The banner the session opens with.
    ///
    /// The banner is three lines: the name of the tool, the hint that names the
    /// commands, and an empty line that separates the banner from the rest of
    /// the session.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::repl::QuiverRepl;
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let repl = QuiverRepl::new(QuiverSession::new());
    /// let banner = repl.banner();
    /// assert_eq!(banner.len(), 3);
    /// assert_eq!(banner[2].text, "");
    /// ```
    pub fn banner(&self) -> Vec<ReportLine> {
        vec![
            ReportLine::with_kind(
                "Quiver REPL: a term rewriting language for adaptive automata",
                LineKind::Banner,
            ),
            ReportLine::with_kind("Type :help for commands, :quit to exit.", LineKind::Banner),
            ReportLine::with_kind("", LineKind::Banner),
        ]
    }

    /// True while the session is in the interactive debug mode.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::repl::QuiverRepl;
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let repl = QuiverRepl::new(QuiverSession::new());
    /// assert!(!repl.in_debug_mode());
    /// ```
    pub fn in_debug_mode(&self) -> bool {
        self.session.debugging()
    }

    /// The prompt the session shows.
    ///
    /// The prompt is the one of the main mode, and the one of the debug mode
    /// while a debug session runs.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::repl::QuiverRepl;
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let repl = QuiverRepl::new(QuiverSession::new());
    /// assert_eq!(repl.prompt(), "quiver> ");
    /// ```
    pub fn prompt(&self) -> &'static str {
        if self.in_debug_mode() {
            DEBUG_PROMPT
        } else {
            PROMPT
        }
    }

    /// Executes one line typed at the session.
    ///
    /// The line is a command when it starts with a colon, and an input to
    /// recognize otherwise. While a debug session runs, the line is a command
    /// of the debug mode.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::repl::QuiverRepl;
    /// use quiver_rs::session::QuiverSession;
    ///
    /// let mut repl = QuiverRepl::new(QuiverSession::new());
    /// let outcome = repl.execute(":quit");
    /// assert!(outcome.finished());
    /// assert_eq!(outcome.lines()[0].text, "goodbye");
    /// ```
    pub fn execute(&mut self, line: &str) -> ReplResult {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return ReplResult::Printed(Vec::new());
        }
        if self.in_debug_mode() {
            self.execute_debug(trimmed)
        } else {
            self.execute_main(trimmed)
        }
    }

    /// Executes one line typed in the main mode.
    ///
    /// A line that does not start with a colon is an input to recognize, and a
    /// line that names no command is reported as unknown.
    fn execute_main(&mut self, trimmed: &str) -> ReplResult {
        if !trimmed.starts_with(':') {
            return ReplResult::Printed(self.session.recognize(Some(trimmed)));
        }
        match find_command(REPL_COMMANDS, trimmed) {
            None => ReplResult::Printed(vec![ReportLine::with_kind(
                format!("unknown command: {}", trimmed),
                LineKind::Failure,
            )]),
            Some(command) => command.handle(&command_argument_of(trimmed), &mut self.session),
        }
    }

    /// Executes one line typed in the debug mode.
    fn execute_debug(&mut self, trimmed: &str) -> ReplResult {
        match find_command(DEBUG_COMMANDS, trimmed) {
            None => ReplResult::Printed(vec![ReportLine::with_kind(
                "unknown debug command; type :help for debug commands",
                LineKind::Failure,
            )]),
            Some(command) => command.handle(&command_argument_of(trimmed), &mut self.session),
        }
    }
}

/// The command a line names.
///
/// The name is the text that precedes the first blank of the line, and the
/// blank is any whitespace: a command may be separated from its argument by a
/// space or by a tab.
///
/// # Examples
///
/// ```
/// use quiver_rs::repl::command_name_of;
///
/// assert_eq!(command_name_of(":load file.quiver"), ":load");
/// ```
pub fn command_name_of(line: &str) -> String {
    line.split_whitespace().next().unwrap_or("").to_string()
}

/// The argument of a command line.
///
/// The argument is the text that follows the name of the command, without its
/// surrounding blanks.
///
/// # Examples
///
/// ```
/// use quiver_rs::repl::command_argument_of;
///
/// assert_eq!(command_argument_of(":load file.quiver"), "file.quiver");
/// assert_eq!(command_argument_of(":rules"), "");
/// ```
pub fn command_argument_of(line: &str) -> String {
    let name = command_name_of(line);
    line[name.len()..].trim().to_string()
}

/// The command a line names, among the commands of a registry.
///
/// The leading colon of the name is dropped, and the aliases of a command are
/// names of the command as well.
///
/// # Examples
///
/// ```
/// use quiver_rs::repl::{REPL_COMMANDS, find_command};
///
/// let command = find_command(REPL_COMMANDS, ":exit").expect("the command is known");
/// assert_eq!(command.name, "quit");
/// ```
pub fn find_command<'a>(
    commands: &'a [ReplCommandSpec],
    line: &str,
) -> Option<&'a ReplCommandSpec> {
    let name = command_name_of(line);
    let name = name.strip_prefix(':').unwrap_or(name.as_str());
    commands
        .iter()
        .find(|command| command.names().any(|n| n == name))
}

/// The help of the interactive REPL.
///
/// The help names the commands of the session, one per line, and it closes with
/// the lines that tell what a line that is not a command means.
///
/// # Examples
///
/// ```
/// use quiver_rs::repl::repl_help;
///
/// assert_eq!(repl_help()[0].text, "Commands:");
/// ```
pub fn repl_help() -> Vec<ReportLine> {
    let mut lines = help_text("Commands", REPL_COMMANDS);
    lines.push(ReportLine::new(""));
    lines.push(ReportLine::new(
        "Any other line (outside debug mode) is treated as input to recognize",
    ));
    lines.push(ReportLine::new(
        "against the loaded automaton. An input is a list of symbols: a bare",
    ));
    lines.push(ReportLine::new(
        "token is one symbol, a quoted string is one symbol, and commas separate",
    ));
    lines.push(ReportLine::new("them."));
    lines
}

/// The help of the interactive debug mode.
///
/// The help names the commands of the debug mode, one per line, and the width
/// of the column of the usages is the width of the longest one.
///
/// # Examples
///
/// ```
/// use quiver_rs::repl::debug_help;
///
/// assert_eq!(debug_help()[0].text, "Debug commands:");
/// ```
pub fn debug_help() -> Vec<ReportLine> {
    help_text("Debug commands", DEBUG_COMMANDS)
}

/// The help of a set of commands.
///
/// The title is the heading of the help, and the width of the column of the
/// usages is the width of the longest usage of the set.
///
/// # Examples
///
/// ```
/// use quiver_rs::repl::{DEBUG_COMMANDS, help_text};
///
/// let help = help_text("Debug commands", DEBUG_COMMANDS);
/// assert_eq!(help[0].text, "Debug commands:");
/// ```
pub fn help_text(title: &str, commands: &[ReplCommandSpec]) -> Vec<ReportLine> {
    let width = commands.iter().map(|c| c.usage.len()).max().unwrap_or(0);
    let mut lines = vec![ReportLine::new(format!("{}:", title))];
    for command in commands {
        lines.push(ReportLine::new(format!(
            "  {:width$}   {}",
            command.usage,
            command.description,
            width = width
        )));
    }
    lines
}

/// Starts the interactive session, optionally loading a program first.
///
/// The program is loaded before the session reads its first line, and the report
/// of the load is printed as the report of any other command.
///
/// The loop prints the banner, the report of the program it loads, and the
/// prompt of the session before every line it reads. The prompt is printed even
/// when the input is piped, so that the transcript of a session that is piped
/// is the transcript of the session, byte for byte.
///
/// # Examples
///
/// ```no_run
/// use quiver_rs::repl::run_repl_with_load;
///
/// run_repl_with_load(Some("program.quiver"));
/// ```
pub fn run_repl_with_load(load: Option<&str>) {
    let mut repl = QuiverRepl::new(QuiverSession::new());
    let palette = Palette::new(crate::colour::standard_output_paints());
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    for line in repl.banner() {
        let _ = writeln!(out, "{}", palette.paint(&line));
    }

    if let Some(path) = load {
        for line in repl.session_mut().load(path) {
            let _ = writeln!(out, "{}", palette.paint(&line));
        }
    }
    let _ = out.flush();

    let stdin = std::io::stdin();
    let mut input = stdin.lock().lines();
    loop {
        let _ = write!(out, "{}", palette.paint_prompt(repl.prompt()));
        let _ = out.flush();
        let line = match input.next() {
            None => break,
            Some(Err(_)) => break,
            Some(Ok(line)) => line,
        };
        let result = repl.execute(&line);
        for report in result.lines() {
            let _ = writeln!(out, "{}", palette.paint(report));
        }
        let _ = out.flush();
        if result.finished() {
            break;
        }
    }
}
