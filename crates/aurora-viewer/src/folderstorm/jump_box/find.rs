//! What the jump box lists, and which entries answer what is typed. Pure:
//! it reads copies and references, and runs nothing.

use crate::folderstorm::desktop::targets::{self, Class, Facts, Greyed, ItemKind, ItemState};
use crate::folderstorm::workspaces::Store;
use crate::folderstorm::workspaces::pick::{self, Kind as LayoutKind};
use crate::ui::toolbar::{self, commands::Catalogue};
use crate::world::appearance::FT_OUTFIT;
use crate::world::inventory::Inventory;
use crate::world::names::NameScope;
use crate::world::social::Social;
use aurora_i18n::tr;
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

/// The most entries listed: typing more narrows the list.
pub const MAX_RESULTS: usize = 50;

/// What an entry opens. Only ids and names the user gave: never an asset id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// A row of the main menu (`menu:…`) or a command of the toolbar.
    Command(String),
    Workspace(String),
    Layout(String),
    /// A friend: their conversation.
    Friend(Uuid),
    /// An outfit folder: worn, after the question of outfit safety.
    Outfit(Uuid),
    /// A landmark item: a teleport there, after Aurora's question.
    Landmark(Uuid),
    /// An Inventory folder: its own window.
    Folder(Uuid),
    /// Preferences, with this text in its search.
    Preferences(String),
}

impl Target {
    /// The order of kinds among entries that answer equally well.
    fn order(&self) -> u8 {
        match self {
            Target::Command(_) => 0,
            Target::Workspace(_) => 1,
            Target::Layout(_) => 2,
            Target::Friend(_) => 3,
            Target::Outfit(_) => 4,
            Target::Landmark(_) => 5,
            Target::Folder(_) => 6,
            Target::Preferences(_) => 7,
        }
    }
}

/// One line of the box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub target: Target,
    pub name: String,
    /// What it is and where: a menu's path, a folder's path, "Online".
    pub detail: String,
    pub icon: String,
    /// Why it does not open now.
    pub greyed: Option<&'static str>,
    folded_name: String,
    /// The detail, and the English name when the interface is in another
    /// language.
    folded_more: String,
}

impl Entry {
    pub fn new(target: Target, name: impl Into<String>, detail: impl Into<String>, icon: impl Into<String>) -> Self {
        let (name, detail) = (name.into(), detail.into());
        Self {
            folded_name: name.to_lowercase(),
            folded_more: detail.to_lowercase(),
            target,
            name,
            detail,
            icon: icon.into(),
            greyed: None,
        }
    }

    /// Found by these words too.
    fn also(mut self, words: &str) -> Self {
        self.folded_more.push(' ');
        self.folded_more.push_str(&words.to_lowercase());
        self
    }
}

/// The row that searches Preferences for `query`.
pub fn preferences(query: &str) -> Entry {
    Entry::new(
        Target::Preferences(query.to_owned()),
        tr!("fs-jump-preferences", text = query),
        tr!("common-preferences"),
        "settings-filled",
    )
}

/// The rows of the main menu, then the toolbar's commands no menu row of the
/// same name covers. `layout`: the rows the user moved to another menu.
pub fn commands(catalogue: &Catalogue, layout: &BTreeMap<String, Vec<String>>, facts: &Facts) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut names = HashSet::new();
    for entry in &catalogue.entries {
        let id = &entry.button.command;
        if entry.group || entry.info || entry.separator || !id.starts_with(toolbar::commands::PREFIX) {
            continue;
        }
        let name = toolbar::label(&entry.button);
        if name.trim().is_empty() {
            continue;
        }
        let mut detail = menu_path(catalogue, layout, id);
        if entry.checked == Some(true) {
            detail = tr!("fs-jump-on", path = detail);
        }
        let mut line = Entry::new(Target::Command(id.clone()), name, detail, &entry.button.icon);
        if let Some(key) = entry.button.tooltip.strip_prefix('@').and_then(|_| aurora_i18n::key_of(name)) {
            line = line.also(aurora_i18n::text_in("en", key));
        }
        if !entry.enabled {
            line.greyed = Some(tr!("fs-jump-greyed"));
        }
        names.insert(bare(&line.folded_name));
        out.push(line);
    }
    for command in toolbar::COMMANDS {
        if !command.ready || targets::class(command.id) != Some(Class::Runs) {
            continue;
        }
        let mut line = Entry::new(
            Target::Command(command.id.to_owned()),
            command.label(),
            tr!("fs-jump-toolbar"),
            command.icon,
        )
        .also(command.label_in("en"));
        if names.contains(&bare(&line.folded_name)) {
            continue;
        }
        line.greyed = targets::command_gate(command.id, facts).err().map(Greyed::text);
        out.push(line);
    }
    out
}

/// A name without the "…" of a row that asks something first.
fn bare(name: &str) -> String {
    name.trim_end_matches(['…', '.', ' ']).to_owned()
}

/// The menus above the row `id`: "World › Environment".
fn menu_path(catalogue: &Catalogue, layout: &BTreeMap<String, Vec<String>>, id: &str) -> String {
    let mut path = Vec::new();
    let mut seen = HashSet::new();
    let mut at = id;
    while seen.insert(at) {
        let parent = layout
            .iter()
            .find(|(_, rows)| rows.iter().any(|row| row == at))
            .map(|(parent, _)| parent.as_str())
            .or_else(|| catalogue.find(at).map(|entry| entry.parent.as_str()))
            .unwrap_or_default();
        let Some(menu) = catalogue.find(parent) else { break };
        path.push(toolbar::label(&menu.button));
        at = parent;
    }
    path.reverse();
    path.join(" › ")
}

