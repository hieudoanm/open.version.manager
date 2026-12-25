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
            Constraint::Length(2),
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
    let line = Line::from(vec![
        Span::styled("ovm ", Style::default().add_modifier(Modifier::BOLD)),
        Span::styled("tui", Style::default().fg(Color::Cyan)),
        Span::raw("  "),
        Span::styled(
            app.snapshot.cwd.display().to_string(),
            Style::default().fg(Color::DarkGray),
        ),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn draw_tools(frame: &mut Frame, area: Rect, app: &App) {
    let range = visible_range(
        app.snapshot.rows.len(),
        app.tool_cursor,
        table_capacity(area),
    );
    let rows: Vec<Row> = app
        .snapshot
        .rows
        .iter()
        .enumerate()
        .skip(range.start)
        .take(range.end - range.start)
        .map(|(index, row)| {
            let style = if index == app.tool_cursor {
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
            .title(focus_title("Tools", app.focus == Focus::Tools)),
    );
    frame.render_widget(table, area);
}

fn draw_detail(frame: &mut Frame, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(8), Constraint::Min(1)])
        .split(area);
    draw_summary(frame, chunks[0], app);
    draw_versions(frame, chunks[1], app);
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
        vec![Line::from("no tools registered")]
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
    let rows: Vec<Row> = versions
        .iter()
        .enumerate()
        .skip(range.start)
        .take(range.end - range.start)
        .map(|(index, version)| {
            let selected = app.focus == Focus::Versions && index == app.version_cursor;
            let cursor = app.focus == Focus::Tools && index == app.version_cursor;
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
            Row::new(vec![version.clone(), status.to_string()]).style(style)
        })
        .collect();
    let table = Table::new(
        rows,
        [Constraint::Percentage(70), Constraint::Percentage(30)],
    )
    .header(
        Row::new(vec!["version", "status"]).style(Style::default().add_modifier(Modifier::BOLD)),
    )
    .block(
        Block::default()
            .borders(Borders::ALL)
            .title(focus_title("Versions", app.focus == Focus::Versions)),
    );
    frame.render_widget(table, area);
}

fn draw_footer(frame: &mut Frame, area: Rect, app: &App) {
    let (first, color) = match &app.mode {
        InputMode::Install { tool } => (
            format!("install {tool} version requirement: {}", app.input),
            Color::Yellow,
        ),
        InputMode::ConfirmUninstall { tool, version } => {
            (format!("uninstall {tool}@{version}? y/n"), Color::Yellow)
        }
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
    let lines = vec![
        Line::styled(first, Style::default().fg(color)),
        Line::styled(
            "j/k move · Tab focus · i install · x uninstall · u user default · p project pin · r refresh · q quit",
            Style::default().fg(Color::DarkGray),
        ),
    ];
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

fn selection_style(active: bool) -> Style {
    if active {
        Style::default().bg(Color::DarkGray)
    } else {
        Style::default().fg(Color::DarkGray)
    }
}
