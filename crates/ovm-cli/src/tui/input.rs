use crossterm::event::KeyCode;

use super::model::{App, Focus, InputMode, Job};

pub fn handle_key(app: &mut App, code: KeyCode) -> Option<Job> {
    match app.mode.clone() {
        InputMode::Normal => normal_key(app, code),
        InputMode::Search => search_key(app, code),
        InputMode::Install { tool } => install_key(app, code, &tool),
        InputMode::ConfirmInstall {
            tool,
            req: _,
            resolved,
            target: _,
        } => confirm_install_key(app, code, &tool, &resolved),
        InputMode::ConfirmUninstall { tool, version } => {
            confirm_uninstall_key(app, code, &tool, &version)
        }
        InputMode::ConfirmBulkUninstall { items } => confirm_bulk_uninstall_key(app, code, &items),
    }
}

fn normal_key(app: &mut App, code: KeyCode) -> Option<Job> {
    match code {
        KeyCode::Char('q') | KeyCode::Esc => app.should_quit = true,
        KeyCode::Tab | KeyCode::BackTab => app.toggle_focus(),
        KeyCode::Right => match app.focus {
            Focus::Tools => app.focus = Focus::Versions,
            Focus::Versions => app.focus = Focus::Remote,
            Focus::Remote => app.focus = Focus::Tools,
        },
        KeyCode::Left | KeyCode::Char('h') => match app.focus {
            Focus::Tools => app.focus = Focus::Remote,
            Focus::Versions => app.focus = Focus::Tools,
            Focus::Remote => app.focus = Focus::Versions,
        },
        KeyCode::Enter if app.focus == Focus::Remote => {
            if let (Some(tool), Some(version)) = (
                app.remote_for.clone(),
                app.selected_remote_version().map(str::to_string),
            ) {
                let target = app.paths.install_dir(&tool, &version);
                app.mode = InputMode::ConfirmInstall {
                    req: version.clone(),
                    resolved: version,
                    target,
                    tool,
                };
                return None;
            }
            app.status = "no remote version selected; press v to load versions".to_string();
        }
        KeyCode::Enter => app.focus = Focus::Versions,
        KeyCode::Down | KeyCode::Char('j') if app.show_log => app.scroll_log_down(),
        KeyCode::Up | KeyCode::Char('k') if app.show_log => app.scroll_log_up(),
        KeyCode::Down | KeyCode::Char('j') => match app.focus {
            Focus::Tools => app.move_tool_down(),
            Focus::Versions => app.move_version_down(),
            Focus::Remote => app.move_remote_down(),
        },
        KeyCode::Up | KeyCode::Char('k') => match app.focus {
            Focus::Tools => app.move_tool_up(),
            Focus::Versions => app.move_version_up(),
            Focus::Remote => app.move_remote_up(),
        },
        KeyCode::Char('r') => {
            app.refresh();
            app.status = "refreshed".to_string();
        }
        KeyCode::Char('/') => {
            app.input = app.filter.clone();
            app.mode = InputMode::Search;
            app.status = "type to filter tools; Enter keeps the filter, Esc clears it".to_string();
        }
        KeyCode::Char('d') => {
            app.show_doctor = !app.show_doctor;
            if app.show_doctor {
                app.show_log = false;
            }
            app.status = if app.show_doctor {
                "doctor view enabled".into()
            } else {
                "doctor view disabled".into()
            };
        }
        KeyCode::Char('l') => {
            app.toggle_log();
            app.status = if app.show_log {
                "operation log enabled; j/k scroll".into()
            } else {
                "operation log disabled".into()
            };
        }
        KeyCode::Char('f') => app.cycle_remote_filter(),
        KeyCode::Char('c') => app.request_cancel(),
        KeyCode::Char('u') if app.busy.is_none() => {
            let result = app.use_selected_as_user_default();
            finish(app, result);
        }
        KeyCode::Char('p') if app.busy.is_none() => {
            let result = app.pin_selected_to_project();
            finish(app, result);
        }
        KeyCode::Char('m') if app.busy.is_none() => {
            let result = app.toggle_mark();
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
        KeyCode::Char('v') if app.busy.is_none() => {
            let selected = app.selected_row().map(|row| row.name.clone());
            if let Some(tool) = selected {
                return Some(Job::Remote { tool });
            }
        }
        KeyCode::Char('x') if app.busy.is_none() => {
            if !app.marked.is_empty() {
                app.mode = InputMode::ConfirmBulkUninstall {
                    items: app.marked.iter().cloned().collect(),
                };
            } else if let Some(row) = app.selected_row() {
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

fn search_key(app: &mut App, code: KeyCode) -> Option<Job> {
    match code {
        KeyCode::Esc => {
            app.input.clear();
            app.filter.clear();
            app.tool_cursor = 0;
            app.mode = InputMode::Normal;
            app.status = "filter cleared".to_string();
        }
        KeyCode::Enter => {
            app.mode = InputMode::Normal;
            app.status = if app.filter.is_empty() {
                "filter empty".into()
            } else {
                format!("filtering tools by `{}`", app.filter)
            };
        }
        KeyCode::Backspace => {
            app.input.pop();
            app.filter = app.input.clone();
            app.tool_cursor = 0;
        }
        KeyCode::Char(ch) => {
            app.input.push(ch);
            app.filter = app.input.clone();
            app.tool_cursor = 0;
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
                Some(Job::ResolveInstall {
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

fn confirm_install_key(app: &mut App, code: KeyCode, tool: &str, resolved: &str) -> Option<Job> {
    match code {
        KeyCode::Char('y') | KeyCode::Enter => {
            app.mode = InputMode::Normal;
            Some(Job::Install {
                tool: tool.to_string(),
                req: resolved.to_string(),
            })
        }
        KeyCode::Char('n') | KeyCode::Esc => {
            app.mode = InputMode::Normal;
            app.status = "install cancelled".to_string();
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

fn confirm_bulk_uninstall_key(
    app: &mut App,
    code: KeyCode,
    items: &[(String, String)],
) -> Option<Job> {
    match code {
        KeyCode::Char('y') | KeyCode::Enter => {
            app.mode = InputMode::Normal;
            Some(Job::UninstallMany {
                items: items.to_vec(),
            })
        }
        KeyCode::Char('n') | KeyCode::Esc => {
            app.mode = InputMode::Normal;
            app.status = "bulk uninstall cancelled".to_string();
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
