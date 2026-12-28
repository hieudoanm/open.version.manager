use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ovm_core::{OpenVmPaths, ProjectConfig, Registry, ResolutionSource, UserConfig, resolve};

use crate::fetch::RemoteVersion;
use crate::report::{self, DoctorReport};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolRow {
    pub name: String,
    pub executables: Vec<String>,
    pub resolved: Option<String>,
    pub req: Option<String>,
    pub source: &'static str,
    pub installed: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub rows: Vec<ToolRow>,
    pub ovm_home: PathBuf,
    pub cwd: PathBuf,
    pub project_config: Option<PathBuf>,
    pub lock_file: PathBuf,
    pub doctor: DoctorReport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Tools,
    Versions,
    Remote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteFilter {
    Stable,
    All,
    Compatible,
}

impl RemoteFilter {
    pub fn next(self) -> Self {
        match self {
            Self::Stable => Self::All,
            Self::All => Self::Compatible,
            Self::Compatible => Self::Stable,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::All => "all",
            Self::Compatible => "compatible",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Search,
    Install {
        tool: String,
    },
    ConfirmInstall {
        tool: String,
        req: String,
        resolved: String,
        target: PathBuf,
    },
    ConfirmUninstall {
        tool: String,
        version: String,
    },
    ConfirmBulkUninstall {
        items: Vec<(String, String)>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    Install { tool: String, req: String },
    ResolveInstall { tool: String, req: String },
    Uninstall { tool: String, version: String },
    UninstallMany { items: Vec<(String, String)> },
    Remote { tool: String },
}

#[derive(Clone, Debug)]
pub enum JobMessage {
    Progress(String),
    Completed {
        job: Job,
        result: Result<String, String>,
        cancelled: bool,
    },
    Remote {
        tool: String,
        result: Result<Vec<RemoteVersion>, String>,
    },
    InstallPlan {
        tool: String,
        req: String,
        result: Result<(String, PathBuf), String>,
    },
}

pub struct App {
    pub paths: OpenVmPaths,
    pub cwd: PathBuf,
    pub snapshot: Snapshot,
    pub focus: Focus,
    pub tool_cursor: usize,
    pub version_cursor: usize,
    pub remote_cursor: usize,
    pub status: String,
    pub input: String,
    pub mode: InputMode,
    pub busy: Option<String>,
    pub should_quit: bool,
    pub filter: String,
    pub remote_for: Option<String>,
    pub remote_versions: Vec<RemoteVersion>,
    pub remote_error: Option<String>,
    pub remote_filter: RemoteFilter,
    pub show_doctor: bool,
    pub show_log: bool,
    pub log_scroll: usize,
    pub marked: BTreeSet<(String, String)>,
    pub operation_log: Vec<String>,
    pub cancel_token: Option<Arc<AtomicBool>>,
}

impl App {
    pub fn new(paths: OpenVmPaths, cwd: PathBuf) -> Self {
        let snapshot = load_snapshot(&paths, &cwd);
        let version_cursor = snapshot.rows.first().map_or(0, preferred_version_cursor);
        Self {
            paths,
            cwd,
            snapshot,
            focus: Focus::Tools,
            tool_cursor: 0,
            version_cursor,
            remote_cursor: 0,
            status: "ready".to_string(),
            input: String::new(),
            mode: InputMode::Normal,
            busy: None,
            should_quit: false,
            filter: String::new(),
            remote_for: None,
            remote_versions: Vec::new(),
            remote_error: None,
            remote_filter: RemoteFilter::Stable,
            show_doctor: false,
            show_log: false,
            log_scroll: 0,
            marked: BTreeSet::new(),
            operation_log: Vec::new(),
            cancel_token: None,
        }
    }

    pub fn refresh(&mut self) {
        let tool = self.selected_row().map(|row| row.name.clone());
        let version = self.selected_version().map(str::to_string);
        self.snapshot = load_snapshot(&self.paths, &self.cwd);
        if let Some(tool) = tool
            && let Some(index) = self
                .visible_indices()
                .into_iter()
                .position(|index| self.snapshot.rows[index].name == tool)
        {
            self.tool_cursor = index;
        }
        self.clamp_tool_cursor();
        if let Some(row) = self.selected_row() {
            self.version_cursor = version
                .and_then(|version| row.installed.iter().position(|v| v == &version))
                .unwrap_or_else(|| preferred_version_cursor(row));
        } else {
            self.version_cursor = 0;
        }
        self.prune_marks();
    }

    pub fn visible_indices(&self) -> Vec<usize> {
        let needle = self.filter.to_lowercase();
        self.snapshot
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                needle.is_empty()
                    || row.name.to_lowercase().contains(&needle)
                    || row
                        .executables
                        .iter()
                        .any(|executable| executable.to_lowercase().contains(&needle))
                    || row.source.to_lowercase().contains(&needle)
                    || row
                        .resolved
                        .as_deref()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&needle)
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn selected_row(&self) -> Option<&ToolRow> {
        let index = self.visible_indices().get(self.tool_cursor).copied()?;
        self.snapshot.rows.get(index)
    }

    pub fn selected_version(&self) -> Option<&str> {
        self.selected_row()
            .and_then(|row| row.installed.get(self.version_cursor))
            .map(String::as_str)
    }

    pub fn filtered_remote_versions(&self) -> Vec<&RemoteVersion> {
        let requirement = self.selected_row().and_then(|row| row.req.as_deref());
        self.remote_versions
            .iter()
            .filter(|version| match self.remote_filter {
                RemoteFilter::All => true,
                RemoteFilter::Stable => !version.prerelease,
                RemoteFilter::Compatible => requirement.is_some_and(|req| {
                    ovm_core::Version::parse(&version.version)
                        .is_ok_and(|version| version.satisfies(req))
                }),
            })
            .collect()
    }

    pub fn selected_remote_version(&self) -> Option<&str> {
        self.filtered_remote_versions()
            .get(self.remote_cursor)
            .map(|version| version.version.as_str())
    }

    pub fn move_tool_down(&mut self) {
        let len = self.visible_indices().len();
        if len > 0 {
            self.tool_cursor = (self.tool_cursor + 1).min(len - 1);
            self.reset_version_cursor();
        }
    }

    pub fn move_tool_up(&mut self) {
        self.tool_cursor = self.tool_cursor.saturating_sub(1);
        self.reset_version_cursor();
    }

    pub fn move_version_down(&mut self) {
        if let Some(row) = self.selected_row()
            && !row.installed.is_empty()
        {
            self.version_cursor = (self.version_cursor + 1).min(row.installed.len() - 1);
        }
    }

    pub fn move_version_up(&mut self) {
        self.version_cursor = self.version_cursor.saturating_sub(1);
    }

    pub fn move_remote_down(&mut self) {
        let len = self.filtered_remote_versions().len();
        if len > 0 {
            self.remote_cursor = (self.remote_cursor + 1).min(len - 1);
        }
    }

    pub fn move_remote_up(&mut self) {
        self.remote_cursor = self.remote_cursor.saturating_sub(1);
    }

    pub fn toggle_focus(&mut self) {
        self.focus = match self.focus {
            Focus::Tools => Focus::Versions,
            Focus::Versions => Focus::Remote,
            Focus::Remote => Focus::Tools,
        };
    }

    pub fn cycle_remote_filter(&mut self) {
        self.remote_filter = self.remote_filter.next();
        self.remote_cursor = 0;
        self.status = format!("remote filter: {}", self.remote_filter.label());
    }

    pub fn set_remote(&mut self, tool: String, versions: Vec<RemoteVersion>) {
        self.remote_for = Some(tool);
        self.remote_versions = versions;
        self.remote_error = None;
        self.remote_cursor = 0;
    }

    pub fn set_remote_error(&mut self, tool: String, error: String) {
        self.remote_for = Some(tool);
        self.remote_versions.clear();
        self.remote_error = Some(error);
        self.remote_cursor = 0;
    }

    pub fn toggle_mark(&mut self) -> Result<String, String> {
        let (tool, version) = self.selected_tool_version()?;
        let key = (tool.clone(), version.clone());
        if self.marked.insert(key.clone()) {
            Ok(format!("marked {tool}@{version}"))
        } else {
            self.marked.remove(&key);
            Ok(format!("unmarked {tool}@{version}"))
        }
    }

    pub fn clear_marks(&mut self) {
        self.marked.clear();
    }

    pub fn request_cancel(&mut self) {
        if let Some(token) = &self.cancel_token {
            token.store(true, Ordering::Relaxed);
            crate::fetch::request_cancellation();
            self.log(
                "cancellation requested; attempting to terminate the active subprocess".into(),
            );
            self.status = "cancellation requested".to_string();
        } else {
            self.status = "no operation is running".to_string();
        }
    }

    pub fn log(&mut self, message: String) {
        self.operation_log.push(message);
        self.log_scroll = 0;
        if self.operation_log.len() > 100 {
            let excess = self.operation_log.len() - 100;
            self.operation_log.drain(..excess);
        }
    }

    pub fn toggle_log(&mut self) {
        self.show_log = !self.show_log;
        if self.show_log {
            self.show_doctor = false;
            self.log_scroll = 0;
        }
    }

    pub fn scroll_log_up(&mut self) {
        let max = self.operation_log.len().saturating_sub(1);
        self.log_scroll = (self.log_scroll + 1).min(max);
    }

    pub fn scroll_log_down(&mut self) {
        self.log_scroll = self.log_scroll.saturating_sub(1);
    }

    pub fn use_selected_as_user_default(&mut self) -> Result<String, String> {
        let (tool, version) = self.selected_tool_version()?;
        let mut config = UserConfig::load(&self.paths.config_file())
            .map_err(|error| format!("read user config: {error}"))?;
        config.set(&tool, &version);
        config
            .save(&self.paths.config_file())
            .map_err(|error| format!("write user config: {error}"))?;
        self.refresh();
        Ok(format!("set {tool} = \"{version}\" (user default)"))
    }

    pub fn pin_selected_to_project(&mut self) -> Result<String, String> {
        let (tool, version) = self.selected_tool_version()?;
        let target = self.cwd.join(".ovm.toml");
        let mut doc = if target.is_file() {
            std::fs::read_to_string(&target)
                .ok()
                .and_then(|text| toml::from_str::<toml::Table>(&text).ok())
                .unwrap_or_default()
        } else {
            toml::Table::new()
        };
        doc.entry("tools")
            .or_insert_with(|| toml::Value::Table(toml::Table::new()))
            .as_table_mut()
            .ok_or_else(|| "`.ovm.toml` has a non-table `tools` key".to_string())?
            .insert(tool.clone(), toml::Value::String(version.clone()));
        let text = toml::to_string_pretty(&doc).map_err(|error| error.to_string())?;
        std::fs::write(&target, text)
            .map_err(|error| format!("write {}: {error}", target.display()))?;
        self.refresh();
        Ok(format!("pinned {tool} = \"{version}\" in .ovm.toml"))
    }

    fn selected_tool_version(&self) -> Result<(String, String), String> {
        let row = self
            .selected_row()
            .ok_or_else(|| "no tool selected".to_string())?;
        let version = row
            .installed
            .get(self.version_cursor)
            .ok_or_else(|| format!("{} has no installed versions", row.name))?;
        Ok((row.name.clone(), version.clone()))
    }

    fn reset_version_cursor(&mut self) {
        self.version_cursor = self.selected_row().map_or(0, preferred_version_cursor);
    }

    fn clamp_tool_cursor(&mut self) {
        let len = self.visible_indices().len();
        if len == 0 {
            self.tool_cursor = 0;
        } else {
            self.tool_cursor = self.tool_cursor.min(len - 1);
        }
    }

    fn prune_marks(&mut self) {
        let installed: BTreeSet<(String, String)> = self
            .snapshot
            .rows
            .iter()
            .flat_map(|row| {
                row.installed
                    .iter()
                    .map(|version| (row.name.clone(), version.clone()))
                    .collect::<Vec<_>>()
            })
            .collect();
        self.marked.retain(|key| installed.contains(key));
    }
}

pub fn load_snapshot(paths: &OpenVmPaths, cwd: &Path) -> Snapshot {
    let registry = Registry::load_dir(&paths.plugins_dir()).unwrap_or_default();
    let project = ProjectConfig::discover(cwd).unwrap_or_default();
    let user = UserConfig::load(&paths.config_file()).unwrap_or_default();

    let mut tools: Vec<String> = registry.names().map(str::to_string).collect();
    for pin in &project.pins {
        if !tools.contains(&pin.tool) {
            tools.push(pin.tool.clone());
        }
    }
    for tool in user.tools.keys() {
        if !tools.contains(tool) {
            tools.push(tool.clone());
        }
    }
    tools.sort();
    tools.dedup();

    Snapshot {
        rows: tools
            .iter()
            .map(|tool| row_for(paths, &registry, tool, cwd))
            .collect(),
        ovm_home: paths.root.clone(),
        cwd: cwd.to_path_buf(),
        project_config: project.path.clone(),
        lock_file: paths.lock_file(cwd),
        doctor: report::doctor(paths, &registry),
    }
}

pub fn installed_versions(paths: &OpenVmPaths, tool: &str) -> Vec<String> {
    report::installed_versions(paths, tool)
}

fn row_for(paths: &OpenVmPaths, registry: &Registry, tool: &str, cwd: &Path) -> ToolRow {
    let plugin = registry.find(tool);
    let canonical = plugin
        .map(|plugin| plugin.name.clone())
        .unwrap_or_else(|| tool.to_string());
    let available = installed_versions(paths, &canonical);
    let (resolved, req, source) = match resolve(paths, registry, &canonical, cwd, &available) {
        Ok(resolution) => (
            Some(resolution.version),
            Some(resolution.req),
            source_name(&resolution.source),
        ),
        Err(_) => (None, None, "unpinned"),
    };
    ToolRow {
        name: canonical,
        executables: plugin
            .map(|plugin| plugin.executables.clone())
            .unwrap_or_default(),
        resolved,
        req,
        source,
        installed: available,
    }
}

fn preferred_version_cursor(row: &ToolRow) -> usize {
    row.resolved
        .as_ref()
        .and_then(|resolved| row.installed.iter().position(|v| v == resolved))
        .unwrap_or_else(|| row.installed.len().saturating_sub(1))
}

fn source_name(source: &ResolutionSource) -> &'static str {
    match source {
        ResolutionSource::Project => "project",
        ResolutionSource::User => "user",
        ResolutionSource::Explicit => "explicit",
        ResolutionSource::Installed => "installed",
    }
}
