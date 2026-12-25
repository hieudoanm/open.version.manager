use crossterm::event::KeyCode;

use super::model::{App, Focus, InputMode, Job};

pub fn handle_key(app: &mut App, code: KeyCode) -> Option<Job> {
    match app.mode.clone() {
        InputMode::Normal => normal_key(app, code),
        InputMode::Install { tool } => install_key(app, code, &tool),
        InputMode::ConfirmUninstall { tool, version } => {
            confirm_uninstall_key(app, code, &tool, &version)
        }
    }
}

fn normal_key(app: &mut App, code: KeyCode) -> Option<Job> {
    match code {
        KeyCode::Char('q') | KeyCode::Esc => app.should_quit = true,
        KeyCode::Tab | KeyCode::BackTab => app.toggle_focus(),
        KeyCode::Right | KeyCode::Enter => app.focus = Focus::Versions,
        KeyCode::Left | KeyCode::Char('h') => app.focus = Focus::Tools,
        KeyCode::Down | KeyCode::Char('j') => match app.focus {
            Focus::Tools => app.move_tool_down(),
            Focus::Versions => app.move_version_down(),
        },
        KeyCode::Up | KeyCode::Char('k') => match app.focus {
            Focus::Tools => app.move_tool_up(),
            Focus::Versions => app.move_version_up(),
        },
        KeyCode::Char('r') => {
            app.refresh();
            app.status = "refreshed".to_string();
        }
        KeyCode::Char('u') if app.busy.is_none() => {
            let result = app.use_selected_as_user_default();
            finish(app, result);
        }
        KeyCode::Char('p') if app.busy.is_none() => {
            let result = app.pin_selected_to_project();
            finish(app, result);
        }
        KeyCode::Char('i') if app.busy.is_none() => {
            let selected = app.selected_row().map(|row| row.name.clone());
            if let Some(tool) = selected {
                app.input.clear();
                app.mode = InputMode::Install { tool: tool.clone() };
                app.status = format!("enter a version requirement for {tool}");
            }
        }
        KeyCode::Char('x') if app.busy.is_none() => {
            if let Some(row) = app.selected_row() {
                if let Some(version) = row.installed.get(app.version_cursor) {
                    app.mode = InputMode::ConfirmUninstall {
                        tool: row.name.clone(),
                        version: version.clone(),
                    };
                } else {
                    app.status = format!("error: {} has no installed versions", row.name);
                }
            }
        }
        _ => {}
    }
    None
}

fn install_key(app: &mut App, code: KeyCode, tool: &str) -> Option<Job> {
    match code {
        KeyCode::Esc => cancel_input(app),
        KeyCode::Enter => {
            let req = app.input.trim().to_string();
            app.input.clear();
            app.mode = InputMode::Normal;
            if req.is_empty() {
                app.status = "install cancelled: empty version requirement".to_string();
                None
            } else {
                Some(Job::Install {
                    tool: tool.to_string(),
                    req,
                })
            }
        }
        KeyCode::Backspace => {
            app.input.pop();
            None
        }
        KeyCode::Char(ch) => {
            app.input.push(ch);
            None
        }
        _ => None,
    }
}

fn confirm_uninstall_key(app: &mut App, code: KeyCode, tool: &str, version: &str) -> Option<Job> {
    match code {
        KeyCode::Char('y') | KeyCode::Enter => {
            app.mode = InputMode::Normal;
            Some(Job::Uninstall {
                tool: tool.to_string(),
                version: version.to_string(),
            })
        }
        KeyCode::Char('n') | KeyCode::Esc => {
            app.mode = InputMode::Normal;
            app.status = "uninstall cancelled".to_string();
            None
        }
        _ => None,
    }
}

fn cancel_input(app: &mut App) -> Option<Job> {
    app.input.clear();
    app.mode = InputMode::Normal;
    app.status = "cancelled".to_string();
    None
}

fn finish(app: &mut App, result: Result<String, String>) {
    match result {
        Ok(message) => app.status = message,
        Err(error) => app.status = format!("error: {error}"),
    }
}
