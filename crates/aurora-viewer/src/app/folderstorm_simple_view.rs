//! Folderstorm: Simple view in the app (the rules are in
//! `crate::folderstorm::simple_view`; folderstorm/plans/new-user-mode.md).
//!
//! Holds the state of the account logged in, from its login to its logout:
//! reads and saves its file, does what the interface asks, closes and opens
//! again the windows a first launch opens, and asks a new account which view
//! it wants. The interface reads what is published here once a frame.

use super::*;
use crate::folderstorm::simple_view::{
    self as view, Request, Shown, bars, offer,
    store::{self, Saved, Windows},
};
use std::path::PathBuf;
use uuid::Uuid;

/// The account logged in.
#[derive(Clone, Default)]
struct Session {
    /// Its file; none in the demo, which writes nothing.
    path: Option<PathBuf>,
    saved: Saved,
    /// This login may still ask which view is wanted.
    ask: bool,
    /// The question is on screen.
    asking: bool,
    /// `saved` changed and waits for the pointer to be up.
    dirty: bool,
    /// The demo's scenario was set up.
    seeded: bool,
}

impl Session {
    fn save(&mut self) {
        self.dirty = false;
        if let Some(path) = &self.path {
            store::save(path.clone(), &self.saved);
        }
    }

    fn shown(&self) -> Shown {
        Shown {
            account: true,
            simple: self.saved.simple,
            pay_limit: self.saved.pay_limit,
        }
    }
}

fn session_id() -> egui::Id {
    egui::Id::unique("fs_simple_view_session")
}

impl App {
    fn take_simple_view(&self) -> Option<Session> {
        self.egui_ctx.data_mut(|d| d.remove_temp::<Session>(session_id()))
    }

    fn put_simple_view(&self, session: Session) {
        view::publish(&self.egui_ctx, session.shown());
        self.egui_ctx.data_mut(|d| d.insert_temp(session_id(), session));
    }

    fn simple_view_layout(&mut self) -> ui::skin::Layout {
        self.dock_layout.of(&self.skin.layout, self.settings.chat_bar.hides()).clone()
    }

    /// At login, right after the account's own bars are in place and before
    /// they are first saved.
    pub(super) fn folderstorm_simple_view_login(&mut self, agent: Uuid) {
        let mut session = Session::default();
        if !self.demo {
            let dir = crate::settings::account_dir(&agent);
            session.saved = store::open(&dir);
            session.path = Some(dir.join(store::FILE));
            session.ask = session.saved.offers > 0;
        }
        let layout = self.simple_view_layout();
        if bars::at_login(&mut self.settings, &mut session.saved, &layout) {
            self.toolbar_ui.profile_applied(&self.egui_ctx);
        }
        if session.saved.simple {
            self.simple_view_close_windows();
        }
        if !self.demo {
            session.save();
        }
        self.put_simple_view(session);
    }

    /// At logout and when the viewer quits. The bars and the windows of
    /// `settings` are the PC's: the login screen and the other accounts
    /// start from them, so they are the full viewer's again. The account's
    /// own files keep Simple view.
    pub(super) fn folderstorm_simple_view_session_ends(&mut self) {
        let Some(mut session) = self.take_simple_view() else { return };
        view::publish(&self.egui_ctx, Shown::default());
        if session.dirty {
            session.save();
        }
        let layout = self.simple_view_layout();
        if !self.demo && bars::in_place(&self.settings) {
            // its simple bars are written before others take their place
            self.settings.release_interface_account();
        }
        if let Some(windows) = bars::session_ends(&mut self.settings, &session.saved, &layout) {
            self.simple_view_open_windows(windows);
            self.settings.show_people = self.panels.people;
            self.settings.show_minimap = self.panels.minimap;
            self.settings.show_chat = self.panels.chat;
            if !self.demo {
                self.settings.save();
            }
        }
    }

