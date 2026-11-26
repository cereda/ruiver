// SPDX-License-Identifier: GPL-3.0-or-later

//! The command-line tool of Ruiver.
//!
//! The binary is a thin shell over the library: it parses the arguments and hands
//! them to [`ruiver::cli::run`], which runs the command that was asked for.

use ruiver::cli;

fn main() {
    cli::run();
}
