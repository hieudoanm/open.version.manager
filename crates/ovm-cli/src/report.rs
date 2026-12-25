//! Shared inventory and diagnostic reports used by the CLI, TUI and MCP server.

use std::path::{Path, PathBuf};

use ovm_core::{OpenVmPaths, ProjectConfig, Registry, ResolutionSource, UserConfig, resolve};
use serde::Serialize;

use crate::fetch;

#[derive(Clone, Debug, Serialize)]
pub struct InventoryRow {
    pub tool: String,
    pub executables: Vec<String>,
    pub installed: Vec<String>,
    pub resolved: Option<String>,
    pub requirement: Option<String>,
    pub source: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct InventoryReport {
    pub tools: Vec<InventoryRow>,
}

#[derive(Clone, Debug, Serialize)]
pub struct OutdatedRow {
    pub tool: String,
    pub requirement: String,
    pub installed: Option<String>,
    pub latest: Option<String>,
    pub outdated: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct OutdatedReport {
    pub tools: Vec<OutdatedRow>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PluginRow {
    pub name: String,
    pub executables: Vec<String>,
    pub versions_url: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DoctorReport {
    pub root: PathBuf,
    pub config: PathBuf,
    pub shims: PathBuf,
    pub installs: PathBuf,
    pub cache: PathBuf,
    pub plugins: PathBuf,
    pub plugins_loaded: usize,
    pub shim_count: usize,
    pub broken_shims: Vec<String>,
    pub shims_on_path: bool,
}

pub fn canonical_tool(registry: &Registry, tool: &str) -> String {
    if let Some(runtime) = fetch::Runtime::from_tool(tool) {
        return runtime.canonical().to_string();
    }
    registry
        .find(tool)
        .map(|plugin| plugin.name.clone())
        .unwrap_or_else(|| tool.to_string())
}

pub fn expand_user_alias(paths: &OpenVmPaths, tool: &str, req: &str) -> String {
    let Ok(user) = UserConfig::load(&paths.config_file()) else {
        return req.to_string();
    };
    let mut resolved = req.to_string();
    for _ in 0..8 {
        let Some(next) = user.get_alias(tool, &resolved) else {
            break;
        };
        if next == resolved {
            break;
        }
        resolved = next.to_string();
    }
    resolved
}

pub fn installed_versions(paths: &OpenVmPaths, tool: &str) -> Vec<String> {
    let dir = paths.installs_dir().join(tool);
    let mut versions: Vec<String> = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().is_dir())
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| !name.starts_with('.'))
                .collect()
        })
        .unwrap_or_default();
    versions.sort();
    versions
}

pub fn select_installed(req: &str, available: &[String]) -> String {
    if available.iter().any(|version| version == req) {
        return req.to_string();
    }
    available
        .iter()
        .filter(|version| {
            ovm_core::Version::parse(version).is_ok_and(|version| version.satisfies(req))
        })
        .max_by(
            |a, b| match (ovm_core::Version::parse(a), ovm_core::Version::parse(b)) {
                (Ok(a), Ok(b)) => a.cmp(&b),
                _ => a.cmp(b),
            },
        )
        .cloned()
        .unwrap_or_else(|| req.to_string())
}

pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    match (ovm_core::Version::parse(a), ovm_core::Version::parse(b)) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        _ => a.cmp(b),
    }
}

pub fn source_name(source: &ResolutionSource) -> &'static str {
    match source {
        ResolutionSource::Project => "project",
        ResolutionSource::User => "user",
        ResolutionSource::Explicit => "explicit",
        ResolutionSource::Installed => "installed",
    }
}

pub fn inventory(paths: &OpenVmPaths, cwd: &Path, registry: &Registry) -> InventoryReport {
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
    let rows = tools
        .into_iter()
        .map(|tool| {
            let installed = installed_versions(paths, &tool);
            let resolution = resolve(paths, registry, &tool, cwd, &installed);
            let (resolved, requirement, source) = match resolution {
                Ok(resolution) => (
                    Some(resolution.version),
                    Some(resolution.req),
                    source_name(&resolution.source).to_string(),
                ),
                Err(_) => (None, None, "unpinned".to_string()),
            };
            InventoryRow {
                executables: registry
                    .get(&tool)
                    .map(|plugin| plugin.executables.clone())
                    .unwrap_or_default(),
                tool,
                installed,
                resolved,
                requirement,
                source,
            }
        })
        .collect();
    InventoryReport { tools: rows }
}

