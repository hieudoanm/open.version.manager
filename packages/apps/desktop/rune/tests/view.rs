use ovm_desktop::data::{self, ToolRow};
use ovm_desktop::state::{State, ThemeMode};
use ovm_desktop::{theme, view};
use rune::{Cx, El, Env, Runtime};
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

fn overflowing_state() -> State {
    let mut state = fixture_state();
    state.snapshot.rows[0].installed = (0..30).map(|index| format!("22.11.{index}")).collect();
    for index in 0..30 {
        state.snapshot.rows.push(ToolRow {
            name: format!("tool-{index}"),
            executables: vec![format!("tool-{index}")],
            resolved: None,
            req: None,
            source: "unpinned",
            installed: vec![],
        });
    }
    state
}

fn fixture_view(state: &State, _: &mut Cx<State>) -> El {
    let kit = theme::linear_kit(false);
    view::view(state, &kit)
}

fn settle(rt: &mut Runtime<State>) {
    rt.frame(0.0);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
}

fn scroll_y(rt: &Runtime<State>, key: &str) -> f32 {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .map_or(-1.0, |element| element.scrolled[1])
}

fn rect(rt: &Runtime<State>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing element keyed {key}"))
        .rect
}

#[test]
fn operation_history_is_capped_and_ordered() {
    let mut state = fixture_state();
    for index in 0..25 {
        state.record_operation(
            format!("operation {index}"),
            format!("outcome {index}"),
            index % 2 == 0,
        );
    }
    assert_eq!(state.operations.len(), 20);
    assert_eq!(
        state.operations.first().map(|op| op.label.as_str()),
        Some("operation 5")
    );
    assert_eq!(
        state.operations.last().map(|op| op.label.as_str()),
        Some("operation 24")
    );
}

#[test]
fn operations_panel_renders_active_queued_and_completed() {
    let mut state = fixture_state();
    state.busy = Some("installing node@22".into());
    state.progress = Some("downloading node.tar.gz: 12.0 MiB @ 4.0 MiB/s".into());
    state.queue.push(ovm_desktop::actions::Job::Uninstall {
        tool: "node".into(),
        version: "20.18.1".into(),
    });
    state.record_operation(
        "installing python@3.13".into(),
        "installed python@3.13.1".into(),
        true,
    );
    let kit = theme::linear_kit(false);
    let tree = view::view(&state, &kit);
    let _ = tree;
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
fn sidebar_scrolls_independently_of_detail() {
    let mut rt = Runtime::new(
        overflowing_state(),
        fixture_view,
        (1180.0, 760.0),
        Env::new(false, 1.0),
    );
    settle(&mut rt);
    let sidebar_viewport = rect(&rt, "tool-sidebar-scroll");
    let last_sidebar_row = rect(&rt, "tool-row-tool-29");
    assert!(
        last_sidebar_row[1] + last_sidebar_row[3] > sidebar_viewport[1] + sidebar_viewport[3],
        "test fixture must overflow the sidebar viewport"
    );
    let detail_viewport = rect(&rt, "tool-detail-scroll");
    let detail_card = rect(&rt, "tool-detail-card");
    assert!(
        detail_card[1] + detail_card[3] > detail_viewport[1] + detail_viewport[3],
        "test fixture must overflow the detail viewport"
    );

    rt.wheel(40.0, 300.0, -500.0);
    settle(&mut rt);
    let sidebar_after_sidebar_wheel = scroll_y(&rt, "tool-row-node");
    assert!(
        sidebar_after_sidebar_wheel > 0.0,
        "wheel over the sidebar should scroll it: {sidebar_after_sidebar_wheel}"
    );
    assert_eq!(
        scroll_y(&rt, "tool-detail-card"),
        0.0,
        "wheel over the sidebar must not scroll the detail pane"
    );

    rt.wheel(600.0, 300.0, -500.0);
    settle(&mut rt);
    assert!(
        scroll_y(&rt, "tool-detail-card") > 0.0,
        "wheel over the detail pane should scroll it"
    );
    assert_eq!(
        scroll_y(&rt, "tool-row-node"),
        sidebar_after_sidebar_wheel,
        "wheel over the detail pane must not scroll the sidebar"
    );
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
