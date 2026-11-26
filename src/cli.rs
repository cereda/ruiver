// SPDX-License-Identifier: GPL-3.0-or-later

//! The command-line interface of quiver-rs.
//!
//! The module owns the surface of the tool: the three subcommands, the options
//! of each of them, the generation of the completions of the shells, and the
//! failures of the command line.
//!
//! The usage failures are reported the way the reference implementation reports
//! them: the summary of the surface goes with the failure, and the process ends
//! with the status `1` and not with the status `2` of the library of the command
//! line.

use std::io::Write;
use std::path::PathBuf;

use clap::error::ErrorKind;
use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::{Shell, generate};

use crate::colour::{ColourPolicy, LineKind, Palette, ReportLine, standard_output_paints};
use crate::program::run_quiver;
use crate::session::verdict;
use crate::terminal::ReplOptions;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The root command of the tool.
///
/// The command holds the subcommands of the tool: the one that runs a program
/// over an input, the one that starts the interactive session and the one that
/// summarizes a program. A bare invocation prints the summary of the surface and
/// ends successfully.
#[derive(Parser)]
#[command(name = "quiver-rs")]
#[command(about = "Quiver: a term rewriting language for adaptive automata")]
#[command(long_about = None)]
#[command(version = VERSION)]
#[command(disable_help_subcommand = true)]
struct Cli {
    /// Generate the completion of the command line for a shell.
    #[arg(long, value_name = "SHELL")]
    generate_completion: Option<Shell>,

    /// The command the user asks for.
    #[command(subcommand)]
    command: Option<Commands>,
}

/// The commands of the tool.
#[derive(Subcommand)]
enum Commands {
    /// Run a Quiver program over an input.
    Run {
        /// The Quiver source file to run.
        #[arg(short = 'i', long = "input", value_name = "FILE", required = true)]
        input: String,

        /// One symbol of the input per argument.
        #[arg(value_name = "SYMBOL")]
        symbols: Vec<String>,

        /// Print the rule-firing trace to stderr.
        #[arg(long = "trace")]
        trace: bool,

        /// Non-deterministic recognition (NFA-style, any path accepts).
        #[arg(long = "nondet")]
        nondet: bool,

        /// The maximum number of steps before the run aborts.
        #[arg(long = "max-steps", value_name = "N", default_value = "10000")]
        max_steps: u64,
    },

    /// Summarize a Quiver program.
    Inspect {
        /// The Quiver source file to summarize.
        #[arg(short = 'i', long = "input", value_name = "FILE", required = true)]
        input: String,
    },

    /// Start the interactive session.
    Repl {
        /// Keep no history of the session on disk.
        #[arg(long = "no-history")]
        no_history: bool,

        /// The file the history of the session is kept in.
        #[arg(long = "history", value_name = "PATH")]
        history: Option<PathBuf>,

        /// The Quiver source file to load before the session starts.
        #[arg(long = "load", value_name = "FILE")]
        load: Option<String>,

        /// Open the session with no banner.
        #[arg(long = "no-banner")]
        no_banner: bool,

        /// Paint the output, even when it does not go to a terminal.
        #[arg(long = "color")]
        color: bool,

        /// Never paint the output.
        #[arg(long = "no-color")]
        no_color: bool,
    },
}

/// Runs the command line.
///
/// The function parses the arguments, runs the command that was asked for and
/// ends the process with the status the command deserves: the status `0` when the
/// command succeeded, and the status `1` when the run failed.
///
/// The help and the version end the process with the status `0`, and a
/// malformed command line ends it with the status `1`, the way the reference
/// implementation ends it.
///
/// # Examples
///
/// ```no_run
/// use quiver_rs::cli::run;
///
/// run();
/// ```
pub fn run() {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            // (the help and the version are not failures: they end the process
            //  successfully, and a malformed command line ends it with the
            //  status one)
            let status = if error.use_stderr() { 1 } else { 0 };
            let _ = error.print();
            std::process::exit(status);
        }
    };

    if let Some(shell) = cli.generate_completion {
        let mut command = Cli::command();
        // The completion is built in memory and written afterwards: a reader
        // that closes the pipe early (`head`, for one) ends the writing
        // quietly, the way the other tools of the shell do.
        let mut buffer = Vec::new();
        generate(shell, &mut command, "quiver-rs", &mut buffer);
        let mut out = std::io::stdout();
        let _ = out.write_all(&buffer);
        let _ = out.flush();
        return;
    }

    match cli.command {
        None => {
            println!("Quiver: a term rewriting language for adaptive automata");
        }
        Some(Commands::Run {
            input,
            symbols,
            trace,
            nondet,
            max_steps,
        }) => {
            // (the commands that paint their own output share the palette: the
            //  user has no choice about the colours here, and the terminal
            //  decides)
            let palette = palette();
            let source = match std::fs::read_to_string(&input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("{}", palette.paint_command(&failure(format!("error: {e}"))));
                    std::process::exit(1);
                }
            };
            let base_dir = std::path::Path::new(&input)
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| ".".to_string());
            let input_opt = match input_of(&symbols) {
                Ok(input) => input,
                Err(message) => usage_failure("run", &message),
            };
            match run_quiver(
                &source,
                input_opt,
                trace,
                max_steps,
                &base_dir,
                Some(&input),
                nondet,
            ) {
                Ok(result) => {
                    println!("{}", palette.paint_command(&verdict(result)));
                }
                Err(e) => {
                    eprintln!("{}", palette.paint_command(&failure(format!("error: {e}"))));
                    std::process::exit(1);
                }
            }
        }
        Some(Commands::Inspect { input }) => {
            let palette = palette();
            match crate::program::load_program(&input) {
                Ok(summary) => {
                    for line in crate::program::inspect_report(&summary) {
                        println!("{}", palette.paint_command(&line));
                    }
                }
                Err(problem) => {
                    eprintln!(
                        "{}",
                        palette.paint_command(&failure(format!("error: {}", problem.detail)))
                    );
                    std::process::exit(1);
                }
            }
        }
        Some(Commands::Repl {
            no_history,
            history,
            load,
            no_banner,
            color,
            no_color,
        }) => {
            // The choice of the colours is read before the session opens: a
            // command line that contradicts itself is a mistake of the user,
            // and it is reported before the session starts.
            let colour = match colour_choice(color, no_color) {
                Ok(colour) => colour,
                Err(message) => usage_failure("repl", &message),
            };
            let options = ReplOptions {
                no_history,
                history_path: history,
                colour,
                show_banner: !no_banner,
                ..ReplOptions::from_environment()
            };
            crate::repl::run_repl_with_options(options, load.as_deref());
        }
    }
}

