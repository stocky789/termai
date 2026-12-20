//! Read saved events on demand, without persisting another copy of commands.
use super::*;
use crate::{agent_files::recovery, threads};
use std::sync::Arc;

struct Row {
    at: u64,
    label: String,
    detail: String,
    thread: String,
    backup: Option<recovery::Backup>,
}

fn event(item: threads::Item) -> Option<String> {
    use threads::Kind::*;
    Some(match item.kind {
        Step { call, state, .. } => {
            let subject = match call.name.as_str() {
                "run_command" => call.args["command"].as_str(),
                "read_file" | "edit_file" | "write_file" => call.args["path"].as_str(),
                _ => None,
            }
            .unwrap_or_default();
            format!("{} \u{b7} {state}   {subject}", call.name.replace('_', " "))
        }
        Tool { tool, status, .. } => format!("{tool} · {status}   {}", item.text),
        Remote { agent, what, state, text, .. } => {
            let mut label = format!("Remote {what} · {state}   {agent}");
            if matches!(what.as_str(), "run" | "copy") {
                label.push_str("   ");
                label.push_str(&text);
            }
            label
        }
        Permission { title, answered, .. } => format!("Approval · {}   {title}", answered.as_deref().unwrap_or("pending")),
        _ => return None,
    })
}

fn load(store: threads::Store, tab: i32) -> (Vec<Row>, String) {
    let mut rows = vec![];
    let mut missing = 0;
    if !store.enabled() {
        return (rows, "History is unavailable in demo mode.".into());
    }
    if tab == 2 {
        let (backups, failed) = match recovery::list() {
            Ok(v) => v,
            Err(e) => return (rows, e),
        };
        missing = failed;
        for b in backups {
            rows.push(Row {
                at: b.at,
                label: format!("{} · {}", b.action, b.path.strip_prefix(r"\\?\").unwrap_or(&b.path)),
                detail: b.account.clone(),
                thread: String::new(),
                backup: Some(b),
            });
        }
    } else {
        for meta in &store.list {
            let Some(saved) = store.load(&meta.id) else {
                missing += 1;
                continue;
            };
            for item in saved.body.items.into_iter().rev() {
                let at = item.at;
                if let Some(text) = event(item) {
                    rows.push(Row {
                        at,
                        label: text.chars().take(512).collect(),
                        detail: format!("{} · {} · {}", meta.host, meta.model, meta.title),
                        thread: meta.id.clone(),
                        backup: None,
                    });
                }
            }
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r.at));
    }
    (
        rows,
        if missing == 0 {
            String::new()
        } else {
            format!("Could not open {missing} saved records. Check file and keychain access.")
        },
    )
}

type Results = Arc<(Vec<Row>, String)>;

pub(super) fn invalidate(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        // Discard results from any load that started before the change.
        d.remove::<uuid::Uuid>(tid("activity_job"));
        d.remove::<Results>(tid("activity_rows"));
        d.insert_temp(tid("activity_reload"), true);
    });
}

pub(crate) fn poll(app: &mut App, ctx: &egui::Context) {
    if let Some(result) = tmp::<Result<String, String>>(ctx, "restore_result") {
        set_tmp::<Result<String, String>>(ctx, "restore_result", None);
        set_tmp(ctx, "restoring", Some(false));
        invalidate(ctx);
        match result {
            Ok(path) => app.toast_success(ctx, format!("Restored {path}")),
            Err(e) => app.toast_error(ctx, e),
        }
    }
}

