//! Snapshot model: the tool list rendered by the desktop console.
//! Pure reads over `ovm-core` — no Rune types, fully headlessly testable.

use std::path::{Path, PathBuf};

use ovm_cli::report::{self, DoctorReport};
use ovm_core::{resolve, OpenVmPaths, ProjectConfig, Registry, ResolutionSource, UserConfig};

/// One row in the tool list: registry membership, resolved version,
/// provenance and the installed versions for that tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolRow {
    pub name: String,
    /// Executable names the plugin provides shims for.
    pub executables: Vec<String>,
    /// Concrete resolved version, when resolution succeeded.
    pub resolved: Option<String>,
    /// The active requirement string (`22`, `>=20`, …), when pinned.
    pub req: Option<String>,
    /// `project` | `user` | `unpinned`.
    pub source: &'static str,
    /// Installed versions, sorted ascending.
    pub installed: Vec<String>,
}

/// Everything the view needs, captured at refresh time.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub rows: Vec<ToolRow>,
    pub ovm_home: PathBuf,
    pub cwd: PathBuf,
    /// `.ovm.toml`/`.tool-versions` discovered for `cwd`, if any.
    pub project_config: Option<PathBuf>,
    pub lock_file: PathBuf,
    /// Filesystem/PATH diagnostic report captured with the snapshot.
    pub doctor: DoctorReport,
    /// `OVM_MOCK=1` — canned rows for e2e/screenshots.
    pub mock: bool,
}

/// Installed version directories for `tool`, sorted ascending.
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

fn source_name(source: &ResolutionSource) -> &'static str {
    match source {
        ResolutionSource::Project => "project",
        ResolutionSource::User => "user",
        ResolutionSource::Explicit => "explicit",
        ResolutionSource::Installed => "installed",
    }
}

fn row_for(paths: &OpenVmPaths, registry: &Registry, tool: &str, cwd: &Path) -> ToolRow {
    let plugin = registry.find(tool);
    let canonical = plugin
        .map(|p| p.name.clone())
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
        executables: plugin.map(|p| p.executables.clone()).unwrap_or_default(),
        resolved,
        req,
        source,
        installed: available,
    }
}

/// Read the live `~/.ovm` state for `cwd`.
pub fn load_snapshot(cwd: &Path) -> Snapshot {
    if std::env::var_os("OVM_MOCK").is_some() {
        return mock_snapshot(cwd);
    }
    let paths = OpenVmPaths::discover();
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
            .map(|tool| row_for(&paths, &registry, tool, cwd))
            .collect(),
        ovm_home: paths.root.clone(),
        cwd: cwd.to_path_buf(),
        project_config: project.path.clone(),
        lock_file: paths.lock_file(cwd),
        doctor: report::doctor(&paths, &registry),
        mock: false,
    }
}

/// Canned rows for `OVM_MOCK=1` — no disk or network access.
pub fn mock_snapshot(cwd: &Path) -> Snapshot {
    let row = |name: &str,
               executables: &[&str],
               resolved: Option<&str>,
               req: Option<&str>,
               source: &'static str,
               installed: &[&str]| ToolRow {
        name: name.to_string(),
        executables: executables.iter().map(|s| s.to_string()).collect(),
        resolved: resolved.map(str::to_string),
        req: req.map(str::to_string),
        source,
        installed: installed.iter().map(|s| s.to_string()).collect(),
    };
    Snapshot {
        rows: vec![
            row(
                "go",
                &["go", "gofmt"],
                Some("1.25.1"),
                Some("1.25"),
                "project",
                &["1.24.3", "1.25.1"],
            ),
            row(
                "node",
                &["node", "npm", "npx", "corepack"],
                Some("22.11.0"),
                Some("22"),
                "user",
                &["20.18.1", "22.11.0", "24.0.0"],
            ),
            row(
                "python",
                &["python", "python3", "pip", "pip3"],
                None,
                None,
                "unpinned",
                &[],
            ),
            row(
                "rust",
                &["cargo", "rustc", "rustfmt", "rustdoc"],
                Some("stable"),
                Some("stable"),
                "project",
                &["stable"],
            ),
            row(
                "java",
                &["java", "javac"],
                Some("21.0.5"),
                Some("21"),
                "project",
                &["17.0.13", "21.0.5"],
            ),
            row(
                "kotlin",
                &["kotlin", "kotlinc"],
                Some("2.1.21"),
                Some("2.1"),
                "user",
                &["2.1.21"],
            ),
            row(
                "swift",
                &["swift", "swiftc"],
                Some("6.0.3"),
                Some("6"),
                "unpinned",
                &["5.10.1", "6.0.3"],
            ),
            row(
                "bun",
                &["bun", "bunx"],
                Some("1.5.0"),
                Some("1.5"),
                "project",
                &["1.4.2", "1.5.0"],
            ),
            row(
                "deno",
                &["deno"],
                Some("2.9.10"),
                Some("2.9"),
                "user",
                &["2.9.10"],
            ),
            row(
                "ruby",
                &["ruby", "gem"],
                Some("3.4.5"),
                Some("3.4"),
                "project",
                &["3.3.8", "3.4.5"],
            ),
        ],
        ovm_home: PathBuf::from("~/.ovm"),
        cwd: cwd.to_path_buf(),
        project_config: Some(cwd.join(".ovm.toml")),
        lock_file: cwd.join("ovm.lock"),
        doctor: DoctorReport {
            root: PathBuf::from("~/.ovm"),
            config: PathBuf::from("~/.ovm/config.toml"),
            shims: PathBuf::from("~/.ovm/shims"),
            installs: PathBuf::from("~/.ovm/installs"),
            cache: PathBuf::from("~/.ovm/cache"),
            plugins: PathBuf::from("~/.ovm/plugins"),
            plugins_loaded: 10,
            shim_count: 18,
            broken_shims: Vec::new(),
            shims_on_path: true,
        },
        mock: true,
    }
}
