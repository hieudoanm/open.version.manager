use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Row, Table};

use super::model::{App, Focus, InputMode, ToolRow};

pub fn draw(frame: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(4),
        ])
        .split(frame.area());

    draw_header(frame, chunks[0], app);
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(34), Constraint::Percentage(66)])
        .split(chunks[1]);
    draw_tools(frame, body[0], app);
    draw_detail(frame, body[1], app);
    draw_footer(frame, chunks[2], app);
}

fn draw_header(frame: &mut Frame, area: Rect, app: &App) {
    let filter = if app.filter.is_empty() {
        String::new()
    } else {
        format!("  filter: {}", app.filter)
    };
    let line = Line::from(vec![
        Span::styled("ovm ", Style::default().add_modifier(Modifier::BOLD)),
        Span::styled("tui", Style::default().fg(Color::Cyan)),
        Span::raw("  "),
        Span::styled(
            app.snapshot.cwd.display().to_string(),
            Style::default().fg(Color::DarkGray),
        ),
        Span::styled(filter, Style::default().fg(Color::Yellow)),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn draw_tools(frame: &mut Frame, area: Rect, app: &App) {
    let visible = app.visible_indices();
    let range = visible_range(visible.len(), app.tool_cursor, table_capacity(area));
    let rows: Vec<Row> = visible
        .iter()
        .enumerate()
        .skip(range.start)
        .take(range.end - range.start)
        .map(|(position, index)| {
            let row = &app.snapshot.rows[*index];
            let style = if position == app.tool_cursor {
                selection_style(app.focus == Focus::Tools)
            } else {
                Style::default()
            };
            Row::new(vec![
                row.name.clone(),
                row.resolved.clone().unwrap_or_else(|| "—".into()),
                row.source.to_string(),
            ])
            .style(style)
        })
        .collect();
    let title = if app.filter.is_empty() {
        "Tools".to_string()
    } else {
        format!("Tools ({}/{})", visible.len(), app.snapshot.rows.len())
    };
    let table = Table::new(
        rows,
        [
            Constraint::Length(11),
            Constraint::Length(12),
            Constraint::Length(9),
        ],
    )
    .header(
        Row::new(vec!["tool", "resolved", "source"])
            .style(Style::default().add_modifier(Modifier::BOLD)),
    )
    .block(
        Block::default()
            .borders(Borders::ALL)
            .title(focus_title_owned(title, app.focus == Focus::Tools)),
    );
    frame.render_widget(table, area);
}

fn draw_detail(frame: &mut Frame, area: Rect, app: &App) {
    if app.show_doctor {
        draw_doctor(frame, area, app);
        return;
    }
    if app.show_log {
        draw_log(frame, area, app);
        return;
    }
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(8), Constraint::Min(1)])
        .split(area);
    draw_summary(frame, chunks[0], app);
    let lower = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[1]);
    draw_versions(frame, lower[0], app);
    draw_remote(frame, lower[1], app);
}

fn draw_summary(frame: &mut Frame, area: Rect, app: &App) {
    let lines = if let Some(row) = app.selected_row() {
        vec![
            Line::from(vec![
                Span::styled(
                    row.name.clone(),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw("  "),
                Span::styled(
                    row.resolved.clone().unwrap_or_else(|| "unpinned".into()),
                    Style::default().fg(if row.resolved.is_some() {
                        Color::Green
                    } else {
                        Color::Yellow
                    }),
                ),
            ]),
            Line::from(format!(
                "requirement: {}",
                row.req.as_deref().unwrap_or("—")
            )),
            Line::from(format!("executables: {}", row.executables.join(", "))),
            Line::from(format!(
                "project: {}",
                app.snapshot
                    .project_config
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "—".into())
            )),
            Line::from(format!("ovm home: {}", app.snapshot.ovm_home.display())),
            Line::from(format!("lock: {}", app.snapshot.lock_file.display())),
        ]
    } else {
        vec![Line::from("no tools match the current filter")]
    };
    frame.render_widget(
        Paragraph::new(lines).block(Block::default().borders(Borders::ALL).title("Detail")),
        area,
    );
}

