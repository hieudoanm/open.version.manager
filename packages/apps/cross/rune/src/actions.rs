//! Background jobs: install/uninstall/pin/remote run off the UI thread and
//! report back through `AppHandle::update_if`, like the sibling Rune apps.

use std::path::Path;
use std::thread;

use ovm_cli::fetch::{self, Runtime};
use ovm_core::{OpenVmPaths, Registry, UserConfig};

use crate::state::State;

/// A unit of background work requested from the view.
#[derive(Clone)]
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
    pub fn label(&self) -> String {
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
            fetch::ensure_shims(
                paths,
                &ovm_cli::installed_shim_executables(paths, &registry),
                &all_shim_executables(&registry),
            )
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

/// Queue `job` on a worker thread; the result lands via `update_if`. When
/// another operation is active the job waits in `state.queue` and starts
/// automatically once the active one finishes.
pub fn spawn(state: &mut State, job: Job) {
    if state.busy.is_some() {
        let label = job.label();
        state.status = format!("queued {label} ({} waiting)", state.queue.len() + 1);
        state.queue.push(job);
        return;
    }
    let Some(handle) = state.handle.clone() else {
        return;
    };
    let label = job.label();
    state.busy = Some(label.clone());
    state.progress = None;
    state.cancelling = false;
    state.status = format!("{label}…");

    let paths = OpenVmPaths::discover();
    let cwd = state.snapshot.cwd.clone();
    let progress_handle = handle.clone();
    let _ = thread::Builder::new()
        .name(format!("ovm {label}"))
        .spawn(move || {
            let operation = label.clone();
            fetch::clear_cancellation();
            fetch::set_progress_handler(Some(Box::new(move |message| {
                let operation = operation.clone();
                progress_handle.update_if(move |s, _| {
                    if s.busy.as_deref() == Some(operation.as_str()) {
                        s.progress = Some(message.clone());
                    }
                    true
                });
            })));
            let result = run_job(&paths, &cwd, job);
            fetch::set_progress_handler(None);
            handle.update_if(move |s, _| {
                s.busy = None;
                s.progress = None;
                let cancelled = s.cancelling;
                s.cancelling = false;
                match result {
                    Ok(JobResult::Message(message)) => {
                        s.record_operation(label.clone(), message.clone(), !cancelled);
                        s.status = message;
                        s.refresh();
                    }
                    Ok(JobResult::Versions { tool, versions }) => {
                        if s.selected.as_deref() == Some(tool.as_str()) {
                            s.remote = versions.into_iter().take(24).collect();
                            s.remote_for = Some(tool.clone());
                        }
                        let message = format!("remote versions loaded for {tool}");
                        s.record_operation(label.clone(), message.clone(), true);
                        s.status = message;
                    }
                    Err(error) => {
                        let message = if cancelled {
                            format!("cancelled: {error}")
                        } else {
                            format!("error: {error}")
                        };
                        s.record_operation(label.clone(), message.clone(), false);
                        s.status = message.clone();
                    }
                }
                if let Some(next) = match s.queue.is_empty() {
                    true => None,
                    false => Some(s.queue.remove(0)),
                } {
                    spawn(s, next);
                }
                true
            });
        });
}

/// Ask the active operation to stop; downloads and subprocesses terminate at
/// the next cancellation checkpoint.
pub fn cancel_active(state: &mut State) {
    if state.busy.is_some() {
        fetch::request_cancellation();
        state.cancelling = true;
        state.status = "cancellation requested".to_string();
    }
}

/// Drop a queued job before it starts, by index into `state.queue`.
pub fn remove_queued(state: &mut State, index: usize) {
    if index < state.queue.len() {
        let job = state.queue.remove(index);
        state.status = format!("removed queued {}", job.label());
    }
}

/// Re-read the snapshot synchronously (Refresh button).
pub fn refresh(state: &mut State) {
    state.refresh();
    state.status = "refreshed".to_string();
}
