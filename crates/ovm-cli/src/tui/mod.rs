mod input;
mod model;
mod render;

use std::io;
use std::path::Path;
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
    let (tx, rx) = mpsc::channel::<Result<String, String>>();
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
        while let Ok(result) = rx.try_recv() {
            app.busy = None;
            match result {
                Ok(message) => {
                    app.status = message;
                    app.refresh();
                }
                Err(error) => app.status = format!("error: {error}"),
            }
        }
    }
    terminal.show_cursor()?;
    Ok(())
}

fn spawn_job(app: &mut model::App, job: model::Job, tx: &mpsc::Sender<Result<String, String>>) {
    if app.busy.is_some() {
        app.status = "another operation is already running".to_string();
        return;
    }
    let label = match &job {
        model::Job::Install { tool, req } => format!("installing {tool}@{req}"),
        model::Job::Uninstall { tool, version } => format!("uninstalling {tool}@{version}"),
    };
    app.busy = Some(format!("{label}…"));
    let paths = app.paths.clone();
    let tx = tx.clone();
    if let Err(error) = thread::Builder::new()
        .name(format!("ovm tui {label}"))
        .spawn(move || {
            let result = run_job(&paths, job);
            let _ = tx.send(result);
        })
    {
        app.busy = None;
        app.status = format!("error: failed to start operation: {error}");
    }
}

fn run_job(paths: &OpenVmPaths, job: model::Job) -> Result<String, String> {
    match job {
        model::Job::Install { tool, req } => install_tool(paths, &tool, &req),
        model::Job::Uninstall { tool, version } => {
            crate::fetch::uninstall(paths, &tool, &version)
                .map_err(|error| format!("uninstall {tool}@{version}: {error}"))?;
            Ok(format!("uninstalled {tool}@{version}"))
        }
    }
}

fn install_tool(paths: &OpenVmPaths, tool: &str, req: &str) -> Result<String, String> {
    let registry = Registry::load_dir(&paths.plugins_dir()).unwrap_or_default();
    let normalized = crate::fetch::Runtime::from_tool(tool)
        .map_or_else(|| req.to_string(), |runtime| runtime.normalize(req));
    let version = crate::fetch::resolve_remote(tool, &normalized)
        .map_err(|error| format!("could not resolve {tool}@{req}: {error}"))?;
    let dir = crate::fetch::install(paths, tool, &version)
        .map_err(|error| format!("install {tool}@{version}: {error}"))?;
    crate::fetch::ensure_shims(paths, &crate::all_shim_executables(&registry))
        .map_err(|error| format!("refresh shims: {error}"))?;
    Ok(format!("installed {tool}@{version} → {}", dir.display()))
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
