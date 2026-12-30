//! Folderstorm: the jump box (FEATURES.md row 6.6;
//! folderstorm/reviews/ux-and-features.md section 2). One small window:
//! type part of a name, press Enter, and the command, friend, landmark,
//! Inventory folder, outfit, workspace or layout of that name opens.
//!
//! It opens from chat (`/j` and `/jump`, [`words`]) or from a key the user
//! sets in Preferences › Shortcuts; no key is set by default. Nothing runs
//! from the chat line itself: `/j bloom` opens the box with "bloom" typed.
//!
//! The box has no way of its own to do anything. It lists names
//! ([`find`]), and hands back the one picked ([`window`]); the app
//! (`app/folderstorm_jump_box.rs`) opens it through the path the menu, the
//! toolbar or the margins' desktop uses, with every check made there.

pub mod find;
mod window;
pub mod words;

#[cfg(test)]
mod tests;

pub use find::{Entry, Target};
pub use window::{is_open, open, show, toggle};
