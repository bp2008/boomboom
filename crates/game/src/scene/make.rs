//! Makes the textures and shapes of the 3D look when the game starts, so that they need no files.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
};

// ---------------------------------------------------------------------------------------------
// Noise. All of it tiles, so textures repeat without seams.
// ---------------------------------------------------------------------------------------------

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xFF_FFFF) as f32 / 0xFF_FFFF as f32
}

/// Value noise with period `p` in both axes.
fn noise(x: f32, y: f32, p: i32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (x0, y0) = ((xi as i32).rem_euclid(p), (yi as i32).rem_euclid(p));
    let (x1, y1) = ((x0 + 1) % p, (y0 + 1) % p);
    let a = hash(x0, y0, seed).lerp(hash(x1, y0, seed), sx);
    let b = hash(x0, y1, seed).lerp(hash(x1, y1, seed), sx);
    a.lerp(b, sy)
}

/// Fractal noise over the unit square, tiling, roughly 0..1.
fn fbm(u: f32, v: f32, base: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm, mut f) = (0.0, 0.5, 0.0, base);
    for o in 0..octaves {
        sum += amp * noise(u * f as f32, v * f as f32, f, seed + o);
        norm += amp;
        amp *= 0.5;
        f *= 2;
    }
    sum / norm
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Marble veins: a ridge in domain-warped noise.
fn veins(u: f32, v: f32, base: i32, seed: u32) -> f32 {
    let w = fbm(u, v, base, 4, seed + 50) - 0.5;
    let n = fbm((u + w * 0.35).rem_euclid(1.0), (v + w * 0.35).rem_euclid(1.0), base, 5, seed);
    1.0 - smooth(0.0, 0.09, (n - 0.5).abs())
}

// ---------------------------------------------------------------------------------------------
// Texture baking
// ---------------------------------------------------------------------------------------------

/// What a surface looks like at one point.
#[derive(Clone, Copy)]
struct Texel {
    color: Vec3, // linear
    height: f32, // in texture widths, scaled by `relief`
    roughness: f32,
    metallic: f32,
}

pub struct TextureSet {
    color: Image,
    normal: Image,
    metal_rough: Image,
}

impl TextureSet {
    pub fn material(self, images: &mut Assets<Image>) -> StandardMaterial {
        StandardMaterial {
            base_color_texture: Some(images.add(self.color)),
            normal_map_texture: Some(images.add(self.normal)),
            metallic_roughness_texture: Some(images.add(self.metal_rough)),
            perceptual_roughness: 1.0,
            metallic: 1.0,
            ..default()
        }
    }
}

fn bake(size: usize, relief: f32, f: impl Fn(f32, f32) -> Texel + Sync) -> TextureSet {
    // Evaluate rows in parallel.
    let mut texels = vec![Texel { color: Vec3::ZERO, height: 0.0, roughness: 0.0, metallic: 0.0 }; size * size];
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    let rows = size.div_ceil(threads);
    std::thread::scope(|s| {
        for (chunk, out) in texels.chunks_mut(rows * size).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (i, t) in out.iter_mut().enumerate() {
                    let (x, y) = (i % size, chunk * rows + i / size);
                    *t = f((x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32);
                }
            });
        }
    });

    let at = |x: usize, y: usize| texels[(y % size) * size + x % size].height;
    let mut color = Vec::with_capacity(size * size);
    let mut normal = Vec::with_capacity(size * size);
    let mut mr = Vec::with_capacity(size * size);
    for y in 0..size {
        for x in 0..size {
            let t = texels[y * size + x];
            let dx = (at(x + 1, y) - at(x + size - 1, y)) * 0.5 * relief * size as f32;
            let dy = (at(x, y + 1) - at(x, y + size - 1)) * 0.5 * relief * size as f32;
            let n = Vec3::new(-dx, dy, 1.0).normalize(); // Bevy uses OpenGL-style (+Y up) normal maps
            color.push(t.color.extend(1.0));
            normal.push((n * 0.5 + 0.5).extend(1.0));
            mr.push(Vec4::new(0.0, t.roughness, t.metallic, 1.0));
        }
    }
    TextureSet {
        color: mipped(color, size, true),
        normal: mipped(normal, size, false),
        metal_rough: mipped(mr, size, false),
    }
}

