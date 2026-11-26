// SPDX-License-Identifier: GPL-3.0-or-later

//! The history of the interactive session.
//!
//! The history is the list of the lines the session has read, and it outlives
//! the session: it is kept in a file, and the next session starts with the
//! lines of the previous one.
//!
//! The module owns the policy of the history, which is the policy of the
//! reference implementation:
//!
//! - a line that repeats the last line of the history is not added again;
//! - a blank line is not added;
//! - a line that begins with a space is not added;
//! - the history of the session keeps [`HISTORY_SIZE`] entries in memory, and
//!   the file keeps [`HISTORY_FILE_SIZE`] entries.
//!
//! The file has the format of the reference implementation: every line holds
//! the time the line was entered, in milliseconds since the epoch, a colon and
//! the line itself. A file of the reference implementation is therefore read
//! by this one, and the other way around.

use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use reedline::{
    CommandLineSearch, History, HistoryItem, HistoryItemId, HistorySessionId, HistoryTimestamp,
    ReedlineError, ReedlineErrorVariants, Result as ReedlineResult, SearchDirection, SearchFilter,
    SearchQuery,
};

/// The number of entries the history of a session keeps in memory.
pub const HISTORY_SIZE: usize = 5_000;

/// The number of entries the history file of a session keeps.
pub const HISTORY_FILE_SIZE: usize = 10_000;

/// The separator between the time of an entry and the line of the entry.
const SEPARATOR: char = ':';

/// An entry of the history: the line and the time it was entered.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    /// The time the line was entered, in milliseconds since the epoch.
    timestamp: u64,

    /// The line itself.
    line: String,
}

/// The history of the interactive session.
///
/// The history is the list of the lines the session has read. It is kept in
/// memory while the session runs, and it is written to a file when the session
/// ends, so that the next session starts with the lines of the previous one.
///
/// # Examples
///
/// ```
/// use quiver_rs::history::QuiverHistory;
///
/// let mut history = QuiverHistory::new(10);
/// history.save_line(":rules");
/// assert_eq!(history.len(), 1);
/// ```
pub struct QuiverHistory {
    /// The entries of the history, the oldest first.
    entries: VecDeque<Entry>,

    /// The file the history is kept in, when it has one.
    file: Option<PathBuf>,

    /// The number of entries the history keeps in memory.
    capacity: usize,

    /// The number of entries the file keeps.
    file_capacity: usize,
}

impl QuiverHistory {
    /// Builds a history that keeps no file.
    ///
    /// The history keeps `capacity` entries in memory, and the oldest entry
    /// falls off the list when the list is full.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::history::QuiverHistory;
    ///
    /// let history = QuiverHistory::new(10);
    /// assert_eq!(history.len(), 0);
    /// ```
    pub fn new(capacity: usize) -> Self {
        QuiverHistory {
            entries: VecDeque::new(),
            file: None,
            capacity,
            file_capacity: HISTORY_FILE_SIZE,
        }
    }

    /// Builds a history that is kept in a file.
    ///
    /// The file is read when the history is built, so that the lines of the
    /// previous session are there from the start, and it is written when the
    /// history is dropped.
    ///
    /// The directory of the file is created when it is missing.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use quiver_rs::history::QuiverHistory;
    /// use std::path::PathBuf;
    ///
    /// let history = QuiverHistory::with_file(10, PathBuf::from("/tmp/quiver-history"));
    /// assert!(history.is_ok());
    /// ```
    pub fn with_file(capacity: usize, file: PathBuf) -> std::io::Result<Self> {
        let mut history = QuiverHistory {
            entries: VecDeque::new(),
            file: Some(file.clone()),
            capacity,
            file_capacity: HISTORY_FILE_SIZE,
        };
        history.load_file(&file)?;
        Ok(history)
    }

    /// The path of the file the history is kept in.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::history::QuiverHistory;
    /// use std::path::{Path, PathBuf};
    ///
    /// let history = QuiverHistory::with_file(10, PathBuf::from("/tmp/quiver-history"))
    ///     .expect("the file is there");
    /// assert_eq!(history.path(), Some(Path::new("/tmp/quiver-history")));
    /// ```
    pub fn path(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// The lines of the history, the oldest first.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::history::QuiverHistory;
    ///
    /// let mut history = QuiverHistory::new(10);
    /// history.save_line(":rules");
    /// assert_eq!(history.lines(), vec![":rules".to_string()]);
    /// ```
    pub fn lines(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|entry| entry.line.clone())
            .collect()
    }

