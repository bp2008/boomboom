//! Footprints in the snow. All of them are one mesh that lies on the ground.

use super::stage::Stage;
use crate::conditions::Weather;
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::collections::VecDeque;

/// One of a foot.
#[derive(Clone, Copy)]
pub struct Print {
    pub at: Vec3,
    turn: f32,
    since: f32,
    /// How deep the snow was.
    depth: f32,
}

/// All of them, the oldest first.
#[derive(Default)]
pub struct Tracks {
    prints: VecDeque<Print>,
    /// When they were last drawn anew, unless that has to happen now.
    drawn: Option<f32>,
}

/// The mesh with them.
#[derive(Component)]
pub struct Trail;

const MOST: usize = 2000;
/// Half the size of the square a foot leaves its mark in.
const HALF: Vec2 = Vec2::new(0.092, 0.154);
/// How much smaller the foot is than [`boot`] has it.
const SMALL: f32 = 0.78;

impl Tracks {
    pub fn add(&mut self, at: Vec3, turn: f32, since: f32, depth: f32) {
        if self.prints.len() >= MOST {
            self.prints.pop_front();
        }
        self.prints.push_back(Print { at, turn, since, depth });
        self.drawn = None;
    }
    /// Those for which this is true are gone.
    pub fn melt(&mut self, is_gone: impl Fn(Vec3) -> bool) {
        let before = self.prints.len();
        self.prints.retain(|p| !is_gone(p.at));
        if self.prints.len() != before {
            self.drawn = None;
        }
    }
}

/// How long they last. New snow and wind cover them.
fn lasts(weather: Weather) -> f32 {
    match weather {
        Weather::Snow => 24.0,
        Weather::Wind | Weather::Storm => 16.0,
        Weather::Blizzard => 9.0,
        _ => 50.0,
    }
}

pub fn draw(mut stage: ResMut<Stage>, trail: Query<&Mesh3d, With<Trail>>, mut meshes: ResMut<Assets<Mesh>>) {
    let (now, life) = (stage.clock, lasts(stage.mood.weather));
    let tracks = &mut stage.tracks;
    // They fade so slowly that it need not be done every time.
    if tracks.prints.is_empty() && tracks.drawn.is_some() || tracks.drawn.is_some_and(|last| now - last < 0.25) {
        return;
    }
    tracks.drawn = Some(now);
    while tracks.prints.front().is_some_and(|p| now - p.since > life) {
        tracks.prints.pop_front();
    }
    for handle in &trail {
        if let Some(mut mesh) = meshes.get_mut(&handle.0) {
            let shown = tracks.prints.iter().map(|p| {
                let left = 1.0 - (now - p.since) / life;
                (p.at, p.turn, p.depth * (left * 2.5).clamp(0.0, 1.0))
            });
            fill(&mut mesh, shown);
        }
    }
}

/// Without any, or with one of them to look at.
pub fn mesh(prints: &[(Vec3, f32, f32)]) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    fill(&mut mesh, prints.iter().copied());
    mesh
}

fn fill(mesh: &mut Mesh, prints: impl Iterator<Item = (Vec3, f32, f32)>) {
    let (mut pos, mut uv, mut tangent, mut colour, mut idx) = (vec![], vec![], vec![], vec![], vec![]);
    // A mesh may never be empty, so there is always one of no size.
    for (k, (at, turn, depth)) in std::iter::once((Vec3::ZERO, 0.0, 0.0)).chain(prints).enumerate() {
        let half = if k == 0 { Vec2::ZERO } else { HALF };
        let b = pos.len() as u32;
        let (sin, cos) = turn.sin_cos();
        let (ahead, right) = (Vec3::new(sin, 0.0, cos), Vec3::new(-cos, 0.0, sin));
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            pos.push((at + right * x * half.x + ahead * y * half.y).to_array());
            uv.push([x * 0.5 + 0.5, 0.5 - y * 0.5]);
            tangent.push([right.x, right.y, right.z, 1.0]);
            colour.push([1.0, 1.0, 1.0, depth]);
        }
        idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; pos.len()]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangent);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colour);
    mesh.insert_indices(Indices::U32(idx));
}

// --- What one looks like ---

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How deep the snow is pressed down there, and how much of it was pushed up around the edge.
fn boot(at: Vec2) -> (f32, f32) {
    let at = at / SMALL;
    let oval = |middle: f32, long: f32, r: f32| (at - Vec2::new(0.0, middle + (at.y - middle).clamp(-long, long))).length() - r;
    let (sole, heel) = (oval(0.052, 0.040, 0.068), oval(-0.108, 0.012, 0.054));
    let k = 0.022;
    let h = (0.5 + 0.5 * (heel - sole) / k).clamp(0.0, 1.0);
    let edge = heel.lerp(sole, h) - k * h * (1.0 - h);
    let tread = 0.12 * smooth(0.2, 0.6, (at.y * 165.0).sin()) * smooth(-0.012, -0.025, edge);
    (smooth(0.004, -0.016, edge) - tread, (-((edge - 0.014) / 0.012).powi(2)).exp())
}

