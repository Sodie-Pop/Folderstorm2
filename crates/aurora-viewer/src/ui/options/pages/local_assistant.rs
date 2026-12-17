//! Folderstorm: Preferences › Local assistant, a page of the System section
//! (FEATURES.md 4.1, 4.4 and 4.5; Folderstorm (C++)'s
//! panel_preferences_local_assistant.xml and doc/plans/assistant-*.md).
//! Access with the bridge's state, "this session only", the permission
//! presets; the recent activity; the Setup rows. Privacy keeps one row
//! that leads here ([`link`]). The token is never shown nor copied.

use super::super::cx::{Cx, Nothing, field};
use super::super::{segmented, toggle};
use super::folderstorm_search::words;
use crate::mcp_bridge::{self, setup};
use crate::ui::widgets;
use folderstorm_mcp_bridge::server::Outcome;
use folderstorm_mcp_bridge::{Class, Level, LocalAssistant, Preset};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// "Custom" chosen while the levels still match a preset: the individual
/// rows stay open (choosing Custom changes no level).
static CUSTOM_OPEN: AtomicBool = AtomicBool::new(false);
/// The assistant picked in Setup.
static CLIENT: AtomicU8 = AtomicU8::new(0);
/// "Copy configuration" was used since the page opened.
static COPIED: AtomicBool = AtomicBool::new(false);

/// Recent activity entries shown.
const SHOWN_ACTIVITY: usize = 5;

fn client() -> setup::Client {
    match CLIENT.load(Ordering::Relaxed) {
        1 => setup::Client::Cursor,
        2 => setup::Client::Codex,
        _ => setup::Client::ClaudeCode,
    }
}

fn set_client(client: setup::Client) {
    let n = match client {
        setup::Client::ClaudeCode => 0,
        setup::Client::Cursor => 1,
        setup::Client::Codex => 2,
    };
    CLIENT.store(n, Ordering::Relaxed);
}

/// Store new settings where they are in force: the session's copy, or the
/// saved settings (true: the app saves them).
fn store(s: &mut crate::settings::Settings, session: Option<LocalAssistant>, new: LocalAssistant) -> bool {
    if session.is_some() {
        mcp_bridge::set_session(Some(new));
        false
    } else {
        let changed = s.local_assistant != new;
        s.local_assistant = new;
        changed
    }
}

/// The row Privacy keeps: whether access is on, and the way to this page.
pub(in crate::ui::options) fn link(cx: &mut Cx) {
    use aurora_i18n::tr;
    let p = cx.p;
    let on = mcp_bridge::session().unwrap_or(cx.s.local_assistant).enabled;
    // its own group, so that the search names its place (Privacy ›)
    cx.group(tr!("fs-mcp-group"), |cx| {
        cx.link_as("privacy.local_assistant");
        words(cx, &["fs-search-mcp"]).row_with(tr!("fs-mcp-group"), tr!("fs-mcp-link-help"), &Nothing, |ui, _, st, _| {
            let state = if on { tr!("fs-mcp-link-on") } else { tr!("fs-mcp-status-off") };
            ui.label(egui::RichText::new(state).size(12.5).color(p.muted));
            let button = tr!("fs-mcp-link-button");
            if widgets::action_button(ui, &p, "arrow-right", button, widgets::ActionKind::Flat, egui::vec2(0.0, 26.0)).clicked() {
                st.go_to = Some((super::super::Page::LocalAssistant, 0, None));
            }
            false
        });
    });
}

