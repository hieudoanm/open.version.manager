use std::path::PathBuf;

use crossterm::event::KeyCode;
use ovm_core::{OpenVmPaths, UserConfig};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

use super::input::handle_key;
use super::model::App;
use super::render::draw;
use crate::fetch::RemoteVersion;

fn remote(version: &str, prerelease: bool) -> RemoteVersion {
    RemoteVersion {
        version: version.to_string(),
        date: None,
        label: None,
        prerelease,
    }
}

fn fixture(tag: &str) -> (PathBuf, OpenVmPaths, PathBuf) {
    let root = std::env::temp_dir().join(format!("ovm-tui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let home = root.join("home");
    let cwd = root.join("project");
    std::fs::create_dir_all(home.join("installs/node/20.18.1")).unwrap();
    std::fs::create_dir_all(home.join("installs/node/22.11.0")).unwrap();
    std::fs::create_dir_all(&cwd).unwrap();
    let paths = OpenVmPaths { root: home };
    let mut user = UserConfig::default();
    user.set("node", "22");
    user.save(&paths.config_file()).unwrap();
    (root, paths, cwd)
}

fn select_node(app: &mut App) {
    while app.selected_row().is_some_and(|row| row.name != "node") {
        app.move_tool_down();
    }
}

#[test]
fn app_prefers_resolved_version_and_clamps_movement() {
    let (root, paths, cwd) = fixture("movement");
    let mut app = App::new(paths, cwd);
    select_node(&mut app);
    assert_eq!(app.selected_version(), Some("22.11.0"));
    app.move_version_up();
    assert_eq!(app.selected_version(), Some("20.18.1"));
    app.move_version_up();
    assert_eq!(app.selected_version(), Some("20.18.1"));
    app.move_version_down();
    app.move_version_down();
    assert_eq!(app.selected_version(), Some("22.11.0"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn user_default_action_updates_config() {
    let (root, paths, cwd) = fixture("user-default");
    let config_path = paths.config_file();
    let mut app = App::new(paths, cwd);
    select_node(&mut app);
    app.move_version_up();
    let message = app.use_selected_as_user_default().unwrap();
    assert!(message.contains("20.18.1"));
    let config = UserConfig::load(&config_path).unwrap();
    assert_eq!(config.get("node"), Some("20.18.1"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn project_pin_action_writes_ovm_toml() {
    let (root, paths, cwd) = fixture("project-pin");
    let target = cwd.join(".ovm.toml");
    let mut app = App::new(paths, cwd);
    select_node(&mut app);
    app.pin_selected_to_project().unwrap();
    let text = std::fs::read_to_string(target).unwrap();
    assert!(text.contains("node = \"22.11.0\""));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn keyboard_navigation_changes_focus_and_quits() {
    let (root, paths, cwd) = fixture("keys");
    let mut app = App::new(paths, cwd);
    handle_key(&mut app, KeyCode::Tab);
    assert_eq!(app.focus, super::model::Focus::Versions);
    handle_key(&mut app, KeyCode::Char('q'));
    assert!(app.should_quit);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_input_returns_job() {
    let (root, paths, cwd) = fixture("install-input");
    let mut app = App::new(paths, cwd);
    select_node(&mut app);
    assert_eq!(handle_key(&mut app, KeyCode::Char('i')), None);
    for ch in "22".chars() {
        assert_eq!(handle_key(&mut app, KeyCode::Char(ch)), None);
    }
    assert_eq!(
        handle_key(&mut app, KeyCode::Enter),
        Some(super::model::Job::ResolveInstall {
            tool: "node".into(),
            req: "22".into(),
        })
    );
    assert_eq!(app.mode, super::model::InputMode::Normal);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn remote_enter_requires_install_confirmation_with_exact_target() {
    let (root, paths, cwd) = fixture("remote-confirm");
    let mut app = App::new(paths, cwd);
    select_node(&mut app);
    app.set_remote("node".into(), vec![remote("22.12.0", false)]);
    app.focus = super::model::Focus::Remote;
    assert_eq!(handle_key(&mut app, KeyCode::Enter), None);
    assert!(matches!(
        app.mode,
        super::model::InputMode::ConfirmInstall { ref resolved, ref tool, .. }
        if resolved == "22.12.0" && tool == "node"
    ));
    assert_eq!(
        handle_key(&mut app, KeyCode::Char('y')),
        Some(super::model::Job::Install {
            tool: "node".into(),
            req: "22.12.0".into(),
        })
    );
    assert_eq!(app.mode, super::model::InputMode::Normal);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_confirmation_can_be_declined() {
    let (root, paths, cwd) = fixture("remote-decline");
    let mut app = App::new(paths, cwd);
    select_node(&mut app);
    app.set_remote("node".into(), vec![remote("22.12.0", false)]);
    app.focus = super::model::Focus::Remote;
    handle_key(&mut app, KeyCode::Enter);
    assert_eq!(handle_key(&mut app, KeyCode::Char('n')), None);
    assert_eq!(app.mode, super::model::InputMode::Normal);
    assert_eq!(app.status, "install cancelled");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn uninstall_requires_confirmation() {
    let (root, paths, cwd) = fixture("uninstall-confirm");
    let mut app = App::new(paths, cwd);
    select_node(&mut app);
    assert_eq!(handle_key(&mut app, KeyCode::Char('x')), None);
    assert_eq!(
        app.mode,
        super::model::InputMode::ConfirmUninstall {
            tool: "node".into(),
            version: "22.11.0".into(),
        }
    );
    assert_eq!(
        handle_key(&mut app, KeyCode::Char('y')),
        Some(super::model::Job::Uninstall {
            tool: "node".into(),
            version: "22.11.0".into(),
        })
    );
    assert_eq!(app.mode, super::model::InputMode::Normal);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn search_filters_visible_tools() {
    let (root, paths, cwd) = fixture("search");
    let mut app = App::new(paths, cwd);
    assert!(app.visible_indices().len() > 1);
    handle_key(&mut app, KeyCode::Char('/'));
    for ch in "node".chars() {
        handle_key(&mut app, KeyCode::Char(ch));
    }
    assert_eq!(app.visible_indices().len(), 1);
    assert_eq!(
        app.selected_row().map(|row| row.name.as_str()),
        Some("node")
    );
    handle_key(&mut app, KeyCode::Enter);
    assert_eq!(app.mode, super::model::InputMode::Normal);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn marked_versions_use_bulk_uninstall_confirmation() {
    let (root, paths, cwd) = fixture("bulk");
    let mut app = App::new(paths, cwd);
    select_node(&mut app);
    assert_eq!(handle_key(&mut app, KeyCode::Char('m')), None);
    assert_eq!(app.marked.len(), 1);
    assert_eq!(handle_key(&mut app, KeyCode::Char('x')), None);
    assert!(matches!(
        app.mode,
        super::model::InputMode::ConfirmBulkUninstall { ref items } if items.len() == 1
    ));
    assert!(matches!(
        handle_key(&mut app, KeyCode::Char('y')),
        Some(super::model::Job::UninstallMany { ref items }) if items.len() == 1
    ));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn remote_filter_excludes_prereleases_in_stable_mode() {
    let (root, paths, cwd) = fixture("remote-filter");
    let mut app = App::new(paths, cwd);
    app.set_remote(
        "node".into(),
        vec![remote("22.11.0", false), remote("23.0.0-rc.1", true)],
    );
    let stable: Vec<&str> = app
        .filtered_remote_versions()
        .into_iter()
        .map(|version| version.version.as_str())
        .collect();
    assert_eq!(stable, vec!["22.11.0"]);
    app.cycle_remote_filter();
    assert_eq!(app.filtered_remote_versions().len(), 2);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn operation_log_scrolls_from_latest_entry() {
    let (root, paths, cwd) = fixture("log-scroll");
    let mut app = App::new(paths, cwd);
    for index in 0..8 {
        app.log(format!("operation {index}"));
    }
    handle_key(&mut app, KeyCode::Char('l'));
    assert!(app.show_log);
    assert_eq!(app.log_scroll, 0);
    handle_key(&mut app, KeyCode::Char('k'));
    handle_key(&mut app, KeyCode::Char('k'));
    assert_eq!(app.log_scroll, 2);
    handle_key(&mut app, KeyCode::Char('j'));
    assert_eq!(app.log_scroll, 1);
    app.log("new operation".into());
    assert_eq!(app.log_scroll, 0);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn visible_range_keeps_cursor_inside_scrolling_window() {
    assert_eq!(super::render::visible_range(4, 3, 10), 0..4);
    assert_eq!(super::render::visible_range(20, 0, 5), 0..5);
    assert_eq!(super::render::visible_range(20, 7, 5), 3..8);
    assert_eq!(super::render::visible_range(20, 19, 5), 15..20);
}

#[test]
fn render_draws_tools_versions_and_help() {
    let (root, paths, cwd) = fixture("render");
    let app = App::new(paths, cwd);
    let backend = TestBackend::new(180, 30);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    let text: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect();
    assert!(text.contains("node"));
    assert!(text.contains("22.11.0"));
    assert!(text.contains("Versions"));
    assert!(text.contains("q quit"));
    let _ = std::fs::remove_dir_all(root);
}
