// SPDX-License-Identifier: GPL-3.0-or-later

//! The terminal layer of the interactive session.
//!
//! The module owns the four things that need a terminal:
//!
//! - the line editing, which the library [`reedline`] provides;
//! - the completion, whose policy lives in [`crate::completion`];
//! - the highlighting, whose policy lives in [`crate::highlighting`];
//! - the history of the session, which is kept in a file.
//!
//! The session that is piped is not a terminal: the lines are read from the
//! standard input as they are, and the prompt is printed before every one of
//! them, so that the transcript of a session that is piped is the transcript of
//! the session, byte for byte.

use std::borrow::Cow;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use nu_ansi_term::{Color, Style};
use reedline::{
    Completer, CompletionResult, Emacs, Highlighter, History, HistoryItem, KeyCode, KeyModifiers,
    MenuBuilder, Prompt, PromptEditMode, PromptHistorySearch, PromptHistorySearchStatus, Reedline,
    ReedlineEvent, Signal, Span, StyledText, Suggestion, default_emacs_keybindings,
};

use crate::colour::{Palette, ReportLine};
use crate::completion::{CompletionLane, completion_at};
use crate::highlighting::{HighlightKind, highlight_spans};
use crate::history::{HISTORY_SIZE, QuiverHistory};
use crate::repl::{QuiverRepl, ReplResult};

/// The options of an interactive session.
///
/// The options tell the session what to do with the history of the session, with
/// the colours of the output and with the banner it opens with.
#[derive(Debug, Clone)]
pub struct ReplOptions {
    /// Whether the session keeps no history on disk.
    pub no_history: bool,

    /// The file the history of the session is kept in, when the user names one.
    pub history_path: Option<PathBuf>,

    /// The value of `XDG_STATE_HOME`, when the environment names one.
    pub state_home: Option<String>,

    /// The home directory of the user.
    pub home: Option<String>,

    /// The choice of the user about the colours: `Some(true)` forces them on,
    /// `Some(false)` forces them off, and `None` leaves the choice to the
    /// terminal.
    pub colour: Option<bool>,

    /// Whether the session opens with the banner.
    pub show_banner: bool,

    /// The lines the session prints after the banner, namely the report of the
    /// program it loads.
    pub opening: Vec<ReportLine>,
}

impl Default for ReplOptions {
    fn default() -> Self {
        ReplOptions {
            no_history: false,
            history_path: None,
            state_home: None,
            home: None,
            colour: None,
            show_banner: true,
            opening: Vec::new(),
        }
    }
}

impl ReplOptions {
    /// The options of a session that takes everything it may from the
    /// environment.
    ///
    /// The environment names the root of the state directory of the XDG
    /// specification and the home directory of the user, and the two are what
    /// the path of the history file is built from.
    ///
    /// # Examples
    ///
    /// ```
    /// use ruiver::terminal::ReplOptions;
    ///
    /// let options = ReplOptions::from_environment();
    /// assert!(options.show_banner);
    /// ```
    pub fn from_environment() -> Self {
        ReplOptions {
            state_home: std::env::var("XDG_STATE_HOME").ok(),
            home: std::env::var("HOME").ok(),
            ..ReplOptions::default()
        }
    }
}

/// The path of the history file of the session.
///
/// The state root of the XDG specification is honoured; with it unset, the XDG
/// default derivation (`$home/.local/state`) makes `~/.local/state/quiver/repl-history`
/// the root, and the chain ends at nothing when there is no home at all. The
/// specification says that a root that is not an absolute path is ignored, and so
/// it is.
///
/// # Examples
///
/// ```
/// use ruiver::terminal::history_file_path;
///
/// let path = history_file_path(Some("/state"), Some("home-of-the-user")).expect("there is a home");
/// assert_eq!(path, std::path::PathBuf::from("/state/quiver/repl-history"));
/// ```
pub fn history_file_path(state_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    if let Some(state) = state_home.filter(|state| !state.trim().is_empty()) {
        let root = Path::new(state);
        if root.is_absolute() {
            return Some(root.join("quiver").join("repl-history"));
        }
    }
    home.filter(|home| !home.trim().is_empty()).map(|home| {
        Path::new(home)
            .join(".local")
            .join("state")
            .join("quiver")
            .join("repl-history")
    })
}

/// The prompt of the interactive session.
///
/// The prompt is the one of the main mode, and the one of the debug mode while a
/// debug session runs. The prompt is painted in cyan, the way the reference
/// implementation paints it.
pub struct QuiverPrompt {
    /// The text of the prompt.
    text: String,
}