/// The page: access, the recent activity, the setup.
pub(in crate::ui::options) fn page(cx: &mut Cx) {
    use aurora_i18n::tr;
    let p = cx.p;
    let session = mcp_bridge::session();
    let current = session.unwrap_or(cx.s.local_assistant);
    // the bridge's state, read once for the three groups
    let status = mcp_bridge::status();
    cx.group(tr!("fs-mcp-access"), |cx| {
        cx.note(tr!("fs-mcp-access-note"));
        // access, saved or for this session only
        if session.is_none() {
            words(cx, &["fs-search-mcp"]).toggle(tr!("fs-mcp-allow"), tr!("fs-mcp-allow-hint"), &field!(local_assistant.enabled));
        } else {
            words(cx, &["fs-search-mcp"]).row(tr!("fs-mcp-allow"), tr!("fs-mcp-allow-hint"), &Nothing, |ui, s| {
                let mut new = current;
                if toggle(ui, &p, &mut new.enabled) {
                    store(s, session, new);
                }
                false
            });
        }
        // what the bridge does now, beside the switch: a coloured pill
        cx.link_as("local_assistant.status");
        words(cx, &["fs-search-mcp"]).row(tr!("fs-mcp-status"), tr!("fs-mcp-status-hint"), &Nothing, |ui, _| {
            let (text, color) = match (status.port, &status.failure) {
                (Some(port), _) => (tr!("fs-mcp-status-ready", port = port.to_string()), p.success),
                (None, Some(reason)) if current.enabled => (tr!("fs-mcp-status-failed", reason = reason.clone()), p.danger),
                _ => (tr!("fs-mcp-status-off").to_owned(), p.muted),
            };
            status_pill(ui, &text, color);
            false
        });
        cx.link_as("local_assistant.session_only");
        words(cx, &["fs-search-mcp"]).row(tr!("fs-mcp-session-only"), tr!("fs-mcp-session-only-hint"), &Nothing, |ui, s| {
            let mut only = session.is_some();
            if toggle(ui, &p, &mut only) {
                mcp_bridge::set_session(only.then_some(s.local_assistant));
            }
            false
        });

        // the presets; Custom opens the individual levels
        let derived = current.permissions.preset();
        let shown = if CUSTOM_OPEN.load(Ordering::Relaxed) {
            Preset::Custom
        } else {
            derived
        };
        let choices = [
            (Preset::ReadOnly, tr!("fs-mcp-preset-read-only"), false),
            (Preset::AskBeforeChanges, tr!("fs-mcp-preset-ask"), false),
            (Preset::Custom, tr!("fs-mcp-preset-custom"), false),
        ];
        let saved_permissions = field!(local_assistant.permissions);
        let track: &dyn super::super::cx::Track = if session.is_none() { &saved_permissions } else { &Nothing };
        words(cx, &["fs-search-mcp"])
            .wide()
            .row(tr!("fs-mcp-permissions"), tr!("fs-mcp-permissions-hint"), track, |ui, s| {
                let mut preset = shown;
                if !segmented(ui, &p, &mut preset, &choices) || preset == shown {
                    return false;
                }
                CUSTOM_OPEN.store(preset == Preset::Custom, Ordering::Relaxed);
                if preset == Preset::Custom {
                    return false;
                }
                store(
                    s,
                    session,
                    LocalAssistant {
                        permissions: preset.permissions(),
                        ..current
                    },
                )
            });
        cx.conditional(shown == Preset::Custom, |cx| {
            let rows = [
                (
                    Class::Read,
                    tr!("fs-mcp-read"),
                    tr!("fs-mcp-read-hint"),
                    field!(local_assistant.permissions.read),
                ),
                (
                    Class::Edit,
                    tr!("fs-mcp-edit"),
                    tr!("fs-mcp-edit-hint"),
                    field!(local_assistant.permissions.edit),
                ),
                (
                    Class::Move,
                    tr!("fs-mcp-move"),
                    tr!("fs-mcp-move-hint"),
                    field!(local_assistant.permissions.move_),
                ),
                (
                    Class::Wear,
                    tr!("fs-mcp-wear"),
                    tr!("fs-mcp-wear-hint"),
                    field!(local_assistant.permissions.wear),
                ),
                (
                    Class::Trash,
                    tr!("fs-mcp-trash"),
                    tr!("fs-mcp-trash-hint"),
                    field!(local_assistant.permissions.trash),
                ),
                (
                    Class::Camera,
                    tr!("fs-mcp-camera"),
                    tr!("fs-mcp-camera-hint"),
                    field!(local_assistant.permissions.camera),
                ),
                // Folderstorm: phase 3, part 4 (navigation)
                (
                    Class::Navigation,
                    tr!("fs-mcp-navigation"),
                    tr!("fs-mcp-navigation-hint"),
                    field!(local_assistant.permissions.navigation),
                ),
                (
                    Class::Content,
                    tr!("fs-mcp-content"),
                    tr!("fs-mcp-content-hint"),
                    field!(local_assistant.permissions.content),
                ),
                // Folderstorm: object inspection and lifecycle (mcp-objects.md)
                (
                    Class::Objects,
                    tr!("fs-mcp-objects"),
                    tr!("fs-mcp-objects-hint"),
                    field!(local_assistant.permissions.objects),
                ),
                (
                    Class::Take,
                    tr!("fs-mcp-take"),
                    tr!("fs-mcp-take-hint"),
                    field!(local_assistant.permissions.take),
                ),
                // Folderstorm: scripts inside objects (mcp-task-scripts.md)
                (
                    Class::Scripts,
                    tr!("fs-mcp-scripts"),
                    tr!("fs-mcp-scripts-hint"),
                    field!(local_assistant.permissions.scripts),
                ),
                // Folderstorm: script testing (mcp-script-testing.md)
                (
                    Class::Interact,
                    tr!("fs-mcp-interact"),
                    tr!("fs-mcp-interact-hint"),
                    field!(local_assistant.permissions.interact),
                ),
                // Folderstorm: building (mcp-building.md)
                (
                    Class::Build,
                    tr!("fs-mcp-build"),
                    tr!("fs-mcp-build-hint"),
                    field!(local_assistant.permissions.build),
                ),
                (
                    Class::NextOwner,
                    tr!("fs-mcp-next-owner"),
                    tr!("fs-mcp-next-owner-hint"),
                    field!(local_assistant.permissions.next_owner),
                ),
                // Folderstorm: gestures and own posing (mcp-gestures.md)
                (
                    Class::Gestures,
                    tr!("fs-mcp-gestures"),
                    tr!("fs-mcp-gestures-hint"),
                    field!(local_assistant.permissions.gestures),
                ),
                (
                    Class::Pose,
                    tr!("fs-mcp-pose"),
                    tr!("fs-mcp-pose-hint"),
                    field!(local_assistant.permissions.pose),
                ),
                // Folderstorm: file uploads (mcp-uploads.md)
                (
                    Class::Upload,
                    tr!("fs-mcp-upload"),
                    tr!("fs-mcp-upload-hint"),
                    field!(local_assistant.permissions.upload),
                ),
            ];
            for (class, label, hint, saved) in rows {
                let mut levels = vec![(Level::Allow, tr!("fs-mcp-level-allow"), false)];
                if class.can_ask() {
                    levels.push((Level::Ask, tr!("fs-mcp-level-ask"), false));
                }
                levels.push((Level::Never, tr!("fs-mcp-level-never"), false));
                let track: &dyn super::super::cx::Track = if session.is_none() { &saved } else { &Nothing };
                words(cx, &["fs-search-mcp"]).row(label, hint, track, |ui, s| {
                    let mut level = current.permissions.level(class);
                    if !segmented(ui, &p, &mut level, &levels) {
                        return false;
                    }
                    let mut new = current;
                    new.permissions.set(class, level);
                    store(s, session, new)
                });
            }
        });
        cx.link_as("local_assistant.upload_budget");
        words(cx, &["fs-search-mcp"]).row(tr!("fs-mcp-budget"), tr!("fs-mcp-budget-hint"), &Nothing, |ui, _| {
            upload_budget(ui, &p);
            false
        });
        cx.note(tr!("fs-mcp-changes-note"));
    });
    cx.group(tr!("fs-mcp-activity"), |cx| {
        // one entry per line across the whole row (in the control column
        // each entry wrapped over several lines); the group names it
        words(cx, &["fs-search-mcp", "fs-search-mcp-activity"]).section_body().row(
            tr!("fs-mcp-activity"),
            tr!("fs-mcp-activity-hint"),
            &Nothing,
            |ui, _| {
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    // Folderstorm: a change still under way has no activity
                    // line until its call answers, nor has a change the
                    // viewer itself asked for (the demo): shown first, the
                    // live ones with Stop (mcp-receipts.md, sections 4, 5).
                    // A receipt older than the oldest line kept had its line
                    // once, and stays out.
                    let oldest = status.activity.first().map(|a| a.at);
                    let unlisted: Vec<&mcp_bridge::ReceiptLine> = status
                        .receipts
                        .iter()
                        .filter(|r| {
                            !status
                                .activity
                                .iter()
                                .any(|a| a.operation_id.as_deref() == Some(r.operation_id.as_str()))
                        })
                        .collect();
                    let finished = unlisted
                        .iter()
                        .rev()
                        .filter(|r| !r.state.live() && oldest.is_none_or(|at| r.asked >= at))
                        .take(SHOWN_ACTIVITY);
                    let under_way: Vec<&mcp_bridge::ReceiptLine> =
                        unlisted.iter().rev().filter(|r| r.state.live()).chain(finished).copied().collect();
                    if status.activity.is_empty() && under_way.is_empty() {
                        ui.label(egui::RichText::new(tr!("fs-mcp-activity-none")).size(12.0).color(p.muted));
                    }
                    let now = std::time::SystemTime::now();
                    let ago = |at: std::time::SystemTime| {
                        let seconds = now.duration_since(at).map_or(0, |d| d.as_secs());
                        if seconds < 60 {
                            tr!("fs-mcp-ago-seconds", count = seconds)
                        } else {
                            tr!("fs-mcp-ago-minutes", count = seconds / 60)
                        }
                    };
                    for receipt in under_way {
                        receipt_line(ui, &p, receipt, ago(receipt.asked));
                    }
                    for entry in status.activity.iter().rev().take(SHOWN_ACTIVITY) {
                        let outcome = match entry.outcome {
                            Outcome::Done => tr!("fs-mcp-outcome-done"),
                            Outcome::Refused => tr!("fs-mcp-outcome-refused"),
                            Outcome::Failed(_) => tr!("fs-mcp-outcome-failed"),
                        };
                        let ago = ago(entry.at);
                        // Folderstorm: a change's line shows its receipt
                        let receipt = entry
                            .operation_id
                            .as_ref()
                            .and_then(|id| status.receipts.iter().find(|r| &r.operation_id == id));
                        if let Some(receipt) = receipt {
                            receipt_line(ui, &p, receipt, ago);
                            continue;
                        }
                        let line = tr!(
                            "fs-mcp-activity-entry",
                            tool = entry.tool.clone(),
                            outcome = outcome.to_owned(),
                            ago = ago
                        );
                        ui.add(egui::Label::new(egui::RichText::new(line).size(12.0).color(p.ink)).truncate());
                    }
                });
                false
            },
        );
    });
    // Setup: the entry for an assistant's MCP settings, and a check; each
    // note under its button, across the row
    cx.group(tr!("fs-mcp-setup"), |cx| {
        let clients = [
            (setup::Client::ClaudeCode, "Claude Code", false),
            (setup::Client::Cursor, "Cursor", false),
            (setup::Client::Codex, "Codex", false),
        ];
        cx.link_as("local_assistant.setup_client");
        words(cx, &["fs-search-mcp"]).row(tr!("fs-mcp-setup-client"), tr!("fs-mcp-setup-client-hint"), &Nothing, |ui, _| {
            let mut chosen = client();
            if segmented(ui, &p, &mut chosen, &clients) {
                set_client(chosen);
                COPIED.store(false, Ordering::Relaxed);
            }
            false
        });
        let sidecar = setup::sidecar_path();
        let present = sidecar.as_ref().is_some_and(|path| path.is_file());
        cx.link_as("local_assistant.setup_copy");
        words(cx, &["fs-search-mcp"])
            .wide()
            .row(tr!("fs-mcp-setup-copy"), tr!("fs-mcp-setup-copy-hint"), &Nothing, |ui, _| {
                ui.vertical(|ui| {
                    let copy = widgets::action_button_if(
                        ui,
                        &p,
                        "copy",
                        tr!("fs-mcp-setup-copy"),
                        widgets::ActionKind::Flat,
                        egui::Vec2::new(0.0, 24.0),
                        sidecar.is_some(),
                    );
                    if copy.clicked()
                        && let Some(path) = &sidecar
                    {
                        ui.ctx()
                            .copy_text(setup::configuration(client(), path, &mcp_bridge::discovery_dir()));
                        COPIED.store(true, Ordering::Relaxed);
                    }
                    let note = if !present {
                        Some((tr!("fs-mcp-setup-missing"), p.warn))
                    } else if COPIED.load(Ordering::Relaxed) {
                        Some((tr!("fs-mcp-setup-copied"), p.muted))
                    } else {
                        None
                    };
                    if let Some((text, color)) = note {
                        ui.add(egui::Label::new(egui::RichText::new(text).size(12.0).color(color)).wrap());
                    }
                });
                false
            });
        let running = status.port.is_some();
        cx.link_as("local_assistant.check");
        words(cx, &["fs-search-mcp"])
            .wide()
            .row(tr!("fs-mcp-check"), tr!("fs-mcp-check-hint"), &Nothing, |ui, _| {
                ui.vertical(|ui| {
                    let check = setup::check();
                    let busy = check == setup::Check::Running;
                    let clicked = widgets::action_button_if(
                        ui,
                        &p,
                        "refresh",
                        tr!("fs-mcp-check"),
                        widgets::ActionKind::Flat,
                        egui::Vec2::new(0.0, 24.0),
                        running && !busy,
                    )
                    .clicked();
                    if clicked {
                        setup::start_check(mcp_bridge::discovery_dir());
                    }
                    let (text, color) = match &check {
                        _ if !running => (tr!("fs-mcp-check-off").to_owned(), p.muted),
                        setup::Check::NotRun => (String::new(), p.muted),
                        setup::Check::Running => (tr!("fs-mcp-check-running").to_owned(), p.muted),
                        setup::Check::Passed { logged_in: true } => (tr!("fs-mcp-check-passed").to_owned(), p.success),
                        setup::Check::Passed { logged_in: false } => (tr!("fs-mcp-check-passed-logged-out").to_owned(), p.success),
                        setup::Check::Failed(setup::Failure::Missing) => (tr!("fs-mcp-check-missing").to_owned(), p.danger),
                        setup::Check::Failed(setup::Failure::Launch) => (tr!("fs-mcp-check-launch").to_owned(), p.danger),
                        setup::Check::Failed(setup::Failure::Timeout) => (tr!("fs-mcp-check-timeout").to_owned(), p.danger),
                        setup::Check::Failed(setup::Failure::Stage(stage)) => (tr!("fs-mcp-check-failed", stage = stage.clone()), p.danger),
                    };
                    if !text.is_empty() {
                        ui.add(egui::Label::new(egui::RichText::new(text).size(12.0).color(color)).wrap());
                    }
                    if busy {
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
                    }
                });
                false
            });
        if !running {
            setup::forget_check();
        }
    });
}