fn draw_versions(frame: &mut Frame, area: Rect, app: &App) {
    let empty: &[String] = &[];
    let (versions, resolved): (&[String], Option<&str>) =
        app.selected_row().map_or((empty, None), |row: &ToolRow| {
            (&row.installed, row.resolved.as_deref())
        });
    let range = visible_range(versions.len(), app.version_cursor, table_capacity(area));
    let tool = app.selected_row().map(|row| row.name.clone());
    let rows: Vec<Row> = versions
        .iter()
        .enumerate()
        .skip(range.start)
        .take(range.end - range.start)
        .map(|(index, version)| {
            let selected = app.focus == Focus::Versions && index == app.version_cursor;
            let cursor = app.focus != Focus::Versions && index == app.version_cursor;
            let style = if selected || cursor {
                selection_style(selected)
            } else {
                Style::default()
            };
            let status = if Some(version.as_str()) == resolved {
                "resolved"
            } else {
                "installed"
            };
            let mark = tool
                .as_ref()
                .is_some_and(|tool| app.marked.contains(&(tool.clone(), version.clone())));
            Row::new(vec![
                if mark { "[x]" } else { "[ ]" }.to_string(),
                version.clone(),
                status.to_string(),
            ])
            .style(style)
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Length(4),
            Constraint::Percentage(66),
            Constraint::Percentage(30),
        ],
    )
    .header(
        Row::new(vec!["mark", "version", "status"])
            .style(Style::default().add_modifier(Modifier::BOLD)),
    )
    .block(
        Block::default()
            .borders(Borders::ALL)
            .title(focus_title("Versions", app.focus == Focus::Versions)),
    );
    frame.render_widget(table, area);
}

fn draw_remote(frame: &mut Frame, area: Rect, app: &App) {
    let versions = app.filtered_remote_versions();
    let range = visible_range(versions.len(), app.remote_cursor, table_capacity(area));
    let rows: Vec<Row> = versions
        .iter()
        .enumerate()
        .skip(range.start)
        .take(range.end - range.start)
        .map(|(index, version)| {
            let selected = app.focus == Focus::Remote && index == app.remote_cursor;
            let cursor = app.focus != Focus::Remote && index == app.remote_cursor;
            let style = if selected || cursor {
                selection_style(selected)
            } else {
                Style::default()
            };
            let mut annotations = Vec::new();
            if let Some(label) = &version.label {
                annotations.push(label.clone());
            }
            if version.prerelease {
                annotations.push("pre".to_string());
            }
            let date = version
                .date
                .as_deref()
                .and_then(|date| date.get(..10))
                .unwrap_or("")
                .to_string();
            Row::new(vec![version.version.clone(), date, annotations.join(" ")]).style(style)
        })
        .collect();
    let tool = app.remote_for.as_deref().unwrap_or("not loaded");
    let title = format!("Remote: {} [{}]", tool, app.remote_filter.label());
    let table = Table::new(
        rows,
        [
            Constraint::Percentage(50),
            Constraint::Length(11),
            Constraint::Percentage(39),
        ],
    )
    .header(
        Row::new(vec!["version", "date", "notes"])
            .style(Style::default().add_modifier(Modifier::BOLD)),
    )
    .block(
        Block::default()
            .borders(Borders::ALL)
            .title(focus_title_owned(title, app.focus == Focus::Remote)),
    );
    frame.render_widget(table, area);
    if let Some(error) = &app.remote_error {
        let message = Paragraph::new(Line::styled(
            format!("remote error: {error}"),
            Style::default().fg(Color::Red),
        ));
        frame.render_widget(
            message,
            Rect {
                y: area.y + area.height.saturating_sub(1),
                height: 1,
                ..area
            },
        );
    }
}

fn draw_log(frame: &mut Frame, area: Rect, app: &App) {
    let capacity = usize::from(area.height.saturating_sub(4)).max(1);
    let end = app.operation_log.len().saturating_sub(app.log_scroll);
    let start = end.saturating_sub(capacity);
    let mut lines: Vec<Line> = app.operation_log[start..end]
        .iter()
        .map(|entry| Line::from(entry.clone()))
        .collect();
    if lines.is_empty() {
        lines.push(Line::styled(
            "no operations logged yet",
            Style::default().fg(Color::DarkGray),
        ));
    }
    lines.push(Line::from(""));
    lines.push(Line::styled(
        format!(
            "j/k scroll · scrollback {} · press l to return",
            if app.log_scroll == 0 {
                "at latest".to_string()
            } else {
                format!("{} up", app.log_scroll)
            }
        ),
        Style::default().fg(Color::DarkGray),
    ));
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::default()
                .borders(Borders::ALL)
                .title("Operation log"),
        ),
        area,
    );
}

