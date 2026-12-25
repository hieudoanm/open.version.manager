use std::path::{Path, PathBuf};

use ovm_core::{OpenVmPaths, ProjectConfig, Registry, ResolutionSource, UserConfig, resolve};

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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Tools,
    Versions,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Install { tool: String },
    ConfirmUninstall { tool: String, version: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    Install { tool: String, req: String },
    Uninstall { tool: String, version: String },
}

pub struct App {
    pub paths: OpenVmPaths,
    pub cwd: PathBuf,
    pub snapshot: Snapshot,
    pub focus: Focus,
    pub tool_cursor: usize,
    pub version_cursor: usize,
    pub status: String,
    pub input: String,
    pub mode: InputMode,
    pub busy: Option<String>,
    pub should_quit: bool,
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
            status: "ready".to_string(),
            input: String::new(),
            mode: InputMode::Normal,
            busy: None,
            should_quit: false,
        }
    }

    pub fn refresh(&mut self) {
        let tool = self.selected_row().map(|row| row.name.clone());
        let version = self.selected_version().map(str::to_string);
        self.snapshot = load_snapshot(&self.paths, &self.cwd);
        if let Some(tool) = tool
            && let Some(index) = self.snapshot.rows.iter().position(|row| row.name == tool)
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
    }

    pub fn selected_row(&self) -> Option<&ToolRow> {
        self.snapshot.rows.get(self.tool_cursor)
    }

    pub fn selected_version(&self) -> Option<&str> {
        self.selected_row()
            .and_then(|row| row.installed.get(self.version_cursor))
            .map(String::as_str)
    }

    pub fn move_tool_down(&mut self) {
        if !self.snapshot.rows.is_empty() {
            self.tool_cursor = (self.tool_cursor + 1).min(self.snapshot.rows.len() - 1);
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

    pub fn toggle_focus(&mut self) {
        self.focus = match self.focus {
            Focus::Tools => Focus::Versions,
            Focus::Versions => Focus::Tools,
        };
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
        if self.snapshot.rows.is_empty() {
            self.tool_cursor = 0;
        } else {
            self.tool_cursor = self.tool_cursor.min(self.snapshot.rows.len() - 1);
        }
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
    }
}

pub fn installed_versions(paths: &OpenVmPaths, tool: &str) -> Vec<String> {
    let dir = paths.installs_dir().join(tool);
    let mut versions: Vec<String> = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().is_dir())
                .filter_map(|entry| entry.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    versions.sort();
    versions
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
    }
}
