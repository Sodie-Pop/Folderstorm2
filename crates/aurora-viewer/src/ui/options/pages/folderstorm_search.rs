//! Folderstorm: the words the Preferences search finds the Folderstorm rows
//! by, besides their labels and help (FEATURES.md row 1.9,
//! `folderstorm/plans/settings-search.md`). Folderstorm (C++) listed such
//! words for its panels ("MCP", "dual monitor", "workspace", "undo").
//!
//! Each row names catalogue entries (`fs-search-*`) holding space-separated
//! words, through Aurora's own [`Cx::keywords`]. The search reads them in the
//! interface's language and, in every language, in English as well: the
//! fork's names (MCP, workspace, layout) are often typed in English whatever
//! the language of the interface.

use super::super::cx::Cx;
use crate::keybinds::Action;

/// The language whose words every language's search reads too.
const ALWAYS: &str = "en";

/// The words of the entries `keys` for the next row; read only while
/// searching, like the other rows' costly keywords.
pub(super) fn words<'c, 'a>(cx: &'c mut Cx<'a>, keys: &[&'static str]) -> &'c mut Cx<'a> {
    if cx.searching() {
        let language = aurora_i18n::language();
        for key in keys {
            cx.keywords(&in_language(language, key));
        }
    }
    cx
}

/// The words of `key` in `language`, followed by the English ones when they
/// differ.
pub(super) fn in_language(language: &str, key: &'static str) -> String {
    let own = aurora_i18n::text_in(language, key);
    let english = aurora_i18n::text_in(ALWAYS, key);
    if own == english {
        own.to_owned()
    } else {
        format!("{own} {english}")
    }
}

/// The fork's actions are nested. Use a dotted path so their links contain
/// only valid characters, keeping the existing links for Aurora actions.
pub(super) fn shortcut_link<'c, 'a>(cx: &'c mut Cx<'a>, action: Action) -> &'c mut Cx<'a> {
    match action {
        Action::Folderstorm(key) => cx.link_as(format_args!("keybinds.Folderstorm.{key:?}")),
        _ => cx.link_as(format_args!("keybinds.{action:?}")),
    }
}

/// A keyboard action of Preferences › Shortcuts: the Folderstorm ones (the
/// layouts' switcher and its toggle) are found as the layouts are, those
/// of the margins' desktop as the desktop is.
pub(super) fn shortcut(cx: &mut Cx, action: Action) {
    use crate::folderstorm::keys::Key;
    match action {
        Action::Folderstorm(Key::JumpBox) => {
            words(cx, &["fs-search-jump"]);
        }
        Action::Folderstorm(Key::DesktopShortcuts | Key::DesktopFocus) => {
            words(cx, &["fs-search-desktop"]);
        }
        Action::Folderstorm(Key::DesktopTaskbar) => {
            words(cx, &["fs-search-taskbar"]);
        }
        Action::Folderstorm(_) => {
            words(cx, &["fs-search-layouts", "fs-search-layouts-quick"]);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::cx::{self, Counts};
    use super::super::super::{OptionsResult, OptionsUi, Page, count, run_ui};
    use super::*;
    use crate::settings::Settings;

    /// Every entry of this module, as the pages use them.
    const KEYS: &[&str] = &[
        "fs-search-mcp",
        "fs-search-mcp-activity",
        "fs-search-viewport",
        "fs-search-desktop",
        "fs-search-taskbar",
        "fs-search-jump",
        "fs-search-photo",
        "fs-search-layouts",
        "fs-search-layouts-list",
        "fs-search-layouts-save",
        "fs-search-layouts-previous",
        "fs-search-layouts-lock",
        "fs-search-layouts-monitors",
        "fs-search-layouts-reset",
        "fs-search-layouts-quick",
        "fs-search-characters",
        "fs-search-chat-upload",
        "fs-search-outfit-safety",
        "fs-search-backup",
        "fs-search-background-alerts",
        "fs-search-background-huds",
    ];

    /// What a user types, in each language, and the entry it must find.
    const FOUND: &[(&str, &str, &str)] = &[
        ("en", "MCP", "fs-search-mcp"),
        ("fr", "IA", "fs-search-mcp"),
        ("ja", "エージェント", "fs-search-mcp"),
        ("en", "dual monitor", "fs-search-viewport"),
        ("en", "desktop shortcut", "fs-search-desktop"),
        ("en", "launcher", "fs-search-desktop"),
        ("fr", "raccourci bureau", "fs-search-desktop"),
        ("ja", "ショートカット", "fs-search-desktop"),
        ("en", "taskbar", "fs-search-taskbar"),
        ("en", "minimized windows", "fs-search-taskbar"),
        ("fr", "barre des tâches", "fs-search-taskbar"),
        ("ja", "タスクバー", "fs-search-taskbar"),
        ("en", "multi-monitor", "fs-search-viewport"),
        ("en", "margins", "fs-search-viewport"),
        ("fr", "double écran", "fs-search-viewport"),
        ("fr", "multi ecran", "fs-search-viewport"),
        ("fr", "marges", "fs-search-viewport"),
        ("ja", "デュアル モニター", "fs-search-viewport"),
        ("ja", "マルチモニター", "fs-search-viewport"),
        ("ja", "余白", "fs-search-viewport"),
        ("en", "photo mode", "fs-search-photo"),
        ("fr", "mode photo", "fs-search-photo"),
        ("ja", "写真モード", "fs-search-photo"),
        ("en", "workspace", "fs-search-layouts"),
        ("fr", "espace de travail", "fs-search-layouts"),
        ("ja", "ワークスペース", "fs-search-layouts"),
        ("en", "favorites", "fs-search-layouts-list"),
        ("fr", "favoris", "fs-search-layouts-list"),
        ("ja", "お気に入り", "fs-search-layouts-list"),
        ("en", "undo", "fs-search-layouts-previous"),
        ("fr", "annuler", "fs-search-layouts-previous"),
        ("ja", "元に戻す", "fs-search-layouts-previous"),
        ("en", "quick switch", "fs-search-layouts-quick"),
        ("en", "switcher", "fs-search-layouts-quick"),
        ("fr", "bascule rapide", "fs-search-layouts-quick"),
        ("fr", "sélecteur", "fs-search-layouts-quick"),
        ("ja", "クイック 切り替え", "fs-search-layouts-quick"),
        ("ja", "スイッチャー", "fs-search-layouts-quick"),
        ("en", "multiple accounts", "fs-search-characters"),
        ("en", "alts", "fs-search-characters"),
        ("en", "session host", "fs-search-characters"),
        ("fr", "plusieurs comptes", "fs-search-characters"),
        ("fr", "hote de session", "fs-search-characters"),
        ("ja", "複数 アカウント", "fs-search-characters"),
        ("ja", "サブ垢", "fs-search-characters"),
        ("en", "image host", "fs-search-chat-upload"),
        ("en", "screenshot", "fs-search-chat-upload"),
        ("fr", "hébergeur", "fs-search-chat-upload"),
        ("fr", "téléverser", "fs-search-chat-upload"),
        ("ja", "画像 アップロード", "fs-search-chat-upload"),
        ("en", "outfit safety", "fs-search-outfit-safety"),
        ("fr", "tenue sécurité", "fs-search-outfit-safety"),
        ("ja", "誤クリック", "fs-search-outfit-safety"),
        ("en", "backup", "fs-search-backup"),
        ("en", "migrate", "fs-search-backup"),
        ("fr", "sauvegarde", "fs-search-backup"),
        ("ja", "バックアップ", "fs-search-backup"),
        ("en", "notification sound", "fs-search-background-alerts"),
        ("fr", "son alerte", "fs-search-background-alerts"),
        ("ja", "アラート 通知", "fs-search-background-alerts"),
        ("en", "hud wallpaper", "fs-search-background-huds"),
        ("fr", "hud fond d'écran", "fs-search-background-huds"),
        ("ja", "HUD 壁紙", "fs-search-background-huds"),
    ];

    #[test]
    fn every_entry_is_in_every_language() {
        for (language, _) in aurora_i18n::available_languages() {
            for key in KEYS {
                let text = aurora_i18n::text_in(language, key);
                assert_ne!(text, *key, "{key} missing in {language}");
                assert!(!text.trim().is_empty(), "{key} empty in {language}");
            }
        }
    }

    #[test]
    fn the_words_are_found_in_their_language() {
        for (language, query, key) in FOUND {
            let text = in_language(language, key);
            assert!(cx::found(&text, &cx::words(query)), "{query:?} ({language}) in {key}: {text}");
        }
    }

    #[test]
    fn the_english_words_are_found_in_every_language() {
        for (language, _) in aurora_i18n::available_languages() {
            for (_, query, key) in FOUND.iter().filter(|(l, ..)| *l == ALWAYS) {
                let text = in_language(language, key);
                assert!(cx::found(&text, &cx::words(query)), "{query:?} in {language}'s {key}: {text}");
            }
        }
    }

    /// The counts of every page for a search.
    fn counts(query: &str) -> Counts {
        let ctx = egui::Context::default();
        let p = crate::theme::Theme::default().palette();
        let mut s = Settings::default();
        let d = Settings::default();
        let mut st = OptionsUi {
            query: query.to_owned(),
            ..Default::default()
        };
        let mut r = OptionsResult::default();
        run_ui(&ctx, egui::RawInput::default(), |ui| count(ui, &p, &mut s, &d, &mut st, &mut r));
        st.counts
    }

    #[test]
    fn preference_links_reach_the_individual_layout_and_shortcut_rows() {
        let ctx = egui::Context::default();
        let p = crate::theme::Theme::default().palette();
        let defaults = Settings::default();
        let mut settings = Settings::default();
        for (path, page, label) in [
            ("folderstorm_workspaces.toggle.0", Page::Workspaces, "fs-layouts-toggle-first"),
            ("folderstorm_workspaces.toggle.1", Page::Workspaces, "fs-layouts-toggle-second"),
            ("keybinds.Folderstorm.LayoutToggle", Page::Shortcuts, "fs-keys-layout-toggle"),
        ] {
            let mut st = OptionsUi::default();
            let mut result = OptionsResult::default();
            st.open_setting(path.to_owned());
            run_ui(&ctx, egui::RawInput::default(), |ui| {
                count(ui, &p, &mut settings, &defaults, &mut st, &mut result);
            });
            assert_eq!(st.go_to.map(|(found, _, _)| found), Some(page), "{path}");
            assert_eq!(st.link_row.as_deref(), Some(aurora_i18n::text(label)), "{path}");
            assert!(!result.changed);
        }
    }

    /// *Show the setting* and *Set a key* of Help › what the fork adds.
    #[test]
    fn every_card_of_the_tour_leads_to_its_row() {
        use crate::folderstorm::tour::{cards::CARDS, key_link};
        let ctx = egui::Context::default();
        let p = crate::theme::Theme::default().palette();
        let defaults = Settings::default();
        let mut settings = Settings::default();
        let links = CARDS
            .iter()
            .flat_map(|card| card.setting.map(str::to_owned).into_iter().chain(card.key.map(key_link)));
        for link in links {
            let mut st = OptionsUi::default();
            let mut result = OptionsResult::default();
            st.open_setting(link.clone());
            run_ui(&ctx, egui::RawInput::default(), |ui| {
                count(ui, &p, &mut settings, &defaults, &mut st, &mut result);
            });
            assert!(st.go_to.is_some() && st.link_row.is_some(), "{link} opens no row");
        }
    }

    /// The pages find their Folderstorm rows by the English words, whatever
    /// the language the tests run in.
    #[test]
    fn the_search_finds_the_folderstorm_rows_on_their_pages() {
        let cases: &[(&str, Page, usize)] = &[
            // Local assistant: access, session only, permissions, status,
            // activity, setup (client, copy, check); Privacy keeps its link
            ("MCP", Page::LocalAssistant, 8),
            ("agent", Page::LocalAssistant, 8),
            ("MCP", Page::Privacy, 1),
            // Workspaces: the world viewport's rows, the saved list, the
            // margins' notice
            ("dual monitor", Page::Workspaces, 10),
            ("multi-monitor", Page::Workspaces, 10),
            ("viewport margins", Page::Workspaces, 5),
            // Workspaces › Margins: the desktop (the switch, the icon size,
            // the single click, Remove all shortcuts)
            ("desktop shortcut", Page::Workspaces, 4),
            ("launcher", Page::Workspaces, 4),
            ("icon size", Page::Workspaces, 1),
            // the taskbar: the switch, its monitor, All open windows
            ("taskbar", Page::Workspaces, 3),
            ("minimized windows", Page::Workspaces, 3),
            ("taskbar", Page::Shortcuts, 1),
            ("photo mode", Page::Workspaces, 1),
            ("workspace", Page::Workspaces, 2),
            ("favorites", Page::Workspaces, 2),
            ("quick switch", Page::Workspaces, 2),
            ("undo", Page::Workspaces, 1),
            ("hud wallpaper", Page::Workspaces, 1),
            // Shortcuts › Other: the layouts' keyboard actions
            ("workspace", Page::Shortcuts, 5),
            ("switcher", Page::Shortcuts, 5),
            // Graphics › Frames per second: other windows of the viewer
            ("multiple accounts", Page::Graphics, 2),
            ("alts", Page::Graphics, 2),
            ("session host", Page::Graphics, 2),
            // Chat › Image uploads
            ("screenshot", Page::Chat, 4),
            ("Zipline", Page::Chat, 4),
            // Inventory: outfit safety
            ("outfit safety", Page::Inventory, 1),
            // Language and updates: the account's setup backup
            ("migrate", Page::System, 5),
        ];
        for (query, page, at_least) in cases {
            let found = counts(query);
            assert!(found.hits(*page) >= *at_least, "{query:?} on {page:?}: {:?}", found.hits);
        }
    }
}
