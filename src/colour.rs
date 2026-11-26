// SPDX-License-Identifier: GPL-3.0-or-later

//! The colours of the output and the policy that decides whether they are painted.
//!
//! The module has three parts:
//!
//! - [`LineKind`] and [`ReportLine`], which describe a line of the output and the
//!   role it plays;
//! - [`Palette`], which paints a line with the ANSI escape sequence of its role;
//! - [`ColourPolicy`], which decides whether the colours are painted at all, and
//!   [`ColourOptions`], which carries the options of the command line.
//!
//! The policy follows the convention of the `NO_COLOR` environment variable: the
//! variable forbids the colours whenever it is present and not empty.

use std::io::IsTerminal;

/// The role a line of the output plays, and the colour it is painted with.
///
/// The role is part of the line and not of the palette, so that a line may be
/// painted differently by different palettes, and so that a test may assert on the
/// role without caring about the escape sequences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// An ordinary line: it is printed as it is.
    Plain,

    /// The banner of the interactive session: it is printed dimmed.
    Banner,

    /// The verdict of a successful recognition: it is printed in green.
    Recognized,

    /// The verdict of a rejected input: it is printed in red.
    Rejected,

    /// A failure: it is printed in bold red.
    Failure,
}

/// A line of the output, together with the role it plays.
///
/// The interactive session returns the lines of its reports as values, so that the
/// caller may paint them, print them or compare them.
#[derive(Debug, Clone)]
pub struct ReportLine {
    /// The text of the line, without the escape sequences.
    pub text: String,

    /// The role the line plays, and the colour it is painted with.
    pub kind: LineKind,
}

impl ReportLine {
    /// Builds an ordinary line, which is printed as it is.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::colour::{LineKind, ReportLine};
    ///
    /// let line = ReportLine::new("true");
    /// assert_eq!(line.text, "true");
    /// assert_eq!(line.kind, LineKind::Plain);
    /// ```
    pub fn new(text: impl Into<String>) -> Self {
        ReportLine {
            text: text.into(),
            kind: LineKind::Plain,
        }
    }

    /// Builds a line with an explicit role.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::colour::{LineKind, ReportLine};
    ///
    /// let line = ReportLine::with_kind("true", LineKind::Recognized);
    /// assert_eq!(line.kind, LineKind::Recognized);
    /// ```
    pub fn with_kind(text: impl Into<String>, kind: LineKind) -> Self {
        ReportLine {
            text: text.into(),
            kind,
        }
    }
}

/// The palette that paints the lines of the output.
///
/// The palette holds no state beyond the decision of painting or not: the same
/// palette paints every line, and a palette that does not paint returns the text
/// of the line unchanged.
pub struct Palette {
    /// Whether the palette paints the lines it is given.
    enabled: bool,
}

impl Palette {
    /// Builds a palette.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::colour::Palette;
    ///
    /// let plain = Palette::new(false);
    /// assert_eq!(plain.paint_prompt("quiver> "), "quiver> ");
    /// ```
    pub fn new(enabled: bool) -> Self {
        Palette { enabled }
    }

    /// Whether the palette paints the lines it is given.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::colour::Palette;
    ///
    /// assert!(!Palette::new(false).enabled());
    /// ```
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Paints a line with the colour of its role.
    ///
    /// A palette that does not paint returns the text of the line unchanged, so
    /// that the output of a piped session is a transcript of the session, byte for
    /// byte.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::colour::{LineKind, Palette, ReportLine};
    ///
    /// let palette = Palette::new(false);
    /// let line = ReportLine::with_kind("true", LineKind::Recognized);
    /// assert_eq!(palette.paint(&line), "true");
    /// ```
    pub fn paint(&self, line: &ReportLine) -> String {
        if !self.enabled {
            return line.text.clone();
        }
        let style = match line.kind {
            LineKind::Plain => "",
            LineKind::Banner => "\u{1b}[2m",
            LineKind::Recognized => "\u{1b}[32m",
            LineKind::Rejected => "\u{1b}[31m",
            LineKind::Failure => "\u{1b}[1;31m",
        };
        if style.is_empty() {
            line.text.clone()
        } else {
            format!("{}{}\u{1b}[0m", style, line.text)
        }
    }

    /// Paints the prompt of the interactive session.
    ///
    /// The prompt is painted in cyan, and a palette that does not paint returns it
    /// unchanged.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::colour::Palette;
    ///
    /// let palette = Palette::new(false);
    /// assert_eq!(palette.paint_prompt("quiver> "), "quiver> ");
    /// ```
    pub fn paint_prompt(&self, prompt: &str) -> String {
        if !self.enabled {
            return prompt.to_string();
        }
        format!("\u{1b}[36m{}\u{1b}[0m", prompt)
    }

