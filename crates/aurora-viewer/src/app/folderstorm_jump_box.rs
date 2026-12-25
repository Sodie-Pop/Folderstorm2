//! Folderstorm: the jump box in the app (the rules are in
//! `crate::folderstorm::jump_box`; FEATURES.md row 6.6).
//!
//! Lists what can be opened now, and opens the entry picked through the path
//! that already opens it, with the checks made there: a menu row through its
//! own handler (`toolbar::commands::request`); a toolbar command, a folder, a
//! landmark and an outfit as a shortcut of the margins' desktop does
//! (`app/folderstorm_desktop.rs`: RLVa, the question before a teleport,
//! outfit safety); a friend's conversation as People does; a workspace or a
//! layout as their window does.
//!
//! The chat words are caught where typed lines arrive: `/j` in nearby chat
//! and in a conversation opens the box and is never sent.

use super::*;
use crate::folderstorm::desktop::targets::{self, Greyed};
use crate::folderstorm::jump_box::{self, Entry, Target, find, words};
use crate::folderstorm::workspaces::menu as layouts;
use crate::world::notice_topics::Topic;
use std::sync::Arc;

/// How often the entries are read again while the box is open, in seconds:
/// what is greyed or online follows, without a walk at every frame.
const REFRESH: f64 = 0.25;
/// The same for the Inventory, which changes at every packet while it loads.
const REFRESH_INVENTORY: f64 = 1.0;

/// The entries of the open box, kept between frames.
#[derive(Clone)]
struct Listed {
    entries: Arc<Vec<Entry>>,
    at: f64,
    things: Arc<Vec<Entry>>,
    things_at: f64,
    /// The Inventory's generation, and whether RLVa hid it.
    things_of: (u64, bool),
}

fn listed_id() -> egui::Id {
    egui::Id::unique("folderstorm_jump_box_listed")
}

impl App {
    /// In the interface's pass, after the windows: the box, and what is
    /// picked in it.
    pub(super) fn folderstorm_jump_box(&mut self, ctx: &egui::Context, p: &crate::theme::Palette, a: &mut UiActions) {
        let on = self.settings.chat_commands.enabled;
        words::publish(ctx, on.then_some(&self.settings.folderstorm_jump_box));
        self.jump_box_demo(ctx);
        if !jump_box::is_open(ctx) {
            ctx.data_mut(|d| d.remove::<Listed>(listed_id()));
            return;
        }
        let entries = self.jump_box_entries(ctx);
        if let Some(target) = jump_box::show(ctx, p, &entries) {
            self.jump_box_open(ctx, target, a);
        }
    }

    fn jump_box_entries(&self, ctx: &egui::Context) -> Arc<Vec<Entry>> {
        let now = ctx.input(|i| i.time);
        let old = ctx.data(|d| d.get_temp::<Listed>(listed_id()));
        // (RlvBehaviourToggleHandler<RLV_BHVR_SHOWINV>: the Inventory is hidden)
        let of = (self.world.inventory.generation, self.world.rlva.has("showinv"));
        if let Some(old) = &old
            && now - old.at < REFRESH
            && old.things_of.1 == of.1
        {
            return old.entries.clone();
        }
        let (things, things_at, things_of) = match old {
            Some(old) if old.things_of == of || (old.things_of.1 == of.1 && now - old.things_at < REFRESH_INVENTORY) => {
                (old.things, old.things_at, old.things_of)
            }
            _ => (Arc::new(find::things(&self.world.inventory, of.1)), now, of),
        };
        let moved = self.settings.toolbar.as_ref().map(|t| t.menu_layout.clone()).unwrap_or_default();
        let catalogue = ui::toolbar::commands::catalogue(ctx);
        let mut entries = find::commands(&catalogue, &moved, &self.desktop_facts(ctx));
        entries.extend(find::layouts(&self.settings.folderstorm_workspaces));
        entries.extend(find::friends(&self.world.social));
        entries.extend(things.iter().cloned());
        let entries = Arc::new(entries);
        let listed = Listed {
            entries: entries.clone(),
            at: now,
            things,
            things_at,
            things_of,
        };
        ctx.data_mut(|d| d.insert_temp(listed_id(), listed));
        entries
    }

