//! The hand that shows who works the menus, and a few more pictures that are drawn here.

use crate::{
    canvas::{Canvas, Font, Picture, Rgba, WHITE},
    classic::METER_COLOURS,
};
use bevy::{asset::RenderAssetUsages, image::ImageSampler, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};

fn fade(colour: Rgba, strength: f32) -> Rgba {
    [colour[0], colour[1], colour[2], colour[3] * strength]
}

/// That of a player, or grey for somebody without a slot.
pub fn colour(slot: Option<usize>) -> Rgba {
    slot.map_or([0.7, 0.7, 0.7, 1.0], |s| METER_COLOURS[s])
}

pub fn boxed(canvas: &mut Canvas, area: Rect, edge: Rgba, face: Rgba) {
    let size = area.size();
    canvas.fill(area.min.x, area.min.y, size.x, size.y, edge);
    canvas.fill(area.min.x + 4.0, area.min.y + 4.0, size.x - 8.0, size.y - 8.0, face);
}

// --- The hand ------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
pub enum Points {
    /// And a little to the left, like the pointer of a mouse. The name is below.
    Up,
    /// At a line of a menu. The name is on the left.
    Right,
}

const HAND: f32 = 88.0;
/// The tip of the finger, from the middle of the picture, in parts of its size.
const TIP: Vec2 = Vec2::new(-0.11, 0.44);

/// A hand whose finger ends at `tip`, with a name beside it if there is one.
pub fn draw_hand(canvas: &mut Canvas, font: &Font, tip: Vec2, points: Points, colour: Rgba, name: &str, strength: f32) {
    let turn: f32 = if points == Points::Up { 14.0 } else { -90.0 };
    let middle = tip - Vec2::from_angle(turn.to_radians()).rotate(TIP) * HAND;
    let at = middle - HAND / 2.0;
    let whole = |picture| crate::canvas::Region { picture, rect: None };
    canvas.draw_turned(whole(Picture::HandEdge), at.x, at.y, HAND, HAND, turn, fade(WHITE, strength));
    canvas.draw_turned(whole(Picture::Hand), at.x, at.y, HAND, HAND, turn, fade(colour, strength));
    if name.is_empty() {
        return;
    }
    let (width, scale) = (font.width(name) * 0.42, 0.42);
    let (left, top) = match points {
        Points::Up => (middle.x - width / 2.0 + 6.0, middle.y - HAND * 0.52),
        Points::Right => ((middle.x - HAND * 0.6 - width).max(14.0), middle.y + font.cap * scale / 2.0),
    };
    let height = font.cap * scale;
    canvas.fill(left - 12.0, top - height - 12.0, width + 24.0, height + 24.0, [0.0, 0.0, 0.0, 0.72 * strength]);
    canvas.fill(left - 12.0, top - height - 16.0, width + 24.0, 5.0, fade(colour, strength));
    font.draw_scaled(canvas, name, left, top, scale, fade(WHITE, strength));
}

/// How far a point is outside a rounded bar.
fn bar(p: Vec2, a: Vec2, b: Vec2, radius: f32) -> f32 {
    let along = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + (b - a) * along) - radius
}

/// Draws the hand, as nobody else has: once for the outline and once for what is inside. And a disc.
pub fn pictures() -> [Image; 3] {
    const SIZE: usize = 128;
    let v = Vec2::new;
    // Seen from the back, the finger up, with the other fingers folded and the thumb to the left.
    // Counted from the top left, in 128 parts.
    let finger = |p: Vec2| bar(p, v(50.0, 17.0), v(50.0, 72.0), 9.5);
    let folded = |p: Vec2, i: usize| {
        let x = 67.0 + 15.5 * i as f32;
        let top = [52.0, 55.0, 61.0][i];
        bar(p, v(x, top), v(x, 78.0), 8.5)
    };
    let palm = |p: Vec2| bar(p, v(60.0, 88.0), v(80.0, 88.0), 21.0).min(bar(p, v(66.0, 98.0), v(76.0, 98.0), 20.0));
    let thumb = |p: Vec2| bar(p, v(27.0, 70.0), v(50.0, 94.0), 8.5);
    let shape = |p: Vec2| {
        let fingers = (0..3).map(|i| folded(p, i)).fold(finger(p), f32::min);
        fingers.min(palm(p)).min(thumb(p))
    };
    // Lines between the fingers.
    let lines = |p: Vec2| {
        (0..3).map(|i| bar(p, v(59.2 + 15.5 * i as f32, 58.0 + 3.0 * i as f32), v(59.2 + 15.5 * i as f32, 77.0), 1.3)).fold(f32::MAX, f32::min)
    };
    let draw = |cover: &dyn Fn(Vec2) -> (f32, f32)| {
        let mut data = Vec::with_capacity(SIZE * SIZE * 4);
        for y in 0..SIZE {
            for x in 0..SIZE {
                let (light, alpha) = cover(v(x as f32 + 0.5, y as f32 + 0.5));
                let light = (light.clamp(0.0, 1.0) * 255.0) as u8;
                data.extend([light, light, light, (alpha.clamp(0.0, 1.0) * 255.0) as u8]);
            }
        }
        let size = Extent3d { width: SIZE as u32, height: SIZE as u32, depth_or_array_layers: 1 };
        let mut image = Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
        image.sampler = ImageSampler::linear();
        image
    };
    let edge = draw(&|p| (1.0, 5.0 - shape(p)));
    let inside = draw(&|p| (0.45 + 0.55 * (lines(p) + 0.5).clamp(0.0, 1.0), 0.5 - shape(p)));
    // Its edge is soft, as it is always drawn much smaller.
    let disc = draw(&|p| (1.0, (64.0 - p.distance(v(64.0, 64.0))) / 5.0));
    [edge, inside, disc]
}