    /// The number of lines the history holds.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::history::QuiverHistory;
    ///
    /// let mut history = QuiverHistory::new(10);
    /// assert_eq!(history.len(), 0);
    /// history.save_line(":rules");
    /// assert_eq!(history.len(), 1);
    /// ```
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the history holds no line.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::history::QuiverHistory;
    ///
    /// assert!(QuiverHistory::new(10).is_empty());
    /// ```
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Adds a line to the history, and answers whether the history took it.
    ///
    /// The line is taken when the policy of the history accepts it: a blank
    /// line, a line that begins with a space and a line that repeats the last
    /// line of the history are refused.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::history::QuiverHistory;
    ///
    /// let mut history = QuiverHistory::new(10);
    /// assert!(history.save_line(":rules"));
    /// assert!(!history.save_line(":rules"));
    /// ```
    pub fn save_line(&mut self, line: &str) -> bool {
        if !self.accepts(line) {
            return false;
        }
        self.push(Self::now(), line.to_string());
        true
    }

    /// Writes the history to its file.
    ///
    /// The function answers the error of the write, and a history that has no
    /// file writes nothing.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use quiver_rs::history::QuiverHistory;
    /// use std::path::PathBuf;
    ///
    /// let mut history = QuiverHistory::with_file(10, PathBuf::from("/tmp/quiver-history"))
    ///     .expect("the history is there");
    /// history.save_line(":rules");
    /// history.write_to_disk().expect("the file is written");
    /// ```
    pub fn write_to_disk(&mut self) -> std::io::Result<()> {
        self.sync()
    }

    /// Whether the history takes a line.
    ///
    /// The policy of the history is the policy of the reference implementation:
    /// a blank line is refused, a line that begins with a space is refused, and
    /// a line that repeats the last line of the history is refused.
    ///
    /// # Examples
    ///
    /// ```
    /// use quiver_rs::history::QuiverHistory;
    ///
    /// let mut history = QuiverHistory::new(10);
    /// assert!(history.accepts(":rules"));
    /// assert!(!history.accepts("   "));
    /// assert!(!history.accepts(" :rules"));
    /// history.save_line(":rules");
    /// assert!(!history.accepts(":rules"));
    /// history.save_line(":quit");
    /// assert!(history.accepts(":rules"));
    /// ```
    pub fn accepts(&self, line: &str) -> bool {
        if line.trim().is_empty() {
            return false;
        }
        if line.starts_with(' ') {
            return false;
        }
        match self.entries.back() {
            Some(last) => last.line != line,
            None => true,
        }
    }

    /// Reads the file of the history and adds its lines to the history.
    ///
    /// The lines of the file are read one by one, and the lines the policy
    /// refuses are left out.
    fn load_file(&mut self, file: &Path) -> std::io::Result<()> {
        if let Some(directory) = file.parent()
            && !directory.as_os_str().is_empty()
        {
            std::fs::create_dir_all(directory)?;
        }
        let Ok(handle) = File::open(file) else {
            // (no history file yet: the history starts empty)
            return Ok(());
        };
        for line in BufReader::new(handle).lines() {
            let Ok(line) = line else {
                break;
            };
            let (timestamp, text) = parse_entry(&line);
            // A line that carries no time is taken as if it had just been
            // entered, the way the reference implementation takes it.
            let timestamp = if timestamp == 0 {
                Self::now()
            } else {
                timestamp
            };
            self.push(timestamp, text);
        }
        Ok(())
    }

    /// Adds a line to the history, and forgets the oldest one when the history
    /// is full.
    fn push(&mut self, timestamp: u64, line: String) {
        if !self.accepts(&line) {
            return;
        }
        if self.capacity == 0 {
            return;
        }
        while self.entries.len() >= self.capacity {
            self.entries.pop_front();
        }
        self.entries.push_back(Entry { timestamp, line });
    }

    /// The time the line was entered, in milliseconds since the epoch.
    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis() as u64)
            .unwrap_or(0)
    }

    /// The item of an entry, with the identifier the history gives it.
    fn item(&self, index: usize, entry: &Entry) -> HistoryItem {
        HistoryItem {
            id: Some(HistoryItemId::new(index as i64)),
            start_timestamp: Some(HistoryTimestamp::from_millis(entry.timestamp as i64)),
            command_line: entry.line.clone(),
            session_id: None,
            hostname: None,
            cwd: None,
            duration: None,
            exit_status: None,
            more_info: None,
        }
    }
}

/// The time of an entry and the line of the entry.
///
/// The file of the history holds one entry per line, and every entry is the
/// time of the line, a colon and the line itself. A line that does not begin
/// with a time is taken as the line itself, so that a file of another shape
/// is still read.
///
/// # Examples
///
/// ```
/// use quiver_rs::history::parse_entry;
///
/// let (timestamp, line) = parse_entry("1700000000000::rules");
/// assert_eq!(timestamp, 1_700_000_000_000);
/// assert_eq!(line, ":rules");
/// ```
pub fn parse_entry(line: &str) -> (u64, String) {
    match line.split_once(SEPARATOR) {
        Some((timestamp, text)) => match timestamp.parse::<u64>() {
            Ok(timestamp) => (timestamp, text.to_string()),
            Err(_) => (0, line.to_string()),
        },
        None => (0, line.to_string()),
    }
}