impl QuiverPrompt {
    /// Builds a prompt with the given text.
    ///
    /// # Examples
    ///
    /// ```
    /// use ruiver::terminal::QuiverPrompt;
    ///
    /// let prompt = QuiverPrompt::new("quiver> ");
    /// assert_eq!(prompt.text(), "quiver> ");
    /// ```
    pub fn new(text: impl Into<String>) -> Self {
        QuiverPrompt { text: text.into() }
    }

    /// The text of the prompt.
    ///
    /// # Examples
    ///
    /// ```
    /// use ruiver::terminal::QuiverPrompt;
    ///
    /// let prompt = QuiverPrompt::new("quiver-debug> ");
    /// assert_eq!(prompt.text(), "quiver-debug> ");
    /// ```
    pub fn text(&self) -> &str {
        &self.text
    }
}

impl Prompt for QuiverPrompt {
    fn render_prompt_left(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.text)
    }

    fn render_prompt_right(&self) -> Cow<'_, str> {
        Cow::Borrowed("")
    }

    fn render_prompt_indicator(&self, _mode: PromptEditMode) -> Cow<'_, str> {
        Cow::Borrowed("")
    }

    fn render_prompt_multiline_indicator(&self) -> Cow<'_, str> {
        Cow::Borrowed("")
    }

    fn render_prompt_history_search_indicator(
        &self,
        history_search: PromptHistorySearch,
    ) -> Cow<'_, str> {
        let prefix = match history_search.status {
            PromptHistorySearchStatus::Passing => "",
            PromptHistorySearchStatus::Failing => "failing ",
        };
        Cow::Owned(format!(
            "({}reverse-search: {}) ",
            prefix, history_search.term
        ))
    }

    fn get_prompt_color(&self) -> Color {
        Color::Cyan
    }
}

/// The highlighter of the interactive session.
///
/// The highlighter paints the line being edited with the spans the policy of
/// [`crate::highlighting`] finds. A session that does not paint leaves the line
/// alone.
pub struct QuiverHighlighter {
    /// Whether the line is painted at all.
    paints: bool,
}

impl QuiverHighlighter {
    /// Builds a highlighter.
    ///
    /// # Examples
    ///
    /// ```
    /// use ruiver::terminal::QuiverHighlighter;
    ///
    /// let highlighter = QuiverHighlighter::new(false);
    /// assert!(!highlighter.paints());
    /// ```
    pub fn new(paints: bool) -> Self {
        QuiverHighlighter { paints }
    }

    /// Whether the highlighter paints the line.
    ///
    /// # Examples
    ///
    /// ```
    /// use ruiver::terminal::QuiverHighlighter;
    ///
    /// assert!(QuiverHighlighter::new(true).paints());
    /// ```
    pub fn paints(&self) -> bool {
        self.paints
    }
}

impl Highlighter for QuiverHighlighter {
    fn highlight(&self, line: &str, _cursor: usize) -> StyledText {
        let mut text = StyledText::new();
        if !self.paints {
            text.push((Style::new(), line.to_string()));
            return text;
        }
        let mut position = 0;
        for span in highlight_spans(line) {
            if span.start > position {
                text.push((Style::new(), line[position..span.start].to_string()));
            }
            text.push((style_of(span.kind), line[span.start..span.end].to_string()));
            position = span.end;
        }
        if position < line.len() {
            text.push((Style::new(), line[position..].to_string()));
        }
        text
    }
}

/// The style a span is painted with.
///
/// The styles are the styles of the reference implementation: the command is
/// cyan, the comment is blue, the string is green, the keyword is magenta, and
/// the number is yellow.
fn style_of(kind: HighlightKind) -> Style {
    let color = match kind {
        HighlightKind::Command => Color::Cyan,
        HighlightKind::Comment => Color::Blue,
        HighlightKind::String => Color::Green,
        HighlightKind::Keyword => Color::Magenta,
        HighlightKind::Number => Color::Yellow,
    };
    Style::new().fg(color)
}

/// The completer of the interactive session.
///
/// The completer answers with the candidates of the policy of
/// [`crate::completion`], and it holds the symbols of the automaton of the
/// loaded program, which the session refreshes after every command that may
/// change them.
pub struct QuiverCompleter {
    /// The symbols of the automaton of the loaded program.
    symbols: Arc<Mutex<Vec<String>>>,
}

