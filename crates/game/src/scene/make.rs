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
            data.extend([enc(t.x), enc(t.y), enc(t.z), (t.w * 255.0 + 0.5) as u8]);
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
        let (top, tone) = blades(u, v, 88, 301);
        let mut color = Vec3::new(0.016, 0.062, 0.006).lerp(Vec3::new(0.105, 0.290, 0.022), top * (0.55 + 0.45 * tone));
        // Greener here, more yellow there.
        color *= Vec3::new(0.72 + 0.62 * cloud, 0.86 + 0.26 * cloud, 1.0);
        color *= 0.80 + 0.32 * chequer(u, v);
        Texel { color, height: top * 0.8 + cloud * 0.2, roughness: 0.92, metallic: 0.0 }
    })
}

/// Blades of grass that lie over each other: how high the topmost one is here, from 0 to 1, and a number
/// that tells it from others.
fn blades(u: f32, v: f32, n: i32, seed: u32) -> (f32, f32) {
    let (x, y) = (u * n as f32, v * n as f32);
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let mut best = (0.0f32, 0.0);
    for j in yi - 2..=yi + 2 {
        for i in xi - 2..=xi + 2 {
            let (a, b) = (i.rem_euclid(n), j.rem_euclid(n));
            let which = hash(a, b, seed);
            let foot = Vec2::new(i as f32 + hash(a, b, seed + 1), j as f32 + hash(a, b, seed + 2));
            // Neighbours lie about the same way.
            let turn = fbm(a as f32 / n as f32, b as f32 / n as f32, 7, 2, seed + 3) * 14.0 + which * 1.6;
            let (along, off) = (Vec2::from_angle(turn), Vec2::new(x, y) - foot);
            let t = off.dot(along) / 1.9;
            if !(0.0..1.0).contains(&t) {
                continue;
            }
            let wide = 0.24 * (1.0 - t).sqrt();
            let side = off.perp_dot(along).abs() / wide;
            let high = (0.30 + 0.70 * t) * (0.6 + 0.4 * which) * (1.0 - 0.45 * side * side);
            if side < 1.0 && high > best.0 {
                best = (high, which);
            }
        }
    }
    best
}

/// Black earth, dead leaves and moss, where no light gets to.
pub fn woods_texture() -> TextureSet {
    bake(1024, 0.022, |u, v| {
        let cloud = fbm(u, v, 6, 4, 380);
        let grain = fbm(u, v, 128, 2, 381);
        let mut color = Vec3::new(0.030, 0.020, 0.012).lerp(Vec3::new(0.092, 0.062, 0.036), grain * 0.7 + cloud * 0.3);
        let mut height = grain * 0.3 + cloud * 0.2;
        // Leaves lie where the moss does not grow.
        let moss = smooth(0.50, 0.64, fbm(u, v, 9, 4, 382) + 0.10 * (1.0 - chequer(u, v)));
        let (a, b, which) = cells(u, v, 58, 383);
        let leaf = smooth(0.04, 0.12, b - a) * smooth(0.35, 0.45, which) * (1.0 - moss);
        color = color.lerp(Vec3::new(0.15, 0.080, 0.030).lerp(Vec3::new(0.24, 0.13, 0.042), (which * 7.0).fract()), leaf * 0.72);
        height += leaf * (0.25 + 0.3 * (which * 5.0).fract());
        color = color.lerp(Vec3::new(0.030, 0.068, 0.018).lerp(Vec3::new(0.075, 0.125, 0.030), grain), moss * 0.85);
        height += moss * (0.2 + 0.25 * grain);
        color *= 0.82 + 0.34 * chequer(u, v);
        Texel { color, height, roughness: 0.94, metallic: 0.0 }
    })
}

