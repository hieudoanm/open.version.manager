use rune::{col, el, row, text, Color, El, ScrollSpec, TextStyle};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, TextInput};

use crate::actions::{self, Job};
use crate::data::ToolRow;
use crate::state::State;
use crate::theme;

fn heading(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).lh(size * 1.15)
}

fn card(children: Vec<El>, k: &Kit) -> El {
    col()
        .w_full()
        .gap(10.0)
        .padding(16.0)
        .fill(k.c.layer_01)
        .gradient(
            theme::with_alpha(k.c.layer_01, 0.96),
            theme::with_alpha(k.c.bg_deep, 0.98),
        )
        .border(1.0, k.c.border_muted)
        .radius(14.0)
        .clip_rounded(14.0)
        .shadow(10.0, 28.0, theme::with_alpha(Color::BLACK, 0.16))
        .children(children)
}

fn label(content: impl Into<String>, k: &Kit) -> El {
    text(content.into().to_uppercase())
        .font(k.ty.caption().tracking(0.8))
        .color(k.c.text_faint)
        .truncate()
}

fn badge(content: impl Into<String>, color: Color, k: &Kit) -> El {
    row()
        .items_center()
        .shrink()
        .px(8.0)
        .py(3.0)
        .radius(999.0)
        .fill(theme::with_alpha(color, 0.13))
        .border(1.0, theme::with_alpha(color, 0.32))
        .child(
            text(content.into())
                .font(k.ty.caption())
                .color(color)
                .truncate(),
        )
}

fn source_color(source: &str) -> Color {
    match source {
        "project" => theme::accent(),
        "user" => theme::cyan(),
        _ => theme::warning(),
    }
}

fn small_button(
    label: &'static str,
    variant: ButtonVariant,
    disabled: bool,
    on_press: impl Fn(&mut State) + 'static,
    k: &Kit,
) -> El {
    Button::new(label)
        .variant(variant)
        .control_size(ControlSize::Small)
        .disabled(disabled)
        .on_press(on_press)
        .build(k)
}

fn tool_row(state: &State, entry: &ToolRow, k: &Kit) -> El {
    let selected = state.selected.as_deref() == Some(entry.name.as_str());
    let name = entry.name.clone();
    let resolved = entry.resolved.clone().unwrap_or_else(|| "—".to_string());
    let installed = if entry.installed.is_empty() {
        "none".to_string()
    } else {
        entry.installed.join(", ")
    };

    let mut el_row = row()
        .key(format!("tool-row-{}", entry.name))
        .w_full()
        .items_center()
        .gap(10.0)
        .px(12.0)
        .py(9.0)
        .radius(10.0)
        .on_press(move |s: &mut State| s.select(name.clone()));
    if selected {
        el_row = el_row
            .fill(theme::with_alpha(theme::accent(), 0.12))
            .border(1.0, theme::with_alpha(theme::accent(), 0.4));
    } else {
        el_row = el_row.fill(k.c.layer_01).border(1.0, k.c.border_muted);
    }
    el_row
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(entry.name.clone())
                        .font(k.ty.small)
                        .color(k.c.text_base)
                        .truncate(),
                )
                .child(
                    text(installed)
                        .font(k.ty.caption())
                        .color(k.c.text_faint)
                        .truncate(),
                ),
        )
        .child(
            col()
                .items_end()
                .child(
                    text(resolved)
                        .font(k.ty.mono)
                        .color(k.c.text_base)
                        .truncate(),
                )
                .child(badge(entry.source, source_color(entry.source), k)),
        )
}

fn sidebar(state: &State, k: &Kit) -> El {
    let rows: Vec<El> = state
        .snapshot
        .rows
        .iter()
        .map(|row| tool_row(state, row, k))
        .collect();
    col()
        .key("tool-sidebar")
        .w(280.0)
        .h_full()
        .min_h(0.0)
        .child(
            col()
                .key("tool-sidebar-scroll")
                .grow(1.0)
                .flex_basis(0.0)
                .min_h(0.0)
                .w_full()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(
                    col()
                        .key("tool-sidebar-rows")
                        .w_full()
                        .gap(8.0)
                        .children(rows),
                ),
        )
}