/// Builds a full mip chain. Without one, distant and grazing surfaces shimmer.
fn mipped(mut level: Vec<Vec4>, size: usize, srgb: bool) -> Image {
    let mut data = Vec::with_capacity(size * size * 16 / 3);
    let (mut s, mut mips) = (size, 0);
    loop {
        for t in &level {
            let enc = |c: f32| {
                let c = c.clamp(0.0, 1.0);
                let c = if !srgb { c } else if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
                (c * 255.0 + 0.5) as u8
            };
            data.extend([enc(t.x), enc(t.y), enc(t.z), 255]);
        }
        mips += 1;
        if s == 1 {
            break;
        }
        let h = s / 2;
        level = (0..h * h)
            .map(|i| {
                let (x, y) = (i % h * 2, i / h * 2);
                (level[y * s + x] + level[y * s + x + 1] + level[(y + 1) * s + x] + level[(y + 1) * s + x + 1]) * 0.25
            })
            .collect();
        s = h;
    }
    let mut image = Image::new_uninit(
        Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm },
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = mips;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
    image
}

/// White marble floor. One repeat covers 4x4 slabs, so slabs differ from each other.
pub fn floor_texture() -> TextureSet {
    bake(2048, 0.012, |u, v| {
        let (gx, gy) = (u * 4.0, v * 4.0);
        let (ix, iy) = (gx as i32, gy as i32);
        let (fx, fy) = (gx.fract(), gy.fract());
        let edge = fx.min(1.0 - fx).min(fy).min(1.0 - fy);
        let grout = 1.0 - smooth(0.012, 0.022, edge);
        let bevel = smooth(0.015, 0.05, edge);
        let r = hash(ix, iy, 7);
        // Shift the veins per slab so that they do not run across the joints.
        let (ou, ov) = ((u + r * 0.71).fract(), (v + hash(ix, iy, 8) * 0.53).fract());
        let vein = veins(ou, ov, 5, 11);
        let fine = veins(ov, ou, 13, 23) * 0.35;
        let cloud = fbm(ou, ov, 6, 4, 31);
        let grain = fbm(u, v, 128, 2, 41);
        let mut color = Vec3::new(0.70, 0.67, 0.62) * (0.72 + 0.2 * r) * (0.8 + 0.3 * cloud);
        color = color.lerp(Vec3::new(0.24, 0.22, 0.24), (vein * 0.65 + fine).min(0.8));
        color = color.lerp(Vec3::new(0.09, 0.08, 0.07) * (0.7 + 0.6 * grain), grout);
        Texel {
            color,
            height: bevel + r * 0.15 - grout * 0.35 + grain * 0.02,
            roughness: (0.30 + 0.25 * cloud + 0.1 * grain).lerp(0.95, grout),
            metallic: 0.0,
        }
    })
}

/// Purple-grey carved block, after the breakable ones of the original Temple level.
pub fn block_texture() -> TextureSet {
    bake(1024, 0.03, |u, v| {
        let d = u.min(1.0 - u).min(v).min(1.0 - v);
        let frame_in = smooth(0.13, 0.155, d);
        let panel = smooth(0.175, 0.20, d);
        // A diamond carved into the middle.
        let diamond_d = (u - 0.5).abs() + (v - 0.5).abs();
        let groove = 1.0 - smooth(0.010, 0.022, (diamond_d - 0.25).abs());
        let boss = 1.0 - smooth(0.10, 0.13, diamond_d);
        let vein = veins(u, v, 4, 90);
        let cloud = fbm(u, v, 5, 5, 91);
        let grain = fbm(u, v, 96, 3, 92);
        let chips = smooth(0.66, 0.72, fbm(u, v, 14, 4, 93)) * (1.0 - smooth(0.02, 0.12, d));
        let mut color = Vec3::new(0.27, 0.21, 0.31) * (0.6 + 0.8 * cloud);
        color = color.lerp(Vec3::new(0.62, 0.56, 0.64), vein * 0.55);
        let carved = (frame_in * (1.0 - panel) + groove).min(1.0);
        color *= 1.0 - 0.55 * carved;
        color = color.lerp(Vec3::new(0.40, 0.36, 0.40), chips);
        Texel {
            color,
            height: 1.0 - 0.45 * frame_in + 0.35 * panel - 0.35 * groove + 0.35 * boss - 0.5 * chips + 0.04 * grain,
            roughness: 0.38 + 0.25 * cloud + 0.3 * carved + 0.25 * chips,
            metallic: 0.0,
        }
    })
}

