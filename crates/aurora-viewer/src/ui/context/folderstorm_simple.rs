//! Folderstorm: the right-click menus in Simple view
//! (`folderstorm/simple_view`, folderstorm/plans/new-user-mode.md). The few
//! things a new resident does with an object, somebody, the ground or their
//! own avatar come first, and every other row waits in one "More" submenu,
//! arranged as it is in the full viewer. The rows and their handlers are the
//! full viewer's: only their place changes, in the list and in the pie.
//!
//! The menu is drawn here and not by `customize`: an arrangement of the full
//! viewer's menu names the places of its rows, which are others here. The
//! user's arrangements are neither applied nor written, and come back with
//! the full viewer.

use super::customize::action_key;
use super::entries::{Entry, Kind};
use super::{ContextMenu, CtxAction, Facts, Target, menu};
use crate::theme::Palette;

/// The icon of the "More" submenu.
const MORE: &str = "dots";

/// The rows that come first, by `customize::action_key` and in this order.
/// Block and Report come up from the "Disturbance" submenu.
pub(super) const FIRST: &[&str] = &[
    // an object, worn or not
    "Touch",
    "TouchWorn",
    "Sit",
    "SitAt",
    "SitGround",
    "StandUp",
    "Buy",
    "Open",
    "Take",
    "Detach",
    "ObjectProfile",
    // the avatar
    "ToggleFly",
    OUTFIT,
    REMOVE,
    // somebody
    "Profile",
    "Im",
    "AddFriend",
    "Call",
    "OfferTeleport",
    "Pay",
    "PayResident",
    // anything
    "Zoom",
    "AboutLand",
    "ResetCamera",
];

/// "Change outfit" of the Appearance submenu.
const OUTFIT: &str = "OpenAppearance:0:false";

/// The Remove submenu (clothing and attachments), kept whole: `takes_off`.
const REMOVE: &str = "Remove";

/// The rows for a nuisance, last and under a line of their own.
pub(super) const SAFETY: &[&str] = &["ToggleBlock", "ToggleBlockObject", "ReportAbuse"];

/// Whether the right-click menus are the simple ones.
pub(super) fn on(ctx: &egui::Context) -> bool {
    crate::folderstorm::simple_view::active(ctx)
}

/// The hook of `context::show`: the menu on screen, from the rows of the
/// full one. Returns the row hovered, for its sound.
pub(super) fn show(
    ctx: &egui::Context,
    p: &Palette,
    shown: &mut Option<ContextMenu>,
    f: &Facts,
    entries: Vec<Entry>,
    use_pie: bool,
    open: &mut bool,
) -> Option<usize> {
    let shown = shown.as_mut()?;
    let entries = simplify(entries);
    let voice = match shown.target {
        Target::Avatar { id, own: false, .. } => f.voice_volume.map(|volume| (id, volume)),
        _ => None,
    };
    if use_pie {
        return super::pie::show(ctx, p, shown, &for_pie(entries), voice, open, true);
    }
    shown.pie_path.clear();
    shown.pie_input_frame = None;
    menu::popup_at(ctx, egui::Id::unique("world_context_menu"), shown.pos, open, p, |ui| {
        if let Some((id, volume)) = voice {
            super::voice_control(ui, p, id, volume);
            menu::separator(ui, p);
        }
        draw(ui, p, &entries);
    })
}

fn draw(ui: &mut egui::Ui, p: &Palette, entries: &[Entry]) {
    for entry in entries {
        let clicked = match &entry.kind {
            Kind::Action(action) => {
                let clicked = match entry.checked {
                    Some(mut on) if entry.enabled => menu::toggle(ui, p, entry.icon, &entry.label, &mut on),
                    Some(on) => menu::check(ui, p, entry.icon, &entry.label, on, false),
                    None => menu::item_if(ui, p, entry.icon, &entry.label, entry.enabled),
                };
                clicked.then_some(action)
            }
            Kind::Submenu(children) => {
                menu::submenu(ui, p, entry.icon, &entry.label, entry.enabled, |ui| draw(ui, p, children));
                None
            }
            Kind::Unavailable => {
                menu::todo(ui, p, entry.icon, &entry.label);
                None
            }
            Kind::Inactive => {
                menu::item_if(ui, p, entry.icon, &entry.label, false);
                None
            }
            Kind::Separator => {
                menu::separator(ui, p);
                None
            }
            Kind::Info => {
                menu::info(ui, p, entry.icon, &entry.label);
                None
            }
        };
        if let Some(action) = clicked {
            super::request(ui.ctx(), action.clone());
        }
    }
}