fn version_row(tool: String, version: String, busy: bool, k: &Kit) -> El {
    row()
        .w_full()
        .items_center()
        .gap(10.0)
        .px(10.0)
        .py(6.0)
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_muted)
        .radius(8.0)
        .child(
            text(version.clone())
                .font(k.ty.mono)
                .color(k.c.text_base)
                .grow(1.0)
                .truncate(),
        )
        .child(
            Button::new("Remove")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .disabled(busy)
                .on_press(move |s: &mut State| {
                    actions::spawn(
                        s,
                        Job::Uninstall {
                            tool: tool.clone(),
                            version: version.clone(),
                        },
                    );
                })
                .build(k),
        )
}

fn doctor_card(state: &State, k: &Kit) -> El {
    let doctor = &state.snapshot.doctor;
    let broken = if doctor.broken_shims.is_empty() {
        "none".to_string()
    } else {
        doctor.broken_shims.join(", ")
    };
    card(
        vec![
            row()
                .w_full()
                .items_center()
                .child(
                    text("Doctor")
                        .font(heading(22.0, 600.0))
                        .color(k.c.text_base),
                )
                .child(el().grow(1.0))
                .child(badge(
                    if doctor.shims_on_path {
                        "PATH ok"
                    } else {
                        "PATH missing"
                    },
                    if doctor.shims_on_path {
                        theme::success()
                    } else {
                        theme::warning()
                    },
                    k,
                )),
            text(format!("root: {}", doctor.root.display()))
                .font(k.ty.mono)
                .color(k.c.text_muted),
            text(format!("config: {}", doctor.config.display()))
                .font(k.ty.mono)
                .color(k.c.text_muted),
            text(format!("shims: {}", doctor.shims.display()))
                .font(k.ty.mono)
                .color(k.c.text_muted),
            text(format!("installs: {}", doctor.installs.display()))
                .font(k.ty.mono)
                .color(k.c.text_muted),
            text(format!("cache: {}", doctor.cache.display()))
                .font(k.ty.mono)
                .color(k.c.text_muted),
            text(format!(
                "plugins loaded: {} · shim count: {} · broken shims: {}",
                doctor.plugins_loaded, doctor.shim_count, broken
            ))
            .font(k.ty.small)
            .color(if doctor.broken_shims.is_empty() {
                k.c.text_muted
            } else {
                theme::danger()
            }),
            small_button(
                "Back to tools",
                ButtonVariant::Outline,
                false,
                |s: &mut State| s.show_doctor = false,
                k,
            ),
        ],
        k,
    )
    .key("tool-detail-card")
}