/// Teal glazed mosaic with gold grout, for the pools.
pub fn mosaic_texture() -> TextureSet {
    bake(1024, 0.02, |u, v| {
        let n = 8.0;
        let (gx, gy) = (u * n, v * n);
        let (fx, fy) = (gx.fract(), gy.fract());
        let edge = fx.min(1.0 - fx).min(fy).min(1.0 - fy);
        let tile = smooth(0.05, 0.10, edge);
        let r = hash(gx as i32, gy as i32, 3);
        let glaze = fbm(u, v, 20, 3, 5);
        let teal = Vec3::new(0.015, 0.17, 0.16).lerp(Vec3::new(0.03, 0.34, 0.27), r) * (0.7 + 0.6 * glaze);
        Texel {
            color: Vec3::new(0.75, 0.50, 0.18).lerp(teal, tile),
            height: smooth(0.05, 0.2, edge) + 0.1 * r,
            roughness: 0.35.lerp(0.10 + 0.12 * glaze, tile),
            metallic: 1.0 - tile,
        }
    })
}

/// Hammered gold.
pub fn gold_texture() -> TextureSet {
    bake(512, 0.012, |u, v| {
        let dents = fbm(u, v, 9, 3, 60);
        let wear = fbm(u, v, 7, 5, 61);
        Texel {
            color: Vec3::new(1.0, 0.68, 0.25) * (0.75 + 0.35 * wear),
            height: dents,
            roughness: 0.16 + 0.28 * wear,
            metallic: 1.0,
        }
    })
}

/// Distance to the nearest of many scattered points, and to the second nearest. Tiles.
fn cells(u: f32, v: f32, n: i32, seed: u32) -> (f32, f32, f32) {
    let (x, y) = (u * n as f32, v * n as f32);
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (mut first, mut second, mut which) = (9.0f32, 9.0f32, 0.0);
    for j in yi - 1..=yi + 1 {
        for i in xi - 1..=xi + 1 {
            let (a, b) = (i.rem_euclid(n), j.rem_euclid(n));
            let d = Vec2::new(i as f32 + hash(a, b, seed) - x, j as f32 + hash(a, b, seed + 1) - y).length();
            if d < first {
                (second, first, which) = (first, d, hash(a, b, seed + 2));
            } else {
                second = second.min(d);
            }
        }
    }
    (first, second, which)
}

/// Every other tile, of the four by four that a floor texture covers.
fn chequer(u: f32, v: f32) -> f32 {
    if ((u * 4.0) as i32 + (v * 4.0) as i32) % 2 == 0 { 0.0 } else { 1.0 }
}

/// The ground under the grass of the forest.
pub fn grass_texture() -> TextureSet {
    bake(1024, 0.02, |u, v| {
        let cloud = fbm(u, v, 8, 4, 300);
        let blades = fbm(u, v, 128, 2, 301);
        let mut color = Vec3::new(0.035, 0.105, 0.010).lerp(Vec3::new(0.135, 0.255, 0.025), blades * 0.7 + cloud * 0.3);
        color = color.lerp(Vec3::new(0.15, 0.10, 0.03), smooth(0.62, 0.78, fbm(u, v, 14, 3, 302)) * 0.35);
        color *= 0.86 + 0.24 * chequer(u, v);
        Texel { color, height: blades * 0.5 + cloud * 0.3, roughness: 0.92, metallic: 0.0 }
    })
}

/// Sand with the marks of the wind.
pub fn sand_texture() -> TextureSet {
    bake(1024, 0.010, |u, v| {
        let warp = fbm(u, v, 4, 4, 310) - 0.5;
        let along = (v * 22.0 + u * 6.0 + warp * 9.0) * std::f32::consts::TAU;
        // Steep on the side away from the wind.
        let ripple = 0.5 + 0.5 * (along + 0.6 * along.sin()).sin();
        let strength = smooth(0.25, 0.7, fbm(u, v, 6, 3, 311));
        let grain = fbm(u, v, 256, 1, 312);
        let mut color = Vec3::new(0.56, 0.41, 0.17).lerp(Vec3::new(0.82, 0.66, 0.33), 0.35 * ripple * strength + 0.65 * grain);
        color *= 0.95 + 0.08 * chequer(u, v);
        Texel { color, height: ripple * strength * 0.8 + grain * 0.12, roughness: 0.88, metallic: 0.0 }
    })
}