/// The bridge's state as a pill of its colour.
fn status_pill(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    let (galley, width) = widgets::tag_pill_layout(ui, text, color);
    let height = galley.size().y + 6.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    widgets::paint_tag_pill(ui, galley, rect, color, color.gamma_multiply(0.16));
}

/// Folderstorm: a change's Recent activity line from its receipt: what the
/// dialog said and where it stands; the program's name in its tooltip
/// (folderstorm/plans/mcp-receipts.md, section 4).
fn receipt_line(ui: &mut egui::Ui, p: &crate::theme::Palette, receipt: &mcp_bridge::ReceiptLine, ago: String) {
    use aurora_i18n::tr;
    use folderstorm_mcp_bridge::receipts::State;
    let state = match receipt.state {
        State::Waiting => tr!("fs-mcp-state-waiting"),
        State::Asking => tr!("fs-mcp-state-asking"),
        State::Queued => tr!("fs-mcp-state-queued"),
        State::Running => tr!("fs-mcp-state-running"),
        State::Done => tr!("fs-mcp-state-done"),
        State::Failed => tr!("fs-mcp-state-failed"),
        State::Refused => tr!("fs-mcp-state-refused"),
        State::Cancelled => tr!("fs-mcp-state-cancelled"),
        State::Stopped => tr!("fs-mcp-state-stopped"),
        State::Stale => tr!("fs-mcp-state-stale"),
        State::Unconfirmed => tr!("fs-mcp-state-unconfirmed"),
    };
    let summary = if receipt.summary.is_empty() {
        receipt.tool.clone()
    } else {
        receipt.summary.clone()
    };
    let line = tr!("fs-mcp-activity-receipt", summary = summary, state = state.to_owned(), ago = ago);
    let who = match &receipt.client {
        Some(client) => tr!("fs-mcp-activity-program", client = client.clone()),
        None => tr!("fs-mcp-activity-program-unnamed").to_owned(),
    };
    ui.horizontal(|ui| {
        // Stop: what has not been sent is not sent (section 5)
        if receipt.state.live()
            && crate::ui::widgets::action_button(
                ui,
                p,
                "hand-stop",
                tr!("fs-mcp-activity-stop"),
                crate::ui::widgets::ActionKind::Flat,
                egui::vec2(70.0, 20.0),
            )
            .on_hover_text(tr!("fs-mcp-activity-stop-hint"))
            .clicked()
        {
            mcp_bridge::cancel(&receipt.operation_id);
        }
        ui.add(egui::Label::new(egui::RichText::new(line).size(12.0).color(p.ink)).truncate())
            .on_hover_text(who);
    });
}

