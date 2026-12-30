//! The jump box's window: a field, the entries that answer it, one line of
//! help. The field has the keyboard when the window opens: ↑ ↓ choose, Enter
//! opens the entry and closes the window, Esc closes it. Those keys are read
//! only while the field has the keyboard, as in the layouts' switcher.

use super::find::{self, Entry, Target};
use crate::folderstorm::workspaces::pick;
use crate::theme::Palette;
use crate::ui::widgets::{self, Floater};
use aurora_i18n::tr;
use egui::{Sense, Vec2, pos2, vec2};
use std::sync::Arc;

/// The window's id. Not one a layout captures or moves.
pub const WINDOW: &str = "fs-jump-box";

const SIZE: Vec2 = vec2(520.0, 380.0);
const ROW_H: f32 = 28.0;
const MAX_QUERY: usize = 120;
/// The entries opened lately that an empty box lists.
const MAX_RECENT: usize = 8;

/// The window's own state, for the session (egui's temporary data).
#[derive(Clone, Debug, Default, PartialEq)]
struct State {
    open: bool,
    /// Just opened: the field takes the keyboard.
    fresh: bool,
    /// The field has the keyboard since this frame: the caret goes to its
    /// end (egui selects the whole text), so that typing goes on from there.
    caret: bool,
    typed: String,
    /// The entry chosen with the arrows or a click. None: the first that
    /// answers what is typed.
    chosen: Option<Target>,
    /// Why the entry last picked did not open.
    refused: Option<&'static str>,
}

/// What was opened lately, last first, for the session.
#[derive(Clone, Default)]
struct Recent(Vec<Target>);

/// The search last made: made again when what is typed or the entries change.
#[derive(Clone)]
struct Found {
    query: String,
    entries: Arc<Vec<Entry>>,
    lines: Arc<Vec<Entry>>,
    total: usize,
}

fn state_id() -> egui::Id {
    egui::Id::unique("folderstorm_jump_box")
}

fn recent_id() -> egui::Id {
    egui::Id::unique("folderstorm_jump_box_recent")
}

fn found_id() -> egui::Id {
    egui::Id::unique("folderstorm_jump_box_found")
}

pub(super) fn field_id() -> egui::Id {
    egui::Id::unique("folderstorm_jump_box_field")
}

fn load(ctx: &egui::Context) -> State {
    ctx.data(|d| d.get_temp::<State>(state_id())).unwrap_or_default()
}

fn keep(ctx: &egui::Context, state: State) {
    ctx.data_mut(|d| d.insert_temp(state_id(), state));
}

pub fn is_open(ctx: &egui::Context) -> bool {
    load(ctx).open
}

/// Opens the box as new, `query` typed in it.
pub fn open(ctx: &egui::Context, query: &str) {
    let mut open = false;
    widgets::open_floater(ctx, WINDOW, &mut open);
    keep(
        ctx,
        State {
            open,
            fresh: true,
            typed: query.chars().take(MAX_QUERY).collect(),
            ..Default::default()
        },
    );
}

/// The box's key: a window shown closes, a minimized one expands, a closed
/// one opens (`widgets::toggle_floater`).
pub fn toggle(ctx: &egui::Context) {
    let mut state = load(ctx);
    let was = state.open;
    widgets::toggle_floater(ctx, WINDOW, &mut state.open);
    if state.open && !was {
        open(ctx, "");
    } else {
        keep(ctx, state);
    }
}

fn recent(ctx: &egui::Context) -> Vec<Target> {
    ctx.data(|d| d.get_temp::<Recent>(recent_id())).unwrap_or_default().0
}

fn remember(ctx: &egui::Context, target: &Target) {
    // (a search of Preferences is typed again as fast)
    if matches!(target, Target::Preferences(_)) {
        return;
    }
    let mut recent = recent(ctx);
    recent.retain(|other| other != target);
    recent.insert(0, target.clone());
    recent.truncate(MAX_RECENT);
    ctx.data_mut(|d| d.insert_temp(recent_id(), Recent(recent)));
}