    /// Paints a line the way the commands that print their own output paint it.
    ///
    /// The commands of the tool write their lines through the library of the
    /// command line, and that library rewrites the escape sequences it writes:
    /// the attributes of a style are written in its own order, and the end of a
    /// style names the defaults it turns off. The session writes its lines
    /// through the line editor, which keeps the sequences as they are.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::colour::{LineKind, Palette, ReportLine};
    ///
    /// let palette = Palette::new(true);
    /// let line = ReportLine::with_kind("true", LineKind::Recognized);
    /// assert_eq!(palette.paint_command(&line), "\u{1b}[32mtrue\u{1b}[39m");
    /// ```
    pub fn paint_command(&self, line: &ReportLine) -> String {
        if !self.enabled {
            return line.text.clone();
        }
        let (style, reset) = match line.kind {
            LineKind::Plain => ("", ""),
            LineKind::Banner => ("\u{1b}[2m", "\u{1b}[22m"),
            LineKind::Recognized => ("\u{1b}[32m", "\u{1b}[39m"),
            LineKind::Rejected => ("\u{1b}[31m", "\u{1b}[39m"),
            LineKind::Failure => ("\u{1b}[31;1m", "\u{1b}[39;22m"),
        };
        if style.is_empty() {
            line.text.clone()
        } else {
            format!("{}{}{}", style, line.text, reset)
        }
    }
}

/// Whether the standard output of the process paints its colours.
///
/// The output paints when the process has a console, that is, when the standard
/// input and the standard output are both terminals, and when the terminal is
/// not a `dumb` one. The environment variable `NO_COLOR` turns the colours off
/// when the user does not ask for them: the convention says that the variable
/// forbids the colours when it is present and not empty, whatever its value.
///
/// # Examples
///
/// ```no_run
/// use quiver_rs::colour::standard_output_paints;
///
/// let paints = standard_output_paints();
/// ```
pub fn standard_output_paints() -> bool {
    std::io::stdin().is_terminal()
        && std::io::stdout().is_terminal()
        && std::env::var("TERM").ok() != Some("dumb".to_string())
        && std::env::var("NO_COLOR").ok().is_none_or(|v| v.is_empty())
}

/// The policy that decides whether the colours are painted.
///
/// The policy combines the decision of the user, given on the command line, with the
/// decision of the environment, given by the `NO_COLOR` variable. The decision of
/// the user wins: `--color` paints the output even when `NO_COLOR` is set, and
/// `--no-color` leaves it plain even when the output goes to a terminal.
pub struct ColourPolicy {
    /// The decision of the user, when there is one.
    forced: Option<bool>,

    /// Whether the environment forbids the colours.
    forbidden: bool,
}

impl ColourPolicy {
    /// Builds a policy.
    ///
    /// The `forced` argument is the decision of the user: `Some(true)` forces the
    /// colours on, `Some(false)` forces them off, and `None` leaves the decision to
    /// the environment and to the terminal.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::colour::ColourPolicy;
    ///
    /// let policy = ColourPolicy::new(Some(true));
    /// assert!(policy.paints(false));
    /// ```
    pub fn new(forced: Option<bool>) -> Self {
        let forbidden = std::env::var("NO_COLOR")
            .map(|v| !v.is_empty())
            .unwrap_or(false);
        ColourPolicy { forced, forbidden }
    }

    /// Decides whether the colours are painted.
    ///
    /// The argument is what the terminal says: whether the stream the output goes
    /// to paints its colours.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::colour::ColourPolicy;
    ///
    /// let policy = ColourPolicy::new(None);
    /// assert!(policy.paints(true));
    /// assert!(!policy.paints(false));
    /// ```
    pub fn paints(&self, terminal_paints: bool) -> bool {
        match self.forced {
            Some(true) => true,
            Some(false) => false,
            None => terminal_paints && !self.forbidden,
        }
    }
}

/// The colour options of the command line.
///
/// The two options are exclusive: the command line refuses to accept them together.
#[derive(Debug, Clone, Copy, Default)]
pub struct ColourOptions {
    /// Whether the user asked for the colours with `--color`.
    pub color: bool,

    /// Whether the user refused the colours with `--no-color`.
    pub no_color: bool,
}

impl ColourOptions {
    /// Builds the options of a command line that says nothing about the colours.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::colour::ColourOptions;
    ///
    /// let options = ColourOptions::new();
    /// assert_eq!(options.choice(), None);
    /// ```
    pub fn new() -> Self {
        ColourOptions {
            color: false,
            no_color: false,
        }
    }

    /// The decision the options carry.
    ///
    /// The result is `None` when the options say nothing about the colours, and
    /// also when they contradict each other: the command line reports the
    /// contradiction as a usage error, and the policy of the session then leaves
    /// the decision to the terminal and to the environment.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::colour::ColourOptions;
    ///
    /// let mut options = ColourOptions::new();
    /// options.color = true;
    /// assert_eq!(options.choice(), Some(true));
    /// ```
    pub fn choice(&self) -> Option<bool> {
        if self.color && self.no_color {
            // Both set: user error, handled by CLI.
            None
        } else if self.color {
            Some(true)
        } else if self.no_color {
            Some(false)
        } else {
            None
        }
    }
}
