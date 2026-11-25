// SPDX-License-Identifier: GPL-3.0-or-later

//! The command-line interface of quiver-rs.

use clap::{Parser, Subcommand};

use crate::program::run_quiver;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Parser)]
#[command(name = "quiver-rs")]
#[command(about = "Quiver: a term rewriting language for adaptive automata")]
#[command(version = VERSION)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Run a Quiver program over an input.
    Run {
        /// The Quiver source file to run.
        #[arg(short = 'i', long = "input", required = true)]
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
        #[arg(long = "max-steps", default_value = "10000")]
        max_steps: u64,
    },

    /// Summarize a Quiver program.
    Inspect {
        /// The Quiver source file to summarize.
        #[arg(short = 'i', long = "input", required = true)]
        input: String,
    },

    /// Start the interactive session.
    Repl {
        /// The Quiver source file to load before the session starts.
        #[arg(long = "load")]
        load: Option<String>,
    },
}

/// Runs the command line.
///
/// The function parses the arguments, runs the command that was asked for and
/// ends the process with the status the command deserves: the status `0` when the
/// command succeeded, and the status `1` when the run failed.
///
/// # Examples
///
/// ```no_run
/// use quiver_rs::cli::run;
///
/// run();
/// ```
pub fn run() {
    let cli = Cli::parse();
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
            let source = match std::fs::read_to_string(&input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("error: {}", e);
                    std::process::exit(1);
                }
            };
            let base_dir = std::path::Path::new(&input)
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| ".".to_string());
            let input_opt = if symbols.is_empty() {
                None
            } else {
                Some(symbols)
            };
            match run_quiver(
                &source,
                input_opt.as_deref(),
                trace,
                max_steps,
                &base_dir,
                Some(&input),
                nondet,
            ) {
                Ok(result) => {
                    if result {
                        println!("true")
                    } else {
                        println!("false")
                    }
                }
                Err(e) => {
                    eprintln!("error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        Some(Commands::Inspect { input }) => {
            let source = match std::fs::read_to_string(&input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("error: {}", e);
                    std::process::exit(1);
                }
            };
            let base_dir = std::path::Path::new(&input)
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| ".".to_string());
            match crate::program::load_body(&source, &base_dir, Some(&input)) {
                Ok(body) => {
                    println!("Program: {}", input);
                    println!("  top-level rules: {}", body.rules.len());
                    println!("  strategies: {}", body.strategies.len());
                    println!(
                        "  active strategy: {} ({}, {} rules)",
                        body.active_strategy.label,
                        format!("{:?}", body.active_strategy.kind).to_lowercase(),
                        body.active_strategy.rules.len()
                    );
                }
                Err(e) => {
                    eprintln!("error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        Some(Commands::Repl { load }) => {
            crate::repl::run_repl_with_load(load.as_deref());
        }
    }
}