fn draw_doctor(frame: &mut Frame, area: Rect, app: &App) {
    let doctor = &app.snapshot.doctor;
    let lines = vec![
        Line::styled("doctor", Style::default().add_modifier(Modifier::BOLD)),
        Line::from(format!("root: {}", doctor.root.display())),
        Line::from(format!("config: {}", doctor.config.display())),
        Line::from(format!("shims: {}", doctor.shims.display())),
        Line::from(format!("installs: {}", doctor.installs.display())),
        Line::from(format!("cache: {}", doctor.cache.display())),
        Line::from(format!("plugins loaded: {}", doctor.plugins_loaded)),
        Line::from(format!("shim count: {}", doctor.shim_count)),
        Line::from(format!(
            "broken shims: {}",
            if doctor.broken_shims.is_empty() {
                "none".into()
            } else {
                doctor.broken_shims.join(", ")
            }
        )),
        Line::from(format!(
            "shims on PATH: {}",
            if doctor.shims_on_path { "yes" } else { "no" }
        )),
        Line::from(""),
        Line::styled(
            "press d to return to the tool detail view",
            Style::default().fg(Color::DarkGray),
        ),
    ];
    frame.render_widget(
        Paragraph::new(lines).block(Block::default().borders(Borders::ALL).title("Doctor")),
        area,
    );
}

fn draw_footer(frame: &mut Frame, area: Rect, app: &App) {
    let (first, color) = match &app.mode {
        InputMode::Search => (format!("/{}", app.input), Color::Yellow),
        InputMode::Install { tool } => (
            format!("install {tool} version requirement: {}", app.input),
            Color::Yellow,
        ),
        InputMode::ConfirmInstall {
            tool,
            req,
            resolved,
            target,
        } => (
            format!(
                "install {tool}@{req} → {resolved} into {}? y/n",
                target.display()
            ),
            Color::Yellow,
        ),
        InputMode::ConfirmUninstall { tool, version } => {
            (format!("uninstall {tool}@{version}? y/n"), Color::Yellow)
        }
        InputMode::ConfirmBulkUninstall { items } => (
            format!("uninstall {} marked versions? y/n", items.len()),
            Color::Yellow,
        ),
        InputMode::Normal => {
            let status = app.busy.clone().unwrap_or_else(|| app.status.clone());
            let color = if app.status.starts_with("error:") {
                Color::Red
            } else {
                Color::DarkGray
            };
            (status, color)
        }
    };
    let mut lines = vec![Line::styled(first, Style::default().fg(color))];
    for entry in app
        .operation_log
        .iter()
        .rev()
        .take(2)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        lines.push(Line::styled(
            entry.clone(),
            Style::default().fg(Color::DarkGray),
        ));
    }
    while lines.len() < 3 {
        lines.push(Line::from(""));
    }
    lines.push(Line::styled(
        "j/k move/scroll · Tab focus · / filter · v remote · f filter · Enter install remote · i install · m mark · x uninstall · d doctor · l log · c cancel · q quit",
        Style::default().fg(Color::DarkGray),
    ));
    frame.render_widget(Paragraph::new(lines), area);
}

fn table_capacity(area: Rect) -> usize {
    usize::from(area.height.saturating_sub(4)).max(1)
}

pub(super) fn visible_range(len: usize, cursor: usize, capacity: usize) -> std::ops::Range<usize> {
    if len <= capacity {
        return 0..len;
    }
    let start = cursor
        .saturating_add(1)
        .saturating_sub(capacity)
        .min(len - capacity);
    start..start + capacity
}

fn focus_title(title: &'static str, focused: bool) -> Span<'static> {
    if focused {
        Span::styled(
            title,
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(title, Style::default().fg(Color::DarkGray))
    }
}

fn focus_title_owned(title: String, focused: bool) -> Span<'static> {
    if focused {
        Span::styled(
            title,
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(title, Style::default().fg(Color::DarkGray))
    }
}

fn selection_style(active: bool) -> Style {
    if active {
        Style::default().bg(Color::DarkGray)
    } else {
        Style::default().fg(Color::DarkGray)
    }
}
