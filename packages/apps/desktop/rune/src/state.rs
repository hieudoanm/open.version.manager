use std::path::PathBuf;

use rune::{AppHandle, TextEdit};

use crate::actions::Job;
use crate::data::{self, Snapshot, ToolRow};

/// A finished background operation, newest last.
pub struct OperationRecord {
    pub label: String,
    pub outcome: String,
    pub ok: bool,
}

pub struct State {
    pub snapshot: Snapshot,
    /// Currently selected tool in the sidebar.
    pub selected: Option<String>,
    /// Version requirement input for install/use actions.
    pub req: TextEdit,
    /// Remote versions fetched on demand for the selected tool.
    pub remote: Vec<String>,
    /// Remote list belongs to this tool (guards stale worker results).
    pub remote_for: Option<String>,
    /// Label of the in-flight background action, if any.
    pub busy: Option<String>,
    /// Jobs waiting for the active operation to finish, oldest first.
    pub queue: Vec<Job>,
    /// Latest byte-level or stage progress for the active operation.
    pub progress: Option<String>,
    /// Cancellation has been requested for the active operation.
    pub cancelling: bool,
    /// Finished operations, newest last, capped at 20.
    pub operations: Vec<OperationRecord>,
    /// Whether the detail pane shows filesystem/PATH diagnostics.
    pub show_doctor: bool,
    pub status: String,
    /// Light/dark override; `System` follows the OS appearance.
    pub theme: ThemeMode,
    pub handle: Option<AppHandle<State>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl ThemeMode {
    /// `RUNE_THEME=light|dark|system` overrides the OS appearance (used by e2e).
    pub fn from_env() -> Self {
        match std::env::var("RUNE_THEME").as_deref() {
            Ok("light") => Self::Light,
            Ok("dark") => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn effective(self, system_dark: bool) -> bool {
        match self {
            Self::System => system_dark,
            Self::Light => false,
            Self::Dark => true,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Auto",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new(None)
    }
}

impl State {
    pub fn new(handle: Option<AppHandle<State>>) -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let mut state = Self {
            snapshot: data::load_snapshot(&cwd),
            selected: None,
            req: TextEdit::default(),
            remote: Vec::new(),
            remote_for: None,
            busy: None,
            queue: Vec::new(),
            progress: None,
            cancelling: false,
            operations: Vec::new(),
            show_doctor: false,
            status: String::new(),
            theme: ThemeMode::from_env(),
            handle,
        };
        if let Some(first) = state.snapshot.rows.first() {
            state.select(first.name.clone());
        }
        state
    }

    /// Re-read `~/.ovm` state; keeps the current selection and req text.
    pub fn refresh(&mut self) {
        let cwd = self.snapshot.cwd.clone();
        self.snapshot = data::load_snapshot(&cwd);
        if let Some(selected) = self.selected.clone() {
            if !self.snapshot.rows.iter().any(|row| row.name == selected) {
                self.selected = self.snapshot.rows.first().map(|row| row.name.clone());
            }
        }
    }

    pub fn select(&mut self, name: String) {
        self.selected = Some(name.clone());
        self.remote.clear();
        self.remote_for = None;
        self.req.text = self
            .snapshot
            .rows
            .iter()
            .find(|row| row.name == name)
            .and_then(|row| row.req.clone())
            .unwrap_or_default();
    }

    /// Record a finished operation, keeping at most 20 entries.
    pub fn record_operation(&mut self, label: String, outcome: String, ok: bool) {
        self.operations.push(OperationRecord { label, outcome, ok });
        if self.operations.len() > 20 {
            let excess = self.operations.len() - 20;
            self.operations.drain(..excess);
        }
    }

    pub fn selected_row(&self) -> Option<&ToolRow> {
        let name = self.selected.as_deref()?;
        self.snapshot.rows.iter().find(|row| row.name == name)
    }
}
