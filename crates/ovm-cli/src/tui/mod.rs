mod input;
mod model;
mod render;

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ovm_core::{OpenVmPaths, Registry};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

pub fn run(paths: &OpenVmPaths, cwd: &Path) -> io::Result<()> {
    let mut app = model::App::new(paths.clone(), cwd.to_path_buf());
    let (tx, rx) = mpsc::channel::<model::JobMessage>();
    let _guard = TerminalGuard::new()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;

    while !app.should_quit {
        terminal.draw(|frame| render::draw(frame, &app))?;
        if event::poll(Duration::from_millis(100))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && let Some(job) = input::handle_key(&mut app, key.code)
        {
            spawn_job(&mut app, job, &tx);
        }
        while let Ok(message) = rx.try_recv() {
            if let model::JobMessage::Progress(progress) = message {
                app.status = progress.clone();
                app.log(progress);
                continue;
            }
            app.busy = None;
            app.cancel_token = None;
            crate::fetch::clear_cancellation();
            crate::fetch::set_progress_handler(None);
            match message {
                model::JobMessage::Progress(_) => unreachable!(),
                model::JobMessage::Completed {
                    job,
                    result,
                    cancelled,
                } => match result {
                    Ok(message) => {
                        app.status = message.clone();
                        app.log(message);
                        match job {
                            model::Job::Uninstall { tool, version } => {
                                app.marked.remove(&(tool, version));
                            }
                            model::Job::UninstallMany { .. } => app.clear_marks(),
                            _ => {}
                        }
                        app.refresh();
                    }
                    Err(error) => {
                        let prefix = if cancelled { "cancelled" } else { "error" };
                        app.status = format!("{prefix}: {error}");
                        app.log(format!("{prefix}: {error}"));
                    }
                },
                model::JobMessage::InstallPlan { tool, req, result } => match result {
                    Ok((resolved, target)) => {
                        app.status = format!("resolved {tool}@{req} → {resolved}");
                        app.log(format!("resolved {tool}@{req} → {resolved}"));
                        app.mode = model::InputMode::ConfirmInstall {
                            tool,
                            req,
                            resolved,
                            target,
                        };
                    }
                    Err(error) => {
                        app.status = format!("error: {error}");
                        app.log(format!("resolve failed: {error}"));
                    }
                },
                model::JobMessage::Remote { tool, result } => match result {
                    Ok(versions) => {
                        let count = versions.len();
                        app.set_remote(tool.clone(), versions);
                        app.status = format!("loaded {count} remote {tool} versions");
                        app.log(format!("loaded remote versions for {tool}"));
                    }
                    Err(error) => {
                        app.set_remote_error(tool.clone(), error.clone());
                        app.status = format!("error: {error}");
                        app.log(format!("remote {tool} failed: {error}"));
                    }
                },
            }
        }
    }
    terminal.show_cursor()?;
    Ok(())
}

fn spawn_job(app: &mut model::App, job: model::Job, tx: &mpsc::Sender<model::JobMessage>) {
    if app.busy.is_some() {
        app.status = "another operation is already running".to_string();
        return;
    }
    let label = match &job {
        model::Job::Install { tool, req } => format!("installing {tool}@{req}"),
        model::Job::ResolveInstall { tool, req } => format!("resolving {tool}@{req}"),
        model::Job::Uninstall { tool, version } => format!("uninstalling {tool}@{version}"),
        model::Job::UninstallMany { items } => format!("uninstalling {} versions", items.len()),
        model::Job::Remote { tool } => format!("loading remote {tool} versions"),
    };
    crate::fetch::clear_cancellation();
    app.busy = Some(format!("{label}…"));
    app.log(format!("started {label}"));
    let paths = app.paths.clone();
    let tx = tx.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    app.cancel_token = Some(cancel.clone());
    if let Err(error) = thread::Builder::new()
        .name(format!("ovm tui {label}"))
        .spawn(move || {
            let progress_tx = tx.clone();
            crate::fetch::set_progress_handler(Some(Box::new(move |message| {
                let _ = progress_tx.send(model::JobMessage::Progress(message));
            })));
            let message = run_job(&paths, job, cancel, tx.clone());
            crate::fetch::set_progress_handler(None);
            let _ = tx.send(message);
        })
    {
        app.busy = None;
        app.cancel_token = None;
        crate::fetch::set_progress_handler(None);
        app.status = format!("error: failed to start operation: {error}");
    }
}