impl QuiverCompleter {
    /// Builds a completer over the symbols of the automaton of the program.
    ///
    /// # Examples
    ///
    /// ```
    /// use ruiver::terminal::QuiverCompleter;
    ///
    /// let completer = QuiverCompleter::new();
    /// assert!(completer.symbols().lock().expect("the lock is free").is_empty());
    /// ```
    pub fn new() -> Self {
        QuiverCompleter {
            symbols: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// The handle the session uses to refresh the symbols of the automaton of
    /// the program.
    ///
    /// # Examples
    ///
    /// ```
    /// use ruiver::terminal::QuiverCompleter;
    ///
    /// let completer = QuiverCompleter::new();
    /// let symbols = completer.symbols();
    /// symbols.lock().expect("the lock is free").push("a".to_string());
    /// assert_eq!(completer.symbols().lock().expect("the lock is free").len(), 1);
    /// ```
    pub fn symbols(&self) -> Arc<Mutex<Vec<String>>> {
        Arc::clone(&self.symbols)
    }
}

impl Default for QuiverCompleter {
    fn default() -> Self {
        Self::new()
    }
}

impl Completer for QuiverCompleter {
    fn complete(&mut self, line: &str, pos: usize) -> CompletionResult {
        let symbols = self
            .symbols
            .lock()
            .map(|symbols| symbols.clone())
            .unwrap_or_default();
        let completion = completion_at(line, pos, &symbols);
        let span = Span::new(pos.saturating_sub(completion.word.len()), pos);
        let suggestions: Vec<Suggestion> = match completion.lane {
            CompletionLane::File => file_candidates(&completion.word, span),
            _ => completion
                .candidates
                .iter()
                .map(|candidate| Suggestion {
                    value: candidate.value.clone(),
                    description: candidate.description.clone(),
                    span,
                    ..Suggestion::default()
                })
                .collect(),
        };
        CompletionResult::fresh(suggestions)
    }
}

/// The candidates of the completion of a file.
///
/// The names of the files are the business of the terminal: the candidates are
/// the entries of the directory the word names, and they are the ones whose
/// name starts with the last piece of the word. A directory carries a
/// separator at the end of its name, so that the completion of a file may go
/// on in the directory it names.
fn file_candidates(word: &str, span: Span) -> Vec<Suggestion> {
    let (directory, prefix) = match word.rfind('/') {
        Some(slash) => (&word[..slash + 1], &word[slash + 1..]),
        None => ("", word),
    };
    let path = if directory.is_empty() {
        PathBuf::from(".")
    } else {
        PathBuf::from(directory)
    };
    let Ok(entries) = std::fs::read_dir(path) else {
        return Vec::new();
    };
    let mut candidates: Vec<Suggestion> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with(prefix) {
                return None;
            }
            let is_directory = entry.file_type().is_ok_and(|kind| kind.is_dir());
            let separator = if is_directory { "/" } else { "" };
            Some(Suggestion {
                value: format!("{}{}{}", directory, name, separator),
                span,
                ..Suggestion::default()
            })
        })
        .collect();
    candidates.sort_by(|left, right| left.value.cmp(&right.value));
    candidates
}

/// Runs the interactive session over the terminal.
///
/// The session paints when the terminal says it can, and the choice of the user
/// overrides the terminal. The banner and the lines the session opens with are
/// printed before the first line is read.
pub fn run_repl_session(repl: &mut QuiverRepl, options: &ReplOptions) {
    let palette = Palette::new(session_paints(options));
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    if options.show_banner {
        for line in repl.banner() {
            let _ = writeln!(out, "{}", palette.paint(&line));
        }
    }
    for line in &options.opening {
        let _ = writeln!(out, "{}", palette.paint(line));
    }
    let _ = out.flush();

    if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        run_with_reedline(repl, options, &palette);
    } else {
        run_with_pipes(repl, options, &palette);
    }
}

/// Whether the session paints.
///
/// The decision is the one of the colour policy: the user may force the colours
/// on or off, and otherwise the terminal decides. The palette, the prompt and the
/// highlighter of the line being edited all read the same decision, so they
/// cannot disagree about it.
fn session_paints(options: &ReplOptions) -> bool {
    let terminal_paints =
        std::io::stdout().is_terminal() && std::env::var("TERM").ok() != Some("dumb".to_string());
    crate::colour::ColourPolicy::new(options.colour).paints(terminal_paints)
}