fn detail(state: &State, k: &Kit) -> El {
    if state.show_doctor {
        return doctor_card(state, k);
    }
    let Some(entry) = state.selected_row() else {
        return card(
            vec![text("Select a tool on the left.").color(k.c.text_muted)],
            k,
        )
        .key("tool-detail-card");
    };
    let tool = entry.name.clone();
    let busy = state.busy.is_some();
    let req_empty = state.req.text.trim().is_empty();

    let mut children = vec![
        row()
            .w_full()
            .items_center()
            .child(
                text(entry.name.clone())
                    .font(heading(22.0, 600.0))
                    .color(k.c.text_base),
            )
            .child(el().grow(1.0))
            .child(badge(
                entry.resolved.clone().unwrap_or_else(|| "unpinned".into()),
                if entry.resolved.is_some() {
                    theme::success()
                } else {
                    theme::warning()
                },
                k,
            ))
            .child(badge(entry.source, source_color(entry.source), k)),
        text(format!(
            "requirement: {} · installed: {}",
            entry.req.clone().unwrap_or_else(|| "—".into()),
            if entry.installed.is_empty() {
                "none".into()
            } else {
                entry.installed.join(", ")
            }
        ))
        .font(k.ty.caption())
        .color(k.c.text_faint),
    ];

    if !entry.executables.is_empty() {
        children.push(
            text(entry.executables.join(", "))
                .font(k.ty.mono)
                .color(k.c.text_muted)
                .truncate(),
        );
    }

    // Requirement input + install.
    let install_tool = tool.clone();
    let install_tool_submit = tool.clone();
    children.push(
        row()
            .w_full()
            .items_end()
            .gap(10.0)
            .child(
                TextInput::new(&state.req)
                    .label("Version requirement")
                    .placeholder("22, >=20, ~3.13, lts…")
                    .on_edit(|s: &mut State| &mut s.req)
                    .on_submit(move |s: &mut State, _| {
                        let req = s.req.text.trim().to_string();
                        if !req.is_empty() {
                            actions::spawn(
                                s,
                                Job::Install {
                                    tool: install_tool_submit.clone(),
                                    req,
                                },
                            );
                        }
                    })
                    .build(k)
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(small_button(
                "Install",
                ButtonVariant::Submit,
                busy || req_empty,
                move |s: &mut State| {
                    let req = s.req.text.trim().to_string();
                    if !req.is_empty() {
                        actions::spawn(
                            s,
                            Job::Install {
                                tool: install_tool.clone(),
                                req,
                            },
                        );
                    }
                },
                k,
            )),
    );

    // Pin actions.
    let use_tool = tool.clone();
    let pin_tool = tool.clone();
    let remote_tool = tool.clone();
    children.push(
        row()
            .w_full()
            .gap(10.0)
            .child(small_button(
                "Set as user default",
                ButtonVariant::Outline,
                busy || req_empty,
                move |s: &mut State| {
                    let req = s.req.text.trim().to_string();
                    if !req.is_empty() {
                        actions::spawn(
                            s,
                            Job::UseDefault {
                                tool: use_tool.clone(),
                                req,
                            },
                        );
                    }
                },
                k,
            ))
            .child(small_button(
                "Pin to project",
                ButtonVariant::Outline,
                busy || req_empty,
                move |s: &mut State| {
                    let req = s.req.text.trim().to_string();
                    if !req.is_empty() {
                        actions::spawn(
                            s,
                            Job::PinProject {
                                tool: pin_tool.clone(),
                                req,
                            },
                        );
                    }
                },
                k,
            ))
            .child(small_button(
                "Remote versions",
                ButtonVariant::Ghost,
                busy,
                move |s: &mut State| {
                    actions::spawn(
                        s,
                        Job::Remote {
                            tool: remote_tool.clone(),
                        },
                    );
                },
                k,
            )),
    );

    // Installed versions.
    children.push(label("Installed", k));
    if entry.installed.is_empty() {
        children.push(
            text("No versions installed yet.")
                .font(k.ty.small)
                .color(k.c.text_faint),
        );
    } else {
        children.extend(
            entry
                .installed
                .iter()
                .map(|version| version_row(tool.clone(), version.clone(), busy, k)),
        );
    }

    // Remote versions (on demand).
    if state.remote_for.as_deref() == Some(tool.as_str()) && !state.remote.is_empty() {
        children.push(label("Remote", k));
        let mut remote_els: Vec<El> = state
            .remote
            .iter()
            .take(12)
            .map(|version| {
                let v = version.clone();
                let install_tool = tool.clone();
                row()
                    .w_full()
                    .items_center()
                    .gap(10.0)
                    .px(10.0)
                    .py(4.0)
                    .child(
                        text(version.clone())
                            .font(k.ty.mono)
                            .color(k.c.text_muted)
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(
                        Button::new("Install")
                            .variant(ButtonVariant::Ghost)
                            .control_size(ControlSize::Small)
                            .disabled(busy)
                            .on_press(move |s: &mut State| {
                                actions::spawn(
                                    s,
                                    Job::Install {
                                        tool: install_tool.clone(),
                                        req: v.clone(),
                                    },
                                );
                            })
                            .build(k),
                    )
            })
            .collect();
        if state.remote.len() > 12 {
            remote_els.push(
                text(format!("… {} more", state.remote.len() - 12))
                    .font(k.ty.caption())
                    .color(k.c.text_faint),
            );
        }
        children.extend(remote_els);
    }

    card(children, k).key("tool-detail-card")
}

fn header(state: &State, k: &Kit) -> El {
    row()
        .w_full()
        .items_center()
        .gap(14.0)
        .child(
            col()
                .child(
                    text("OVM Desktop")
                        .font(heading(20.0, 650.0))
                        .color(k.c.text_base),
                )
                .child(
                    text("dev tool & runtime version manager")
                        .font(k.ty.caption())
                        .color(k.c.text_faint),
                ),
        )
        .child(el().grow(1.0))
        .child(
            text(state.snapshot.ovm_home.display().to_string())
                .font(k.ty.mono)
                .color(k.c.text_faint)
                .truncate(),
        )
        .child(small_button(
            "Refresh",
            ButtonVariant::Outline,
            state.busy.is_some(),
            |s: &mut State| actions::refresh(s),
            k,
        ))
        .child(small_button(
            "Doctor",
            ButtonVariant::Outline,
            state.busy.is_some(),
            |s: &mut State| s.show_doctor = !s.show_doctor,
            k,
        ))
        .child(
            Button::new(state.theme.label())
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut State| s.theme = s.theme.cycle())
                .build(k),
        )
}

fn operations_panel(state: &State, k: &Kit) -> El {
    let mut children: Vec<El> = Vec::new();
    if let Some(active) = &state.busy {
        let mut line = row()
            .w_full()
            .items_center()
            .gap(10.0)
            .child(badge("active", theme::accent(), k))
            .child(
                text(active.clone())
                    .font(k.ty.small)
                    .color(k.c.text_base)
                    .truncate(),
            )
            .child(el().grow(1.0))
            .child(
                Button::new("Cancel")
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .disabled(state.cancelling)
                    .on_press(|s: &mut State| actions::cancel_active(s))
                    .build(k),
            );
        if state.cancelling {
            line = line.child(
                text("cancelling…")
                    .font(k.ty.caption())
                    .color(theme::warning()),
            );
        }
        children.push(line);
        if let Some(progress) = &state.progress {
            children.push(
                text(progress.clone())
                    .font(k.ty.caption())
                    .color(k.c.text_faint)
                    .truncate(),
            );
        }
    }
    for (index, job) in state.queue.iter().enumerate() {
        children.push(
            row()
                .w_full()
                .items_center()
                .gap(10.0)
                .child(badge("queued", theme::warning(), k))
                .child(
                    text(job.label())
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .truncate(),
                )
                .child(el().grow(1.0))
                .child(
                    Button::new("Drop")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut State| actions::remove_queued(s, index))
                        .build(k),
                ),
        );
    }
    for operation in state.operations.iter().rev().take(4).rev() {
        children.push(
            row()
                .w_full()
                .items_center()
                .gap(10.0)
                .child(badge(
                    if operation.ok { "done" } else { "failed" },
                    if operation.ok {
                        theme::success()
                    } else {
                        theme::danger()
                    },
                    k,
                ))
                .child(
                    text(format!("{} — {}", operation.label, operation.outcome))
                        .font(k.ty.caption())
                        .color(k.c.text_faint)
                        .truncate(),
                ),
        );
    }
    col().w_full().gap(6.0).children(children)
}