pub fn requirement_for(
    paths: &OpenVmPaths,
    cwd: &Path,
    registry: &Registry,
    tool: &str,
) -> Option<String> {
    let canonical = canonical_tool(registry, tool);
    let project = ProjectConfig::discover(cwd).ok()?;
    let aliases: &[&str] = match canonical.as_str() {
        "node" => &["nodejs", "node.js"],
        "go" => &["golang"],
        "python" => &["python3", "py"],
        _ => &[],
    };
    let project_req = std::iter::once(canonical.as_str())
        .chain(aliases.iter().copied())
        .find_map(|name| project.get(name))
        .map(ToOwned::to_owned);
    let req = project_req.or_else(|| {
        UserConfig::load(&paths.config_file())
            .ok()
            .and_then(|user| user.get(&canonical).map(ToOwned::to_owned))
    })?;
    Some(expand_user_alias(paths, &canonical, &req))
}

pub fn outdated(
    paths: &OpenVmPaths,
    cwd: &Path,
    registry: &Registry,
    tools: &[String],
) -> OutdatedReport {
    let rows = inventory(paths, cwd, registry).tools;
    let selected: Vec<String> = if tools.is_empty() {
        rows.iter()
            .filter(|row| row.requirement.is_some() || !row.installed.is_empty())
            .map(|row| row.tool.clone())
            .collect()
    } else {
        tools
            .iter()
            .map(|tool| canonical_tool(registry, tool))
            .collect()
    };
    let mut output = Vec::new();
    for tool in selected {
        let row = rows.iter().find(|row| row.tool == tool);
        let requirement = row
            .and_then(|row| row.requirement.clone())
            .or_else(|| requirement_for(paths, cwd, registry, &tool))
            .unwrap_or_else(|| "latest".to_string());
        let normalized = fetch::Runtime::from_tool(&tool).map_or(requirement.clone(), |runtime| {
            runtime.normalize(&requirement)
        });
        let latest_result = fetch::resolve_remote(&tool, &normalized);
        let matching_installed = row.and_then(|row| {
            row.installed
                .iter()
                .filter(|version| {
                    ovm_core::Version::parse(version)
                        .is_ok_and(|version| version.satisfies(&normalized))
                })
                .max_by(|a, b| compare_versions(a, b))
                .cloned()
                .or_else(|| row.resolved.clone())
        });
        match latest_result {
            Ok(latest) => {
                let outdated = matching_installed
                    .as_ref()
                    .is_none_or(|installed| compare_versions(installed, &latest).is_lt());
                output.push(OutdatedRow {
                    tool,
                    requirement,
                    installed: matching_installed,
                    latest: Some(latest),
                    outdated,
                    error: None,
                });
            }
            Err(error) => output.push(OutdatedRow {
                tool,
                requirement,
                installed: matching_installed,
                latest: None,
                outdated: false,
                error: Some(error.to_string()),
            }),
        }
    }
    OutdatedReport { tools: output }
}

pub fn plugin_rows(registry: &Registry) -> Vec<PluginRow> {
    registry
        .names()
        .filter_map(|name| registry.get(name))
        .map(|plugin| PluginRow {
            name: plugin.name.clone(),
            executables: plugin.executables.clone(),
            versions_url: plugin.versions_url.clone(),
        })
        .collect()
}

pub fn doctor(paths: &OpenVmPaths, registry: &Registry) -> DoctorReport {
    let mut shim_count = 0;
    let mut broken_shims = Vec::new();
    if let Ok(entries) = std::fs::read_dir(paths.shims_dir()) {
        for entry in entries.flatten() {
            let path = entry.path();
            shim_count += 1;
            if !path.exists() {
                broken_shims.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
    }
    broken_shims.sort();
    DoctorReport {
        root: paths.root.clone(),
        config: paths.config_file(),
        shims: paths.shims_dir(),
        installs: paths.installs_dir(),
        cache: paths.cache_dir(),
        plugins: paths.plugins_dir(),
        plugins_loaded: registry.names().count(),
        shim_count,
        broken_shims,
        shims_on_path: std::env::var_os("PATH").is_some_and(|path| {
            std::env::split_paths(&path).any(|entry| entry == paths.shims_dir())
        }),
    }
}

pub fn print_json<T: Serialize>(value: &T) -> std::io::Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_installed_prefers_highest_matching() {
        let installed = vec![
            "22.1.0".to_string(),
            "22.3.0".to_string(),
            "23.0.0".to_string(),
        ];
        assert_eq!(select_installed("22", &installed), "22.3.0");
    }

    #[test]
    fn compares_versions_numerically() {
        assert!(compare_versions("22.10.0", "22.9.0").is_gt());
    }

    #[test]
    fn installed_versions_hides_atomic_staging_and_backup_dirs() {
        let root = std::env::temp_dir().join(format!("ovm-report-hidden-{}", std::process::id()));
        let paths = OpenVmPaths { root: root.clone() };
        std::fs::create_dir_all(paths.install_dir("node", "22.0.0")).unwrap();
        std::fs::create_dir_all(paths.install_dir("node", ".22.0.0.tmp-1")).unwrap();
        std::fs::create_dir_all(paths.install_dir("node", ".22.0.0.backup-1")).unwrap();
        assert_eq!(installed_versions(&paths, "node"), vec!["22.0.0"]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
