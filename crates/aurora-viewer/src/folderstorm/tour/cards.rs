//! The cards. A feature merged into `main` gets one line here and its two
//! texts in every catalogue (`fs-tour-<id>`, `fs-tour-<id>-text`).

use crate::folderstorm::keys::Key;
use crate::keybinds::Action;

/// What *Open* opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    Inventory,
    NewInventory,
    Appearance,
    Layouts,
    GestureBoard,
}

pub struct Card {
    /// Kept in the settings: never renamed.
    pub id: &'static str,
    pub icon: &'static str,
    pub title: &'static str,
    pub text: &'static str,
    pub open: Option<Open>,
    /// The link of its first row in Preferences.
    pub setting: Option<&'static str>,
    pub key: Option<Action>,
}

macro_rules! card {
    ($id:literal, $icon:literal, $open:expr, $setting:expr, $key:expr) => {
        Card {
            id: $id,
            icon: $icon,
            title: concat!("fs-tour-", $id),
            text: concat!("fs-tour-", $id, "-text"),
            open: $open,
            setting: $setting,
            key: $key,
        }
    };
}

pub const CARDS: &[Card] = &[
    card!(
        "layouts",
        "layout-dashboard-filled",
        Some(Open::Layouts),
        None,
        Some(Action::Folderstorm(Key::LayoutSwitcher))
    ),
    card!(
        "inventory-windows",
        "app-window-filled",
        Some(Open::NewInventory),
        None,
        Some(Action::NewInventoryWindow)
    ),
    card!("inventory-tabs", "bookmark-filled", Some(Open::Inventory), None, None),
    card!("folder-jump", "folder-open-filled", Some(Open::Inventory), None, None),
    card!("bulk-changes", "edit-filled", Some(Open::Inventory), None, None),
    card!("folder-upload", "file-upload-filled", Some(Open::Inventory), None, None),
    card!("outfit-safety", "shield-filled", None, Some("inventory.context_wear"), None),
    card!("previous-look", "hanger-2-filled", Some(Open::Appearance), None, None),
    card!("gesture-boards", "layout-grid-filled", Some(Open::GestureBoard), None, None),
    card!("viewport", "aspect-ratio-filled", None, Some("folderstorm_viewport.enabled"), None),
    card!(
        "desktop",
        "device-desktop-filled",
        None,
        Some("folderstorm_desktop.shortcuts_on"),
        Some(Action::Folderstorm(Key::DesktopShortcuts))
    ),
    card!(
        "background",
        "photo-filled",
        None,
        Some("folderstorm_workspaces.background.kind"),
        None
    ),
    card!("chat-images", "message-filled", None, Some("folderstorm_chat_upload.enabled"), None),
    card!("characters", "stack-2-filled", None, Some("folderstorm_characters.behind_3d"), None),
    card!("alerts", "bell-ringing-filled", None, Some("folderstorm_alerts.enabled"), None),
    card!("backup", "archive-filled", None, Some("folderstorm_backup.export"), None),
    card!("assistant", "message-chatbot-filled", None, Some("local_assistant.enabled"), None),
];
