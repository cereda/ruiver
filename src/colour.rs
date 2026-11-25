// SPDX-License-Identifier: GPL-3.0-or-later

//! Colours and line kinds for output.

use std::io::IsTerminal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Plain,
    Banner,
    Recognized,
    Rejected,
    Failure,
}

#[derive(Debug, Clone)]
pub struct ReportLine {
    pub text: String,
    pub kind: LineKind,
}

impl ReportLine {
    pub fn new(text: impl Into<String>) -> Self {
        ReportLine {
            text: text.into(),
            kind: LineKind::Plain,
        }
    }
    pub fn with_kind(text: impl Into<String>, kind: LineKind) -> Self {
        ReportLine {
            text: text.into(),
            kind,
        }
    }
}

pub struct Palette {
    enabled: bool,
}

impl Palette {
    pub fn new(enabled: bool) -> Self {
        Palette { enabled }
    }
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

    pub fn paint_prompt(&self, prompt: &str) -> String {
        if !self.enabled {
            return prompt.to_string();
        }
        format!("\u{1b}[36m{}\u{1b}[0m", prompt)
    }
}

pub fn standard_output_paints() -> bool {
    std::io::stdout().is_terminal()
        && std::env::var("TERM").ok() != Some("dumb".to_string())
        && std::env::var("NO_COLOR").ok().is_none_or(|v| v.is_empty())
}

pub struct ColourPolicy {
    forced: Option<bool>,
    forbidden: bool,
}

impl ColourPolicy {
    pub fn new(forced: Option<bool>) -> Self {
        let forbidden = std::env::var("NO_COLOR")
            .map(|v| !v.is_empty())
            .unwrap_or(false);
        ColourPolicy { forced, forbidden }
    }
    pub fn paints(&self, terminal_paints: bool) -> bool {
        match self.forced {
            Some(true) => true,
            Some(false) => false,
            None => terminal_paints && !self.forbidden,
        }
    }
}

pub struct ColourOptions {
    pub color: bool,
    pub no_color: bool,
}

impl Default for ColourOptions {
    fn default() -> Self {
        ColourOptions::new()
    }
}

impl ColourOptions {
    pub fn new() -> Self {
        ColourOptions {
            color: false,
            no_color: false,
        }
    }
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