    /// Once a frame in the world. True when the settings changed.
    pub(super) fn folderstorm_simple_view(&mut self, ctx: &egui::Context, p: &Palette) -> bool {
        let Some(mut session) = self.take_simple_view() else {
            return false;
        };
        let mut changed = false;
        if self.demo {
            changed |= self.simple_view_demo(ctx, &mut session);
        }
        if bars::replaced(&self.settings, &mut session.saved) {
            session.save();
        }
        for request in view::take_requests(ctx) {
            match request {
                Request::Simple(on) => changed |= self.simple_view_set(ctx, &mut session, on),
                Request::PayLimit(limit) => {
                    session.saved.pay_limit = limit;
                    session.dirty = true;
                }
            }
        }
        changed |= self.simple_view_offer(ctx, p, &mut session);
        // an amount being dragged changes at every frame
        if session.dirty && !ctx.input(|i| i.pointer.any_down()) {
            session.save();
        }
        self.put_simple_view(session);
        changed
    }

    /// Simple view, or the full viewer. True when the view changed.
    fn simple_view_set(&mut self, ctx: &egui::Context, session: &mut Session, on: bool) -> bool {
        session.ask = false;
        session.asking = false;
        if session.saved.simple == on {
            // an answer all the same: not asked again
            session.saved.chosen(on);
            session.save();
            return false;
        }
        let was = self.settings.clone();
        if on {
            let windows = Windows {
                people: self.panels.people,
                minimap: self.panels.minimap,
                conversations: self.panels.chat,
            };
            bars::enter(&mut self.settings, &mut session.saved, windows);
            self.simple_view_close_windows();
        } else {
            let layout = self.simple_view_layout();
            let windows = bars::leave(&mut self.settings, &mut session.saved, &layout);
            self.simple_view_open_windows(windows);
            self.world.system_message(aurora_i18n::tr!(
                "fs-simple-view-left",
                help = aurora_i18n::tr!("common-help"),
                simple = aurora_i18n::tr!("fs-simple-view")
            ));
        }
        self.toolbar_ui.open = false;
        self.toolbar_ui.interface_loaded(&was, &self.settings);
        self.toolbar_ui.profile_applied(ctx);
        session.save();
        self.settings.save();
        true
    }

    /// The windows a first launch opens over the world.
    fn simple_view_close_windows(&mut self) {
        self.panels.people = false;
        self.panels.minimap = false;
        self.panels.chat = false;
    }

    fn simple_view_open_windows(&mut self, windows: Windows) {
        self.panels.people |= windows.people;
        self.panels.minimap |= windows.minimap;
        self.panels.chat |= windows.conversations;
    }

    /// The question of the first logins, once the world shows and nothing
    /// else asks something. True when the settings changed.
    fn simple_view_offer(&mut self, ctx: &egui::Context, p: &Palette, session: &mut Session) -> bool {
        if !session.asking {
            let free = matches!(self.screen, Screen::World)
                && self.windows_drawn()
                && self.tp_overlay.is_none()
                && self.toolbar_ui.notice.checked
                && !self.toolbar_ui.notice.open
                && ctx.memory(|m| m.top_modal_layer()).is_none();
            if !session.ask || !free {
                return false;
            }
            session.ask = false;
            session.asking = true;
            session.saved.offers = session.saved.offers.saturating_sub(1);
            session.save();
        }
        if !self.windows_drawn() {
            return false;
        }
        match offer::show(ctx, p) {
            Some(offer::Answer::Simple) => self.simple_view_set(ctx, session, true),
            Some(offer::Answer::Full) => self.simple_view_set(ctx, session, false),
            Some(offer::Answer::Later) => {
                session.asking = false;
                false
            }
            None => false,
        }
    }

    /// `AURORA_DEMO_SIMPLE_VIEW=<mode>` (docs/TESTING.md): `1` starts in
    /// Simple view; `offer` asks the question of a first login; `full` goes
    /// back to the full viewer at frame 400, after Simple view. True when
    /// the settings changed.
    fn simple_view_demo(&mut self, ctx: &egui::Context, session: &mut Session) -> bool {
        let Ok(mode) = std::env::var("AURORA_DEMO_SIMPLE_VIEW") else {
            return false;
        };
        if !matches!(self.screen, Screen::World) || self.settings.toolbar.is_none() {
            return false;
        }
        if !session.seeded {
            session.seeded = true;
            if mode == "offer" {
                session.saved.offers = store::OFFERS;
                session.ask = true;
                return false;
            }
            return self.simple_view_set(ctx, session, true);
        }
        if mode == "full" && self.frame_count == 400 {
            return self.simple_view_set(ctx, session, false);
        }
        false
    }
}