/// Earth that has not seen rain for years.
pub fn dirt_texture() -> TextureSet {
    bake(1024, 0.016, |u, v| {
        let (wu, wv) = (u + (fbm(u, v, 9, 3, 320) - 0.5) * 0.05, v + (fbm(u, v, 9, 3, 321) - 0.5) * 0.05);
        let (a, b, which) = cells(wu.rem_euclid(1.0), wv.rem_euclid(1.0), 13, 322);
        // Only some places are dry enough to break up.
        let dry = smooth(0.40, 0.60, fbm(u, v, 5, 3, 325));
        let crack = (1.0 - smooth(0.02, 0.09, b - a)) * dry;
        let grain = fbm(u, v, 160, 2, 326);
        let cloud = fbm(u, v, 6, 4, 327);
        let mut color = Vec3::new(0.20, 0.090, 0.042).lerp(Vec3::new(0.40, 0.205, 0.105), 0.5 * grain + 0.4 * cloud + 0.18 * which * dry);
        color *= (1.0 - 0.72 * crack) * (0.93 + 0.11 * chequer(u, v));
        Texel {
            color,
            height: grain * 0.18 + cloud * 0.3 + dry * 0.2 * (1.0 - a) - crack * 0.6,
            roughness: 0.93,
            metallic: 0.0,
        }
    })
}

/// Snow that people have walked over a little.
pub fn snow_texture() -> TextureSet {
    bake(1024, 0.012, |u, v| {
        let soft = fbm(u, v, 9, 3, 330);
        let grain = fbm(u, v, 200, 2, 331);
        let trodden = smooth(0.58, 0.72, fbm(u, v, 22, 3, 332));
        let mut color = Vec3::new(0.66, 0.74, 0.86).lerp(Vec3::new(0.86, 0.90, 0.95), 0.5 * soft + 0.5 * grain);
        color *= (1.0 - 0.10 * trodden) * (0.945 + 0.065 * chequer(u, v));
        Texel { color, height: soft * 1.4 + grain * 0.12 - trodden * 0.35, roughness: 0.62 + 0.2 * grain, metallic: 0.0 }
    })
}

/// Pixels as large as those of the original: twenty to a tile.
const PIXELS: f32 = 20.0;

pub fn retro_floor_texture() -> TextureSet {
    bake(1024, 0.0, |u, v| {
        let (x, y) = ((u * 4.0 * PIXELS) as i32, (v * 4.0 * PIXELS) as i32);
        let r = hash(x, y, 340);
        let mut color = Vec3::new(0.0, 0.155, 0.0) * (0.84 + 0.32 * r);
        color *= 0.88 + 0.24 * chequer(u, v);
        // A blade of pixels here and there.
        if hash(x, y / 2, 341) > 0.975 {
            color = Vec3::new(0.05, 0.36, 0.02);
        }
        Texel { color, height: 0.0, roughness: 0.85, metallic: 0.0 }
    })
}

/// The bricks of the original, pixel by pixel.
pub fn brick_texture() -> TextureSet {
    bake(512, 0.05, |u, v| {
        let (x, y) = ((u * PIXELS) as i32, (v * PIXELS) as i32);
        let course = (y / 7).min(2);
        let (row, first) = (y - course * 7, [2, 10, 6][course as usize]);
        let tall = if course == 2 { 5 } else { 6 };
        let along = (x - first).rem_euclid(11);
        let (joint, top, end) = (row >= tall || along == 10, row == 0, row == tall - 1 || along == 9);
        let r = hash((x - first).div_euclid(11), course, 350);
        let grey = if joint { 0.030 } else if top { 0.42 } else if end { 0.13 } else { 0.23 + 0.05 * r };
        Texel { color: Vec3::splat(grey), height: if joint { 0.0 } else { 0.5 }, roughness: 0.75, metallic: 0.0 }
    })
}

