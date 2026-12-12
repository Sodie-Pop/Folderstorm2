//! Folderstorm: a pick's picture changed by a texture of the inventory
//! dropped on it (bug report 0000006: "dragging a texture doesn't do
//! anything"), in both looks of the profile. The Legacy Viewer's pick
//! panel takes one on its picture (LLTextureCtrl::handleDragAndDrop,
//! indra/newview/lltexturectrl.cpp), as Folderstorm (C++) did. The same
//! textures as the profile's picker (`ui::profile`): any texture of the
//! inventory, a link followed; only the asset id goes into the pick, as
//! when it is chosen in the picker.

use crate::theme::Palette;
use crate::world::World;
use uuid::Uuid;

/// The texture released on `rect` this frame, while inventory is carried
/// over it (outlined, with the copy cursor); `enabled` false refuses it
/// (a pick that is not ours, or not being edited).
pub fn dropped(ui: &egui::Ui, p: &Palette, world: &World, rect: egui::Rect, enabled: bool) -> Option<Uuid> {
    let target = crate::ui::resource_drop::Target::hovered(ui, rect, false, enabled)?;
    target
        .receive(ui.ctx(), p, &world.inventory, |_| true)
        .map(|resource| resource.asset)
}