pub(super) fn show(app: &mut App, ui: &mut egui::Ui, tab: i32, changed: bool) {
    let ctx = ui.ctx().clone();
    let frame = ctx.cumulative_frame_nr();
    let entered = tmp::<u64>(&ctx, "activity_frame").is_none_or(|n| n + 1 < frame);
    set_tmp(&ctx, "activity_frame", Some(frame));
    let hint = if tab == 2 {
        "The last 100 backups are encrypted on this device. Restore saves the current version first and stops if the file has changed. Reconnect to the same SSH account for remote files."
    } else {
        "Tool calls and approvals from saved threads. Only edits and overwrites through TermAI’s file tools have backups. Shell commands and external tools are outside recovery."
    };
    ui.label(RichText::new(hint).color(style::TEXT_TERTIARY));
    ui.add_space(style::SP_8);
    let mut q: String = tmp(&ctx, "activity_search").unwrap_or_default();
    if changed {
        q.clear();
    }
    let refresh = ui
        .horizontal(|ui| {
            if ui.add(style::field(&mut q, "Search hosts and actions").desired_width(280.0)).changed() || changed {
                set_tmp(&ctx, "activity_search", Some(q.clone()));
                set_tmp(&ctx, "activity_count", Some(50usize));
            }
            btn(Kind::Secondary, "Refresh").small().ui(ui).clicked()
        })
        .inner;
    if changed || entered || refresh || tmp(&ctx, "activity_reload").unwrap_or(false) {
        let store = app.threads.clone();
        let id = uuid::Uuid::new_v4();
        set_tmp(&ctx, "activity_job", Some(id));
        set_tmp(&ctx, "activity_reload", Some(false));
        set_tmp::<Results>(&ctx, "activity_rows", None);
        let ctx = ctx.clone();
        crate::session::runtime().spawn_blocking(move || {
            let rows = Arc::new(load(store, tab));
            ctx.data_mut(|d| {
                if d.get_temp(tid("activity_job")) == Some(id) {
                    d.insert_temp(tid("activity_rows"), rows);
                }
            });
            ctx.request_repaint();
        });
    }
    ui.add_space(style::SP_12);
    let Some(rows) = tmp::<Results>(&ctx, "activity_rows") else {
        ui.spinner();
        return;
    };
    if !rows.1.is_empty() {
        ui.label(&rows.1);
    }
    let query = q.trim().to_lowercase();
    let mut shown = 0;
    let count = tmp(&ctx, "activity_count").unwrap_or(50usize);
    for row in &rows.0 {
        if !query.is_empty() && !row.label.to_lowercase().contains(&query) && !row.detail.to_lowercase().contains(&query) {
            continue;
        }
        if shown == count {
            if btn(Kind::Ghost, "Show more").ui(ui).clicked() {
                set_tmp(&ctx, "activity_count", Some(count + 50));
            }
            break;
        }
        shown += 1;
        style::divider(ui);
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                vec2((ui.available_width() - 110.0).max(80.0), 48.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.add(egui::Label::new(row.label.replace(['\r', '\n'], " ")).truncate())
                        .on_hover_text(&row.label);
                    let detail = format!("{}   {}", threads::stamp(row.at), row.detail);
                    ui.add(egui::Label::new(RichText::new(&detail).color(style::TEXT_TERTIARY).size(style::TS_SMALL)).truncate())
                        .on_hover_text(detail);
                },
            );
            if let Some(b) = &row.backup {
                if tmp(&ctx, "restoring").unwrap_or(false) {
                    ui.spinner();
                } else if let Some(host) = b.target(app) {
                    if btn(Kind::Secondary, "Restore")
                        .small()
                        .ui(ui)
                        .on_hover_text("Replace the current contents with the version before this action")
                        .clicked()
                    {
                        set_tmp(&ctx, "restoring", Some(true));
                        let b = b.clone();
                        let ctx = ctx.clone();
                        crate::session::runtime().spawn(async move {
                            let result = b.restore(host).await.map(|_| b.path);
                            set_tmp(&ctx, "restore_result", Some(result));
                            ctx.request_repaint();
                        });
                    }
                } else {
                    ui.label("Offline")
                        .on_hover_text("Connect to the original server and account to restore.");
                }
            } else if btn(Kind::Ghost, "View thread").small().ui(ui).clicked() {
                app.show_thread(&row.thread, &ctx);
            }
        });
    }
    if shown == 0 {
        ui.label(if !query.is_empty() {
            "No matches."
        } else if tab == 2 {
            "No file backups yet."
        } else {
            "No saved agent actions yet."
        });
    }
}

#[test]
fn invalidating_activity_drops_cached_rows_and_pending_load() {
    let ctx = egui::Context::default();
    let rows: Results = Arc::new((vec![], String::new()));
    set_tmp(&ctx, "activity_rows", Some(rows));
    set_tmp(&ctx, "activity_job", Some(uuid::Uuid::new_v4()));
    invalidate(&ctx);
    assert!(tmp::<Results>(&ctx, "activity_rows").is_none());
    assert!(tmp::<uuid::Uuid>(&ctx, "activity_job").is_none());
    assert_eq!(tmp(&ctx, "activity_reload"), Some(true));
}

#[test]
fn remote_activity_includes_commands_and_paths_but_omits_input_and_output() {
    for (what, text) in [("run", "ls /tmp"), ("copy", "/tmp/config.ini"), ("input", "secret")] {
        let row = event(threads::Item {
            kind: threads::Kind::Remote {
                thread: "source".into(),
                agent: "Alice".into(),
                what: what.into(),
                text: text.into(),
                state: "done".into(),
                output: "private".into(),
                secs: 1.0,
                exit: None,
            },
            ..Default::default()
        })
        .unwrap();
        assert_eq!(row.contains(text), what != "input");
        assert!(row.contains("Alice") && !row.contains("private"));
    }
}

#[test]
fn activity_shows_paths_without_copying_file_contents() {
    let item = threads::Item {
        kind: threads::Kind::Step {
            call: threads::Call {
                name: "write_file".into(),
                args: serde_json::json!({"path":"config.ini","content":"private"}),
                ..Default::default()
            },
            state: "done".into(),
            result: None,
            output: "private".into(),
            secs: 1.0,
            exit: None,
        },
        ..Default::default()
    };
    let row = event(item).unwrap();
    assert!(row.contains("config.ini") && row.contains("done") && !row.contains("private"));
    assert!(event(threads::Item::default()).is_none());
}
