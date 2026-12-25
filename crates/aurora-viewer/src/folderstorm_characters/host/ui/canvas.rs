//! The pixels of a host's window, painted by the processor.
//!
//! The windows are laid out again at each look at the viewers (`TICK`,
//! five times a second), and most of the time come out as they were, or
//! but for a clock, a caret or a card's state. Laying out costs a
//! millisecond or two, painting everything a hundred times that: the canvas
//! keeps what it last painted and paints again only where that changed.

use crate::crash::software::Painter;
use egui::{
    Color32, TextureId,
    epaint::{ClippedPrimitive, Mesh, Primitive, Vertex},
};

/// Left, top, right, bottom, in pixels.
type Area = [usize; 4];

/// Past this many places that changed, one area holds them all.
const PLACES: usize = 6;

#[derive(Default)]
pub struct Canvas {
    painter: Painter,
    /// The last picture painted with `repaint`.
    last: Option<Picture>,
}

struct Picture {
    size: [usize; 2],
    scale: f32,
    background: Color32,
    primitives: Vec<ClippedPrimitive>,
}

impl Canvas {
    /// The whole window, whatever `pixels` holds.
    #[cfg(test)]
    pub fn paint(
        &mut self,
        pixels: &mut [u32],
        size: [usize; 2],
        primitives: &[ClippedPrimitive],
        delta: &egui::TexturesDelta,
        scale: f32,
        background: Color32,
    ) {
        self.last = None;
        self.painter.paint(pixels, size, primitives, delta, scale, background);
    }

    /// The window as `primitives` show it. `kept`: `pixels` still holds the
    /// last picture this painted, so only what differs from it is painted.
    /// Returns the number of pixels painted again.
    #[allow(clippy::too_many_arguments)]
    pub fn repaint(
        &mut self,
        pixels: &mut [u32],
        size: [usize; 2],
        primitives: Vec<ClippedPrimitive>,
        delta: &egui::TexturesDelta,
        scale: f32,
        background: Color32,
        kept: bool,
    ) -> usize {
        self.painter.update_textures(delta);
        let last = self
            .last
            .take()
            .filter(|last| kept && last.size == size && last.scale == scale && last.background == background);
        let areas = match &last {
            Some(last) => {
                let new: Vec<TextureId> = delta.set.iter().map(|(id, _)| *id).collect();
                changed(&last.primitives, &primitives, &new, size, scale)
            }
            None => vec![[0, 0, size[0], size[1]]],
        };
        let fill = (u32::from(background.r()) << 16) | (u32::from(background.g()) << 8) | u32::from(background.b());
        let mut painted = 0;
        for area in areas {
            for row in pixels.chunks_exact_mut(size[0].max(1)).take(area[3]).skip(area[1]) {
                row[area[0]..area[2]].fill(fill);
            }
            self.painter.draw_in(pixels, size, &primitives, scale, area);
            painted += (area[2] - area[0]) * (area[3] - area[1]);
        }
        self.painter.free_textures(delta);
        self.last = Some(Picture {
            size,
            scale,
            background,
            primitives,
        });
        painted
    }
}

/// Where two pictures differ. Outside these areas the same triangles lie
/// in the same order in both, so the pixels are the same. `new` holds the
/// textures that were just written: what shows them is painted again.
fn changed(old: &[ClippedPrimitive], now: &[ClippedPrimitive], new: &[TextureId], size: [usize; 2], scale: f32) -> Vec<Area> {
    let same = |a: &ClippedPrimitive, b: &ClippedPrimitive| {
        !written(b, new)
            && a.clip_rect == b.clip_rect
            && matches!((&a.primitive, &b.primitive), (Primitive::Mesh(a), Primitive::Mesh(b)) if a == b)
    };
    let head = old.iter().zip(now).take_while(|(a, b)| same(a, b)).count();
    let (old, now) = (&old[head..], &now[head..]);
    let tail = old.iter().rev().zip(now.iter().rev()).take_while(|(a, b)| same(a, b)).count();
    let (old, now) = (&old[..old.len() - tail], &now[..now.len() - tail]);
    let mut places = Places {
        size,
        scale,
        areas: Vec::new(),
    };
    if old.len() == now.len() {
        for (a, b) in old.iter().zip(now) {
            match (&a.primitive, &b.primitive) {
                (Primitive::Mesh(from), Primitive::Mesh(to))
                    if a.clip_rect == b.clip_rect && from.texture_id == to.texture_id && !written(b, new) =>
                {
                    if from != to {
                        places.meshes(a.clip_rect, from, to);
                    }
                }
                _ => {
                    places.whole(a);
                    places.whole(b);
                }
            }
        }
    } else {
        old.iter().chain(now).for_each(|p| places.whole(p));
    }
    places.areas
}

