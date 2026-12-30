//! Folderstorm: the shortcuts of the processor's painter
//! (`crash/software.rs`), which draws the session host's windows several
//! times a second. The pixels are the same as without them, bit for bit;
//! the tests hold them to the plain way.
//!
//! - A row of a triangle is one run of pixels: its ends are looked for,
//!   instead of trying every pixel of the triangle's box.
//! - Most of a window is plain colour. egui gives those triangles the
//!   white pixel at the corner of its texture (`epaint::WHITE_UV`): there is
//!   nothing to sample, and with one colour nothing to mix from corner to
//!   corner either.

use egui::{Color32, ColorImage, Pos2, epaint::Vertex, epaint::WHITE_UV};
use std::ops::Range;

/// Rows shorter than this are tried pixel by pixel.
const SHORT: usize = 8;

/// `crash::software`'s, the same operations in the same order: a pixel
/// must not fall on another side of an edge here than there.
fn edge(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

fn centre(x: usize, y: usize) -> Pos2 {
    egui::pos2(x as f32 + 0.5, y as f32 + 0.5)
}

/// The first of `row` for which `after` holds (its end when none does):
/// `after` never goes back to false along the row.
fn first(mut row: Range<usize>, after: impl Fn(usize) -> bool) -> usize {
    while row.start < row.end {
        let middle = row.start + (row.end - row.start) / 2;
        if after(middle) {
            row.end = middle;
        } else {
            row.start = middle + 1;
        }
    }
    row.start
}

/// The pixels of `row`, on line `y`, that the triangle `v` covers
/// (`inclusive`: whether each edge owns the pixels that lie on it, the edge
/// facing corner 0 first). Along a row the side of an edge changes once at
/// most, rounding included: each step of `edge` keeps the order of its `x`.
/// A short row may come back whole: the caller still tries each pixel.
pub fn span(v: &[Vertex; 3], inclusive: [bool; 3], y: usize, row: Range<usize>) -> Range<usize> {
    if row.len() < SHORT {
        return row;
    }
    cut(v, inclusive, y, row)
}

fn cut(v: &[Vertex; 3], inclusive: [bool; 3], y: usize, mut row: Range<usize>) -> Range<usize> {
    for ((from, to), inclusive) in [(1, 2), (2, 0), (0, 1)].into_iter().zip(inclusive) {
        let (a, b) = (v[from].pos, v[to].pos);
        let outside = |x: usize| {
            let w = edge(a, b, centre(x, y));
            w < 0.0 || (w == 0.0 && !inclusive)
        };
        if b.y > a.y {
            row.end = first(row.clone(), outside);
        } else if b.y < a.y {
            row.start = first(row.clone(), |x| !outside(x));
        } else if !row.is_empty() && outside(row.start) {
            row.end = row.start;
        }
        if row.is_empty() {
            break;
        }
    }
    row
}

/// Draws the triangle `v` (its corners in pixels, turning so that `area` is
/// positive) in `rect` (left, top, right, bottom) when it is plain colour;
/// false, and nothing drawn, when it shows a picture or a letter.
pub fn plain(
    pixels: &mut [u32],
    width: usize,
    rect: [usize; 4],
    v: &[Vertex; 3],
    area: f32,
    inclusive: [bool; 3],
    texture: &ColorImage,
) -> bool {
    if v.iter().any(|v| v.uv != WHITE_UV) || texture.pixels.first() != Some(&Color32::WHITE) {
        return false;
    }
    let colour = v[0].color;
    let flat = v[1].color == colour && v[2].color == colour;
    if flat && colour == Color32::TRANSPARENT {
        return true;
    }
    let solid = (u32::from(colour.r()) << 16) | (u32::from(colour.g()) << 8) | u32::from(colour.b());
    for y in rect[1]..rect[3] {
        let run = cut(v, inclusive, y, rect[0]..rect[2]);
        let start = run.start;
        let Some(row) = pixels.get_mut(y * width + run.start..y * width + run.end) else {
            continue;
        };
        if flat && colour.a() == 255 {
            row.fill(solid);
        } else if flat {
            for target in row {
                *target = over(colour, *target);
            }
        } else {
            for (i, target) in row.iter_mut().enumerate() {
                *target = mixed(v, area, centre(start + i, y), *target);
            }
        }
    }
    true
}

/// A colour (premultiplied) over a pixel. In whole numbers: `d × (255 − a)`
/// is never halfway between two multiples of 255, which is odd, so this
/// rounds as the painter's fractions do.
fn over(colour: Color32, under: u32) -> u32 {
    let rest = 255 - u32::from(colour.a());
    let channel = |c: u8, shift: u32| {
        let d = (under >> shift) & 255;
        (u32::from(c) + (2 * d * rest + 255) / 510).min(255) << shift
    };
    channel(colour.r(), 16) | channel(colour.g(), 8) | channel(colour.b(), 0)
}

/// The corners' colours mixed at `p`, over a pixel: the painter's own
/// operations, without the texture.
fn mixed(v: &[Vertex; 3], area: f32, p: Pos2, under: u32) -> u32 {
    let w = [
        edge(v[1].pos, v[2].pos, p),
        edge(v[2].pos, v[0].pos, p),
        edge(v[0].pos, v[1].pos, p),
    ]
    .map(|w| w / area);
    let colour: [f32; 4] = std::array::from_fn(|channel| {
        let at = |i: usize| f32::from(v[i].color[channel]) * w[i];
        (at(0) + at(1) + at(2)) * 255.0 / 255.0
    });
    let rest = 1.0 - colour[3] / 255.0;
    [16, 8, 0].into_iter().enumerate().fold(0, |out, (channel, shift)| {
        let d = ((under >> shift) & 255) as f32;
        out | ((colour[channel] + d * rest).round().clamp(0.0, 255.0) as u32) << shift
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers that look like chance and are the same at every run.
    struct Dice(u64);

    impl Dice {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }

        /// A corner: often on whole or half pixels, where the edges' ties
        /// are, and at times outside the picture.
        fn at(&mut self, size: usize) -> f32 {
            let span = (size as u64 + 20) * 64;
            let at = self.below(span) as f32 / 64.0 - 10.0;
            match self.below(3) {
                0 => at.round(),
                1 => (at * 2.0).round() / 2.0,
                _ => at,
            }
        }

        fn colour(&mut self) -> Color32 {
            let a = [0, 255, self.below(256) as u8][self.below(3) as usize];
            // (premultiplied, and at times brighter than its own cover, as
            // egui's additive colours are)
            let top = if self.below(4) == 0 { 255 } else { a };
            let mut c = || if top == 0 { 0 } else { self.below(u64::from(top) + 1) as u8 };
            Color32::from_rgba_premultiplied(c(), c(), c(), a)
        }
    }

    /// The painter's plain way (`crash::software`, as Aurora wrote it), on
    /// a white texture.
    fn slowly(pixels: &mut [u32], width: usize, rect: [usize; 4], v: &[Vertex; 3], area: f32, inclusive: [bool; 3]) {
        for y in rect[1]..rect[3] {
            for x in rect[0]..rect[2] {
                let p = centre(x, y);
                let weights = [
                    edge(v[1].pos, v[2].pos, p),
                    edge(v[2].pos, v[0].pos, p),
                    edge(v[0].pos, v[1].pos, p),
                ];
                if weights.iter().zip(inclusive).any(|(&w, include)| w < 0.0 || (w == 0.0 && !include)) {
                    continue;
                }
                let w = weights.map(|w| w / area);
                let mut color = [0.0; 4];
                for (channel, value) in color.iter_mut().enumerate() {
                    *value = (0..3).map(|i| f32::from(v[i].color[channel]) * w[i]).sum::<f32>() * 255.0 / 255.0;
                }
                let target = &mut pixels[y * width + x];
                let alpha = color[3] / 255.0;
                let mut blended = 0;
                for (channel, shift) in [16, 8, 0].into_iter().enumerate() {
                    let destination = ((*target >> shift) & 255) as f32;
                    blended |= ((color[channel] + destination * (1.0 - alpha)).round().clamp(0.0, 255.0) as u32) << shift;
                }
                *target = blended;
            }
        }
    }

    #[test]
    fn raster_shortcuts_give_the_painters_very_pixels() {
        const SIZE: [usize; 2] = [61, 47];
        let mut dice = Dice(0x5eed_1234_9876_4321);
        let texture = ColorImage::filled([2, 2], Color32::WHITE);
        let mut fast: Vec<u32> = (0..SIZE[0] * SIZE[1]).map(|_| dice.next() as u32 & 0xff_ffff).collect();
        let mut slow = fast.clone();
        let mut drawn = 0;
        for round in 0..6000 {
            let colour = dice.colour();
            let flat = dice.below(2) == 0;
            let mut v: [Vertex; 3] = std::array::from_fn(|_| Vertex {
                pos: egui::pos2(dice.at(SIZE[0]), dice.at(SIZE[1])),
                uv: WHITE_UV,
                color: if flat { colour } else { dice.colour() },
            });
            let mut area = edge(v[0].pos, v[1].pos, v[2].pos);
            if area.abs() < f32::EPSILON {
                continue;
            }
            if area < 0.0 {
                v.swap(1, 2);
                area = -area;
            }
            let inclusive = std::array::from_fn(|_| dice.below(2) == 0);
            let (left, top) = (dice.below(8) as usize, dice.below(8) as usize);
            let rect = [left, top, SIZE[0] - dice.below(8) as usize, SIZE[1] - dice.below(8) as usize];
            let before = slow.clone();
            slowly(&mut slow, SIZE[0], rect, &v, area, inclusive);
            assert!(plain(&mut fast, SIZE[0], rect, &v, area, inclusive, &texture));
            assert!(fast == slow, "round {round}: {v:?}");
            drawn += usize::from(before != slow);
        }
        assert!(drawn > 2000, "the test draws something ({drawn})");
    }

    #[test]
    fn a_colour_over_a_pixel_rounds_as_fractions_do() {
        for a in 0..=255u8 {
            for d in 0..=255u32 {
                let exact = f64::from(a / 2) + f64::from(d) * (1.0 - f64::from(a) / 255.0);
                let c = Color32::from_rgba_premultiplied(a / 2, a / 2, a / 2, a);
                assert_eq!(over(c, d * 0x01_0101) & 255, exact.round() as u32, "{a} over {d}");
            }
        }
    }

    #[test]
    fn pictures_and_letters_are_left_to_the_painter() {
        let texture = ColorImage::filled([2, 2], Color32::WHITE);
        let corner = |x, y, uv| Vertex {
            pos: egui::pos2(x, y),
            uv,
            color: Color32::RED,
        };
        let mut pixels = [0; 16];
        let letter = [
            corner(0.0, 0.0, WHITE_UV),
            corner(4.0, 0.0, egui::pos2(1.0, 0.0)),
            corner(4.0, 4.0, egui::pos2(1.0, 1.0)),
        ];
        assert!(!plain(&mut pixels, 4, [0, 0, 4, 4], &letter, 16.0, [true; 3], &texture));
        // a texture without egui's white corner is a picture
        let plain_corners = letter.map(|v| Vertex { uv: WHITE_UV, ..v });
        let picture = ColorImage::filled([2, 2], Color32::GRAY);
        assert!(!plain(&mut pixels, 4, [0, 0, 4, 4], &plain_corners, 16.0, [true; 3], &picture));
        assert_eq!(pixels, [0; 16]);
    }
}
