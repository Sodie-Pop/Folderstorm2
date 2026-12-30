//! Folderstorm: the fork's own network code. Upstream's files only call it,
//! each call marked `// Folderstorm:`. The reasons and the measurements are in
//! `folderstorm/reviews/networking-threads-async.md`.

pub(crate) mod big_reply;
pub(crate) mod child_index;
pub(crate) mod first_send;
pub(crate) mod limits;
pub(crate) mod runtime;
