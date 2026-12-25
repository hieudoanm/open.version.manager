use ovm_desktop::data::{self, ToolRow};
use ovm_desktop::state::{State, ThemeMode};
use ovm_desktop::{theme, view};
use std::path::PathBuf;

fn fixture_row() -> ToolRow {
    ToolRow {
        name: "node".into(),
        executables: vec!["node".into(), "npm".into()],
        resolved: Some("22.11.0".into()),
        req: Some("22".into()),
        source: "user",
        installed: vec!["20.18.1".into(), "22.11.0".into()],
    }
}

fn fixture_state() -> State {
    let mut state = State::default();
    state.snapshot.rows = vec![
        fixture_row(),
        ToolRow {
            name: "python".into(),
            executables: vec!["python3".into()],
            resolved: None,
            req: None,
            source: "unpinned",
            installed: vec![],
        },
    ];
    state.snapshot.mock = true;
    state.snapshot.ovm_home = PathBuf::from("/tmp/.ovm");
    state.select("node".into());
    state.req.text = "22".into();
    state
}

#[test]
fn theme_modes_cycle() {
    assert_eq!(ThemeMode::System.cycle(), ThemeMode::Light);
    assert_eq!(ThemeMode::Light.cycle(), ThemeMode::Dark);
    assert_eq!(ThemeMode::Dark.cycle(), ThemeMode::System);
    assert!(!ThemeMode::Light.effective(true));
    assert!(ThemeMode::Dark.effective(false));
    assert!(ThemeMode::System.effective(true));
    assert!(!ThemeMode::System.effective(false));
}

#[test]
fn kits_build_for_both_modes() {
    let _dark = theme::linear_kit(true);
    let _light = theme::linear_kit(false);
}

#[test]
fn view_tree_builds_for_selected_and_empty_states() {
    let state = fixture_state();
    let kit = theme::linear_kit(false);
    let _ = view::view(&state, &kit);

    let mut empty = State::default();
    empty.snapshot.rows.clear();
    empty.selected = None;
    let _ = view::view(&empty, &kit);
}

#[test]
fn select_sets_req_from_pin_and_clears_remote() {
    let mut state = fixture_state();
    state.remote = vec!["22.12.0".into()];
    state.remote_for = Some("node".into());
    state.select("python".into());
    assert_eq!(state.selected.as_deref(), Some("python"));
    assert!(state.remote.is_empty());
    assert!(state.req.text.is_empty());
}

#[test]
fn mock_snapshot_has_expected_rows() {
    let snap = data::mock_snapshot(std::path::Path::new("/tmp/project"));
    assert!(snap.mock);
    let node = snap.rows.iter().find(|r| r.name == "node").unwrap();
    assert_eq!(node.resolved.as_deref(), Some("22.11.0"));
    assert_eq!(node.source, "user");
    assert!(node.installed.contains(&"22.11.0".to_string()));
}

#[test]
fn installed_versions_reads_sorted_dirs() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = ovm_core::OpenVmPaths {
        root: tmp.path().to_path_buf(),
    };
    let installs = paths.installs_dir().join("node");
    std::fs::create_dir_all(installs.join("22.11.0")).unwrap();
    std::fs::create_dir_all(installs.join("20.0.0")).unwrap();
    std::fs::write(installs.join("not-a-dir"), b"x").unwrap();
    assert_eq!(
        data::installed_versions(&paths, "node"),
        vec!["20.0.0".to_string(), "22.11.0".to_string()]
    );
    assert!(data::installed_versions(&paths, "missing").is_empty());
}
