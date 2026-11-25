// SPDX-License-Identifier: GPL-3.0-or-later

//! The command-line tool of `quiver-rs`.
//!
//! The binary is a thin shell over the library: it parses the arguments and hands
//! them to [`quiver_rs::cli::run`], which runs the command that was asked for.

use quiver_rs::cli;

fn main() {
    cli::run();
}
