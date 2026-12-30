//! Folderstorm: the window of what the fork adds, in the app (the cards are
//! in `crate::folderstorm::tour`).

use super::*;
use crate::folderstorm::tour::{self, Facts, Request, cards::Open};
use crate::ui::skin::Layout;
use crate::world::notice_topics::Topic;

impl App {
    /// In the interface's pass, after the gesture boards.
    pub(super) fn folderstorm_tour(&mut self, ctx: &egui::Context, p: &crate::theme::Palette) {
        self.tour_demo(ctx);
        if let Some(command) = tour::next_button(ctx) {
            ui::toolbar::add_from_menu(ctx, command);
        }
        if tour::count_visit(ctx, &mut self.settings.folderstorm_tour) {
            self.settings.save();
        }
        if !tour::is_open(ctx) {
            return;
        }
        let missing = if self.settings.folderstorm_tour.buttons_offered {
            Vec::new()
        } else {
            self.missing_folderstorm_buttons()
        };
        let keys = &self.settings.keybinds;
        let facts = Facts {
            key: &|action| keys.get(action).iter().flatten().next().map(|binding| binding.label()),
            offer: &missing,
        };
        match tour::show(ctx, p, &facts) {
            None => {}
            Some(Request::Open(open)) => self.open_from_tour(ctx, open),
            Some(Request::Setting(link)) => {
                self.options_ui.open_setting(link);
                ui::widgets::open_floater(ctx, ui::options::WINDOW, &mut self.panels.settings);
            }
            Some(answer @ (Request::AddButtons | Request::Decline)) => {
                if answer == Request::AddButtons {
                    tour::add_buttons(ctx, missing);
                }
                self.settings.folderstorm_tour.buttons_offered = true;
                self.settings.save();
            }
        }
    }

    /// The fork's buttons that no toolbar holds; none while the toolbars
    /// are locked, since nothing can be added then.
    fn missing_folderstorm_buttons(&self) -> Vec<&'static str> {
        let toolbar = self.settings.toolbar.as_ref();
        if toolbar.is_some_and(|toolbar| toolbar.locked) {
            return Vec::new();
        }
        let layout = Layout::default();
        tour::BUTTONS
            .into_iter()
            .filter(|command| toolbar.is_none_or(|toolbar| !toolbar.placed(command, &layout)))
            .collect()
    }

    fn open_from_tour(&mut self, ctx: &egui::Context, open: Open) {
        match open {
            Open::Inventory => ui::widgets::open_floater(ctx, "inventory", &mut self.panels.inventory),
            Open::NewInventory => _ = self.inventory_ui.folderstorm_new_window(ctx),
            // as its shortcut (`on_input`): not while RLVa keeps us seated
            Open::Appearance => {
                let stand_up = NetCommand::OneShotControl(control::STAND_UP);
                let held = self.world.agent.is_sitting() && !self.world.rlva_allows_command(&stand_up, uuid::Uuid::nil());
                if held {
                    self.world.system_notice(aurora_i18n::tr!("rlva-blocked"), Topic::Warning);
                } else {
                    ui::widgets::open_floater(ctx, "appearance", &mut self.panels.appearance);
                }
            }
            Open::Layouts => crate::folderstorm::workspaces::switcher::open(ctx),
            Open::GestureBoard => crate::folderstorm::gesture_boards::open(ctx),
        }
    }

    /// `AURORA_DEMO_TOUR=1` opens the window; `new` as if two of its cards
    /// were not there at the last visit (docs/TESTING.md).
    fn tour_demo(&mut self, ctx: &egui::Context) {
        let seeded = egui::Id::unique("fs_tour_demo");
        if !self.demo || !matches!(self.screen, Screen::World) || self.frame_count < 30 || ctx.data(|d| d.get_temp(seeded)) == Some(true) {
            return;
        }
        let Ok(mode) = std::env::var("AURORA_DEMO_TOUR") else {
            return;
        };
        ctx.data_mut(|d| d.insert_temp(seeded, true));
        if mode == "new" {
            let store = &mut self.settings.folderstorm_tour;
            _ = store.visit();
            store.seen.remove("backup");
            store.seen.remove("gesture-boards");
        }
        tour::toggle(ctx);
    }
}