/// The usable workspaces and layouts, favorites first.
pub fn layouts(store: &Store) -> Vec<Entry> {
    pick::entries(store)
        .into_iter()
        .filter_map(|line| {
            let name = line.name(store)?;
            Some(match line.kind {
                LayoutKind::Workspace => Entry::new(
                    Target::Workspace(name.to_owned()),
                    name,
                    tr!("fs-workspaces-one"),
                    "app-window-filled",
                ),
                LayoutKind::Layout => Entry::new(Target::Layout(name.to_owned()), name, tr!("fs-jump-layout"), "layout-grid-filled"),
            })
        })
        .collect()
}

/// The friends, by the name the friends list shows and by their user name.
pub fn friends(social: &Social) -> Vec<Entry> {
    let options = social.avatar_names.options;
    let mut seen = HashSet::new();
    social
        .friends
        .iter()
        .filter(|friend| seen.insert(friend.id))
        .map(|friend| {
            let (name, full) = match social.avatar_names.get_in(NameScope::Roster, &friend.id) {
                Some(name) => (name.display(&options), name.complete(&options)),
                None => {
                    let legacy = social.name_in(NameScope::Roster, &friend.id);
                    (legacy.clone(), legacy)
                }
            };
            let detail = if friend.online {
                tr!("fs-jump-friend-online")
            } else {
                tr!("fs-jump-friend-offline")
            };
            Entry::new(Target::Friend(friend.id), name, detail, "user-filled").also(&full)
        })
        .collect()
}

/// The user's Inventory folders, their outfits and their landmarks, out of
/// the Trash. Nothing while RLVa hides the Inventory (`@showinv`).
pub fn things(inv: &Inventory, no_inventory: bool) -> Vec<Entry> {
    if no_inventory || inv.root.is_nil() {
        return Vec::new();
    }
    let place = |kind: &'static str, path: &str| {
        if path.is_empty() {
            kind.to_owned()
        } else {
            format!("{kind} · {path}")
        }
    };
    let folders = crate::ui::inventory::InventoryUi::folderstorm_folder_paths(inv);
    // each folder's own path below My Inventory, for the landmarks in it
    // ("My Inventory" itself would answer for all of them)
    let inside: HashMap<Uuid, String> = folders
        .iter()
        .map(|(id, name, path)| {
            (
                *id,
                if path.is_empty() {
                    name.clone()
                } else {
                    format!("{path} / {name}")
                },
            )
        })
        .collect();
    let mut out: Vec<Entry> = folders
        .into_iter()
        .map(|(id, name, path)| {
            if inv.folders.get(&id).is_some_and(|folder| folder.info.type_default == FT_OUTFIT) {
                Entry::new(Target::Outfit(id), name, place(tr!("fs-jump-outfit"), &path), targets::ICON_OUTFIT)
            } else {
                Entry::new(Target::Folder(id), name, place(tr!("fs-jump-folder"), &path), targets::ICON_FOLDER)
            }
        })
        .collect();
    // (3: a landmark. Its links are left out: they name it a second time)
    for item in inv.items.values().filter(|item| item.asset_type == 3) {
        let live = matches!(
            targets::item_state(inv, item.id),
            ItemState::Live {
                kind: ItemKind::Landmark,
                ..
            }
        );
        if live {
            let path = match inside.get(&item.parent) {
                Some(path) => path.clone(),
                None if item.parent == inv.root => String::new(),
                // (a landmark of the Library)
                None => crate::ui::inventory::inventory_path(inv, item.parent),
            };
            out.push(Entry::new(
                Target::Landmark(item.id),
                item.name.clone(),
                place(tr!("common-landmark"), &path),
                "map-pin-filled",
            ));
        }
    }
    out
}

/// How well `entry` answers: lower is better, None is not at all.
fn rank(entry: &Entry, query: &str, words: &[&str]) -> Option<u8> {
    if bare(&entry.folded_name) == bare(query) {
        return Some(0);
    }
    if entry.folded_name.starts_with(query) {
        return Some(1);
    }
    let starts = |word: &&str| {
        entry
            .folded_name
            .split(|c: char| !c.is_alphanumeric())
            .any(|part| part.starts_with(word))
    };
    if words.iter().all(starts) {
        return Some(2);
    }
    if words.iter().all(|word| entry.folded_name.contains(word)) {
        return Some(3);
    }
    words
        .iter()
        .all(|word| entry.folded_name.contains(word) || entry.folded_more.contains(word))
        .then_some(4)
}

/// The places in `entries` of those that answer `query`, best first, and how
/// many there are in all. Nothing typed finds nothing.
pub fn search(entries: &[Entry], query: &str) -> (Vec<usize>, usize) {
    let query = query.trim().to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return (Vec::new(), 0);
    }
    let mut found: Vec<_> = entries
        .iter()
        .enumerate()
        .filter_map(|(at, entry)| {
            let rank = rank(entry, &query, &words)?;
            let length = entry.folded_name.chars().count();
            Some((
                (
                    rank,
                    entry.greyed.is_some(),
                    entry.target.order(),
                    length,
                    entry.folded_name.as_str(),
                    at,
                ),
                at,
            ))
        })
        .collect();
    let total = found.len();
    found.sort_unstable();
    found.truncate(MAX_RESULTS);
    (found.into_iter().map(|(_, at)| at).collect(), total)
}