    /// Opens what was picked. Every path below checks again what greys it:
    /// it may have changed since the box was drawn.
    fn jump_box_open(&mut self, ctx: &egui::Context, target: Target, a: &mut UiActions) {
        let no_inventory = self.world.rlva.has("showinv");
        match target {
            Target::Command(id) if id.starts_with(ui::toolbar::commands::PREFIX) => ui::toolbar::commands::request(ctx, &id),
            Target::Command(id) => {
                let facts = self.desktop_facts(ctx);
                match targets::command_gate(&id, &facts) {
                    Ok(()) => {
                        let action = folderstorm_desktop::run(ctx, &id, &facts, &mut self.panels);
                        if !matches!(action, BarAction::None) {
                            a.bar = action;
                        }
                    }
                    Err(why) => self.world.system_notice(why.text(), Topic::Warning),
                }
            }
            Target::Workspace(name) => layouts::ask(ctx, layouts::Request::ApplyWorkspace(name)),
            Target::Layout(name) => layouts::ask(ctx, layouts::Request::Apply(name)),
            // (@startim is checked there)
            Target::Friend(id) => self.open_conversation_to_type(id),
            Target::Outfit(id) => self.desktop_wear_outfit(id, false, no_inventory),
            Target::Landmark(id) => {
                let facts = self.desktop_facts(ctx);
                self.desktop_open_item(id, &facts, no_inventory);
            }
            Target::Folder(id) => self.jump_box_folder(ctx, id, no_inventory),
            Target::Preferences(query) => {
                ui::widgets::open_floater(ctx, ui::options::WINDOW, &mut self.panels.settings);
                let (page, tab) = (self.options_ui.page, self.options_ui.tab);
                self.options_ui.open(page, tab);
                self.options_ui.query = query;
            }
        }
    }

    /// The folder's own window: the one open on it, or a new one.
    fn jump_box_folder(&mut self, ctx: &egui::Context, folder: uuid::Uuid, no_inventory: bool) {
        if no_inventory {
            self.world.system_notice(Greyed::Rlva.text(), Topic::Warning);
            return;
        }
        if targets::folder_state(&self.world.inventory, folder) != targets::FolderState::Live {
            self.world.system_notice(Greyed::FolderGone.text(), Topic::Warning);
            return;
        }
        let open = self.inventory_ui.folderstorm_folder_windows();
        match open.into_iter().find(|(_, root)| *root == folder) {
            Some((window, _)) => ui::widgets::bring_floater_front(ctx, &window),
            None => _ = self.inventory_ui.folderstorm_open_folder(folder),
        }
    }

    /// What a typed line asks of the box; None when it is a line to send
    /// (`words::query`). `nearby`: typed in nearby chat, where gestures are.
    pub(super) fn folderstorm_jump_query(&self, text: &str, nearby: bool) -> Option<String> {
        if !self.settings.chat_commands.enabled {
            return None;
        }
        let gestures = nearby.then_some(&self.gesture_state.manager);
        words::query(&self.settings.folderstorm_jump_box, gestures, text)
    }

    /// A line typed in nearby chat or in a conversation: opens the box when
    /// it is `/j` or `/jump`. True: the line is not to be sent.
    pub(super) fn folderstorm_jump_line(&mut self, text: &str, nearby: bool) -> bool {
        let Some(query) = self.folderstorm_jump_query(text, nearby) else {
            return false;
        };
        jump_box::open(&self.egui_ctx, &query);
        true
    }

    /// The box's key (Preferences › Shortcuts; none by default). Nothing
    /// while the interface is hidden: the box would not be seen.
    pub(super) fn folderstorm_jump_key(&mut self) {
        let hidden = self.camera.mouselook() || ui::widgets::interface_hidden(&self.egui_ctx);
        if !hidden {
            jump_box::toggle(&self.egui_ctx);
        }
    }

    /// `AURORA_DEMO_JUMP_BOX=<text>` (docs/TESTING.md): the box opens at
    /// frame 30 with that text typed; `1` opens it empty. A text that starts
    /// with one of the chat words ("/j bloom") goes through the chat's path.
    fn jump_box_demo(&mut self, ctx: &egui::Context) {
        let done = egui::Id::unique("folderstorm_jump_box_demo");
        if !self.demo || self.frame_count < 30 || ctx.data(|d| d.get_temp::<bool>(done)).is_some() {
            return;
        }
        ctx.data_mut(|d| d.insert_temp(done, true));
        let Ok(text) = std::env::var("AURORA_DEMO_JUMP_BOX") else {
            return;
        };
        let caught = self.folderstorm_jump_line(&text, true);
        log::info!("demo jump box: “{text}”, a chat word: {caught}");
        if !caught {
            jump_box::open(ctx, if text == "1" { "" } else { &text });
        }
    }
}