/// The palette of the commands that paint their own output.
///
/// The user has no choice about the colours in these commands: the terminal
/// decides, and the environment variable `NO_COLOR` forbids them when it is
/// present and not empty.
fn palette() -> Palette {
    Palette::new(ColourPolicy::new(None).paints(standard_output_paints()))
}

/// The line that reports a failure.
///
/// The failure is painted in bold red when the output paints.
fn failure(message: impl Into<String>) -> ReportLine {
    ReportLine::with_kind(message.into(), LineKind::Failure)
}

/// The symbols of the input, as the command line gives them.
///
/// Every argument that is not an option is one symbol of the input, and the
/// name of the symbol is the text of the argument. The empty argument is the
/// exception: it denotes the empty input, and it cannot be combined with the
/// other symbols.
///
/// The result is `None` when the command line gives no symbol at all: the
/// program declares the input in that case. The result is an empty slice when
/// the command line gives the empty argument alone: the input is the empty
/// word in that case.
///
/// # Examples
///
/// ```
/// use quiver_rs::cli::input_of;
///
/// assert_eq!(input_of(&[]), Ok(None));
/// assert_eq!(input_of(&["a".to_string(), "b".to_string()]).unwrap().unwrap().len(), 2);
/// assert_eq!(input_of(&["".to_string()]).unwrap().unwrap().len(), 0);
/// assert!(input_of(&["".to_string(), "a".to_string()]).is_err());
/// ```
pub fn input_of(symbols: &[String]) -> Result<Option<&[String]>, String> {
    if symbols.is_empty() {
        return Ok(None);
    }
    let empty = symbols.iter().filter(|symbol| symbol.is_empty()).count();
    match (empty, symbols.len()) {
        (0, _) => Ok(Some(symbols)),
        (1, 1) => Ok(Some(&[])),
        _ => Err(
            "the empty argument denotes the empty input and cannot be combined with other symbols"
                .to_string(),
        ),
    }
}

/// The choice of the user about the colours.
///
/// The two flags contradict each other: a command line that takes both is a
/// mistake of the user. The choice is `Some(true)` when the user asks for the
/// colours, `Some(false)` when the user forbids them, and `None` when the user
/// makes no choice and the terminal decides.
///
/// # Examples
///
/// ```
/// use quiver_rs::cli::colour_choice;
///
/// assert_eq!(colour_choice(false, false), Ok(None));
/// assert_eq!(colour_choice(true, false), Ok(Some(true)));
/// assert_eq!(colour_choice(false, true), Ok(Some(false)));
/// assert!(colour_choice(true, true).is_err());
/// ```
pub fn colour_choice(color: bool, no_color: bool) -> Result<Option<bool>, String> {
    match (color, no_color) {
        (true, true) => Err("--color and --no-color cannot be used together".to_string()),
        (true, false) => Ok(Some(true)),
        (false, true) => Ok(Some(false)),
        (false, false) => Ok(None),
    }
}

/// Reports a usage failure and ends the process.
///
/// The failure carries the summary of the surface of the command, the way the
/// reference implementation reports it, and the process ends with the status
/// one.
///
/// # Examples
///
/// ```no_run
/// use quiver_rs::cli::usage_failure;
///
/// usage_failure("repl", "--color and --no-color cannot be used together");
/// ```
pub fn usage_failure(command: &str, message: &str) -> ! {
    let mut root = Cli::command();
    let name = format!("{} {}", root.get_name(), command);
    let error = match root.find_subcommand_mut(command) {
        Some(subcommand) => {
            // (the summary of the surface names the command as the user named
            //  it, and not as the subcommand alone)
            subcommand.set_bin_name(name);
            subcommand.error(ErrorKind::ArgumentConflict, message)
        }
        None => root.error(ErrorKind::ArgumentConflict, message),
    };
    let _ = error.print();
    std::process::exit(1);
}