/// The lines of the box for what is typed, and how many answer in all. With
/// nothing typed: what was opened lately and is still there.
fn lines(ctx: &egui::Context, entries: &Arc<Vec<Entry>>, typed: &str) -> (Arc<Vec<Entry>>, usize) {
    if typed.trim().is_empty() {
        let lines: Vec<Entry> = recent(ctx)
            .iter()
            .filter_map(|target| entries.iter().find(|entry| entry.target == *target).cloned())
            .collect();
        let total = lines.len();
        return (Arc::new(lines), total);
    }
    let found = ctx.data(|d| d.get_temp::<Found>(found_id()));
    if let Some(found) = found.filter(|found| found.query == typed && Arc::ptr_eq(&found.entries, entries)) {
        return (found.lines, found.total);
    }
    let (at, total) = find::search(entries, typed);
    let mut lines: Vec<Entry> = at.into_iter().map(|at| entries[at].clone()).collect();
    lines.push(find::preferences(typed.trim()));
    let lines = Arc::new(lines);
    let found = Found {
        query: typed.to_owned(),
        entries: entries.clone(),
        lines: lines.clone(),
        total,
    };
    ctx.data_mut(|d| d.insert_temp(found_id(), found));
    (lines, total)
}

/// One line: the icon, the name, and what it is at the right.
fn line(ui: &mut egui::Ui, p: &Palette, entry: &Entry, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    let fill = if selected {
        p.violet.gamma_multiply(0.35)
    } else if response.hovered() {
        p.raised
    } else {
        p.field
    };
    ui.painter().rect_filled(rect, widgets::inner_radius(ui.visuals()), fill);
    let ink = if entry.greyed.is_some() { p.muted_dim } else { p.ink };
    if let Some(icon) = crate::ui::icons::global(&entry.icon) {
        ui.painter().image(
            icon.id(),
            egui::Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(15.0)),
            egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            if entry.greyed.is_some() { p.muted_dim } else { p.muted },
        );
    }
    let (left, right) = (rect.left() + 32.0, rect.right() - 8.0);
    let font = egui::FontId::proportional(13.0);
    let small = egui::FontId::proportional(11.0);
    let width = |text: &str, font: &egui::FontId| ui.painter().layout_no_wrap(text.to_owned(), font.clone(), ink).size().x;
    // the name first: the detail takes what is left, a third at least
    let room = (right - left).max(1.0);
    let name_w = width(&entry.name, &font).min(room * 0.64);
    let detail_w = width(&entry.detail, &small).min((room - name_w - 12.0).max(1.0));
    widgets::paint_elided(ui, &entry.name, pos2(left, rect.center().y), name_w + 1.0, font, ink);
    widgets::paint_elided(
        ui,
        &entry.detail,
        pos2(right - detail_w, rect.center().y),
        detail_w + 1.0,
        small,
        p.muted,
    );
    let why = entry.greyed.unwrap_or_default();
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::Button,
            true,
            selected,
            format!("{}, {} {why}", entry.name, entry.detail),
        )
    });
    let mut tip = format!("{}\n{}", entry.name, entry.detail);
    if !why.is_empty() {
        tip.push('\n');
        tip.push_str(why);
    }
    response.on_hover_text(tip)
}

/// Takes Enter from this frame's keys. True for a press, not for a key
/// still held: the Enter that sent `/j bloom` must not pick from the box.
fn take_enter(ui: &egui::Ui) -> bool {
    ui.input_mut(|i| {
        let mut pressed = false;
        i.events.retain(|event| match event {
            egui::Event::Key {
                key: egui::Key::Enter,
                pressed: true,
                repeat,
                modifiers,
                ..
            } if modifiers.is_none() => {
                pressed |= !repeat;
                false
            }
            _ => true,
        });
        pressed
    })
}