/// A cloudy night sky with a glow round the moon. It gives wet surfaces something to reflect. Soft on
/// purpose: it doubles as the ambient light.
pub fn night_sky(moon: Vec3) -> Image {
    sky(|d| {
        if d.y < 0.0 {
            return Vec3::new(0.012, 0.014, 0.02);
        }
        let cloud = clouds(d);
        let glow = d.dot(moon).max(0.0);
        let mut col = Vec3::new(0.16, 0.15, 0.27).lerp(Vec3::new(0.035, 0.06, 0.17), smooth(0.0, 0.7, d.y));
        col += Vec3::new(0.34, 0.42, 0.62) * cloud * (0.35 + 2.2 * glow.powi(6));
        col + Vec3::new(0.7, 0.8, 1.0) * glow.powi(60) * 1.5
    })
}

/// A sky by day: from the horizon to the top, with the sun and some clouds.
pub fn day_sky(top: Vec3, horizon: Vec3, ground: Vec3, sun: Vec3, sunlight: Vec3) -> Image {
    sky(|d| {
        if d.y < 0.0 {
            return ground;
        }
        let glow = d.dot(sun).max(0.0);
        let col = horizon.lerp(top, smooth(0.0, 0.6, d.y)).lerp(horizon * 1.5, 0.7 * clouds(d));
        col + sunlight * (0.3 * glow.powi(8) + 3.0 * glow.powi(80))
    })
}

/// The ceiling of a club: dark, with lamps of all colours.
pub fn club_sky() -> Image {
    let lamps: Vec<(Vec3, Vec3)> = (0..14)
        .map(|k| {
            let (turn, up) = (k as f32 * 2.4, 0.25 + 0.7 * hash(k, 1, 360));
            let colour = [Vec3::new(1.0, 0.1, 0.7), Vec3::new(0.1, 0.5, 1.0), Vec3::new(0.5, 0.15, 1.0), Vec3::new(0.1, 1.0, 0.7), Vec3::new(1.0, 0.6, 0.1)];
            (Vec3::new(turn.cos(), up, turn.sin()).normalize(), colour[k as usize % 5])
        })
        .collect();
    sky(|d| {
        let base = Vec3::new(0.05, 0.03, 0.12) * (0.4 + 0.6 * d.y.max(0.0));
        lamps.iter().fold(base, |sum, (at, colour)| {
            let near = d.dot(*at).max(0.0);
            sum + *colour * (0.35 * near.powi(12) + 5.0 * near.powi(220))
        })
    })
}

/// On a plane overhead, fading out towards the horizon.
fn clouds(d: Vec3) -> f32 {
    let q = Vec2::new(d.x, d.z) / (d.y.max(0.0) + 0.25);
    let c = fbm((q.x * 0.11).rem_euclid(1.0), (q.y * 0.11).rem_euclid(1.0), 8, 5, 200);
    smooth(0.42, 0.72, c) * smooth(0.0, 0.25, d.y)
}

