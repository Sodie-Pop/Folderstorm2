//! Folderstorm: the jump box's chat words, in Preferences › Commands beside
//! the viewer's other chat commands (`crate::folderstorm::jump_box`,
//! FEATURES.md row 6.6). Its key is in Preferences › Shortcuts.

use super::super::cx::{Cx, field};
use super::commands::command;
use super::folderstorm_search::words;
use aurora_i18n::tr;

/// `off`: the chat bar takes no commands.
pub(super) fn group(cx: &mut Cx, off: bool) {
    cx.group(tr!("fs-jump-title"), |cx| {
        cx.note(tr!("fs-jump-note"));
        cx.greyed(off);
        let usage = tr!("fs-jump-usage");
        words(cx, &["fs-search-jump"]);
        command(
            cx,
            tr!("fs-jump-word"),
            usage,
            tr!("fs-jump-word-help"),
            &field!(folderstorm_jump_box.short),
        );
        words(cx, &["fs-search-jump"]);
        command(
            cx,
            tr!("fs-jump-word-long"),
            usage,
            tr!("fs-jump-word-help"),
            &field!(folderstorm_jump_box.long),
        );
    });
}
