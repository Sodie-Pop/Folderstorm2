//! The words that open the jump box from chat: `/j` and `/jump`, which the
//! user can change or empty in Preferences › Commands.
//!
//! Only a line the user typed is looked at (the app's hooks are where typed
//! lines arrive): never a gesture's words, nor a line sent for a character
//! in the background.

use crate::gestures::Manager;
use serde::{Deserialize, Serialize};

/// The two words. An empty one opens nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub short: String,
    pub long: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            short: "/j".into(),
            long: "/jump".into(),
        }
    }
}

impl Settings {
    fn words(&self) -> impl Iterator<Item = &str> {
        [self.short.trim(), self.long.trim()].into_iter().filter(|word| !word.is_empty())
    }

    /// Whether `text` is one of the words, whole, in any case.
    fn has(&self, text: &str) -> bool {
        let text = text.to_lowercase();
        self.words().any(|word| word.to_lowercase() == text)
    }
}

/// A typed line that opens the box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The word as it was typed.
    pub word: String,
    /// What follows it: what the box opens with.
    pub query: String,
}

/// The line `text` when it opens the box: one of the words, alone or
/// followed by a space. "/joy" is not `/j`, and a text of several lines is a
/// message.
pub fn parse(settings: &Settings, text: &str) -> Option<Line> {
    let text = text.trim();
    if text.contains(['\n', '\r']) {
        return None;
    }
    let (word, query) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    settings.has(word).then(|| Line {
        word: word.to_owned(),
        query: query.trim().to_owned(),
    })
}

/// What the box opens with for a typed line; None when the line is one to
/// send. `gestures`: those of nearby chat, where a gesture whose trigger is
/// that very word keeps it (the user chose that word first).
pub fn query(settings: &Settings, gestures: Option<&Manager>, text: &str) -> Option<String> {
    let line = parse(settings, text)?;
    let word = line.word.to_lowercase();
    let taken = gestures.is_some_and(|gestures| {
        let triggers = gestures.matching(&line.word);
        triggers.iter().any(|(trigger, _)| trigger.to_lowercase() == word)
    });
    (!taken).then_some(line.query)
}

fn published_id() -> egui::Id {
    egui::Id::unique("folderstorm_jump_box_words")
}

/// Tells the chat field the words in use; None while chat commands are off.
pub fn publish(ctx: &egui::Context, settings: Option<&Settings>) {
    let current = ctx.data(|d| d.get_temp::<Settings>(published_id()));
    if current.as_ref() == settings {
        return;
    }
    ctx.data_mut(|d| match settings {
        Some(settings) => _ = d.insert_temp(published_id(), settings.clone()),
        None => d.remove::<Settings>(published_id()),
    });
}

/// Whether the chat field holds exactly one of the words: it is then left as
/// typed. Without this, a gesture `/joy` completes `/j`, and Enter plays it.
pub fn typed(ctx: &egui::Context, text: &str) -> bool {
    ctx.data(|d| d.get_temp::<Settings>(published_id()))
        .is_some_and(|settings| settings.has(text))
}