/// Whether a primitive shows a texture of `new`.
fn written(primitive: &ClippedPrimitive, new: &[TextureId]) -> bool {
    matches!(&primitive.primitive, Primitive::Mesh(mesh) if new.contains(&mesh.texture_id))
}

struct Places {
    size: [usize; 2],
    scale: f32,
    areas: Vec<Area>,
}

impl Places {
    fn whole(&mut self, primitive: &ClippedPrimitive) {
        if let Primitive::Mesh(mesh) = &primitive.primitive {
            let bounds = triangles(mesh).fold(egui::Rect::NOTHING, |bounds, i| around(bounds, corners(mesh, i)));
            self.add(primitive.clip_rect, bounds);
        }
    }

    /// Two states of one mesh: the triangles alike at its start and at its
    /// end are left out. (By their corners: a letter more moves the
    /// numbers of all the corners after it.)
    fn meshes(&mut self, clip: egui::Rect, from: &Mesh, to: &Mesh) {
        let (a, b) = (triangles(from), triangles(to));
        let head = a
            .clone()
            .zip(b.clone())
            .take_while(|(i, j)| corners(from, *i) == corners(to, *j))
            .count();
        let (a, b) = (a.skip(head), b.skip(head));
        let tail = a
            .clone()
            .rev()
            .zip(b.clone().rev())
            .take_while(|(i, j)| corners(from, *i) == corners(to, *j))
            .count();
        let mut bounds = egui::Rect::NOTHING;
        for i in a.rev().skip(tail) {
            bounds = around(bounds, corners(from, i));
        }
        for i in b.rev().skip(tail) {
            bounds = around(bounds, corners(to, i));
        }
        self.add(clip, bounds);
    }

    fn add(&mut self, clip: egui::Rect, bounds: egui::Rect) {
        let low = |v: f32, max: usize| (v * self.scale).floor().clamp(0.0, max as f32) as usize;
        let high = |v: f32, max: usize| (v * self.scale).ceil().clamp(0.0, max as f32) as usize;
        let mut area = [
            low(clip.min.x.max(bounds.min.x), self.size[0]),
            low(clip.min.y.max(bounds.min.y), self.size[1]),
            high(clip.max.x.min(bounds.max.x), self.size[0]),
            high(clip.max.y.min(bounds.max.y), self.size[1]),
        ];
        if area[0] >= area[2] || area[1] >= area[3] {
            return;
        }
        // one area for those that overlap, and for all past `PLACES`
        while let Some(at) = self
            .areas
            .iter()
            .position(|a| a[0] < area[2] && area[0] < a[2] && a[1] < area[3] && area[1] < a[3])
        {
            area = union(area, self.areas.swap_remove(at));
        }
        self.areas.push(area);
        if self.areas.len() > PLACES {
            let all = self.areas.drain(..).reduce(union);
            self.areas.extend(all);
        }
    }
}