/// A cube map from the colour in each direction.
fn sky(colour: impl Fn(Vec3) -> Vec3) -> Image {
    const S: usize = 128;
    let mut data = Vec::with_capacity(S * S * 6 * 16);
    for face in 0..6 {
        for y in 0..S {
            for x in 0..S {
                let (u, v) = ((x as f32 + 0.5) / S as f32 * 2.0 - 1.0, (y as f32 + 0.5) / S as f32 * 2.0 - 1.0);
                let d = match face {
                    0 => Vec3::new(1.0, -v, -u),
                    1 => Vec3::new(-1.0, -v, u),
                    2 => Vec3::new(u, 1.0, v),
                    3 => Vec3::new(u, -1.0, -v),
                    4 => Vec3::new(u, -v, 1.0),
                    _ => Vec3::new(-u, -v, -1.0),
                }
                .normalize();
                let col = colour(d);
                data.extend([col.x, col.y, col.z, 1.0].iter().flat_map(|c| c.to_le_bytes()));
            }
        }
    }
    let mut image = Image::new(
        Extent3d { width: S as u32, height: S as u32, depth_or_array_layers: 6 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba32Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image
}

// ---------------------------------------------------------------------------------------------
// Meshes. Solari can only trace meshes with exactly position, normal, UV and tangent, and indices.
// ---------------------------------------------------------------------------------------------

pub fn traceable(mesh: impl Into<Mesh>) -> Mesh {
    mesh.into().with_generated_tangents().expect("mesh has positions, normals, UVs and indices")
}

fn mesh_from(positions: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, indices: Vec<u32>) -> Mesh {
    traceable(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
            .with_inserted_indices(Indices::U32(indices)),
    )
}

/// A box with rounded edges. Edges that catch the light are most of what makes a block look solid.
pub fn rounded_box(size: Vec3, radius: f32) -> Mesh {
    const N: usize = 10; // quads per face side; outer ones bend round the edge
    let half = size * 0.5;
    let inner = half - Vec3::splat(radius);
    let (mut p, mut n, mut uv, mut idx) = (vec![], vec![], vec![], vec![]);
    // Sample positions along a side: dense in the rounded part, sparse in the flat part.
    let coord = |i: usize, h: f32| -> f32 {
        let k = N / 2 - 1; // samples across each rounded edge
        if i <= k {
            -h + radius * (i as f32 / k as f32)
        } else if i >= N - k {
            h - radius * ((N - i) as f32 / k as f32)
        } else {
            0.0
        }
    };
    for (normal, u_axis, v_axis) in [
        (Vec3::X, Vec3::NEG_Z, Vec3::Y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
    ] {
        let (hu, hv, hn) = (half.dot(u_axis.abs()), half.dot(v_axis.abs()), half.dot(normal.abs()));
        let base = p.len() as u32;
        for j in 0..=N {
            for i in 0..=N {
                let flat = normal * hn + u_axis * coord(i, hu) + v_axis * coord(j, hv);
                let core = flat.clamp(-inner, inner);
                let dir = (flat - core).normalize_or(normal);
                p.push((core + dir * radius).to_array());
                n.push(dir.to_array());
                uv.push([(coord(i, hu) / hu) * 0.5 + 0.5, 0.5 - (coord(j, hv) / hv) * 0.5]);
            }
        }
        let w = N as u32 + 1;
        for j in 0..N as u32 {
            for i in 0..N as u32 {
                let a = base + j * w + i;
                idx.extend([a, a + 1, a + w + 1, a, a + w + 1, a + w]);
            }
        }
    }
    mesh_from(p, n, uv, idx)
}

/// Spins a profile of (radius, height) points round the Y axis. `flutes` cuts grooves, as on a column.
pub fn lathe(profile: &[(f32, f32)], segments: usize, flutes: Option<(usize, f32)>) -> Mesh {
    let (mut p, mut n, mut uv, mut idx) = (vec![], vec![], vec![], vec![]);
    let radius_at = |r: f32, a: f32| match flutes {
        Some((count, depth)) => r - depth * (0.5 + 0.5 * (a * count as f32).cos()).powf(0.6),
        None => r,
    };
    let along: Vec<Vec2> =
        profile.windows(2).map(|w| Vec2::new(w[1].0 - w[0].0, w[1].1 - w[0].1).normalize_or(Vec2::Y)).collect();
    // Gentle bends look round, sharp ones stay edges.
    let bend = |a: usize, b: Option<&Vec2>| match b {
        Some(b) if along[a].dot(*b) > 0.75 => (along[a] + *b).normalize(),
        _ => along[a],
    };
    let mut length = 0.0;
    for (i, pair) in profile.windows(2).enumerate() {
        let ((r0, y0), (r1, y1)) = (pair[0], pair[1]);
        let ups = [bend(i, i.checked_sub(1).and_then(|b| along.get(b))), bend(i, along.get(i + 1))];
        let seg_len = ((r1 - r0).powi(2) + (y1 - y0).powi(2)).sqrt();
        let base = p.len() as u32;
        for s in 0..=segments {
            let a = s as f32 / segments as f32 * std::f32::consts::TAU;
            let e = 0.01;
            // Around the circumference, then up the profile; their cross product points outwards.
            let around = Vec3::new((a + e).cos() * radius_at(r0.max(r1), a + e), 0.0, (a + e).sin() * radius_at(r0.max(r1), a + e))
                - Vec3::new((a - e).cos() * radius_at(r0.max(r1), a - e), 0.0, (a - e).sin() * radius_at(r0.max(r1), a - e));
            for ((r, y, l), up) in [(r0, y0, length), (r1, y1, length + seg_len)].into_iter().zip(ups) {
                let up = Vec3::new(a.cos() * up.x, up.y, a.sin() * up.x);
                let normal = up.cross(around).normalize_or(Vec3::Y);
                let rr = radius_at(r, a).max(0.0);
                p.push([a.cos() * rr, y, a.sin() * rr]);
                n.push(normal.to_array());
                uv.push([s as f32 / segments as f32 * 2.0, -l]);
            }
        }
        for s in 0..segments as u32 {
            let a = base + s * 2;
            idx.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
        }
        length += seg_len;
    }
    mesh_from(p, n, uv, idx)
}

/// A square frame (the rim of a pool): outer half-size, inner half-size, height.
pub fn pool_rim(outer: f32, inner: f32, height: f32) -> Mesh {
    let w = outer - inner;
    let mut mesh: Option<Mesh> = None;
    for k in 0..4 {
        let long = k % 2 == 0;
        // Two sides run the full width, two fit between them.
        let length = if long { outer * 2.0 } else { inner * 2.0 };
        let mut part = rounded_box(Vec3::new(length, height, w), 0.035);
        // Keep mosaic tiles square on the long, thin sides.
        if let Some(bevy::mesh::VertexAttributeValues::Float32x2(uvs)) = part.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
            for uv in uvs.iter_mut() {
                uv[0] *= length;
                uv[1] *= height.max(w);
            }
        }
        let part = part
            .translated_by(Vec3::new(0.0, height * 0.5, outer - w * 0.5))
            .rotated_by(Quat::from_rotation_y(k as f32 * std::f32::consts::FRAC_PI_2));
        match &mut mesh {
            Some(m) => m.merge(&part).unwrap(),
            None => mesh = Some(part),
        }
    }
    mesh.unwrap()
}

/// A flat, upward-facing rectangle whose UVs are world units divided by `uv_scale`. The joints of the
/// floor texture run between the tiles of the board, whose middles are at whole numbers.
pub fn ground(half: Vec2, uv_scale: f32) -> Mesh {
    let c = [[-half.x, half.y], [half.x, half.y], [half.x, -half.y], [-half.x, -half.y]];
    mesh_from(
        c.iter().map(|c| [c[0], 0.0, c[1]]).collect(),
        vec![[0.0, 1.0, 0.0]; 4],
        c.iter().map(|c| [(c[0] + 0.5) / uv_scale, (c[1] + 0.5) / uv_scale]).collect(),
        vec![0, 1, 2, 0, 2, 3],
    )
}

/// Turns a piece of pixel art into a tablet with the picture raised from it. Faces +Z, 1 wide.
/// `atlas` holds RGBA bytes, `size` pixels, and `rect` is the part to use.
pub fn relief(atlas: &[u8], size: UVec2, rect: Rect, background: bool) -> Mesh {
    let n = rect.width() as i32;
    let pixel = |x: i32, y: i32| -> Option<[u8; 3]> {
        if x < 0 || y < 0 || x >= n || y >= n {
            return None;
        }
        let at = ((rect.min.y as i32 + y) as usize * size.x as usize + (rect.min.x as i32 + x) as usize) * 4;
        (atlas[at + 3] > 127).then(|| [atlas[at], atlas[at + 1], atlas[at + 2]])
    };
    // What the outer two rings are mostly made of is frame and background.
    let mut flat: Vec<[u8; 3]> = vec![];
    if background {
        let cells = || (0..n).flat_map(|y| (0..n).map(move |x| (x, y))).filter(|(x, y)| pixel(*x, *y).is_some());
        let first = cells().map(|(x, _)| x).min().unwrap_or(0);
        for ring in [first, first + 1, first + 2] {
            let on_ring = |v: i32| v == ring || v == n - 1 - ring;
            let edge: Vec<_> = cells().filter(|(x, y)| on_ring(*x) || on_ring(*y)).filter_map(|(x, y)| pixel(x, y)).collect();
            let common = edge.iter().max_by_key(|c| edge.iter().filter(|d| d == c).count());
            flat.extend(common);
        }
    }
    const BACK: f32 = -0.07;
    const LOW: f32 = 0.03;
    const HIGH: f32 = 0.12;
    let height = |x, y| pixel(x, y).map_or(BACK, |c| if flat.contains(&c) { LOW } else { HIGH });
    let (mut p, mut normals, mut uv, mut idx) = (vec![], vec![], vec![], vec![]);
    let unit = 1.0 / n as f32;
    let mut face = |corners: [Vec3; 4], normal: Vec3, x: i32, y: i32| {
        let base = p.len() as u32;
        for (corner, (du, dv)) in corners.into_iter().zip([(0.1, 0.9), (0.9, 0.9), (0.9, 0.1), (0.1, 0.1)]) {
            p.push(corner.to_array());
            normals.push(normal.to_array());
            uv.push([(rect.min.x + x as f32 + du) / size.x as f32, (rect.min.y + y as f32 + dv) / size.y as f32]);
        }
        idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    };
    for y in 0..n {
        for x in 0..n {
            if pixel(x, y).is_none() {
                continue;
            }
            let top = height(x, y);
            let (l, r) = (x as f32 * unit - 0.5, (x + 1) as f32 * unit - 0.5);
            let (t, b) = (0.5 - y as f32 * unit, 0.5 - (y + 1) as f32 * unit);
            let v = Vec3::new;
            face([v(l, b, top), v(r, b, top), v(r, t, top), v(l, t, top)], Vec3::Z, x, y);
            face([v(r, b, BACK), v(l, b, BACK), v(l, t, BACK), v(r, t, BACK)], Vec3::NEG_Z, x, y);
            for (dx, dy, normal, (x0, y0), (x1, y1)) in [
                (1, 0, Vec3::X, (r, b), (r, t)),
                (-1, 0, Vec3::NEG_X, (l, t), (l, b)),
                (0, -1, Vec3::Y, (r, t), (l, t)),
                (0, 1, Vec3::NEG_Y, (l, b), (r, b)),
            ] {
                let low = height(x + dx, y + dy);
                if low < top {
                    face([v(x0, y0, top), v(x0, y0, low), v(x1, y1, low), v(x1, y1, top)], normal, x, y);
                }
            }
        }
    }
    mesh_from(p, normals, uv, idx)
}

// ---------------------------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    fn normals_face_outwards(mesh: &Mesh, centre: impl Fn(Vec3) -> Vec3) {
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let Some(VertexAttributeValues::Float32x3(nor)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!() };
        let idx: Vec<usize> = mesh.indices().unwrap().iter().collect();
        for t in idx.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(pos[t[k]]));
            let face = (b - a).cross(c - a);
            if face.length() < 1e-7 {
                continue; // degenerate at a pole
            }
            let mid = (a + b + c) / 3.0;
            assert!(face.dot(mid - centre(mid)) > 0.0, "triangle winding faces inwards at {mid}");
            assert!(face.dot(Vec3::from(nor[t[0]])) > 0.0, "normal disagrees with winding at {mid}");
        }
    }

    #[test]
    fn rounded_box_faces_outwards() {
        normals_face_outwards(&rounded_box(Vec3::new(1.0, 0.8, 0.6), 0.1), |_| Vec3::ZERO);
    }

    #[test]
    fn lathe_faces_outwards() {
        normals_face_outwards(&lathe(&[(0.5, 0.0), (0.5, 1.0), (0.4, 2.0)], 48, None), |m| Vec3::new(0.0, m.y - 0.1, 0.0));
    }

    #[test]
    fn relief_is_closed_and_faces_outwards() {
        // A red frame around a white dot, on a 4 x 4 picture.
        let mut art = vec![];
        for y in 0..4 {
            for x in 0..4 {
                let dot = (1..3).contains(&x) && (1..3).contains(&y);
                art.extend(if dot { [255, 255, 255, 255] } else { [200, 0, 0, 255] });
            }
        }
        let mesh = relief(&art, UVec2::splat(4), Rect::new(0.0, 0.0, 4.0, 4.0), false);
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let Some(VertexAttributeValues::Float32x3(nor)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!() };
        let idx: Vec<usize> = mesh.indices().unwrap().iter().collect();
        let mut volume = 0.0;
        for t in idx.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(pos[t[k]]));
            assert!((b - a).cross(c - a).dot(Vec3::from(nor[t[0]])) > 0.0);
            volume += a.dot(b.cross(c)) / 6.0;
        }
        // Everything is raised, so it is a plain box.
        assert!((volume - 0.19).abs() < 1e-4, "{volume}");
    }

    #[test]
    fn noise_tiles() {
        for i in 0..50 {
            let t = i as f32 / 50.0;
            assert!((fbm(0.0, t, 5, 5, 1) - fbm(1.0, t, 5, 5, 1)).abs() < 1e-3);
        }
    }
}
