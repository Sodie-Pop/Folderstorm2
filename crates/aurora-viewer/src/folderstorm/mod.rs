//! Folderstorm2's own features, kept apart from Aurora's code so that
//! upstream merges stay small (folderstorm/AGENT_RULES.md). Aurora's files
//! reach them through one-line hooks marked `// Folderstorm:`.

pub mod background_alerts;
pub mod backgrounds;
pub mod backup;
pub mod bulk_plan;
pub mod cards_in_sight;
pub mod chat_upload;
pub mod desktop;
pub mod diagram;
pub mod event_budget;
pub mod folder_upload;
pub mod gesture_boards;
pub mod gpu_diag;
pub mod jump_box;
pub mod kept;
pub mod keys;
pub mod left_in_world;
pub mod login_screen;
pub mod margin_pointer;
pub mod owed_lines;
pub mod photo_viewport;
pub mod pick_picture;
pub mod raster;
pub mod reminders;
pub mod rez_overrides;
pub mod settings_lists;
pub mod simple_view;
pub mod small_files;
pub mod tour;
pub mod viewport;
pub mod workspaces;