/// The history of the session.
///
/// The history is kept in a file, and the file is the one the options name. A
/// session that keeps no history has a history in memory alone.
fn build_history(options: &ReplOptions) -> Option<Box<dyn History>> {
    if options.no_history {
        return Some(Box::new(QuiverHistory::new(HISTORY_SIZE)));
    }
    let path = options
        .history_path
        .clone()
        .or_else(|| history_file_path(options.state_home.as_deref(), options.home.as_deref()))?;
    match QuiverHistory::with_file(HISTORY_SIZE, path) {
        Ok(history) => Some(Box::new(history)),
        // (an unwritable history file: the history of the session stays in
        //  memory, and the next run faces the same world)
        Err(_) => Some(Box::new(QuiverHistory::new(HISTORY_SIZE))),
    }
}

/// Runs the session over a terminal, with the line editing of the library.
///
/// The session reads the lines with the line editor, and the completion, the
/// highlighting and the history are the ones of the terminal layer.
fn run_with_reedline(repl: &mut QuiverRepl, options: &ReplOptions, palette: &Palette) {
    let completer = QuiverCompleter::new();
    let symbols = completer.symbols();
    if let Ok(mut held) = symbols.lock() {
        *held = repl.session().symbols().to_vec();
    }

    // The tab key opens the menu of the completion, the way the line editors
    // do: the menu of the completion is the one of the engine, and the tab key
    // falls back to the cycling of the menu when there is no candidate.
    let mut keybindings = default_emacs_keybindings();
    keybindings.add_binding(
        KeyModifiers::NONE,
        KeyCode::Tab,
        ReedlineEvent::UntilFound(vec![
            ReedlineEvent::Menu("completion_menu".to_string()),
            ReedlineEvent::MenuNext,
        ]),
    );

    let mut engine = Reedline::create()
        .with_completer(Box::new(completer))
        .with_highlighter(Box::new(QuiverHighlighter::new(palette.enabled())))
        .with_menu(reedline::ReedlineMenu::EngineCompleter(Box::new(
            reedline::ColumnarMenu::default().with_name("completion_menu"),
        )))
        .with_quick_completions(true)
        .with_partial_completions(true)
        .with_edit_mode(Box::new(Emacs::new(keybindings)));
    if let Some(history) = build_history(options) {
        engine = engine.with_history(history);
    }

    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    loop {
        let prompt = QuiverPrompt::new(repl.prompt());
        let signal = match engine.read_line(&prompt) {
            Ok(signal) => signal,
            // (the terminal is gone: the session ends with it)
            Err(_) => break,
        };
        let line = match signal {
            Signal::Success(line) => line,
            // (Ctrl-C: the line dies, and the prompt is fresh)
            Signal::CtrlC(_) => continue,
            // (Ctrl-D: the session ends)
            _ => break,
        };
        let finished = answer(repl, &line, palette, &mut out);
        if let Ok(mut held) = symbols.lock() {
            *held = repl.session().symbols().to_vec();
        }
        if finished {
            break;
        }
    }
    // The history is written when the session ends, so that the next session
    // starts with the lines of this one.
    let _ = engine.sync_history();
}

/// Runs the session over pipes.
///
/// The lines are read as they are, and the prompt is printed before every one of
/// them, the way the reference implementation prints it. The history of the
/// session is kept in the file, and not in memory alone.
fn run_with_pipes(repl: &mut QuiverRepl, options: &ReplOptions, palette: &Palette) {
    let mut history = build_history(options);
    let stdin = std::io::stdin();
    let mut input = stdin.lock().lines();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    loop {
        let _ = write!(out, "{}", palette.paint_prompt(repl.prompt()));
        let _ = out.flush();
        let line = match input.next() {
            None => break,
            Some(Err(_)) => break,
            Some(Ok(line)) => line,
        };
        if let Some(history) = history.as_mut() {
            let _ = history.save(HistoryItem::from_command_line(line.clone()));
        }
        let finished = answer(repl, &line, palette, &mut out);
        if finished {
            break;
        }
    }
    // The history is written when the session ends, so that the next session
    // starts with the lines of this one.
    if let Some(history) = history.as_mut() {
        let _ = history.sync();
    }
}

/// Runs one line of the session and prints the lines it answers with.
///
/// The answer tells whether the session goes on.
fn answer(repl: &mut QuiverRepl, line: &str, palette: &Palette, out: &mut impl Write) -> bool {
    let result: ReplResult = repl.execute(line);
    for report in result.lines() {
        let _ = writeln!(out, "{}", palette.paint(report));
    }
    let _ = out.flush();
    result.finished()
}