fn status_bar(state: &State, k: &Kit) -> El {
    let mut parts = vec![format!("cwd: {}", state.snapshot.cwd.display())];
    if let Some(project) = &state.snapshot.project_config {
        parts.push(format!("project: {}", project.display()));
    }
    parts.push(format!("lock: {}", state.snapshot.lock_file.display()));
    if state.snapshot.mock {
        parts.push("mock data".to_string());
    }
    row()
        .w_full()
        .items_center()
        .gap(16.0)
        .px(4.0)
        .child(
            text(parts.join("  ·  "))
                .font(k.ty.caption())
                .color(k.c.text_faint)
                .truncate()
                .grow(1.0),
        )
        .child(
            text(if state.busy.is_some() {
                state.busy.clone().unwrap_or_default()
            } else {
                state.status.clone()
            })
            .font(k.ty.caption())
            .color(if state.status.starts_with("error:") {
                theme::danger()
            } else {
                k.c.text_muted
            })
            .truncate(),
        )
}

pub fn view(state: &State, k: &Kit) -> El {
    col().w_full().h_full().fill(k.c.page).child(
        col()
            .w_full()
            .h_full()
            .min_h(0.0)
            .px(22.0)
            .py(18.0)
            .gap(14.0)
            .child(el().h(8.0))
            .child(header(state, k))
            .child(
                row()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .gap(14.0)
                    .child(sidebar(state, k))
                    .child(
                        col()
                            .key("tool-detail-scroll")
                            .grow(1.0)
                            .flex_basis(0.0)
                            .min_w(0.0)
                            .h_full()
                            .min_h(0.0)
                            .scroll(ScrollSpec {
                                stick_bottom: false,
                            })
                            .child(detail(state, k)),
                    ),
            )
            .child({
                if state.busy.is_some() || !state.queue.is_empty() || !state.operations.is_empty() {
                    operations_panel(state, k).key("operations-panel")
                } else {
                    el().key("operations-panel")
                }
            })
            .child(status_bar(state, k))
            .child(
                text("Native Rust · Rune GPU interface · ovm-core + plugin fetchers")
                    .font(k.ty.caption())
                    .color(k.c.text_faint),
            ),
    )
}