/// The rows of the pie: its eight slices, "More" last with every row that
/// has none, rather than a "More" inside another.
fn for_pie(mut entries: Vec<Entry>) -> Vec<Entry> {
    /// The slices beside "More".
    const FIRST_SLICES: usize = 7;
    entries.retain(|entry| !matches!(entry.kind, Kind::Separator));
    if entries.last().is_some_and(|entry| entry.icon == MORE) && entries.len() > FIRST_SLICES + 1 {
        let mut late = entries.split_off(FIRST_SLICES);
        if let Some(mut more) = late.pop() {
            if let Kind::Submenu(children) = &mut more.kind {
                children.splice(0..0, late);
            }
            entries.push(more);
        }
    }
    entries
}

pub(super) fn simplify(entries: Vec<Entry>) -> Vec<Entry> {
    let mut taken: Vec<(usize, Entry)> = Vec::new();
    let mut safety: Vec<(usize, Entry)> = Vec::new();
    let more = tidy(rest(entries, &mut taken, &mut safety));
    if taken.is_empty() && safety.is_empty() {
        return more;
    }
    let in_order = |mut rows: Vec<(usize, Entry)>| {
        rows.sort_by_key(|(rank, _)| *rank);
        rows.into_iter().map(|(_, entry)| entry)
    };
    let mut out: Vec<Entry> = in_order(taken).collect();
    if !safety.is_empty() {
        if !out.is_empty() {
            out.push(separator());
        }
        out.extend(in_order(safety));
    }
    if !more.is_empty() {
        out.push(separator());
        out.push(Entry {
            icon: MORE,
            label: aurora_i18n::tr!("fs-simple-view-more").into(),
            enabled: true,
            checked: None,
            kind: Kind::Submenu(more),
        });
    }
    out
}

fn separator() -> Entry {
    Entry {
        icon: "",
        label: String::new(),
        enabled: false,
        checked: None,
        kind: Kind::Separator,
    }
}

/// The rank of a key among the rows of `list`.
fn rank(list: &[&str], key: &str) -> Option<usize> {
    list.iter().position(|kept| *kept == key)
}

/// Whether a submenu takes clothing or attachments off, one or all.
fn takes_off(entries: &[Entry]) -> bool {
    entries.iter().any(|entry| match &entry.kind {
        Kind::Action(action) => matches!(
            action,
            CtxAction::TakeOffClothing(_) | CtxAction::DetachAt(_) | CtxAction::DetachAll
        ),
        Kind::Submenu(children) => takes_off(children),
        _ => false,
    })
}

/// Takes the rows that come first out of `entries`, the submenus included,
/// and returns the others where they were. A row greyed out stays with
/// them: it says nothing to somebody new. So does the second of two rows
/// of the same action.
fn rest(entries: Vec<Entry>, taken: &mut Vec<(usize, Entry)>, safety: &mut Vec<(usize, Entry)>) -> Vec<Entry> {
    let free = |rows: &[(usize, Entry)], at: &usize| rows.iter().all(|(other, _)| other != at);
    let mut left = Vec::new();
    for mut entry in entries {
        let key = match &entry.kind {
            _ if !entry.enabled => None,
            Kind::Action(action) => Some(action_key(action)),
            Kind::Submenu(children) => takes_off(children).then(|| REMOVE.to_owned()),
            _ => None,
        };
        if let Some(at) = key.as_deref().and_then(|key| rank(FIRST, key)).filter(|at| free(taken, at)) {
            taken.push((at, entry));
        } else if let Some(at) = key.as_deref().and_then(|key| rank(SAFETY, key)).filter(|at| free(safety, at)) {
            safety.push((at, entry));
        } else {
            if let Kind::Submenu(children) = entry.kind {
                entry.kind = Kind::Submenu(tidy(rest(children, taken, safety)));
            }
            left.push(entry);
        }
    }
    left
}

/// No submenu left empty, and no line at an end nor two in a row.
fn tidy(entries: Vec<Entry>) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for entry in entries {
        let drop = match &entry.kind {
            Kind::Submenu(children) => children.is_empty(),
            Kind::Separator => out.last().is_none_or(|last| matches!(last.kind, Kind::Separator)),
            _ => false,
        };
        if !drop {
            out.push(entry);
        }
    }
    if out.last().is_some_and(|last| matches!(last.kind, Kind::Separator)) {
        out.pop();
    }
    out
}

#[cfg(test)]
#[path = "folderstorm_simple_tests.rs"]
mod tests;