/// The skin of another world: dark hills with veins between them, where something blue runs.
pub fn planet_texture() -> TextureSet {
    bake(1024, 0.020, |u, v| {
        let bend = |seed| (fbm(u, v, 7, 3, seed) - 0.5) * 0.07;
        let (wu, wv) = ((u + bend(390)).rem_euclid(1.0), (v + bend(391)).rem_euclid(1.0));
        let (a, b, which) = cells(wu, wv, 15, 392);
        let hill = smooth(0.02, 0.45, b - a);
        let vein = 1.0 - smooth(0.015, 0.085, b - a);
        let grain = fbm(u, v, 150, 2, 393);
        let cloud = fbm(u, v, 5, 4, 394);
        let mut color = Vec3::new(0.085, 0.055, 0.115).lerp(Vec3::new(0.235, 0.165, 0.285), 0.35 * grain + 0.35 * cloud + 0.30 * hill);
        color = color.lerp(Vec3::new(0.16, 0.085, 0.13), 0.5 * smooth(0.6, 0.9, which));
        color *= 0.80 + 0.36 * chequer(u, v);
        color = color.lerp(Vec3::new(0.030, 0.24, 0.23), vein * 0.75 * smooth(0.35, 0.6, fbm(u, v, 4, 3, 395)));
        Texel { color, height: hill * 0.75 + grain * 0.22 + cloud * 0.3, roughness: 0.80 - 0.35 * vein, metallic: 0.0 }
    })
}