pub fn material(images: &mut Assets<Image>) -> StandardMaterial {
    const WIDE: usize = 64;
    let size = Extent3d { width: WIDE as u32, height: WIDE as u32 * 2, depth_or_array_layers: 1 };
    let (mut colours, mut normals, mut mips) = (vec![], vec![], 0);
    let mut wide = WIDE;
    while wide > 0 {
        for y in 0..wide * 2 {
            for x in 0..wide {
                let at = Vec2::new((x as f32 + 0.5) / wide as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / wide as f32) * HALF;
                let (deep, pushed) = boot(at);
                let high = |at: Vec2| {
                    let (deep, pushed) = boot(at);
                    pushed * 0.010 - deep * 0.030
                };
                let e = (HALF.x / wide as f32).max(0.003);
                let slope = Vec2::new(high(at + Vec2::X * e) - high(at - Vec2::X * e), high(at + Vec2::Y * e) - high(at - Vec2::Y * e)) / (2.0 * e);
                let n = (Vec3::new(-slope.x, -slope.y, 1.0).normalize() * 0.5 + 0.5) * 255.0;
                normals.extend([n.x as u8, n.y as u8, n.z as u8, 255]);
                // Pressed snow is darker, and bluer.
                let c = Vec3::new(232.0, 238.0, 250.0).lerp(Vec3::new(140.0, 160.0, 204.0), deep.clamp(0.0, 1.0));
                colours.extend([c.x as u8, c.y as u8, c.z as u8, ((deep * 0.9).max(pushed * 0.75).clamp(0.0, 1.0) * 255.0) as u8]);
            }
        }
        (wide, mips) = (wide / 2, mips + 1);
    }
    let mut add = |data: Vec<u8>, format: TextureFormat| {
        let mut image = Image::new_uninit(size, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
        image.data = Some(data);
        image.texture_descriptor.mip_level_count = mips;
        let linear = ImageFilterMode::Linear;
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mag_filter: linear, min_filter: linear, mipmap_filter: linear, ..default() });
        images.add(image)
    };
    StandardMaterial {
        base_color_texture: Some(add(colours, TextureFormat::Rgba8UnormSrgb)),
        normal_map_texture: Some(add(normals, TextureFormat::Rgba8Unorm)),
        perceptual_roughness: 0.8,
        alpha_mode: AlphaMode::Blend,
        ..default()
    }
}

// --- Where there is snow ---

/// The same patches as in shaders/wet.wesl, for how much of the ground is under snow at a place.
pub fn cover(at: Vec2, snow: f32) -> f32 {
    let patches = fbm(at * 1.3) * 0.86 + noise(at * 9.0) * 0.14;
    smooth(0.94 - snow, 1.26 - snow, patches + 0.1)
}

fn hash(at: Vec2) -> f32 {
    let mut v = (at + 0.5).floor().as_ivec2().as_uvec2();
    let mix = |v: UVec2| UVec2::new(v.x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223), v.y.wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
    let stir = |mut v: UVec2| {
        v.x = v.x.wrapping_add(v.y.wrapping_mul(1_664_525));
        v.y = v.y.wrapping_add(v.x.wrapping_mul(1_664_525));
        UVec2::new(v.x ^ (v.x >> 16), v.y ^ (v.y >> 16))
    };
    v = stir(stir(mix(v)));
    (v.x & 0xFF_FFFF) as f32 / 16_777_216.0
}

fn noise(at: Vec2) -> f32 {
    let i = at.floor();
    let f = at - i;
    let u = f * f * (3.0 - 2.0 * f);
    let (a, b) = (hash(i).lerp(hash(i + Vec2::X), u.x), hash(i + Vec2::Y).lerp(hash(i + Vec2::ONE), u.x));
    a.lerp(b, u.y)
}

fn fbm(mut at: Vec2) -> f32 {
    let (mut sum, mut share) = (0.0, 0.5);
    for _ in 0..4 {
        sum += share * noise(at);
        at = at * 2.03 + Vec2::new(17.0, 9.0);
        share *= 0.5;
    }
    sum / 0.9375
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_go_away_again() {
        let mut tracks = Tracks::default();
        for k in 0..MOST + 5 {
            tracks.add(Vec3::X * k as f32, 0.0, k as f32, 1.0);
        }
        assert_eq!(tracks.prints.len(), MOST);
        tracks.melt(|at| at.x < 10.0);
        assert_eq!((tracks.prints.len(), tracks.prints[0].at.x), (MOST - 5, 10.0));
    }

    #[test]
    fn more_snow_covers_more() {
        let share = |snow: f32| (0..400).map(|k| cover(Vec2::new(k as f32 * 0.37, k as f32 * 0.21), snow)).sum::<f32>() / 400.0;
        assert!(share(0.38) < share(0.6) && share(0.6) < share(0.85));
        assert!(share(0.85) > 0.6, "{}", share(0.85));
    }
}
