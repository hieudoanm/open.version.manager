//! Background jobs: install/uninstall/pin/remote run off the UI thread and
//! report back through `AppHandle::update_if`, like the sibling Rune apps.

use std::path::Path;
use std::thread;

use ovm_cli::fetch::{self, Runtime};
use ovm_core::{OpenVmPaths, Registry, UserConfig};

use crate::state::State;

/// A unit of background work requested from the view.
pub enum Job {
    /// `ovm install tool@req`
    Install { tool: String, req: String },
    /// `ovm uninstall tool version` (exact installed version)
    Uninstall { tool: String, version: String },
    /// `ovm use tool req` — user default in `~/.ovm/config.toml`
    UseDefault { tool: String, req: String },
    /// `ovm use tool req --path` — `.ovm.toml` pin in the launch directory
    PinProject { tool: String, req: String },
    /// `ovm ls-remote tool`
    Remote { tool: String },
}

impl Job {
    fn label(&self) -> String {
        match self {
            Self::Install { tool, req } => format!("installing {tool}@{req}"),
            Self::Uninstall { tool, version } => format!("uninstalling {tool}@{version}"),
            Self::UseDefault { tool, req } => format!("setting {tool} = \"{req}\""),
            Self::PinProject { tool, req } => format!("pinning {tool} = \"{req}\""),
            Self::Remote { tool } => format!("listing remote {tool} versions"),
        }
    }
}

/// What a finished job hands back to the UI thread.
enum JobResult {
    Message(String),
    Versions { tool: String, versions: Vec<String> },
}

fn registry(paths: &OpenVmPaths) -> Registry {
    Registry::load_dir(&paths.plugins_dir()).unwrap_or_default()
}

fn canonical_tool(registry: &Registry, tool: &str) -> String {
    registry
        .find(tool)
        .map(|plugin| plugin.name.clone())
        .unwrap_or_else(|| tool.to_string())
}

fn all_shim_executables(registry: &Registry) -> Vec<String> {
    let mut executables = registry
        .names()
        .filter(|name| {
            fetch::Runtime::from_tool(name).is_some_and(|runtime| runtime.supports_install())
        })
        .flat_map(|name| {
            registry
                .get(name)
                .map(|plugin| plugin.executables.clone())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>();
    executables.sort();
    executables.dedup();
    executables
}

fn normalize(tool: &str, req: &str) -> String {
    Runtime::from_tool(tool).map_or_else(|| req.to_string(), |r| r.normalize(req))
}

fn run_job(paths: &OpenVmPaths, cwd: &Path, job: Job) -> Result<JobResult, String> {
    let registry = registry(paths);
    match job {
        Job::Install { tool, req } => {
            let tool = canonical_tool(&registry, &tool);
            let normalized = normalize(&tool, &req);
            let version = fetch::resolve_remote(&tool, &normalized)
                .map_err(|e| format!("could not resolve {tool}@{req}: {e}"))?;
            let dir = fetch::install(paths, &tool, &version)
                .map_err(|e| format!("install {tool}@{version}: {e}"))?;
            fetch::ensure_shims(paths, &all_shim_executables(&registry))
                .map_err(|e| format!("refresh shims: {e}"))?;
            Ok(JobResult::Message(format!(
                "installed {tool}@{version} → {}",
                dir.display()
            )))
        }
        Job::Uninstall { tool, version } => {
            let tool = canonical_tool(&registry, &tool);
            fetch::uninstall(paths, &tool, &version)
                .map_err(|e| format!("uninstall {tool}@{version}: {e}"))?;
            Ok(JobResult::Message(format!("uninstalled {tool}@{version}")))
        }
        Job::UseDefault { tool, req } => {
            let tool = canonical_tool(&registry, &tool);
            let mut config = UserConfig::load(&paths.config_file()).unwrap_or_default();
            config.set(&tool, &req);
            config
                .save(&paths.config_file())
                .map_err(|e| format!("write {}: {e}", paths.config_file().display()))?;
            Ok(JobResult::Message(format!(
                "set {tool} = \"{req}\" (user default)"
            )))
        }
        Job::PinProject { tool, req } => {
            let tool = canonical_tool(&registry, &tool);
            let target = cwd.join(".ovm.toml");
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
                .ok_or("`.ovm.toml` has a non-table `tools` key")?
                .insert(tool.clone(), toml::Value::String(req.clone()));
            let text = toml::to_string_pretty(&doc).map_err(|e| e.to_string())?;
            std::fs::write(&target, text)
                .map_err(|e| format!("write {}: {e}", target.display()))?;
            Ok(JobResult::Message(format!(
                "pinned {tool} = \"{req}\" in {}",
                target.display()
            )))
        }
        Job::Remote { tool } => {
            let tool = canonical_tool(&registry, &tool);
            let versions = fetch::remote_versions(&tool)
                .map_err(|e| format!("remote versions for {tool}: {e}"))?;
            Ok(JobResult::Versions { tool, versions })
        }
    }
}

/// Queue `job` on a worker thread; the result lands via `update_if`.
pub fn spawn(state: &mut State, job: Job) {
    let Some(handle) = state.handle.clone() else {
        return;
    };
    if state.busy.is_some() {
        return;
    }
    let label = job.label();
    state.busy = Some(label.clone());
    state.status = format!("{label}…");

    let paths = OpenVmPaths::discover();
    let cwd = state.snapshot.cwd.clone();
    let _ = thread::Builder::new()
        .name(format!("ovm {label}"))
        .spawn(move || {
            let result = run_job(&paths, &cwd, job);
            handle.update_if(move |s, _| {
                s.busy = None;
                match result {
                    Ok(JobResult::Message(message)) => {
                        s.status = message;
                        s.refresh();
                    }
                    Ok(JobResult::Versions { tool, versions }) => {
                        if s.selected.as_deref() == Some(tool.as_str()) {
                            s.remote = versions.into_iter().take(24).collect();
                            s.remote_for = Some(tool.clone());
                        }
                        s.status = format!("remote versions loaded for {tool}");
                    }
                    Err(error) => {
                        s.status = format!("error: {error}");
                    }
                }
                true
            });
        });
}

/// Re-read the snapshot synchronously (Refresh button).
pub fn refresh(state: &mut State) {
    state.refresh();
    state.status = "refreshed".to_string();
}