/// What a ship leaves on the ground where it lands. Lies as [`ground`] does on a square of that size.
pub fn soot() -> Image {
    const SIZE: usize = 512;
    let texel = |i: usize| {
        // The pattern of the ground begins in the middle of a tile, which is not that of the texture.
        let at = |k: usize| (((k as f32 + 0.5) / SIZE as f32 - 0.5 / 15.2 + 0.5).rem_euclid(1.0) - 0.5) * 2.0;
        let (x, y) = (at(i % SIZE), at(i / SIZE));
        let grain = 0.75 + 0.5 * fbm(x * 0.5 + 0.5, y * 0.5 + 0.5, 24, 4, 480);
        // Ash around the edges, where it is thinner.
        let dark = super::expedition::scorched(Vec2::new(x, y));
        Vec3::new(0.030, 0.026, 0.028).lerp(Vec3::new(0.012, 0.010, 0.010), dark).extend((dark * grain).min(0.96))
    };
    mipped((0..SIZE * SIZE).map(texel).collect(), SIZE, true)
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

/// The deck of a ship, or the floor of a railway car: four planks to a tile, which run from left to right.
pub fn planks_texture() -> TextureSet {
    bake(1024, 0.010, |u, v| {
        let row = (v * 16.0).floor();
        let across = (v * 16.0).fract();
        // Each plank is two tiles long, and begins where its neighbours do not.
        let along = (u * 2.0 + hash(row as i32, 0, 700) * 0.9).rem_euclid(2.0);
        let (plank, at) = (along.floor(), along.fract());
        let tone = hash(row as i32, plank as i32, 701);
        let seam = smooth(0.0, 0.07, across.min(1.0 - across)) * smooth(0.0, 0.007, at.min(1.0 - at));
        let grain = fbm(u + tone * 0.37, (v * 9.0 + tone).fract(), 6, 5, 702 + row as u32);
        let lines = (0.5 + 0.5 * ((across + (grain - 0.5) * 0.9) * 26.0 + tone * 9.0).sin()).powi(2);
        let worn = fbm(u, v, 7, 4, 730);
        // A nail at each corner of a plank.
        let nail = Vec2::new((at.min(1.0 - at) - 0.022) * 8.0, across.min(1.0 - across) - 0.24).length();
        let is_nail = 1.0 - smooth(0.04, 0.07, nail);
        let mut color = Vec3::new(0.130, 0.066, 0.030).lerp(Vec3::new(0.390, 0.232, 0.118), 0.25 + 0.38 * tone + 0.30 * grain - 0.22 * lines);
        color = color.lerp(Vec3::splat(color.element_sum() / 3.0) * 1.05, 0.25 + 0.3 * worn);
        color *= (0.16 + 0.84 * seam) * (0.90 + 0.13 * chequer(u, v));
        color = color.lerp(Vec3::splat(0.045), is_nail * 0.8);
        Texel { color, height: seam * 0.8 + grain * 0.12 - lines * 0.10 + is_nail * 0.06, roughness: 0.62 + 0.25 * grain, metallic: 0.0 }
    })
}

/// The yard of a castle: slabs of all sizes with moss between them. One tile is made of two by two or less.
pub fn flagstone_texture() -> TextureSet {
    bake(1024, 0.018, |u, v| {
        let (tx, ty) = ((u * 4.0).floor(), (v * 4.0).floor());
        let (fx, fy) = ((u * 4.0).fract(), (v * 4.0).fract());
        // How each tile is cut: whole, in two either way, or in four.
        let cut = hash(tx as i32, ty as i32, 760);
        let (nx, ny) = if cut < 0.28 { (1.0, 1.0) } else if cut < 0.52 { (2.0, 1.0) } else if cut < 0.76 { (1.0, 2.0) } else { (2.0, 2.0) };
        let bend = 0.02 * (fbm(u, v, 24, 2, 761) - 0.5);
        let (px, py) = ((fx + bend).clamp(0.0, 0.999) * nx, (fy + bend).clamp(0.0, 0.999) * ny);
        let (ix, iy) = (px.floor(), py.floor());
        let gap = ((px.fract().min(1.0 - px.fract())) / nx).min(py.fract().min(1.0 - py.fract()) / ny);
        let tone = hash((tx * 2.0 + ix) as i32, (ty * 2.0 + iy) as i32, 762);
        let joint = smooth(0.012, 0.050, gap + 0.018 * (fbm(u, v, 60, 2, 763) - 0.5));
        let grain = fbm(u, v, 90, 3, 764);
        let cloud = fbm(u, v, 8, 4, 765);
        let crack = (1.0 - smooth(0.0, 0.035, (fbm(u, v, 10, 4, 766) - 0.5).abs())) * smooth(0.55, 0.75, tone);
        let moss = smooth(0.50, 0.72, fbm(u, v, 7, 4, 767)) * (1.0 - joint * 0.75);
        let mut color = Vec3::new(0.115, 0.112, 0.120).lerp(Vec3::new(0.330, 0.310, 0.290), 0.30 * tone + 0.35 * grain + 0.40 * cloud);
        color *= (0.24 + 0.76 * joint) * (1.0 - 0.55 * crack) * (0.90 + 0.14 * chequer(u, v));
        color = color.lerp(Vec3::new(0.055, 0.105, 0.030) * (0.6 + 0.8 * grain), moss * 0.85);
        Texel { color, height: joint * 0.7 + 0.16 * tone + grain * 0.14 - crack * 0.25, roughness: 0.80 + 0.12 * grain - 0.10 * tone, metallic: 0.0 }
    })
}

/// What lava becomes when it is cold: black slabs with cracks, and ash in the hollows.
pub fn basalt_texture() -> TextureSet {
    bake(1024, 0.024, |u, v| {
        let (wu, wv) = (u + (fbm(u, v, 12, 3, 780) - 0.5) * 0.045, v + (fbm(u, v, 12, 3, 781) - 0.5) * 0.045);
        let (a, b, which) = cells(wu.rem_euclid(1.0), wv.rem_euclid(1.0), 9, 782);
        let (c, d, _) = cells(wu.rem_euclid(1.0), wv.rem_euclid(1.0), 30, 785);
        let edge = smooth(0.02, 0.13, b - a);
        let fine = smooth(0.0, 0.10, d - c);
        let grain = fbm(u, v, 120, 3, 788);
        let ash = smooth(0.48, 0.70, fbm(u, v, 6, 4, 789));
        let mut color = Vec3::new(0.030, 0.027, 0.030).lerp(Vec3::new(0.125, 0.108, 0.108), 0.45 * which + 0.45 * grain);
        color = color.lerp(Vec3::new(0.200, 0.172, 0.160) * (0.7 + 0.5 * grain), ash * 0.65);
        color *= (0.25 + 0.75 * edge) * (0.72 + 0.28 * fine) * (0.86 + 0.24 * chequer(u, v));
        Texel { color, height: edge * 0.6 + which * 0.22 + fine * 0.12 + grain * 0.12, roughness: 0.62 + 0.3 * ash, metallic: 0.0 }
    })
}

/// The roofs of railway cars, and what one walks on around the engine: painted plates with rivets along their edges.
pub fn plates_texture() -> TextureSet {
    bake(1024, 0.010, |u, v| {
        let (fx, fy) = ((u * 4.0).fract(), (v * 4.0).fract());
        let which = hash((u * 4.0) as i32, (v * 4.0) as i32, 800);
        let gap = fx.min(1.0 - fx).min(fy.min(1.0 - fy));
        let seam = smooth(0.004, 0.018, gap);
        // Eight rivets to a side, a little away from the edge.
        let rivet = |a: f32, b: f32| Vec2::new((a * 8.0).fract() / 8.0 - 0.0625, b.min(1.0 - b) - 0.060).length();
        let head = 1.0 - smooth(0.012, 0.022, rivet(fx, fy).min(rivet(fy, fx)));
        let rust = smooth(0.52, 0.74, fbm(u, v, 9, 5, 801) + 0.10 * (1.0 - smooth(0.0, 0.14, gap)));
        let grain = fbm(u, v, 110, 2, 803);
        let scratch = smooth(0.72, 0.80, fbm(u, (v * 6.0).fract(), 8, 5, 804));
        let mut color = Vec3::new(0.085, 0.100, 0.112).lerp(Vec3::new(0.155, 0.170, 0.180), 0.5 * which + 0.4 * grain + 0.35 * scratch);
        color = color.lerp(Vec3::new(0.215, 0.085, 0.032) * (0.6 + 0.8 * grain), rust * 0.75);
        color *= (0.30 + 0.70 * seam) * (0.90 + 0.15 * chequer(u, v));
        color += Vec3::splat(0.05) * head;
        Texel { color, height: seam * 0.5 + head * 0.5 + grain * 0.03, roughness: 0.42 + 0.40 * rust + 0.10 * grain, metallic: 0.55 * (1.0 - rust) }
    })
}

/// The top of a desk: long boards of dark wood under lacquer, with the rings of old mugs on it.
pub fn desk_texture() -> TextureSet {
    bake(1024, 0.004, |u, v| {
        let row = (v * 4.0).floor();
        let tone = hash(row as i32, 3, 840);
        let across = (v * 4.0).fract();
        let grain = fbm(u, (v * 6.0 + tone).fract(), 5, 6, 841 + row as u32);
        let lines = (0.5 + 0.5 * ((across * 1.3 + (grain - 0.5) * 1.5) * 34.0 + tone * 20.0).sin()).powf(1.6);
        let pores = smooth(0.62, 0.80, fbm(u, (v * 12.0).fract(), 40, 2, 850));
        let seam = smooth(0.0, 0.010, across.min(1.0 - across));
        let ring = |x: f32, y: f32, r: f32| {
            let off = (Vec2::new(u - x, v - y).length() - r).abs();
            (1.0 - smooth(0.004, 0.009, off)) * smooth(0.35, 0.60, fbm(u, v, 9, 3, 852))
        };
        let stain = ring(0.30, 0.62, 0.13).max(ring(0.76, 0.22, 0.13));
        let mut color = Vec3::new(0.110, 0.046, 0.020).lerp(Vec3::new(0.300, 0.150, 0.066), 0.22 * tone + 0.34 * grain + 0.40 * lines);
        color *= (0.45 + 0.55 * seam) * (1.0 - 0.35 * pores) * (0.84 + 0.30 * chequer(u, v)) * (1.0 - 0.35 * stain);
        Texel { color, height: seam * 0.6 + 0.10 * lines - 0.20 * pores, roughness: 0.34 + 0.18 * grain + 0.25 * stain, metallic: 0.0 }
    })
}

/// Deep blue wool with stars on every other tile, and a line of yellow around each of them.
pub fn carpet_texture() -> TextureSet {
    bake(1024, 0.020, |u, v| {
        let (tx, ty) = ((u * 4.0).floor() as i32, (v * 4.0).floor() as i32);
        // The pile is never quite straight.
        let bend = Vec2::new(fbm(u, v, 40, 2, 860) - 0.5, fbm(u, v, 40, 2, 861) - 0.5) * 0.045;
        let p = Vec2::new((u * 4.0).fract() - 0.5, (v * 4.0).fract() - 0.5) + bend;
        let is_light = (tx + ty) % 2 == 0;
        let angle = p.y.atan2(p.x) + 0.3 * tx as f32;
        // Five points.
        let k = (angle * 5.0 / std::f32::consts::TAU).rem_euclid(1.0);
        let edge = 0.26 - 0.26 * (1.0 - (2.0 * k - 1.0).abs()).min(1.0) * 0.55;
        let star = if is_light { 1.0 - smooth(edge - 0.018, edge + 0.018, p.length()) } else { 0.0 };
        let border = p.abs().max_element();
        let line = smooth(0.425, 0.440, border) * (1.0 - smooth(0.462, 0.478, border));
        let dot = if is_light { 0.0 } else { 1.0 - smooth(0.055, 0.080, p.length()) };
        let tuft = fbm(u, v, 200, 2, 862);
        let (loops, _, _) = cells(u, v, 128, 863);
        let wear = fbm(u, v, 6, 4, 864);
        let ground = if is_light { Vec3::new(0.050, 0.165, 0.330) } else { Vec3::new(0.034, 0.112, 0.245) };
        let mut color = ground.lerp(Vec3::new(0.82, 0.56, 0.13), star * 0.92);
        color = color.lerp(Vec3::new(0.30, 0.42, 0.52), line * 0.55);
        color = color.lerp(Vec3::new(0.62, 0.18, 0.16), dot * 0.9);
        color *= 0.62 + 0.50 * tuft + 0.22 * wear;
        Texel { color, height: 0.55 * (1.0 - loops) + 0.4 * tuft + 0.12 * star, roughness: 0.97, metallic: 0.0 }
    })
}

/// Poured concrete that many wheels have crossed: slabs of two by two tiles, with oil on them and yellow corners.
pub fn concrete_texture() -> TextureSet {
    bake(1024, 0.006, |u, v| {
        let slab = |x: f32| ((x * 2.0).fract() - 0.5).abs();
        let gap = 0.5 - slab(u).max(slab(v));
        let seam = smooth(0.002, 0.007, gap);
        let grit = fbm(u, v, 180, 2, 870);
        let cloud = fbm(u, v, 5, 6, 871);
        let tone = hash((u * 2.0) as i32, (v * 2.0) as i32, 872);
        let crack = 1.0 - smooth(0.0, 0.010, (fbm(u, v, 7, 5, 873) - 0.5).abs()) * smooth(0.55, 0.50, fbm(u, v, 3, 3, 874));
        let crack = crack * smooth(0.56, 0.64, fbm(u, v, 4, 3, 875));
        let oil = 0.35 * smooth(0.66, 0.78, fbm(u, v, 9, 4, 876));
        // Marks at the corners of the slabs, worn off here and there.
        let near = |x: f32| 0.5 - slab(x);
        let (a, b) = (near(u), near(v));
        let mark = smooth(0.020, 0.024, a.min(b)) * (1.0 - smooth(0.040, 0.044, a.min(b))) * (1.0 - smooth(0.115, 0.120, a.max(b)));
        let mark = mark * smooth(0.36, 0.50, fbm(u, v, 30, 3, 877));
        let mut color = Vec3::new(0.190, 0.196, 0.205).lerp(Vec3::new(0.330, 0.330, 0.325), 0.30 * cloud + 0.38 * tone + 0.30 * grit);
        color *= (0.42 + 0.58 * seam) * (1.0 - 0.30 * crack) * (0.92 + 0.13 * chequer(u, v));
        color = color.lerp(Vec3::new(0.045, 0.044, 0.048), 0.70 * oil);
        color = color.lerp(Vec3::new(0.78, 0.48, 0.04), 0.85 * mark);
        Texel { color, height: 0.6 * seam + 0.10 * grit - 0.3 * crack, roughness: 0.80 - 0.50 * oil - 0.10 * mark, metallic: 0.0 }
    })
}

/// Steel to walk on: a plate per tile, with raised strokes that take turns in which way they lean.
pub fn tread_texture() -> TextureSet {
    bake(1024, 0.010, |u, v| {
        let (fx, fy) = ((u * 4.0).fract(), (v * 4.0).fract());
        let which = hash((u * 4.0) as i32, (v * 4.0) as i32, 880);
        let gap = fx.min(1.0 - fx).min(fy.min(1.0 - fy));
        let seam = smooth(0.006, 0.020, gap);
        let (cx, cy) = ((fx * 8.0).floor(), (fy * 8.0).floor());
        let p = Vec2::new((fx * 8.0).fract() - 0.5, (fy * 8.0).fract() - 0.5);
        let leans = if (cx + cy) as i32 % 2 == 0 { 1.0 } else { -1.0 };
        let (along, across) = ((p.x + leans * p.y) * 0.7071, (p.x - leans * p.y) * 0.7071);
        let stroke = 1.0 - smooth(0.07, 0.13, across.abs() + 0.55 * (along.abs() - 0.22).max(0.0));
        let stroke = stroke * (1.0 - smooth(0.40, 0.46, along.abs())) * smooth(0.050, 0.070, gap);
        let screw = 1.0 - smooth(0.012, 0.020, Vec2::new(fx.min(1.0 - fx) - 0.045, fy.min(1.0 - fy) - 0.045).length());
        let rust = smooth(0.60, 0.78, fbm(u, v, 8, 5, 881)) * (1.0 - stroke);
        let grain = fbm(u, v, 120, 2, 882);
        let wear = fbm(u, v, 6, 4, 883);
        let mut color = Vec3::new(0.112, 0.116, 0.128).lerp(Vec3::new(0.190, 0.194, 0.205), 0.35 * which + 0.35 * grain + 0.40 * wear);
        color = color.lerp(Vec3::new(0.42, 0.42, 0.43), 0.55 * stroke * (0.4 + 0.8 * wear)) + Vec3::splat(0.10) * screw;
        color = color.lerp(Vec3::new(0.200, 0.080, 0.030) * (0.6 + 0.8 * grain), 0.65 * rust);
        color *= (0.30 + 0.70 * seam) * (0.90 + 0.15 * chequer(u, v));
        Texel { color, height: 0.45 * seam + 0.50 * stroke + 0.3 * screw + 0.02 * grain, roughness: 0.46 + 0.35 * rust + 0.10 * grain - 0.12 * stroke, metallic: 0.45 * (1.0 - rust) }
    })
}

/// The floor of the machine: dark tiles as smooth as glass, with lines of copper let into them like those of a chip.
pub fn circuit_texture() -> TextureSet {
    bake(1024, 0.004, |u, v| {
        let (fx, fy) = ((u * 4.0).fract(), (v * 4.0).fract());
        let (tx, ty) = ((u * 4.0).floor() as i32, (v * 4.0).floor() as i32);
        let which = hash(tx, ty, 890);
        let gap = fx.min(1.0 - fx).min(fy.min(1.0 - fy));
        let seam = smooth(0.004, 0.014, gap);
        // Every tile has some lines with a corner in them, and a pad at each end.
        let (x, y) = if which < 0.25 { (fx, fy) } else if which < 0.5 { (1.0 - fx, fy) } else if which < 0.75 { (fy, 1.0 - fx) } else { (1.0 - fy, 1.0 - fx) };
        let (mut line, mut pad) = (0.0f32, 0.0f32);
        for k in 0..4 {
            let at = 0.20 + 0.13 * k as f32;
            let end = 0.88 - 0.10 * k as f32;
            let flat = if (0.12..at).contains(&x) { (y - at).abs() } else { 1.0 };
            let bent = if (at..at + 0.12).contains(&x) { (y - at - (x - at)).abs() * 0.7071 } else { 1.0 };
            let up = if (at + 0.12..end).contains(&y) { (x - at - 0.12).abs() } else { 1.0 };
            line = line.max(1.0 - smooth(0.007, 0.013, flat.min(bent).min(up)));
            for spot in [Vec2::new(0.12, at), Vec2::new(at + 0.12, end)] {
                let off = (Vec2::new(x, y) - spot).length();
                pad = pad.max((1.0 - smooth(0.024, 0.030, off)) * smooth(0.010, 0.014, off));
            }
        }
        let copper = line.max(pad) * smooth(0.10, 0.80, which * 7.0 % 1.0 + 0.35);
        let grain = fbm(u, v, 90, 3, 891);
        let smear = fbm(u, v, 6, 5, 892);
        let mut color = Vec3::new(0.060, 0.068, 0.092).lerp(Vec3::new(0.100, 0.112, 0.145), 0.5 * hash(tx, ty, 893) + 0.5 * smear);
        color *= (0.35 + 0.65 * seam) * (0.86 + 0.30 * chequer(u, v));
        color = color.lerp(Vec3::new(0.62, 0.30, 0.13), 0.80 * copper);
        Texel { color, height: 0.7 * seam - 0.15 * copper, roughness: 0.30 + 0.22 * smear + 0.08 * grain, metallic: 0.75 * copper }
    })
}

/// A quilt: every tile is a patch of another cloth, soft in its middle, with stitches along its edges.
pub fn quilt_texture() -> TextureSet {
    // Pale and dark ones take turns, so that one can count them.
    const CLOTHS: [[Vec3; 2]; 8] = [
        [Vec3::new(0.46, 0.10, 0.13), Vec3::new(0.78, 0.60, 0.46)],
        [Vec3::new(0.08, 0.18, 0.38), Vec3::new(0.60, 0.68, 0.74)],
        [Vec3::new(0.10, 0.28, 0.22), Vec3::new(0.66, 0.68, 0.48)],
        [Vec3::new(0.28, 0.12, 0.34), Vec3::new(0.74, 0.54, 0.66)],
        [Vec3::new(0.66, 0.54, 0.38), Vec3::new(0.50, 0.14, 0.13)],
        [Vec3::new(0.50, 0.58, 0.66), Vec3::new(0.10, 0.20, 0.42)],
        [Vec3::new(0.60, 0.60, 0.40), Vec3::new(0.12, 0.32, 0.24)],
        [Vec3::new(0.66, 0.48, 0.56), Vec3::new(0.36, 0.14, 0.40)],
    ];
    bake(1024, 0.030, |u, v| {
        let (tx, ty) = ((u * 4.0).floor() as i32, (v * 4.0).floor() as i32);
        let (x, y) = ((u * 4.0).fract(), (v * 4.0).fract());
        let is_pale = (tx + ty) % 2 == 0;
        let which = (hash(tx, ty, 870) * 4.0) as usize % 4 + if is_pale { 4 } else { 0 };
        let [ground, print] = CLOTHS[which];
        let pattern = match (hash(tx, ty, 871) * 5.0) as i32 {
            0 => smooth(0.30, 0.36, ((x * 6.0).fract() - 0.5).abs()),
            1 => 1.0 - smooth(0.20, 0.26, Vec2::new((x * 5.0).fract() - 0.5, (y * 5.0).fract() - 0.5).length()),
            2 => 0.5 * smooth(0.22, 0.27, ((x * 4.0).fract() - 0.5).abs()) + 0.5 * smooth(0.22, 0.27, ((y * 4.0).fract() - 0.5).abs()),
            3 => smooth(0.26, 0.32, (((x + y) * 4.0).fract() - 0.5).abs()),
            _ => 1.0 - smooth(0.05, 0.09, (((x * 3.0).fract() - 0.5).abs() + ((y * 3.0).fract() - 0.5).abs() - 0.28).abs()),
        };
        let gap = x.min(1.0 - x).min(y.min(1.0 - y));
        let seam = smooth(0.0, 0.035, gap);
        // Stitches go along the edges.
        let along = if x.min(1.0 - x) < y.min(1.0 - y) { y } else { x };
        let stitch = (1.0 - smooth(0.007, 0.013, (gap - 0.055).abs())) * smooth(0.20, 0.30, ((along * 14.0).fract() - 0.5).abs());
        let puff = (smooth(0.0, 0.30, gap) * 0.9).powf(0.7);
        let weave = 0.5 + 0.25 * (u * 1600.0).sin() + 0.25 * (v * 1600.0).sin();
        let fold = fbm(u, v, 12, 3, 872);
        let mut color = ground.lerp(print, pattern * 0.75) * 0.62;
        color *= (0.30 + 0.70 * seam) * (0.80 + 0.12 * weave + 0.24 * fold);
        color = color.lerp(Vec3::new(0.80, 0.74, 0.60), stitch * 0.85);
        Texel { color, height: puff + 0.30 * fold - 0.15 * stitch + 0.03 * weave, roughness: 0.92, metallic: 0.0 }
    })
}

/// Stones beside a railway, as they look when they fly past: long streaks more than stones.
pub fn passing_ground_texture() -> TextureSet {
    bake(1024, 0.012, |u, v| {
        let (a, b, which) = cells(u, v, 22, 820);
        let cloud = fbm(u, v, 5, 5, 823);
        let tuft = smooth(0.58, 0.72, fbm(u, v, 14, 4, 824));
        let stone = smooth(0.05, 0.16, b - a) * smooth(0.62, 0.70, which);
        let grain = fbm(u, v, 130, 2, 825);
        let mut color = Vec3::new(0.225, 0.110, 0.055).lerp(Vec3::new(0.430, 0.245, 0.130), 0.6 * cloud + 0.35 * grain);
        color = color.lerp(Vec3::new(0.30, 0.20, 0.15) * (0.6 + 0.6 * which), stone * 0.7);
        color = color.lerp(Vec3::new(0.130, 0.140, 0.055) * (0.6 + 0.8 * grain), tuft * 0.7);
        Texel { color, height: 0.3 * cloud + 0.5 * stone * (1.0 - a) + 0.1 * grain + 0.15 * tuft, roughness: 0.93, metallic: 0.0 }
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
    ground_at(Vec2::ZERO, half, uv_scale)
}
/// The same around some other place than the middle, with the pattern where it would be otherwise.
pub fn ground_at(at: Vec2, half: Vec2, uv_scale: f32) -> Mesh {
    let c = [[-half.x, half.y], [half.x, half.y], [half.x, -half.y], [-half.x, -half.y]].map(|[x, z]| [x + at.x, z + at.y]);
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