/// The window's body: the entry picked, and whether the window closes.
fn body(ui: &mut egui::Ui, p: &Palette, entries: &Arc<Vec<Entry>>, st: &mut State) -> (Option<Entry>, bool) {
    let field = field_id();
    let ctx = ui.ctx().clone();
    let (mut close, mut reveal) = (false, false);
    let mut enter = false;
    let (mut shown, mut total) = lines(&ctx, entries, &st.typed);
    let place = |st: &State, shown: &[Entry]| {
        st.chosen
            .as_ref()
            .and_then(|chosen| shown.iter().position(|line| line.target == *chosen))
            // (nothing typed: nothing chosen, so that a second Enter does
            // not open what was opened last)
            .or_else(|| (!st.typed.trim().is_empty() && !shown.is_empty()).then_some(0))
    };
    // read before the field, which would lose the keyboard on Enter
    if ui.memory(|m| m.has_focus(field)) {
        let none = egui::Modifiers::NONE;
        let (down, up) = ui.input_mut(|i| (i.consume_key(none, egui::Key::ArrowDown), i.consume_key(none, egui::Key::ArrowUp)));
        enter = take_enter(ui);
        if down || up {
            let at = pick::step(shown.len(), place(st, &shown), down);
            st.chosen = at.map(|at| shown[at].target.clone());
            st.refused = None;
            reveal = true;
        }
        if down || up || enter {
            // the keyboard stays in the field
            ui.memory_mut(|m| {
                m.request_focus(field);
                m.move_focus(egui::FocusDirection::None);
            });
        }
    }
    let width = ui.available_width();
    let before = st.typed.clone();
    let response = widgets::search_text_edit(ui, p, &mut st.typed, |edit| {
        edit.id(field)
            .hint_text(tr!("fs-jump-hint"))
            .desired_width(width)
            .char_limit(MAX_QUERY)
    });
    if std::mem::take(&mut st.fresh) {
        response.request_focus();
        st.caret = true;
    } else if st.caret && response.has_focus() {
        st.caret = false;
        let end = egui::text::CCursor::new(st.typed.chars().count());
        let mut edit = egui::text_edit::TextEditState::load(&ctx, field).unwrap_or_default();
        edit.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
        edit.store(&ctx, field);
    }
    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if st.typed != before {
        // what is typed chooses anew
        st.chosen = None;
        st.refused = None;
        reveal = true;
        (shown, total) = lines(&ctx, entries, &st.typed);
    }
    let at = place(st, &shown);
    // The field may just have consumed text or a paste in the same frame as Enter.
    let mut picked = at.filter(|_| enter).map(|at| shown[at].clone());
    ui.add_space(4.0);
    let (mut above, foot) = widgets::above_footer(ui);
    above.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        if shown.is_empty() {
            ui.add(egui::Label::new(egui::RichText::new(tr!("fs-jump-empty")).size(12.0).color(p.muted)).wrap());
            return;
        }
        if st.typed.trim().is_empty() {
            ui.label(egui::RichText::new(tr!("fs-jump-recent").to_uppercase()).size(10.5).color(p.muted));
        }
        crate::ui::scroll_area::ScrollArea::vertical()
            .id_salt("fs-jump-box-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (n, entry) in shown.iter().enumerate() {
                    let response = line(ui, p, entry, at == Some(n));
                    if reveal && at == Some(n) {
                        response.scroll_to_me(None);
                    }
                    if response.clicked() {
                        st.chosen = Some(entry.target.clone());
                        picked = Some(entry.clone());
                    }
                }
            });
    });
    foot.show(ui, |ui| {
        widgets::divider(ui, p);
        // (the row of Preferences is not one of those found)
        let more = total.saturating_sub(find::MAX_RESULTS);
        let (text, ink) = match st.refused {
            Some(why) => (why.to_owned(), p.warn),
            None if more > 0 => (tr!("fs-jump-more", count = more), p.muted),
            None => (tr!("fs-jump-keys").to_owned(), p.muted),
        };
        ui.add(egui::Label::new(egui::RichText::new(text).size(11.5).color(ink)).wrap());
    });
    // a greyed entry says why, and the box stays
    if let Some(why) = picked.as_ref().and_then(|entry| entry.greyed) {
        st.refused = Some(why);
        ui.memory_mut(|m| m.request_focus(field));
        picked = None;
    }
    (picked, close)
}

/// Draws the box when it is open: the entry the user picked, for the app to
/// open.
pub fn show(ctx: &egui::Context, p: &Palette, entries: &Arc<Vec<Entry>>) -> Option<Target> {
    let mut st = load(ctx);
    if !st.open {
        return None;
    }
    let before = st.clone();
    let room = crate::ui::layout::work_area(ctx);
    let size = SIZE.min(room.size() - Vec2::splat(24.0)).max(vec2(320.0, 200.0));
    let pos = pos2(room.center().x - size.x / 2.0, room.top() + (room.height() - size.y) * 0.25);
    let mut open = true;
    let (picked, close) = Floater::new(WINDOW, tr!("fs-jump-title"), pos, size)
        .help(tr!("fs-jump-help"))
        .show(ctx, p, &mut open, |ui| body(ui, p, entries, &mut st))
        .unwrap_or_default();
    let picked = picked.map(|entry| entry.target);
    if let Some(target) = &picked {
        remember(ctx, target);
    }
    if close || !open || picked.is_some() {
        st.open = false;
        ctx.data_mut(|d| d.remove::<Found>(found_id()));
    }
    if st != before {
        keep(ctx, st);
    }
    picked
}