/// The allowance is shared across sessions, independent of undoable settings.
fn upload_budget(ui: &mut egui::Ui, p: &crate::theme::Palette) {
    use aurora_i18n::tr;
    use mcp_bridge::uploads::budget::Balance;
    use widgets::{ActionKind, action_button};
    let Some(store) = mcp_bridge::upload_budget() else {
        ui.label(tr!("fs-mcp-budget-login"));
        return;
    };
    let id = egui::Id::unique(("mcp_upload_budget", &store));
    let mut dialog = ui.data(|d| d.get_temp::<(Balance, u32, bool)>(id));
    let size = egui::vec2(0.0, 26.0);
    // Cache only the display, never a spending decision or confirmation.
    let display = id.with("remaining");
    let now = std::time::Instant::now();
    let cached = ui.data(|d| d.get_temp::<(std::time::Instant, Option<Balance>)>(display));
    let balance = match cached {
        Some((time, amount)) if now.duration_since(time).as_millis() < 500 => amount,
        _ => {
            let amount = store.read().ok();
            ui.data_mut(|d| d.insert_temp(display, (now, amount)));
            amount
        }
    };
    let Some(balance) = balance else {
        ui.colored_label(p.danger, tr!("fs-mcp-budget-error"));
        return;
    };
    ui.label(tr!("fs-mcp-budget-left", amount = balance.remaining.to_string()));
    if action_button(ui, p, "pencil", tr!("fs-mcp-budget-set"), ActionKind::Flat, size).clicked() {
        dialog = Some((balance, balance.remaining, false));
    }
    if let Some((before, mut amount, mut review)) = dialog {
        let mut close = false;
        let mut failed = false;
        let modal = widgets::Modal::new(id.with("confirm")).show(ui.ctx(), |ui| {
            ui.set_width(360.0);
            ui.strong(tr!("fs-mcp-budget"));
            ui.add_space(8.0);
            if review {
                widgets::dialog_text(
                    ui,
                    egui::RichText::new(tr!(
                        "fs-mcp-budget-confirm",
                        before = before.remaining.to_string(),
                        amount = amount.to_string()
                    )),
                );
            } else {
                widgets::dialog_text(ui, egui::RichText::new(tr!("fs-mcp-budget-hint")));
                ui.add(egui::DragValue::new(&mut amount).range(0..=i32::MAX as u32).prefix("L$"));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if review {
                    if action_button(ui, p, "check", tr!("fs-mcp-budget-apply"), ActionKind::Primary, size).clicked() {
                        failed = store.confirm(before, amount).is_err();
                        close = true;
                    }
                } else if action_button(ui, p, "arrow-right", tr!("fs-mcp-budget-review"), ActionKind::Primary, size).clicked() {
                    review = true;
                }
                if action_button(ui, p, "x", tr!("common-cancel"), ActionKind::Flat, size).clicked() {
                    close = true;
                }
            });
        });
        let closed = close || modal.should_close();
        ui.data_mut(|d| {
            if closed {
                d.remove::<(Balance, u32, bool)>(id);
                d.remove::<(std::time::Instant, Option<Balance>)>(display);
                d.insert_temp(id.with("error"), failed);
            } else {
                d.insert_temp(id, (before, amount, review));
            }
        });
    }
    if ui.data(|d| d.get_temp::<bool>(id.with("error"))).unwrap_or(false) {
        ui.colored_label(p.danger, tr!("fs-mcp-budget-error"));
    }
}