impl History for QuiverHistory {
    fn save(&mut self, item: HistoryItem) -> ReedlineResult<HistoryItem> {
        let timestamp = item
            .start_timestamp
            .map(|timestamp| timestamp.to_millis().max(0) as u64)
            .unwrap_or_else(Self::now);
        if !self.accepts(&item.command_line) {
            // (the line is not added: the history keeps what it has)
            return Ok(item);
        }
        self.push(timestamp, item.command_line.clone());
        let index = self.entries.len().saturating_sub(1);
        let entry = self
            .entries
            .back()
            .expect("the line was just added")
            .clone();
        Ok(self.item(index, &entry))
    }

    fn load(&self, id: HistoryItemId) -> ReedlineResult<HistoryItem> {
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        let entry = self.entries.get(index).ok_or(ReedlineError(
            ReedlineErrorVariants::OtherHistoryError("Item does not exist"),
        ))?;
        Ok(self.item(index, entry))
    }

    fn count(&self, query: SearchQuery) -> ReedlineResult<i64> {
        Ok(self.search(query)?.len() as i64)
    }

    fn search(&self, query: SearchQuery) -> ReedlineResult<Vec<HistoryItem>> {
        let mut results: Vec<HistoryItem> = Vec::new();
        for (index, entry) in self.entries.iter().enumerate() {
            let id = index as i64;
            if let Some(start) = query.start_id
                && id <= start.0
            {
                continue;
            }
            if let Some(end) = query.end_id
                && id >= end.0
            {
                continue;
            }
            if let Some(start) = query.start_time
                && entry.timestamp < start.to_millis().max(0) as u64
            {
                continue;
            }
            if let Some(end) = query.end_time
                && entry.timestamp > end.to_millis().max(0) as u64
            {
                continue;
            }
            if !matches_filter(&query.filter, &entry.line) {
                continue;
            }
            results.push(self.item(index, entry));
        }
        if matches!(query.direction, SearchDirection::Backward) {
            results.reverse();
        }
        if let Some(limit) = query.limit {
            results.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        }
        Ok(results)
    }

    fn update(
        &mut self,
        _id: HistoryItemId,
        _updater: &dyn Fn(HistoryItem) -> HistoryItem,
    ) -> ReedlineResult<()> {
        Err(ReedlineError(
            ReedlineErrorVariants::HistoryFeatureUnsupported {
                history: "QuiverHistory",
                feature: "updating entries",
            },
        ))
    }

    fn clear(&mut self) -> ReedlineResult<()> {
        self.entries.clear();
        if let Some(file) = &self.file
            && file.exists()
        {
            std::fs::remove_file(file)
                .map_err(|error| ReedlineError(ReedlineErrorVariants::IOError(error)))?;
        }
        Ok(())
    }

    fn delete(&mut self, _id: HistoryItemId) -> ReedlineResult<()> {
        Err(ReedlineError(
            ReedlineErrorVariants::HistoryFeatureUnsupported {
                history: "QuiverHistory",
                feature: "removing entries",
            },
        ))
    }

    fn sync(&mut self) -> std::io::Result<()> {
        let Some(file) = self.file.clone() else {
            return Ok(());
        };
        if let Some(directory) = file.parent()
            && !directory.as_os_str().is_empty()
        {
            std::fs::create_dir_all(directory)?;
        }
        let handle = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&file)?;
        let mut writer = BufWriter::new(handle);
        let start = self.entries.len().saturating_sub(self.file_capacity);
        for entry in self.entries.iter().skip(start) {
            writeln!(writer, "{}{}{}", entry.timestamp, SEPARATOR, entry.line)?;
        }
        writer.flush()
    }

    fn session(&self) -> Option<HistorySessionId> {
        None
    }
}

/// Whether an entry of the history matches the filter of a query.
///
/// The filter knows the text of the line: the line may begin with it, hold it
/// or be it.
///
/// The filter of the reference implementation also names the line the cursor
/// stands on, so that the navigation skips it. The history holds no duplicate
/// line, and the navigation skips the entries the cursor already passed by
/// their identifier, so the filter needs no such rule here.
fn matches_filter(filter: &SearchFilter, line: &str) -> bool {
    match &filter.command_line {
        Some(CommandLineSearch::Prefix(prefix)) => line.starts_with(prefix),
        Some(CommandLineSearch::Substring(substring)) => line.contains(substring),
        Some(CommandLineSearch::Exact(exact)) => line == exact,
        None => true,
    }
}

impl Drop for QuiverHistory {
    fn drop(&mut self) {
        // (the history is written when it dies, so that the next session
        //  starts with the lines of this one)
        let _ = self.sync();
    }
}