fn union(a: Area, b: Area) -> Area {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

/// The numbers of a mesh's triangles.
fn triangles(mesh: &Mesh) -> std::ops::Range<usize> {
    0..mesh.indices.len() / 3
}

fn corners(mesh: &Mesh, triangle: usize) -> [Option<&Vertex>; 3] {
    std::array::from_fn(|i| mesh.vertices.get(mesh.indices[triangle * 3 + i] as usize))
}

fn around(bounds: egui::Rect, corners: [Option<&Vertex>; 3]) -> egui::Rect {
    // (the painter draws a triangle only with its three corners)
    let [Some(a), Some(b), Some(c)] = corners else {
        return bounds;
    };
    let mut bounds = bounds;
    for v in [a, b, c] {
        bounds.extend_with(v.pos);
    }
    bounds
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: usize = 480;
    const HIGH: usize = 320;

    /// A window of the host in small: cards with their state and clock, a
    /// field with its caret, a picture.
    struct Sheet {
        context: egui::Context,
        picture: Option<egui::TextureHandle>,
        states: Vec<String>,
        field: String,
        caret: bool,
        tint: Color32,
    }

    impl Sheet {
        fn new() -> Self {
            Self {
                context: egui::Context::default(),
                picture: None,
                states: (0..5).map(|i| format!("Character {i}: 00:00")).collect(),
                field: "Hello".to_owned(),
                caret: false,
                tint: Color32::DARK_GREEN,
            }
        }

        fn frame(&mut self, scale: f32) -> (Vec<ClippedPrimitive>, egui::TexturesDelta) {
            let mut raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(WIDE as f32, HIGH as f32) / scale,
                )),
                ..Default::default()
            };
            raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
            let context = self.context.clone();
            let mut output = context.run_ui(raw, |ui| {
                let picture = self.picture.get_or_insert_with(|| {
                    let image = egui::ColorImage::filled([8, 8], Color32::BLUE);
                    ui.ctx().load_texture("picture", image, egui::TextureOptions::LINEAR)
                });
                for state in &self.states {
                    egui::Frame::group(ui.style()).fill(self.tint).show(ui, |ui| ui.label(state));
                }
                let field = ui.label(&self.field);
                if self.caret {
                    ui.painter().vline(field.rect.right(), field.rect.y_range(), (1.0, Color32::WHITE));
                }
                ui.image((picture.id(), egui::vec2(40.0, 30.0)));
            });
            let primitives = context.tessellate(std::mem::take(&mut output.shapes), output.pixels_per_point);
            (primitives, std::mem::take(&mut output.textures_delta))
        }
    }

    /// Paints a frame over the last one and from nothing: the pixels are
    /// the same. Returns how many were painted.
    fn both(canvas: &mut Canvas, whole: &mut Painter, pixels: &mut [u32], sheet: &mut Sheet, scale: f32) -> usize {
        let (primitives, mut delta) = sheet.frame(scale);
        let size = [WIDE, HIGH];
        let mut expected = vec![0; pixels.len()];
        whole.paint(&mut expected, size, &primitives, &delta, scale, Color32::BLACK);
        let painted = canvas.repaint(pixels, size, primitives, &delta, scale, Color32::BLACK, true);
        delta.clear();
        assert!(expected == pixels, "the pixels are those of a whole painting");
        painted
    }

    #[test]
    fn canvas_paints_only_what_changed_and_the_same_pixels() {
        for scale in [1.0, 1.25, 1.5] {
            let (mut canvas, mut whole) = (Canvas::default(), Painter::default());
            let mut pixels = vec![0x12_3456; WIDE * HIGH];
            let mut sheet = Sheet::new();
            let all = WIDE * HIGH;
            assert_eq!(
                both(&mut canvas, &mut whole, &mut pixels, &mut sheet, scale),
                all,
                "the first frame"
            );
            // (egui may take a frame or two to settle)
            for _ in 0..3 {
                both(&mut canvas, &mut whole, &mut pixels, &mut sheet, scale);
            }
            assert_eq!(both(&mut canvas, &mut whole, &mut pixels, &mut sheet, scale), 0, "nothing changed");
            // the caret shows, then hides
            for caret in [true, false] {
                sheet.caret = caret;
                let painted = both(&mut canvas, &mut whole, &mut pixels, &mut sheet, scale);
                assert!(painted > 0 && painted < all / 20, "the caret: {painted}");
            }
            // a digit of a clock
            sheet.states[2] = "Character 2: 00:01".to_owned();
            let painted = both(&mut canvas, &mut whole, &mut pixels, &mut sheet, scale);
            assert!(painted > 0 && painted < all / 2, "a clock: {painted}");
            // the picture alone is written again
            if let Some(picture) = &mut sheet.picture {
                picture.set(egui::ColorImage::filled([8, 8], Color32::RED), egui::TextureOptions::LINEAR);
            }
            let painted = both(&mut canvas, &mut whole, &mut pixels, &mut sheet, scale);
            assert!(painted > 0 && painted < all / 10, "a picture: {painted}");
            // letters not drawn before, a longer field, a card less
            sheet.field = "Hello, wörld! ÆØÅ — «quotes»".to_owned();
            both(&mut canvas, &mut whole, &mut pixels, &mut sheet, scale);
            both(&mut canvas, &mut whole, &mut pixels, &mut sheet, scale);
            sheet.states.remove(1);
            both(&mut canvas, &mut whole, &mut pixels, &mut sheet, scale);
            sheet.tint = Color32::from_rgba_unmultiplied(80, 0, 0, 90);
            both(&mut canvas, &mut whole, &mut pixels, &mut sheet, scale);
        }
    }

    #[test]
    fn pixels_that_were_lost_are_all_painted() {
        let mut canvas = Canvas::default();
        let mut sheet = Sheet::new();
        let all = WIDE * HIGH;
        let mut painted = |sheet: &mut Sheet, width: usize, background: Color32, kept: bool| {
            let (primitives, mut delta) = sheet.frame(1.0);
            let mut pixels = vec![0; width * HIGH];
            let painted = canvas.repaint(&mut pixels, [width, HIGH], primitives, &delta, 1.0, background, kept);
            delta.clear();
            painted
        };
        for _ in 0..4 {
            painted(&mut sheet, WIDE, Color32::BLACK, true);
        }
        assert_eq!(painted(&mut sheet, WIDE, Color32::BLACK, true), 0);
        assert_eq!(
            painted(&mut sheet, WIDE, Color32::BLACK, false),
            all,
            "the system took the pixels back"
        );
        assert_eq!(painted(&mut sheet, WIDE, Color32::GRAY, true), all, "another background");
        assert_eq!(painted(&mut sheet, WIDE - 1, Color32::GRAY, true), all - HIGH, "another size");
    }
}