fn run_job(
    paths: &OpenVmPaths,
    job: model::Job,
    cancel: Arc<AtomicBool>,
    progress: mpsc::Sender<model::JobMessage>,
) -> model::JobMessage {
    let original = job.clone();
    let cancelled = cancel.clone();
    let result = match job {
        model::Job::Install { tool, req } => install_tool(paths, &tool, &req, &cancel, &progress),
        model::Job::ResolveInstall { tool, req } => {
            let normalized = crate::fetch::Runtime::from_tool(&tool)
                .map_or_else(|| req.clone(), |runtime| runtime.normalize(&req));
            let result = if is_cancelled(&cancel) {
                Err("cancelled before resolution started".to_string())
            } else {
                crate::fetch::resolve_remote(&tool, &normalized)
                    .map(|resolved| (resolved.clone(), paths.install_dir(&tool, &resolved)))
                    .map_err(|error| format!("could not resolve {tool}@{req}: {error}"))
            };
            return model::JobMessage::InstallPlan { tool, req, result };
        }
        model::Job::Uninstall { tool, version } => {
            if is_cancelled(&cancel) {
                Err("cancelled before uninstall started".to_string())
            } else {
                match crate::fetch::uninstall(paths, &tool, &version) {
                    Ok(()) => Ok(format!("uninstalled {tool}@{version}")),
                    Err(error) => Err(format!("uninstall {tool}@{version}: {error}")),
                }
            }
        }
        model::Job::UninstallMany { items } => uninstall_many(paths, &items, &cancel, &progress),
        model::Job::Remote { tool } => {
            let result = if is_cancelled(&cancel) {
                Err("cancelled before remote query started".to_string())
            } else {
                crate::fetch::remote_version_info(&tool)
                    .map_err(|error| format!("list remote {tool} versions: {error}"))
            };
            return model::JobMessage::Remote { tool, result };
        }
    };
    model::JobMessage::Completed {
        job: original,
        result,
        cancelled: cancelled.load(Ordering::Relaxed),
    }
}

fn uninstall_many(
    paths: &OpenVmPaths,
    items: &[(String, String)],
    cancel: &Arc<AtomicBool>,
    progress: &mpsc::Sender<model::JobMessage>,
) -> Result<String, String> {
    let mut completed = 0;
    let mut errors = Vec::new();
    for (tool, version) in items {
        if is_cancelled(cancel) {
            return Ok(format!(
                "cancelled after uninstalling {completed}/{} versions",
                items.len()
            ));
        }
        send_progress(progress, format!("uninstalling {tool}@{version}"));
        match crate::fetch::uninstall(paths, tool, version) {
            Ok(()) => {
                completed += 1;
                send_progress(
                    progress,
                    format!("uninstalled {completed}/{} versions", items.len()),
                );
            }
            Err(error) => errors.push(format!("{tool}@{version}: {error}")),
        }
    }
    if errors.is_empty() {
        Ok(format!("uninstalled {completed} versions"))
    } else {
        Err(format!(
            "uninstalled {completed}/{} versions; failures: {}",
            items.len(),
            errors.join("; ")
        ))
    }
}

fn install_tool(
    paths: &OpenVmPaths,
    tool: &str,
    req: &str,
    cancel: &Arc<AtomicBool>,
    progress: &mpsc::Sender<model::JobMessage>,
) -> Result<String, String> {
    if is_cancelled(cancel) {
        return Err("cancelled before resolution started".to_string());
    }
    send_progress(progress, format!("resolving {tool}@{req}"));
    let registry = Registry::load_dir(&paths.plugins_dir()).unwrap_or_default();
    let normalized = crate::fetch::Runtime::from_tool(tool)
        .map_or_else(|| req.to_string(), |runtime| runtime.normalize(req));
    let version = crate::fetch::resolve_remote(tool, &normalized)
        .map_err(|error| format!("could not resolve {tool}@{req}: {error}"))?;
    if is_cancelled(cancel) {
        return Err(format!("cancelled before installing {tool}@{version}"));
    }
    send_progress(progress, format!("installing {tool}@{version}"));
    let dir = crate::fetch::install(paths, tool, &version)
        .map_err(|error| format!("install {tool}@{version}: {error}"))?;
    send_progress(progress, "refreshing shims".to_string());
    crate::fetch::ensure_shims(
        paths,
        &crate::installed_shim_executables(paths, &registry),
        &crate::all_shim_executables(&registry),
    )
    .map_err(|error| format!("refresh shims: {error}"))?;
    Ok(format!("installed {tool}@{version} → {}", dir.display()))
}

fn send_progress(progress: &mpsc::Sender<model::JobMessage>, message: String) {
    let _ = progress.send(model::JobMessage::Progress(message));
}

fn is_cancelled(cancel: &Arc<AtomicBool>) -> bool {
    cancel.load(Ordering::Relaxed)
}

struct TerminalGuard;

impl TerminalGuard {
    fn new() -> io::Result<Self> {
        enable_raw_mode()?;
        if let Err(error) = execute!(io::stdout(), EnterAlternateScreen) {
            let _ = disable_raw_mode();
            return Err(error);
        }
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        let _ = disable_raw_mode();
    }
}

#[cfg(test)]
mod tests;
